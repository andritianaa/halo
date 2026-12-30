//! The models each provider offers this user, kept between two launches.
use crate::{Problem, Provider, files};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    io,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

const DAY: u64 = 24 * 60 * 60;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Model {
    pub id: String,
    /// What the provider calls it; the identifier when it says nothing else.
    pub name: String,
}

/// One page of an answer.
#[derive(Debug, PartialEq)]
pub struct Listed {
    pub models: Vec<Model>,
    /// The parameter that asks for the page after this one.
    pub next: Option<(&'static str, String)>,
}

impl Listed {
    /// Reads the answer to [`crate::models`]. Models that cannot write are left out when the
    /// provider says so, or when their name does.
    pub fn read(provider: Provider, json: &str) -> Result<Self, Problem> {
        let root: Value = serde_json::from_str(json).map_err(|_| Problem::Address)?;
        let rows = root
            .as_array()
            .or_else(|| root["data"].as_array())
            .or_else(|| root["models"].as_array())
            .ok_or(Problem::Address)?;
        let models: Vec<Model> = rows.iter().filter_map(|row| model(provider, row)).collect();
        let token = |name: &str| root[name].as_str().filter(|t| !t.is_empty());
        let next = match provider {
            Provider::Gemini | Provider::Fireworks => {
                token("nextPageToken").map(|token| ("pageToken", token.into()))
            }
            Provider::Cohere => token("next_page_token").map(|token| ("page_token", token.into())),
            Provider::Claude if root["has_more"] == true => {
                token("last_id").map(|id| ("after_id", id.into()))
            }
            _ => None,
        };
        Ok(Self { models, next })
    }
}

fn model(provider: Provider, row: &Value) -> Option<Model> {
    let writes = match provider {
        Provider::Gemini => row["supportedGenerationMethods"]
            .as_array()
            .is_some_and(|all| all.iter().any(|m| m == "generateContent")),
        Provider::Fireworks => row["supportsServerless"] == true,
        Provider::Cohere => row["is_deprecated"] != true,
        Provider::Mistral => row["capabilities"]["completion_chat"] != false,
        Provider::Together => row["type"].as_str().is_none_or(|kind| kind == "chat"),
        _ => true,
    };
    let id = row["id"].as_str().or_else(|| row["name"].as_str())?.trim();
    let id = id.strip_prefix("models/").unwrap_or(id);
    let small = id.to_ascii_lowercase();
    let other = [
        "embed",
        "whisper",
        "tts",
        "dall-e",
        "moderation",
        "transcribe",
        "rerank",
        "sora-",
    ];
    if !writes || id.is_empty() || other.iter().any(|word| small.contains(word)) {
        return None;
    }
    let name = ["display_name", "displayName", "name"]
        .iter()
        .find_map(|key| row[*key].as_str())
        .map(str::trim)
        .filter(|name| !name.is_empty() && !name.contains("models/"))
        .unwrap_or(id);
    Some(Model {
        id: id.into(),
        name: name.into(),
    })
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Known {
    /// The user's own address it came from, empty for a provider's.
    address: String,
    /// Seconds since 1970: the last attempt, and the last that worked.
    tried: u64,
    fetched: u64,
    models: Vec<Model>,
}

/// The last good list of each provider.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Models(BTreeMap<String, Known>);

#[must_use]
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs())
}

impl Models {
    #[must_use]
    pub fn load(folder: &Path) -> Self {
        std::fs::read(folder.join(files::MODELS))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, folder: &Path) -> io::Result<()> {
        files::write(&folder.join(files::MODELS), &serde_json::to_vec(self)?)
    }

    fn known(&self, provider: Provider, address: &str) -> Option<&Known> {
        self.0
            .get(provider.as_str())
            .filter(|known| known.address == address)
    }

    #[must_use]
    pub fn of(&self, provider: Provider, address: &str) -> &[Model] {
        self.known(provider, address)
            .map_or(&[], |known| &known.models)
    }

    /// When the list shown was made, in seconds since 1970.
    #[must_use]
    pub fn fetched(&self, provider: Provider, address: &str) -> Option<u64> {
        self.known(provider, address)
            .map(|known| known.fetched)
            .filter(|&time| time > 0)
    }

