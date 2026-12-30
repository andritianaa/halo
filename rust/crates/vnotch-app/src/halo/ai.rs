//! The AI page: one provider's key and model at a time, and the lists the providers give.
//! The network is used in threads of their own, one per question.
use super::{
    runtime::{Command, Core},
    sections::icon,
    tools::{Action, Button, DANGER, Field, GOOD, MUTED, State, TEXT, Ui},
};
use crate::{Result, ai_setup, canvas::WHITE};
use halo_ai::{Account, Model, Models, PROVIDERS, Problem, Provider, Setup};
use parking_lot::Mutex;
use std::{collections::HashSet, rc::Rc, sync::Arc, thread};
use vnotch_rust::sys::m09::ai_models;

/// Models shown at once; typing finds the others.
const ROWS: usize = 8;

type Out = Result<()>;

/// What the threads bring back.
#[derive(Default)]
struct Shared {
    models: Models,
    testing: Option<Provider>,
    listing: HashSet<Provider>,
    /// How the last test ended.
    tested: Option<(Provider, std::result::Result<(), Problem>)>,
    /// Lists that could not be refreshed.
    stale: HashSet<Provider>,
    changed: bool,
}

pub struct Ai {
    /// The provider on the page; the one in use until another is clicked.
    shown: Option<Provider>,
    failed: bool,
    shared: Arc<Mutex<Shared>>,
}

impl Ai {
    pub fn load() -> Self {
        let shared = Shared {
            models: Models::load(&halo_ai::folder()),
            ..Shared::default()
        };
        Self {
            shown: None,
            failed: false,
            shared: Arc::new(Mutex::new(shared)),
        }
    }

    /// A thread brought something since the last call.
    pub fn changed(&self) -> bool {
        std::mem::take(&mut self.shared.lock().changed)
    }

    /// Asks again for the lists older than a day, of the providers the user has set up.
    pub fn refresh_old(&self) {
        let Some(setup) = ai_setup::current().filter(|setup| setup.online) else {
            return;
        };
        for provider in PROVIDERS {
            let account = setup.account(provider);
            let due = {
                let shared = self.shared.lock();
                let address = account.address.trim();
                shared.models.due(provider, address, halo_ai::now())
            };
            if due && setup.known(provider) {
                self.list(provider, account.clone());
            }
        }
    }

    fn list(&self, provider: Provider, account: Account) {
        if !self.shared.lock().listing.insert(provider) {
            return;
        }
        self.start(move |shared| {
            let answer = ai_models::list(provider, &account);
            let mut shared = shared.lock();
            shared.listing.remove(&provider);
            let _ = shared.keep((provider, &account), answer.map(Some));
        });
    }

    fn test(&self, provider: Provider, account: Account) {
        {
            let mut shared = self.shared.lock();
            if shared.testing.is_some() {
                return;
            }
            shared.testing = Some(provider);
            shared.tested = None;
        }
        self.start(move |shared| {
            let answer = ai_models::test(provider, &account);
            let mut shared = shared.lock();
            shared.testing = None;
            let result = shared.keep((provider, &account), answer);
            shared.tested = Some((provider, result));
        });
    }

    fn start(&self, work: impl FnOnce(&Mutex<Shared>) + Send + 'static) {
        let shared = Arc::clone(&self.shared);
        let started = thread::Builder::new()
            .name("halo-ai".into())
            .spawn(move || {
                work(&shared);
                shared.lock().changed = true;
            });
        if let Err(error) = started {
            crate::media::report(format_args!("AI page: {error}"));
            let mut shared = self.shared.lock();
            shared.testing = None;
            shared.listing.clear();
        }
    }

    fn forget(&self, provider: Provider) {
        let mut shared = self.shared.lock();
        shared.models.forget(provider);
        shared.tested = None;
        shared.save();
    }
}

impl Shared {
    fn save(&self) {
        if let Err(error) = self.models.save(&halo_ai::folder()) {
            crate::media::report(format_args!("Saving the lists of models: {error}"));
        }
    }

