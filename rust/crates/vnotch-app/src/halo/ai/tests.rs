use super::*;
use crate::{
    halo::tools::{Input, Look, Section, Tools},
    settings_editor,
    settings_view::{CONTENT_TOP, SettingsView},
};
use halo_ai::mock::{KEY, Server};
use halo_core::i18n::Lang;
use std::{path::Path, time::Duration};

fn account(key: &str, model: &str) -> Account {
    Account {
        key: key.into(),
        model: model.into(),
        address: String::new(),
    }
}

#[test]
fn the_provider_in_use_changes_only_when_it_cannot_answer() {
    let mut setup = Setup::default();
    setup.accounts.insert(Provider::Groq, account("k", ""));
    settle(&mut setup, Provider::Groq);
    assert_eq!(setup.active, Provider::Groq);
    setup.accounts.insert(Provider::Mistral, account("k", "m"));
    settle(&mut setup, Provider::Mistral);
    assert_eq!(setup.active, Provider::Mistral);
    // A second key does not take the place of the one in use.
    setup.accounts.insert(Provider::Groq, account("k", "m"));
    settle(&mut setup, Provider::Groq);
    assert_eq!(setup.active, Provider::Mistral);
    // Without its key, another that can answer does.
    setup.accounts.remove(&Provider::Mistral);
    settle(&mut setup, Provider::Mistral);
    assert_eq!(setup.active, Provider::Groq);
}

#[test]
fn a_search_finds_words_in_any_order() {
    let model = Model {
        id: "maker/big-model-2".into(),
        name: "Big Model 2".into(),
    };
    assert!(matches(&model, "2 maker") && matches(&model, ""));
    assert!(!matches(&model, "big small"));
}

#[test]
fn every_problem_has_a_text() {
    for problem in [
        Problem::NoKey,
        Problem::NoModel,
        Problem::WrongKey,
        Problem::NotAllowed,
        Problem::NoCredit,
        Problem::TooMany,
        Problem::WrongModel,
        Problem::TooLong,
        Problem::Refused,
        Problem::Down,
        Problem::Offline,
        Problem::Slow,
        Problem::Cut,
        Problem::Empty,
        Problem::Address,
        Problem::Moved,
        Problem::NotSecure,
        Problem::Other(418),
    ] {
        let key = format!("ai.error.{}", problem.id());
        for lang in Lang::ALL {
            assert_ne!(halo_core::i18n::t(lang, &key), key);
        }
    }
}

/// The page as the user goes through it, against a server on this PC. It writes the setup, so
/// it runs alone: `HALO_HOME=<empty folder> HALO_PREVIEW=<folder> … ai::tests::walk --ignored`.
struct Walk {
    tools: Tools,
    core: Core,
    editor: settings_editor::Editor,
    folder: std::path::PathBuf,
    look: Look,
}

impl Walk {
    fn picture(&mut self, name: &str) -> Result<()> {
        self.tools.tick(&mut self.core)?;
        std::thread::sleep(Duration::from_millis(250));
        let mut window = SettingsView::new(96)?;
        window.reduced_motion = true;
        window.draw(&self.editor)?;
        self.tools.refresh();
        window.tool = self.tools.tick(&mut self.core)?;
        window.draw(&self.editor)?;
        window
            .image
            .save(self.folder.join(format!("ai-{name}.png")))?;
        Ok(())
    }

    fn write(&mut self, field: Field, text: &str) -> Result<()> {
        self.tools.state.focus = Some(field);
        self.tools.tick(&mut self.core)?;
        for unit in text.encode_utf16() {
            self.tools.handle(Input::Character(unit), &mut self.core)?;
        }
        self.tools.tick(&mut self.core).map(drop)
    }