    /// Whether a day has passed since the last attempt, or the clock was moved back.
    #[must_use]
    pub fn due(&self, provider: Provider, address: &str, now: u64) -> bool {
        self.known(provider, address)
            .is_none_or(|known| now.abs_diff(known.tried) >= DAY)
    }

    /// Notes an attempt. A failed or empty one keeps the last good list.
    pub fn record(
        &mut self,
        (provider, address): (Provider, &str),
        now: u64,
        models: Option<Vec<Model>>,
    ) {
        let known = self.0.entry(provider.as_str().into()).or_default();
        if known.address != address {
            *known = Known {
                address: address.into(),
                ..Known::default()
            };
        }
        known.tried = now;
        if let Some(mut models) = models.filter(|models| !models.is_empty()) {
            models.sort_by_cached_key(|model| model.name.to_lowercase());
            models.dedup_by(|a, b| a.id == b.id);
            known.models = models;
            known.fetched = now;
        }
    }

    pub fn forget(&mut self, provider: Provider) {
        self.0.remove(provider.as_str());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(provider: Provider, json: &str) -> Vec<String> {
        let listed = Listed::read(provider, json).unwrap();
        listed.models.into_iter().map(|model| model.id).collect()
    }

    #[test]
    fn every_shape_of_list_is_read() {
        let gemini = r#"{"models":[{"name":"models/g-1","displayName":"G 1","supportedGenerationMethods":["generateContent"]},{"name":"models/e","supportedGenerationMethods":["embedContent"]}],"nextPageToken":"n&x"}"#;
        assert_eq!(ids(Provider::Gemini, gemini), ["g-1"]);
        let listed = Listed::read(Provider::Gemini, gemini).unwrap();
        assert_eq!(listed.models[0].name, "G 1");
        let first = crate::models(Provider::Gemini, "", "k").unwrap();
        let next = crate::more_models(&first, &listed).unwrap();
        assert!(next.url.ends_with("?pageSize=1000&pageToken=n%26x"));

        let plain = r#"{"object":"list","data":[{"id":"m"},{"id":"text-embedding-1"}]}"#;
        assert_eq!(ids(Provider::OpenAi, plain), ["m"]);
        let bare = r#"[{"id":"a/b","type":"chat"},{"id":"c","type":"image"}]"#;
        assert_eq!(ids(Provider::Together, bare), ["a/b"]);
        let cohere = r#"{"models":[{"name":"c-1"},{"name":"c-0","is_deprecated":true}]}"#;
        assert_eq!(ids(Provider::Cohere, cohere), ["c-1"]);
        let path = "accounts/fireworks/models/k";
        let fireworks = format!(
            r#"{{"models":[{{"name":"{path}","displayName":"K","supportsServerless":true}},{{"name":"x"}}]}}"#
        );
        assert_eq!(ids(Provider::Fireworks, &fireworks), [path]);
        assert_eq!(
            Listed::read(Provider::Custom, "<html>").unwrap_err(),
            Problem::Address
        );
    }

    #[test]
    fn a_failed_refresh_keeps_the_last_list_and_waits_a_day() {
        let mut models = Models::default();
        let place = (Provider::Custom, "http://nas/v1");
        let (provider, address) = place;
        assert!(models.due(provider, address, 5));
        let model = |id: &str| Model {
            id: id.into(),
            name: id.into(),
        };
        models.record(place, DAY, Some(vec![model("b"), model("a")]));
        assert_eq!(models.of(provider, address)[0].id, "a");
        assert!(!models.due(provider, address, 2 * DAY - 1));
        models.record(place, 2 * DAY, None);
        assert_eq!(models.of(provider, address).len(), 2);
        assert_eq!(models.fetched(provider, address), Some(DAY));
        assert!(!models.due(provider, address, 2 * DAY + 1));
        assert!(models.due(provider, address, 3 * DAY));
        // Another address is another list.
        assert!(models.of(provider, "http://other/v1").is_empty());
    }
}
