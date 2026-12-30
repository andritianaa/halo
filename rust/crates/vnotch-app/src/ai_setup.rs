//! The AI setup in use, shared by the search and the AI page. Halo notes reads the same file.
use halo_ai::{Account, Provider, Setup};
use parking_lot::Mutex;
use std::{io, path::Path, sync::Arc};
use vnotch_core::settings::NotchSettings;

/// Halo notes starts Halo with this to open the AI page.
pub const PAGE_ARG: &str = "--ai-settings";

static CURRENT: Mutex<Option<Arc<Setup>>> = Mutex::new(None);

/// `None` before the start, and in tests.
pub fn current() -> Option<Arc<Setup>> {
    CURRENT.lock().clone()
}

pub fn allowed(settings: &NotchSettings) -> bool {
    !settings.enable_local_only_mode && settings.allow_online_ai
}

/// Changes the setup and saves it. What could not be saved is not used either.
pub fn update(change: impl FnOnce(&mut Setup)) -> io::Result<()> {
    let mut current = CURRENT.lock();
    let old = current.as_deref().cloned().unwrap_or_default();
    let mut new = old.clone();
    change(&mut new);
    if new != old {
        new.save(&halo_ai::folder())?;
    }
    *current = Some(Arc::new(new));
    Ok(())
}

/// Reads the setup. The keys that 1.0.1 kept with the notch's settings move to it once; returns
/// `true` when they are safely in the new file and must leave the old one.
pub fn start(settings: &NotchSettings) -> bool {
    let (setup, moved) = read(&halo_ai::folder(), settings);
    *CURRENT.lock() = Some(Arc::new(setup));
    moved
}

fn read(folder: &Path, settings: &NotchSettings) -> (Setup, bool) {
    if Setup::exists(folder) {
        // Also after a crash between the two files: the old keys leave the settings then.
        return (Setup::load(folder).unwrap_or_default(), true);
    }
    let old = from_old(settings);
    let saved = old.save(folder);
    if let Err(error) = &saved {
        crate::media::report(format_args!("Saving the AI setup: {error}"));
    }
    (old, saved.is_ok())
}

/// Online AI was allowed or forbidden in the privacy page.
pub fn follow(settings: &NotchSettings) {
    let online = allowed(settings);
    if current().is_some_and(|setup| setup.online != online)
        && let Err(error) = update(|setup| setup.online = online)
    {
        crate::media::report(format_args!("Saving the AI setup: {error}"));
    }
}

fn from_old(s: &NotchSettings) -> Setup {
    let account = |key: &Option<String>, model: &str| Account {
        key: key.as_deref().unwrap_or_default().trim().into(),
        model: model.trim().into(),
        address: String::new(),
    };
    let accounts = [
        (
            Provider::OpenAi,
            account(&s.spotlight_open_ai_api_key, &s.spotlight_open_ai_model),
        ),
        (
            Provider::Gemini,
            account(&s.spotlight_gemini_api_key, &s.spotlight_gemini_model),
        ),
        (
            Provider::Claude,
            account(&s.spotlight_claude_api_key, &s.spotlight_claude_model),
        ),
        (
            Provider::DeepSeek,
            account(&s.spotlight_deep_seek_api_key, &s.spotlight_deep_seek_model),
        ),
    ];
    Setup {
        online: allowed(s),
        active: Provider::parse(&s.spotlight_ai_provider).unwrap_or(Provider::OpenAi),
        accounts: accounts
            .into_iter()
            .filter(|(_, account)| *account != Account::default())
            .collect(),
    }
}

/// Without this, a key removed in the AI page would stay in the old file. Returns whether there
/// was one.
pub fn drop_old(s: &mut NotchSettings) -> bool {
    let mut found = false;
    for key in [
        &mut s.spotlight_open_ai_api_key,
        &mut s.spotlight_gemini_api_key,
        &mut s.spotlight_claude_api_key,
        &mut s.spotlight_deep_seek_api_key,
    ] {
        found |= key.as_ref().is_some_and(|key| !key.is_empty());
        *key = Some(String::new());
    }
    found
}

/// What the search uses: these settings with the current AI setup.
pub fn with_current(settings: &NotchSettings) -> NotchSettings {
    let mut settings = settings.clone();
    if let Some(setup) = current() {
        setup
            .active
            .as_str()
            .clone_into(&mut settings.spotlight_ai_provider);
        settings.ai = Some(setup);
    }
    settings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keys_of_the_last_version_move_once() {
        let folder = std::env::temp_dir().join(format!("halo-ai-move-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let mut settings = NotchSettings {
            spotlight_ai_provider: "Claude".into(),
            spotlight_claude_api_key: Some(" example ".into()),
            spotlight_claude_model: "model".into(),
            spotlight_gemini_api_key: Some("other".into()),
            allow_online_ai: true,
            ..NotchSettings::default()
        };
        let (setup, moved) = read(&folder, &settings);
        assert!(moved && setup.online && setup.ready(Provider::Claude));
        assert_eq!(setup.active, Provider::Claude);
        assert_eq!(setup.account(Provider::Claude).key, "example");
        assert_eq!(setup.accounts.len(), 2);
        assert_eq!(Setup::load(&folder), Some(setup));
        assert!(drop_old(&mut settings) && !drop_old(&mut settings));
        assert_eq!(settings.spotlight_claude_api_key.as_deref(), Some(""));
        // A key removed since then does not come back from old settings.
        Setup::default().save(&folder).unwrap();
        settings.spotlight_claude_api_key = Some("old".into());
        assert_eq!(read(&folder, &settings), (Setup::default(), true));
        let _ = std::fs::remove_dir_all(folder);
    }
}