    /// Keeps the list that came, or the last good one when none did.
    fn keep(
        &mut self,
        (provider, asked): (Provider, &Account),
        answer: std::result::Result<Option<Vec<Model>>, Problem>,
    ) -> std::result::Result<(), Problem> {
        // The key was changed or removed while its list was on the way.
        let current = ai_setup::current();
        let same = current.is_none_or(|setup| {
            let now = setup.account(provider);
            now.key == asked.key && now.address == asked.address
        });
        let (models, result) = match answer {
            Ok(models) => (models, Ok(())),
            Err(problem) => (None, Err(problem)),
        };
        if same {
            if models.is_some() {
                self.stale.remove(&provider);
            } else if result.is_err() {
                self.stale.insert(provider);
            }
            let place = (provider, asked.address.trim());
            self.models.record(place, halo_ai::now(), models);
            self.save();
        }
        result
    }
}

/// Saves a change, and tells the search.
fn change(state: &mut State, core: &mut Core, change: impl FnOnce(&mut Setup)) -> bool {
    let saved = ai_setup::update(change);
    if let Err(error) = &saved {
        crate::media::report(format_args!("Saving the AI setup: {error}"));
    }
    core.ai.failed = saved.is_err();
    state.requests.push(Command::AiChanged);
    saved.is_ok()
}

fn clear(state: &mut State) {
    for field in [Field::AiKey, Field::AiAddress, Field::AiModel] {
        state.clear(field);
    }
}

/// The provider in use must answer when one can: a new one replaces it only if it could not.
fn settle(setup: &mut Setup, wanted: Provider) {
    if setup.ready(setup.active) {
        return;
    }
    let other = PROVIDERS.into_iter().find(|p| setup.ready(*p));
    if setup.ready(wanted) || !setup.known(setup.active) {
        setup.active = if setup.known(wanted) {
            wanted
        } else {
            other.unwrap_or(setup.active)
        };
    }
}

/// Saves what was typed, then tries it.
fn save_and_test(state: &mut State, core: &mut Core, provider: Provider) {
    let key = zeroize::Zeroizing::new(state.text(Field::AiKey).trim().to_owned());
    let address = state.text(Field::AiAddress).trim().to_owned();
    let saved = change(state, core, |setup| {
        let account = setup.accounts.entry(provider).or_default();
        if !key.is_empty() {
            key.as_str().clone_into(&mut account.key);
        }
        if !address.is_empty() {
            account.address = address;
        } else if account.address.is_empty() && provider.own_address() {
            // Ollama and LM Studio count as set up from the first test.
            provider.base().clone_into(&mut account.address);
        }
        settle(setup, provider);
    });
    if !saved {
        return;
    }
    state.clear(Field::AiKey);
    state.clear(Field::AiAddress);
    state.focus = None;
    if let Some(setup) = ai_setup::current()
        && setup.online
        && setup.known(provider)
    {
        core.ai.test(provider, setup.account(provider).clone());
    }
}

fn remove(state: &mut State, core: &mut Core, provider: Provider) {
    clear(state);
    let removed = change(state, core, |setup| {
        setup.accounts.remove(&provider);
        let active = setup.active;
        settle(setup, active);
    });
    if removed {
        core.ai.forget(provider);
    }
}

fn choose_model(state: &mut State, core: &mut Core, (provider, model): (Provider, &str)) {
    state.clear(Field::AiModel);
    change(state, core, |setup| {
        let account = setup.accounts.entry(provider).or_default();
        model.trim().clone_into(&mut account.model);
        settle(setup, provider);
    });
    core.ai.shared.lock().tested = None;
}

fn name(core: &Core, provider: Provider) -> String {
    if provider == Provider::Custom {
        core.text("ai.custom")
    } else {
        provider.label().into()
    }
}

/// Every word typed is in the name or the identifier.
fn matches(model: &Model, search: &str) -> bool {
    let text = format!("{} {}", model.name, model.id).to_lowercase();
    search.split_whitespace().all(|word| text.contains(word))
}

