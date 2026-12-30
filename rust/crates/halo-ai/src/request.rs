//! What to send to a provider. Nothing here touches the network.
use crate::{Problem, Provider, list::Listed};
use serde_json::{Value, json};
use std::net::{IpAddr, Ipv6Addr};

/// One HTTP request. The key is in `headers`; it never goes in the address.
#[derive(Clone, PartialEq)]
pub struct Request {
    pub url: String,
    pub headers: Vec<(&'static str, String)>,
    /// Sent as JSON with POST; without it, the request is a GET.
    pub body: Option<Value>,
}

/// A question, with the instructions that go before it.
#[derive(Clone, Copy)]
pub struct Ask<'a> {
    pub model: &'a str,
    pub system: &'a str,
    pub text: &'a str,
    pub stream: bool,
}

/// The address requests start from: the provider's own, or the user's once checked.
pub fn address(provider: Provider, custom: &str) -> Result<String, Problem> {
    let custom = custom.trim().trim_end_matches('/');
    if !provider.own_address() || (custom.is_empty() && provider != Provider::Custom) {
        return Ok(provider.base().into());
    }
    let (secure, rest) = if let Some(rest) = strip(custom, "https://") {
        (true, rest)
    } else if let Some(rest) = strip(custom, "http://") {
        (false, rest)
    } else {
        return Err(Problem::Address);
    };
    let host = rest.split('/').next().unwrap_or_default();
    let odd = |c: char| c.is_whitespace() || c.is_control() || matches!(c, '@' | '?' | '#' | '\\');
    if host.is_empty() || custom.contains(odd) {
        return Err(Problem::Address);
    }
    if secure || local(host) {
        Ok(custom.into())
    } else {
        Err(Problem::NotSecure)
    }
}

fn strip<'a>(text: &'a str, start: &str) -> Option<&'a str> {
    let (head, rest) = text.split_at_checked(start.len())?;
    head.eq_ignore_ascii_case(start).then_some(rest)
}

/// This PC or the local network, where plain HTTP is accepted.
fn local(host: &str) -> bool {
    let name = match host.strip_prefix('[') {
        Some(rest) => rest.split(']').next().unwrap_or_default(),
        None => host.split(':').next().unwrap_or_default(),
    };
    match name.parse() {
        Ok(IpAddr::V4(ip)) => ip.is_loopback() || ip.is_private() || ip.is_link_local(),
        Ok(IpAddr::V6(ip)) => {
            ip == Ipv6Addr::LOCALHOST || ip.is_unique_local() || ip.is_unicast_link_local()
        }
        Err(_) => {
            let name = name.to_ascii_lowercase();
            let letters = name.contains(|c: char| c.is_ascii_alphabetic());
            // A single word is a machine of the network. Digits alone are a disguised address.
            letters && !name.starts_with("0x") && !name.contains('.')
                || [".localhost", ".local", ".lan", ".home.arpa"]
                    .iter()
                    .any(|end| name.ends_with(end))
        }
    }
}

/// A key as it may go in a header, without the spaces a paste brings.
fn key(provider: Provider, key: &str) -> Result<&str, Problem> {
    let key = key.trim();
    if key.is_empty() {
        return if provider.own_address() {
            Ok(key)
        } else {
            Err(Problem::NoKey)
        };
    }
    if key.len() > 4096 || !key.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(Problem::WrongKey);
    }
    Ok(key)
}

fn headers(provider: Provider, key: &str) -> Vec<(&'static str, String)> {
    match provider {
        Provider::Claude => vec![
            ("x-api-key", key.into()),
            ("anthropic-version", "2023-06-01".into()),
        ],
        Provider::Gemini => vec![("x-goog-api-key", key.into())],
        _ if key.is_empty() => Vec::new(),
        _ => vec![("authorization", format!("Bearer {key}"))],
    }
}

/// Asks for the list of models.
pub fn models(provider: Provider, custom: &str, secret: &str) -> Result<Request, Problem> {
    let secret = key(provider, secret)?;
    let base = address(provider, custom)?;
    let url = match provider {
        Provider::Claude => format!("{base}/models?limit=1000"),
        Provider::Gemini => format!("{base}/models?pageSize=1000"),
        Provider::OpenRouter => format!("{base}/models?output_modalities=text&limit=1000"),
        // These two keep their catalogue apart from the address that answers.
        Provider::Fireworks => {
            "https://api.fireworks.ai/v1/accounts/fireworks/models?pageSize=200".into()
        }
        Provider::Cohere => "https://api.cohere.com/v1/models?endpoint=chat&page_size=1000".into(),
        _ => format!("{base}/models"),
    };
    Ok(Request {
        url,
        headers: headers(provider, secret),
        body: None,
    })
}

/// The next page of the list. Only a page number comes from the answer, never an address.
#[must_use]
pub fn more_models(first: &Request, listed: &Listed) -> Option<Request> {
    let (name, value) = listed.next.as_ref()?;
    let mut next = first.clone();
    next.url = format!("{}&{name}={}", first.url, escape(value));
    Some(next)
}

