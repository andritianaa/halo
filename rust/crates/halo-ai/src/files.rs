//! The files both apps read.
//!
//! `ai.json`:
//! ```json
//! { "version": 1, "online": true, "active": "Claude",
//!   "providers": { "Claude": { "key": "enc:…", "model": "…", "address": "" } } }
//! ```
//! A key is encrypted by Windows for this user (DPAPI), so a copy is useless elsewhere.
use crate::{Provider, secret};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fmt, io,
    path::{Path, PathBuf},
};

const SETUP: &str = "ai.json";
pub(crate) const MODELS: &str = "ai-models.json";

/// `%APPDATA%\Halo`, or `%HALO_HOME%` when set, like Halo's other settings.
#[must_use]
pub fn folder() -> PathBuf {
    if let Some(home) = std::env::var_os("HALO_HOME").filter(|home| !home.is_empty()) {
        return PathBuf::from(home);
    }
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Halo")
}

/// Replaces a file in one step, so that a reader never sees half of it.
pub(crate) fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let new = path.with_extension("json.new");
    std::fs::write(&new, bytes)?;
    std::fs::rename(&new, path)
}

/// What the user gave for one provider.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Account {
    pub key: String,
    pub model: String,
    /// Only for a program on the user's own PC or network.
    pub address: String,
}

impl fmt::Debug for Account {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Never the key: this ends up in logs.
        f.debug_struct("Account")
            .field("key", &!self.key.is_empty())
            .field("model", &self.model)
            .field("address", &self.address)
            .finish()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Setup {
    /// Off when the user forbids online AI in Halo's privacy page.
    pub online: bool,
    pub active: Provider,
    pub accounts: BTreeMap<Provider, Account>,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            online: true,
            active: Provider::OpenAi,
            accounts: BTreeMap::new(),
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Stored {
    #[serde(default)]
    version: u32,
    #[serde(default = "yes")]
    online: bool,
    #[serde(default)]
    active: String,
    #[serde(default)]
    providers: BTreeMap<String, StoredAccount>,
}

const fn yes() -> bool {
    true
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct StoredAccount {
    key: String,
    model: String,
    address: String,
}

impl Setup {
    /// `None` when there is no file, or nothing readable in it.
    #[must_use]
    pub fn load(folder: &Path) -> Option<Self> {
        let bytes = std::fs::read(folder.join(SETUP)).ok()?;
        let stored: Stored = serde_json::from_slice(&bytes).ok()?;
        let accounts = stored.providers.into_iter().filter_map(|(name, stored)| {
            let account = Account {
                // A key from another PC or user cannot be read; the user pastes it again.
                key: secret::open(&stored.key).unwrap_or_default(),
                model: stored.model,
                address: stored.address,
            };
            Some((Provider::parse(&name)?, account))
        });
        Some(Self {
            online: stored.online,
            accounts: accounts.collect(),
            active: Provider::parse(&stored.active).unwrap_or(Provider::OpenAi),
        })
    }

    /// Whether Halo already wrote the file, readable or not.
    #[must_use]
    pub fn exists(folder: &Path) -> bool {
        folder.join(SETUP).exists()
    }

    /// Fails rather than write a key that is not encrypted.
    pub fn save(&self, folder: &Path) -> io::Result<()> {
        let mut providers = BTreeMap::new();
        for (provider, account) in &self.accounts {
            if *account == Account::default() {
                continue;
            }
            let stored = StoredAccount {
                key: secret::seal(&account.key)?,
                model: account.model.clone(),
                address: account.address.clone(),
            };
            providers.insert(provider.as_str().to_owned(), stored);
        }
        let stored = Stored {
            version: 1,
            online: self.online,
            active: self.active.as_str().into(),
            providers,
        };
        write(&folder.join(SETUP), &serde_json::to_vec_pretty(&stored)?)
    }

    /// The account of a provider, empty when it has none.
    #[must_use]
    pub fn account(&self, provider: Provider) -> &Account {
        static NONE: Account = Account {
            key: String::new(),
            model: String::new(),
            address: String::new(),
        };
        self.accounts.get(&provider).unwrap_or(&NONE)
    }

    /// The user has given what this provider needs to be asked for its models.
    #[must_use]
    pub fn known(&self, provider: Provider) -> bool {
        let account = self.account(provider);
        match provider {
            Provider::Custom => !account.address.trim().is_empty(),
            Provider::Ollama | Provider::LmStudio => *account != Account::default(),
            _ => !account.key.trim().is_empty(),
        }
    }

    /// It can answer: known, with a model.
    #[must_use]
    pub fn ready(&self, provider: Provider) -> bool {
        self.known(provider) && !self.account(provider).model.trim().is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("halo-ai-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder
    }

    #[cfg(windows)]
    #[test]
    fn keys_are_encrypted_in_the_file_and_never_printed() {
        let folder = temporary("setup");
        assert!(!Setup::exists(&folder) && Setup::load(&folder).is_none());
        let mut setup = Setup {
            active: Provider::Groq,
            online: false,
            ..Setup::default()
        };
        for (provider, key) in [(Provider::Groq, "plain-secret"), (Provider::Xai, "other")] {
            let account = Account {
                key: key.into(),
                model: "m".into(),
                address: String::new(),
            };
            setup.accounts.insert(provider, account);
        }
        setup.save(&folder).unwrap();
        let raw = std::fs::read_to_string(folder.join(SETUP)).unwrap();
        assert!(!raw.contains("plain-secret") && raw.contains("enc:"));
        assert!(!format!("{setup:?}").contains("plain-secret"));
        assert_eq!(Setup::load(&folder), Some(setup));
        // A key that cannot be opened is dropped, the rest stays.
        let broken = raw.replace("enc:", "enc:AAAA");
        std::fs::write(folder.join(SETUP), broken).unwrap();
        let read = Setup::load(&folder).unwrap();
        assert_eq!(read.account(Provider::Groq).key, "");
        assert_eq!(read.account(Provider::Groq).model, "m");
        assert!(!read.ready(Provider::Groq));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_damaged_file_or_an_unknown_name_is_no_setup() {
        let folder = temporary("damaged");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(SETUP), "{").unwrap();
        assert!(Setup::load(&folder).is_none());
        std::fs::write(
            folder.join(SETUP),
            r#"{"active":"Nobody","providers":{"Nobody":{"key":"x"},"Ollama":{"model":"m"}}}"#,
        )
        .unwrap();
        let setup = Setup::load(&folder).unwrap();
        assert!(setup.online && setup.ready(Provider::Ollama));
        assert_eq!(setup.accounts.len(), 1);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