pub fn page(ui: &mut Ui<'_>, state: &mut State, core: &Core) -> Out {
    let setup = ai_setup::current().unwrap_or_default();
    let shown = core.ai.shown.unwrap_or(setup.active);
    ui.intro(&core.text("ai.intro"))?;
    if !setup.online {
        ui.card(|ui| ui.colored_paragraph(&core.text("ai.blocked"), WHITE))?;
    }
    if core.ai.failed {
        ui.card(|ui| ui.colored_paragraph(&core.text("ai.save_failed"), DANGER))?;
    }
    ui.card(|ui| {
        ui.heading(&core.text("ai.provider"))?;
        let choices = PROVIDERS.map(|provider| {
            let button = Button::new(name(core, provider), move |state, core| {
                clear(state);
                state.focus = None;
                core.ai.shown = Some(provider);
            })
            .chosen(provider == shown);
            if setup.known(provider) {
                button.icon(icon::CIRCLE_CHECK)
            } else {
                button
            }
        });
        ui.buttons(choices.into())
    })?;
    ui.card(|ui| account(ui, state, (core, &setup, shown)))?;
    if setup.known(shown) {
        ui.card(|ui| models(ui, state, (core, &setup, shown)))?;
    }
    Ok(())
}

fn account(ui: &mut Ui<'_>, state: &State, page: (&Core, &Setup, Provider)) -> Out {
    let (core, setup, provider) = page;
    let account = setup.account(provider);
    let known = setup.known(provider);
    let label = name(core, provider);
    ui.heading(&label)?;
    let submit: Action = Rc::new(move |state, core| save_and_test(state, core, provider));
    let width = ui.width;
    if provider.own_address() {
        let hint = if !account.address.is_empty() {
            account.address.clone()
        } else if provider == Provider::Custom {
            core.text("ai.address.hint")
        } else {
            core.format("ai.address.default", &[("address", provider.base())])
        };
        let field = (Field::AiAddress, hint.as_str());
        ui.field(field, (state, false), (width, Rc::clone(&submit)))?;
    }
    let hint = if account.key.is_empty() {
        "ai.key.hint"
    } else {
        "ai.key.saved"
    };
    let field = (Field::AiKey, &*core.text(hint));
    ui.field(field, (state, true), (width, Rc::clone(&submit)))?;
    if provider.own_address() && account.key.is_empty() {
        ui.paragraph(&core.text("ai.key.optional"))?;
    } else {
        let to = if provider == Provider::Custom {
            &account.address
        } else {
            &label
        };
        ui.paragraph(&core.format("ai.key.where", &[("name", to)]))?;
    }
    if !account.model.trim().is_empty() {
        ui.paragraph(&core.text("ai.test.hint"))?;
    }
    ui.space(10.0);
    let (testing, tested) = {
        let shared = core.ai.shared.lock();
        (shared.testing == Some(provider), shared.tested)
    };
    let typed = [Field::AiKey, Field::AiAddress]
        .into_iter()
        .any(|field| !state.text(field).trim().is_empty());
    let test = if testing {
        "ai.testing"
    } else if typed {
        "ai.save_test"
    } else if provider.own_address() {
        "ai.test_address"
    } else {
        "ai.test"
    };
    let mut buttons = Vec::new();
    if typed || known || provider.own_address() && provider != Provider::Custom {
        buttons.push(Button {
            action: submit,
            ..Button::new(core.text(test), |_, _| {}).chosen(typed || !known)
        });
    }
    if known && setup.active != provider {
        buttons.push(Button::new(core.text("ai.use"), move |state, core| {
            change(state, core, |setup| setup.active = provider);
        }));
    }
    if known {
        let label = ui.confirm_label("ai-remove", &core.text("ai.remove"));
        buttons.push(Button::danger("ai-remove", label, move |state, core| {
            remove(state, core, provider);
        }));
    }
    if !buttons.is_empty() {
        ui.buttons(buttons)?;
    }
    if known && setup.active == provider {
        ui.line(&core.text("ai.in_use"), (12.5, MUTED))?;
    }
    match tested.filter(|(tested, _)| *tested == provider && !testing) {
        Some((_, Ok(()))) => ui.colored_paragraph(&core.text("ai.works"), GOOD),
        Some((_, Err(problem))) => {
            let text = core.text(&format!("ai.error.{}", problem.id()));
            ui.colored_paragraph(&text, DANGER)
        }
        None => Ok(()),
    }
}