    /// Enter, then the wait for the answer.
    fn enter(&mut self) -> Result<Option<Problem>> {
        self.tools.handle(Input::Character(0x0D), &mut self.core)?;
        for _ in 0..200 {
            std::thread::sleep(Duration::from_millis(50));
            let shared = self.core.ai.shared.lock();
            if shared.testing.is_none() && shared.tested.is_some() {
                return Ok(shared.tested.and_then(|(_, result)| result.err()));
            }
        }
        Err("no answer".into())
    }

    fn show(&mut self, provider: Provider) {
        clear(&mut self.tools.state);
        self.core.ai.shown = Some(provider);
    }
}

#[test]
#[ignore = "Writes the AI setup and pictures for people to look at"]
fn walk() -> Result<()> {
    let folder = std::env::var_os("HALO_PREVIEW").ok_or("HALO_PREVIEW is not set")?;
    std::env::var_os("HALO_HOME").ok_or("HALO_HOME is not set")?;
    let english = std::env::var("HALO_PREVIEW_LANG").is_ok_and(|lang| lang == "en");
    let settings = vnotch_core::settings::NotchSettings {
        has_seen_cpp26_notice: true,
        language: if english { "en" } else { "fr" }.into(),
        allow_online_ai: true,
        ..Default::default()
    };
    ai_setup::start(&settings);
    let server = Server::start();
    let mut core = Core::open();
    core.config.lang = if english { Lang::En } else { Lang::Fr };
    let page = settings_editor::Section::Ai;
    let look = Look {
        window: 0,
        scale: 1.0,
        layout: crate::settings_view::layout::Layout::default(),
        top: CONTENT_TOP,
        accent: settings.accent_color.clone(),
        reduced: true,
        mirrored: false,
    };
    let mut walk = Walk {
        tools: Tools::new()?,
        core,
        editor: settings_editor::Editor::new(&settings, page),
        folder: Path::new(&folder).to_owned(),
        look,
    };
    let open = Input::Open(Section::Ai, walk.look.clone());
    walk.tools.handle(open, &mut walk.core)?;
    walk.show(Provider::OpenRouter);
    walk.picture("1-empty")?;
    // Only addresses of this PC are ever tried here.
    walk.show(Provider::Custom);
    walk.write(Field::AiAddress, &server.address)?;
    walk.write(Field::AiKey, "bad-key")?;
    walk.picture("2-typed")?;
    assert_eq!(walk.enter()?, Some(Problem::WrongKey));
    walk.picture("3-wrong-key")?;
    walk.write(Field::AiKey, KEY)?;
    assert_eq!(walk.enter()?, None);
    walk.picture("4-works")?;
    walk.tools.handle(Input::Wheel(-1200), &mut walk.core)?;
    walk.picture("5-models")?;
    walk.write(Field::AiModel, "poor")?;
    walk.picture("6-search")?;
    walk.tools.handle(Input::Character(0x0D), &mut walk.core)?;
    let setup = ai_setup::current().ok_or("no setup")?;
    assert_eq!(setup.account(Provider::Custom).model, "poor");
    assert_eq!(setup.active, Provider::Custom);
    assert_eq!(Setup::load(&halo_ai::folder()).as_ref(), Some(&*setup));
    let file = std::fs::read_to_string(halo_ai::folder().join("ai.json"))?;
    assert!(!file.contains(KEY) && file.contains("enc:"));
    walk.write(Field::AiKey, KEY)?;
    assert_eq!(walk.enter()?, Some(Problem::NoCredit));
    walk.tools.handle(Input::Wheel(1200), &mut walk.core)?;
    walk.picture("7-no-credit")?;
    // The list is a day away from being asked again.
    let asked = server.seen.lock().map_err(|_| "seen")?.len();
    walk.core.ai.refresh_old();
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(server.seen.lock().map_err(|_| "seen")?.len(), asked);
    remove(&mut walk.tools.state, &mut walk.core, Provider::Custom);
    let setup = ai_setup::current().ok_or("no setup")?;
    assert!(setup.accounts.is_empty());
    walk.core.close();
    Ok(())
}
