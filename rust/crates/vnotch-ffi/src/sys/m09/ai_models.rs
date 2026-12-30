//! Lists a provider's models and tests the user's key, with that key and nothing else.

use std::time::Duration;

use halo_ai::{Account, Ask, Listed, Model, Problem, Provider, Request};

use super::shared_tokio_runtime;

/// The most pages read for one list.
const PAGES: usize = 10;
const MAX_LIST_BYTES: usize = 16 * 1024 * 1024;
const MAX_ERROR_BYTES: usize = 16 * 1024;
const LIST_TIMEOUT: Duration = Duration::from_secs(20);
/// A model on the user's own PC may first have to load.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(90);

/// The start of an error's text, to be compared and never shown.
pub(super) async fn error_text(response: reqwest::Response) -> String {
    let read = read(response, MAX_ERROR_BYTES);
    tokio::time::timeout(Duration::from_secs(5), read)
        .await
        .ok()
        .and_then(Result::ok)
        .unwrap_or_default()
}

/// Reads the body, up to `most` bytes.
async fn read(mut response: reqwest::Response, most: usize) -> Result<String, Problem> {
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|error| failed(&error))? {
        bytes.extend_from_slice(&chunk);
        if bytes.len() > most {
            bytes.truncate(most);
            break;
        }
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn failed(error: &reqwest::Error) -> Problem {
    if error.is_timeout() {
        Problem::Slow
    } else {
        Problem::Offline
    }
}

async fn send(
    client: &reqwest::Client,
    request: &Request,
    timeout: Duration,
) -> Result<String, Problem> {
    let mut builder = match &request.body {
        Some(body) => client.post(&request.url).json(body),
        None => client.get(&request.url),
    }
    .timeout(timeout);
    for (name, value) in &request.headers {
        let mut value =
            reqwest::header::HeaderValue::from_str(value).map_err(|_| Problem::WrongKey)?;
        value.set_sensitive(true);
        builder = builder.header(*name, value);
    }
    let response = builder.send().await.map_err(|error| failed(&error))?;
    let status = response.status().as_u16();
    if (200..300).contains(&status) {
        read(response, MAX_LIST_BYTES).await
    } else {
        Err(halo_ai::problem(status, &error_text(response).await))
    }
}

fn client() -> Result<reqwest::Client, Problem> {
    reqwest::Client::builder()
        .no_proxy()
        // The key is for this address only.
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(10))
        .build()
        .map_err(|_| Problem::Offline)
}

async fn fetch(
    client: &reqwest::Client,
    provider: Provider,
    account: &Account,
) -> Result<Vec<Model>, Problem> {
    let first = halo_ai::models(provider, &account.address, &account.key)?;
    let mut request = first.clone();
    let mut models = Vec::new();
    for _ in 0..PAGES {
        let answer = send(client, &request, LIST_TIMEOUT).await;
        let answer = answer.map_err(|problem| match problem {
            Problem::WrongModel => Problem::Address,
            other => other,
        })?;
        let mut page = Listed::read(provider, &answer)?;
        models.append(&mut page.models);
        let Some(next) = halo_ai::more_models(&first, &page) else {
            break;
        };
        request = next;
    }
    Ok(models)
}

/// The models this account can use. Blocks until the provider has answered.
///
/// # Errors
/// Returns what went wrong, in words the settings page can show.
pub fn list(provider: Provider, account: &Account) -> Result<Vec<Model>, Problem> {
    let runtime = shared_tokio_runtime().map_err(|_| Problem::Offline)?;
    runtime.block_on(fetch(&client()?, provider, account))
}

/// Tries the key: it asks for the list, then for one word when a model is chosen, since only an
/// answer shows that the account has credit. Gives the list back when there is one.
///
/// # Errors
/// Returns what went wrong, in words the settings page can show.
pub fn test(provider: Provider, account: &Account) -> Result<Option<Vec<Model>>, Problem> {
    let runtime = shared_tokio_runtime().map_err(|_| Problem::Offline)?;
    runtime.block_on(async {
        let client = client()?;
        if let Some(check) = halo_ai::check(provider, &account.key)? {
            send(&client, &check, LIST_TIMEOUT).await?;
        }
        let chosen = !account.model.trim().is_empty();
        let models = match fetch(&client, provider, account).await {
            Ok(models) => Some(models),
            // Some servers answer questions without listing their models.
            Err(Problem::Address) if chosen && provider.own_address() => None,
            Err(problem) => return Err(problem),
        };
        if chosen {
            let ask = Ask {
                model: &account.model,
                system: "",
                text: "Reply with the word OK.",
                stream: false,
            };
            let request = halo_ai::chat(provider, &account.address, &account.key, ask)?;
            send(&client, &request, ANSWER_TIMEOUT).await?;
        }
        Ok(models)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use halo_ai::mock::{KEY, Server};

    fn account(server: &Server, key: &str, model: &str) -> Account {
        Account {
            key: key.into(),
            model: model.into(),
            address: server.address.clone(),
        }
    }

    #[test]
    fn a_test_says_what_is_wrong_and_never_follows_a_redirect() {
        let server = Server::start();
        let provider = Provider::Custom;
        let models = list(provider, &account(&server, KEY, "")).unwrap();
        assert_eq!(models[0].id, "normal");
        for (key, model, wrong) in [
            (KEY, "normal", None),
            (KEY, "", None),
            ("bad-key", "normal", Some(Problem::WrongKey)),
            ("", "normal", Some(Problem::WrongKey)),
            (KEY, "poor", Some(Problem::NoCredit)),
            (KEY, "busy", Some(Problem::TooMany)),
            (KEY, "moved", Some(Problem::Moved)),
        ] {
            let result = test(provider, &account(&server, key, model));
            assert_eq!(result.err(), wrong, "{key} {model}");
        }
        let seen = server.seen.lock().unwrap();
        assert!(seen.iter().all(|head| !head.contains("stolen")));
        let nobody = Account {
            address: "http://127.0.0.1:1/v1".into(),
            ..Account::default()
        };
        assert_eq!(list(provider, &nobody), Err(Problem::Offline));
    }
}