fn models(ui: &mut Ui<'_>, state: &State, page: (&Core, &Setup, Provider)) -> Out {
    let (core, setup, provider) = page;
    let account = setup.account(provider);
    let chosen = account.model.trim();
    let shared = core.ai.shared.lock();
    let all = shared.models.of(provider, account.address.trim());
    ui.heading(&core.text("ai.model"))?;
    let typed = state.text(Field::AiModel).trim().to_owned();
    let search = typed.to_lowercase();
    let mut found: Vec<&Model> = all.iter().filter(|m| matches(m, &search)).collect();
    // The one in use stays in sight.
    found.sort_by_key(|model| model.id != chosen);
    let exact = all.iter().any(|model| model.id == typed);
    // Enter takes the only one left, or the name as it was typed.
    let first = match found.as_slice() {
        [only] => only.id.clone(),
        _ => typed.clone(),
    };
    let submit: Action = Rc::new(move |state, core| {
        if !first.is_empty() {
            choose_model(state, core, (provider, &first));
        }
    });
    let hint = core.text("ai.model.search");
    let width = ui.width;
    ui.field((Field::AiModel, &hint), (state, false), (width, submit))?;
    let known = all.iter().any(|model| model.id == chosen);
    if typed.is_empty() && !chosen.is_empty() && !known {
        row(ui, (provider, chosen, chosen), true)?;
    }
    for model in found.iter().take(ROWS) {
        row(ui, (provider, &model.id, &model.name), model.id == chosen)?;
    }
    if found.len() > ROWS {
        let more = (found.len() - ROWS).to_string();
        ui.line(
            &core.format("ai.model.more", &[("n", &more)]),
            (12.5, MUTED),
        )?;
    }
    if !typed.is_empty() && !exact {
        let label = core.format("ai.model.use", &[("name", &typed)]);
        ui.buttons(vec![Button::new(label, move |state, core| {
            choose_model(state, core, (provider, &typed));
        })])?;
    }
    if all.is_empty() {
        ui.paragraph(&core.text("ai.model.none"))?;
    }
    ui.space(6.0);
    let listing = shared.listing.contains(&provider);
    if setup.online {
        let label = if listing {
            "ai.model.loading"
        } else {
            "ai.model.refresh"
        };
        let refresh = Button::new(core.text(label), move |_, core| {
            if let Some(setup) = ai_setup::current() {
                core.ai.list(provider, setup.account(provider).clone());
            }
        });
        ui.buttons(vec![refresh.icon(icon::REFRESH)])?;
    }
    if let Some(time) = shared.models.fetched(provider, account.address.trim()) {
        let date = super::sections::local_time(time as i64, "%d/%m/%Y %H:%M");
        ui.line(
            &core.format("ai.model.updated", &[("date", &date)]),
            (12.5, MUTED),
        )?;
    }
    if shared.stale.contains(&provider) && !all.is_empty() && !listing {
        ui.paragraph(&core.text("ai.model.kept"))?;
    }
    ui.paragraph(&core.text("ai.model.daily"))
}

fn row(ui: &mut Ui<'_>, model: (Provider, &str, &str), chosen: bool) -> Out {
    let (provider, id, name) = model;
    let rect = [ui.left, ui.y, ui.width, 38.0];
    let pick = id.to_owned();
    let action: Action = Rc::new(move |state, core| choose_model(state, core, (provider, &pick)));
    ui.row(rect, action);
    let middle = ui.y + 19.0;
    let (cell, ink) = if chosen {
        (icon::CIRCLE_CHECK, GOOD)
    } else {
        (icon::CIRCLE, MUTED)
    };
    ui.icon(cell, (ui.left + 18.0, middle), (0.9, ink));
    // The identifier tells apart two models of the same name.
    let half = if name == id { ui.width - 48.0 } else { 260.0 };
    let place = (ui.left + 36.0, middle, half);
    ui.canvas
        .left(name, place, (13.0, if chosen { WHITE } else { TEXT }))?;
    if name != id {
        let place = (ui.left + 306.0, middle, ui.width - 318.0);
        ui.canvas.left(id, place, (11.5, MUTED))?;
    }
    ui.space(42.0);
    Ok(())
}

#[cfg(test)]
mod tests;