/// OpenRouter shows its list to anyone, so its keys are checked on their own page.
pub fn check(provider: Provider, secret: &str) -> Result<Option<Request>, Problem> {
    if provider != Provider::OpenRouter {
        return Ok(None);
    }
    Ok(Some(Request {
        url: format!("{}/key", provider.base()),
        headers: headers(provider, key(provider, secret)?),
        body: None,
    }))
}

/// Asks one question.
pub fn chat(
    provider: Provider,
    custom: &str,
    secret: &str,
    ask: Ask<'_>,
) -> Result<Request, Problem> {
    let secret = key(provider, secret)?;
    let base = address(provider, custom)?;
    let model = ask.model.trim();
    if model.is_empty() {
        return Err(Problem::NoModel);
    }
    let user = json!({ "role": "user", "content": ask.text });
    let (url, body) = match provider {
        Provider::Claude => {
            let mut body = json!({
                "model": model, "max_tokens": 8192, "messages": [user], "stream": ask.stream
            });
            if !ask.system.is_empty() {
                body["system"] = ask.system.into();
            }
            (format!("{base}/messages"), body)
        }
        Provider::Gemini => {
            let action = if ask.stream {
                "streamGenerateContent?alt=sse"
            } else {
                "generateContent"
            };
            let mut body =
                json!({ "contents": [{ "role": "user", "parts": [{ "text": ask.text }] }] });
            if !ask.system.is_empty() {
                body["systemInstruction"] = json!({ "parts": [{ "text": ask.system }] });
            }
            (format!("{base}/models/{}:{action}", escape(model)), body)
        }
        _ => {
            let mut messages = vec![user];
            if !ask.system.is_empty() {
                messages.insert(0, json!({ "role": "system", "content": ask.system }));
            }
            (
                format!("{base}/chat/completions"),
                json!({ "model": model, "messages": messages, "stream": ask.stream }),
            )
        }
    };
    Ok(Request {
        url,
        headers: headers(provider, secret),
        body: Some(body),
    })
}

fn escape(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'-' | b'_' | b'.' | b'~' => char::from(b).to_string(),
            _ if b.is_ascii_alphanumeric() => char::from(b).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_http_only_goes_to_this_pc_or_the_local_network() {
        for good in [
            "https://ai.example.com/v1",
            "http://localhost:8080/v1/",
            "http://127.0.0.1:1234",
            "http://192.168.1.20:11434/v1",
            "http://[::1]:8080/v1",
            "http://nas:8080/v1",
            "HTTP://server.local/v1",
        ] {
            assert!(address(Provider::Custom, good).is_ok(), "{good}");
        }
        for (bad, problem) in [
            ("http://ai.example.com/v1", Problem::NotSecure),
            ("http://8.8.8.8/v1", Problem::NotSecure),
            ("http://134744072/v1", Problem::NotSecure),
            ("http://0x08080808/v1", Problem::NotSecure),
            ("http://localhost.example.com", Problem::NotSecure),
            ("http://localhost@evil.example/v1", Problem::Address),
            ("https://a.example/v1?x=1", Problem::Address),
            ("https://a.example\\@b.example", Problem::Address),
            ("ftp://a.example", Problem::Address),
            ("https://", Problem::Address),
            ("", Problem::Address),
        ] {
            assert_eq!(address(Provider::Custom, bad), Err(problem), "{bad}");
        }
        // A typed address never moves a provider's key elsewhere.
        assert_eq!(
            address(Provider::OpenAi, "https://evil.example").unwrap(),
            Provider::OpenAi.base()
        );
        assert_eq!(
            address(Provider::Ollama, " ").unwrap(),
            Provider::Ollama.base()
        );
    }

    #[test]
    fn keys_stay_out_of_addresses_and_bad_ones_are_refused() {
        let ask = Ask {
            model: "a/b",
            system: "be brief",
            text: "hello",
            stream: true,
        };
        for provider in crate::PROVIDERS {
            let request = chat(provider, "http://localhost:1/v1", " secret-key\r\n", ask).unwrap();
            assert!(!request.url.contains("secret"), "{provider:?}");
            assert!(
                request
                    .headers
                    .iter()
                    .any(|(_, v)| v.contains("secret-key"))
            );
            assert!(models(provider, "http://localhost:1/v1", "k").is_ok());
            let own = provider.own_address();
            assert_eq!(chat(provider, "http://localhost:1", "", ask).is_ok(), own);
            assert!(chat(provider, "http://localhost:1", "two words", ask).is_err());
        }
        let gemini = chat(Provider::Gemini, "", "k", ask).unwrap();
        assert!(
            gemini
                .url
                .ends_with("/models/a%2Fb:streamGenerateContent?alt=sse")
        );
    }
}
