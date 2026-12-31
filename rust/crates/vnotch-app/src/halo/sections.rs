//! What each section of the tools window shows. All figures come straight from Halo's modules.
use super::{
    keys::{self, Answer, KEYS, NOTCH_KEYS, Overlap},
    runtime::{Command, Core},
    tools::{
        Action, BLUE, BUTTON, Button, DANGER, Field, GOOD, MUTED, Picked, Section, State, TEXT, Ui,
        VaultJob,
    },
};
use crate::{
    Result,
    canvas::{WHITE, layout_count},
};
use halo_modules::{
    accent::{CharSet, variants},
    activity::{day_start, format_duration},
    clipboard::{Content, Entry},
    colorpicker::Format,
    focus::Phase,
    images::{OutFormat, Resize, is_image},
    resources::SortBy,
    system::format_bytes,
};
use halo_secure::{
    net::{LimiterStatus, Rule},
    traffic::{Period, format_rate},
    vault::password_strength,
};
use image::{RgbaImage, imageops::FilterType};
use std::{
    path::{Path, PathBuf},
    process::Command as Process,
    rc::Rc,
    sync::Arc,
    time::Instant,
};
use zeroize::Zeroizing;

/// Cells of `icons.png`, in the order of `icons.txt`.
pub mod icon {
    pub const PLAY: u32 = 16;
    pub const PAUSE: u32 = 17;
    pub const RESET: u32 = 18;
    pub const PLUS: u32 = 19;
    pub const CROSS: u32 = 21;
    pub const COPY: u32 = 22;
    pub const TRASH: u32 = 23;
    pub const PIN: u32 = 24;
    pub const EYE: u32 = 26;
    pub const EYE_OFF: u32 = 27;
    pub const LOCK: u32 = 28;
    pub const DOWNLOAD: u32 = 30;
    pub const FILE: u32 = 31;
    pub const FOLDER: u32 = 32;
    pub const MIC: u32 = 33;
    pub const SCAN: u32 = 35;
    pub const MONITOR: u32 = 36;
    pub const SQUARE: u32 = 37;
    pub const CIRCLE: u32 = 38;
    pub const CIRCLE_CHECK: u32 = 39;
    pub const BAN: u32 = 44;
    pub const REFRESH: u32 = 45;
    pub const LINK: u32 = 55;
    pub const TYPE: u32 = 59;
    pub const PIPETTE: u32 = 5;
    pub const GAUGE: u32 = 3;
    pub const WIFI: u32 = 11;
}

/// Rows shown at most in the long lists; search narrows them down.
const CLIPS: usize = 120;
const APPS: usize = 40;

type Out = Result<()>;

pub fn draw(ui: &mut Ui<'_>, state: &mut State, core: &mut Core) -> Out {
    match state.section {
        Section::Productivity => productivity(ui, state, core),
        Section::Clipboard => clipboard(ui, state, core),
        Section::System => system(ui, core),
        Section::Resources => resources(ui, state, core),
        Section::Activity => activity(ui, state, core),
        Section::Picker => picker(ui, core),
        Section::Images => images(ui, state, core),
        Section::Capture => capture(ui, state, core),
        Section::Vault => vault(ui, state, core),
        Section::Network => network(ui, core),
        Section::WifiKeys => wifi_keys(ui, state, core),
        Section::Accent => accent(ui, core),
        Section::Spotlight => spotlight(ui, core),
        Section::Shortcuts => shortcuts(ui, core),
        Section::Playlists => super::playlists_page::draw(ui, state, core),
        Section::Ai => super::ai::page(ui, state, core),
    }
}

/// Shows a file in Explorer, selected.
pub fn reveal(path: &Path) {
    use std::os::windows::process::CommandExt;
    // Explorer wants the quotes around the path alone, which `arg` would not do.
    let mut argument = std::ffi::OsString::from("/select,\"");
    argument.push(path);
    argument.push("\"");
    start(Process::new("explorer.exe").raw_arg(argument));
}

fn open(path: &Path) {
    start(Process::new("explorer.exe").arg(path));
}

/// The end of a folder's path, enough to find it: `Documents\\Halo\\Captures`.
pub fn place(folder: &Path) -> String {
    let names: Vec<_> = folder
        .iter()
        .map(std::ffi::OsStr::to_string_lossy)
        .collect();
    names[names.len().saturating_sub(3)..].join("\\")
}

/// Opens one of Halo's folders, made on the way if nothing was saved in it yet.
fn folder_button(core: &Core, folder: fn(halo_capture::Folders) -> PathBuf) -> Button {
    Button::new(core.text("capture.open_folder"), move |state, core| {
        let folder = folder(core.folders());
        match std::fs::create_dir_all(&folder) {
            Ok(()) => open(&folder),
            Err(error) => state
                .messages
                .push(format!("{}: {error}", folder.display())),
        }
    })
    .icon(icon::FOLDER)
}

fn saved_in(ui: &mut Ui<'_>, core: &Core, folder: &Path) -> Out {
    ui.paragraph(&core.format("folder.saved_in", &[("folder", &place(folder))]))
}

fn start(process: &mut Process) {
    if let Err(error) = process.spawn() {
        crate::media::report(format_args!("Opening Explorer: {error}"));
    }
}

pub fn local_time(seconds: i64, format: &str) -> String {
    chrono::DateTime::from_timestamp(seconds, 0)
        .map(|time| {
            time.with_timezone(&chrono::Local)
                .format(format)
                .to_string()
        })
        .unwrap_or_default()
}

fn program(exe: &str) -> &str {
    exe.strip_suffix(".exe")
        .or_else(|| exe.strip_suffix(".EXE"))
        .unwrap_or(exe)
}

/// Sensitive modules stay off until the user has read what they do.
fn opt_in(ui: &mut Ui<'_>, core: &Core, (id, what): (&'static str, &str)) -> Out {
    ui.card(|ui| {
        ui.heading(&core.text("optin.title"))?;
        ui.colored_paragraph(&core.text(what), WHITE)?;
        ui.space(6.0);
        ui.paragraph(&core.text("optin.local"))?;
        ui.space(10.0);
        ui.buttons(vec![
            Button::new(core.text("optin.enable"), move |_, core| {
                core.update(|config| {
                    config.modules.insert(id.into(), true);
                });
            })
            .strong(),
        ])
    })
}

/// Offers what only an administrator may do; the notch itself always starts without rights.
fn elevate(ui: &mut Ui<'_>, core: &Core) -> Out {
    ui.buttons(vec![Button::new(core.text("page.elevate"), |state, _| {
        state.requests.push(Command::Elevate);
    })])
}

fn productivity(ui: &mut Ui<'_>, state: &State, core: &Core) -> Out {
    ui.intro(&core.text("prod.intro"))?;
    let now = Instant::now();
    let (phase, running, left, progress) = core.modules.focus.with(|focus| {
        (
            focus.phase(),
            focus.running(),
            focus.remaining(now).as_secs_f64().ceil() as u64,
            f64::from(focus.progress(now)),
        )
    });
    let day = day_start(0);
    let tasks = core.modules.tasks.clone();
    let (sessions, minutes) = tasks
        .as_ref()
        .map_or((0, 0), |tasks| tasks.focus_stats(day));
    ui.card(|ui| {
        let name = match phase {
            Phase::Idle => "prod.ready",
            Phase::Focus => "prod.focus",
            Phase::Break => "prod.break",
        };
        ui.line(&core.text(name), (12.5, MUTED))?;
        ui.line(&super::page::clock(left), (40.0, WHITE))?;
        ui.space(4.0);
        ui.meter([ui.left, ui.y, ui.width, 5.0], progress, ui.accent);
        ui.space(18.0);
        let toggle = if running {
            Button::new(core.text("activity.pause"), |_, core| core.toggle_focus())
                .icon(icon::PAUSE)
        } else {
            Button::new(core.text("prod.start"), |_, core| core.toggle_focus()).icon(icon::PLAY)
        };
        let mut buttons = vec![
            toggle.strong(),
            Button::new(core.text("prod.reset"), |_, core| {
                core.modules.focus.with(|focus| focus.reset());
            })
            .icon(icon::RESET),
        ];
        for (focus, rest) in [(15, 3), (25, 5), (50, 10)] {
            let chosen = core.config.settings.focus_minutes == focus;
            let label = format!("{focus} / {rest} min");
            buttons.push(
                Button::new(label, move |_, core| {
                    core.update(|config| {
                        config.settings.focus_minutes = focus;
                        config.settings.break_minutes = rest;
                    });
                    core.sync_focus_lengths();
                })
                .chosen(chosen),
            );
        }
        ui.buttons(buttons)?;
        let spent = format_duration(i64::from(minutes) * 60);
        ui.line(
            &format!(
                "{sessions} {} · {spent} {}",
                core.text("prod.sessions"),
                core.text("prod.minutes")
            ),
            (12.5, MUTED),
        )
    })?;
    ui.card(|ui| {
        ui.heading(&core.text("activity.today"))?;
        let Some(tasks) = tasks else {
            return ui.paragraph(&core.text("db.unavailable"));
        };
        let add: Action = Rc::new(|state, core| {
            let text = state.text(Field::NewTask).trim().to_owned();
            if let Some(tasks) = &core.modules.tasks
                && !text.is_empty()
            {
                tasks.add(&text, None, false);
                state.clear(Field::NewTask);
            }
        });
        let top = ui.y;
        let button = Button {
            action: Rc::clone(&add),
            ..Button::new(core.text("prod.add"), |_, _| {}).icon(icon::PLUS)
        };
        let width = ui.width - 140.0;
        let hint = core.text("prod.new_task");
        ui.field((Field::NewTask, &hint), (state, false), (width, add))?;
        ui.button(ui.left + width + 8.0, top + 2.0, &button)?;
        for task in tasks.today(day, day + 86_400) {
            let id = task.id;
            let row = [ui.left, ui.y, ui.width, 38.0];
            ui.row(
                row,
                Rc::new(move |_, core| {
                    if let Some(tasks) = &core.modules.tasks {
                        tasks.toggle(id);
                    }
                }),
            );
            let middle = ui.y + 19.0;
            let (cell, ink) = if task.done {
                (icon::CIRCLE_CHECK, GOOD)
            } else {
                (icon::CIRCLE, MUTED)
            };
            ui.icon(cell, (ui.left + 18.0, middle), (0.9, ink));
            let ink = if task.done { MUTED } else { WHITE };
            ui.canvas.left(
                &task.text,
                (ui.left + 36.0, middle, ui.width - 84.0),
                (13.5, ink),
            )?;
            let delete = Button::new("", move |_, core| {
                if let Some(tasks) = &core.modules.tasks {
                    tasks.delete(id);
                }
            })
            .icon(icon::TRASH);
            ui.button(ui.left + ui.width - 36.0, ui.y + 2.0, &delete)?;
            ui.space(42.0);
        }
        Ok(())
    })?;
    ui.card(|ui| {
        ui.heading(&core.text("prod.distractions"))?;
        ui.paragraph(&core.text("prod.distractions.hint"))?;
        let apps: Vec<_> = core
            .config
            .settings
            .distraction_apps
            .iter()
            .map(|app| program(app))
            .collect();
        ui.space(4.0);
        ui.colored_paragraph(&apps.join(" · "), WHITE)
    })
}

fn thumbnail<'a>(state: &'a mut State, id: i64, png: &[u8]) -> Option<&'a RgbaImage> {
    state
        .thumbnails
        .entry(id)
        .or_insert_with(|| {
            let image = image::load_from_memory(png).ok()?;
            Some(
                image
                    .resize_to_fill(112, 72, FilterType::Triangle)
                    .into_rgba8(),
            )
        })
        .as_ref()
}

fn clipboard(ui: &mut Ui<'_>, state: &mut State, core: &Core) -> Out {
    ui.intro(&core.text("clipboard.intro"))?;
    if !core.running("clipboard") {
        return opt_in(ui, core, ("clipboard", "clipboard.what"));
    }
    let Some(store) = core.modules.clipboard.clone() else {
        return ui.paragraph(&core.text("db.unavailable"));
    };
    let hint = core.text("page.search");
    let nothing: Action = Rc::new(|_, _| {});
    let width = ui.width;
    ui.field((Field::ClipSearch, &hint), (state, false), (width, nothing))?;
    let mut filters = Vec::new();
    for (value, name) in [
        (0, "clipboard.all"),
        (1, "clipboard.text"),
        (2, "clipboard.links"),
        (3, "clipboard.images_f"),
    ] {
        filters.push(
            Button::new(core.text(name), move |state, _| state.clip_filter = value)
                .chosen(state.clip_filter == value),
        );
    }
    let clear = ui.confirm_label("clips", &core.text("clipboard.clear"));
    filters.push(
        Button::danger("clips", clear, |_, core| {
            if let Some(store) = &core.modules.clipboard {
                store.clear();
            }
        })
        .icon(icon::TRASH),
    );
    ui.buttons(filters)?;
    let entries = state
        .clips
        .take()
        .unwrap_or_else(|| store.list(state.text(Field::ClipSearch), CLIPS));
    let filter = state.clip_filter;
    let wanted = |entry: &&Entry| match filter {
        1 => matches!(entry.content, Content::Text(_)) && !entry.is_link(),
        2 => entry.is_link(),
        3 => matches!(entry.content, Content::Image { .. }),
        _ => true,
    };
    let mut any = false;
    for (pinned, name) in [(true, "clipboard.pinned"), (false, "clipboard.recent")] {
        let mut titled = false;
        for entry in entries.iter().filter(|entry| entry.pinned == pinned) {
            if !wanted(&entry) {
                continue;
            }
            if !titled {
                ui.line(&core.text(name), (12.5, MUTED))?;
                titled = true;
                any = true;
            }
            clip_row(ui, state, (core, entry))?;
        }
    }
    if !any {
        ui.space(10.0);
        ui.paragraph(&core.text("clipboard.empty"))?;
    }
    state.clips = Some(entries);
    ui.space(12.0);
    let settings = &core.config.settings;
    ui.card(|ui| {
        ui.heading(&core.text("clipboard.privacy"))?;
        ui.switch(
            &core.text("clipboard.encrypt"),
            settings.clip_encrypt,
            |config, on| config.settings.clip_encrypt = on,
        )?;
        ui.switch(
            &core.text("clipboard.images"),
            settings.clip_images,
            |config, on| config.settings.clip_images = on,
        )?;
        ui.space(4.0);
        ui.line(&core.text("clipboard.autoclear"), (12.5, MUTED))?;
        let mut buttons = Vec::new();
        for (minutes, name) in [
            (0, "clipboard.never"),
            (60, "clipboard.1h"),
            (1440, "clipboard.24h"),
        ] {
            let chosen = settings.clip_autoclear_minutes == minutes;
            buttons.push(Button::setting(core.text(name), chosen, move |config| {
                config.settings.clip_autoclear_minutes = minutes;
            }));
        }
        ui.buttons(buttons)?;
        ui.line(
            &format!("{} · {}", core.text("clipboard.capacity"), store.count()),
            (12.5, MUTED),
        )?;
        let mut buttons = Vec::new();
        for capacity in [100, 500, 2000] {
            let chosen = settings.clip_capacity == capacity;
            buttons.push(Button::setting(
                capacity.to_string(),
                chosen,
                move |config| config.settings.clip_capacity = capacity,
            ));
        }
        ui.buttons(buttons)?;
        let apps: Vec<_> = settings
            .clip_exclude_apps
            .iter()
            .map(|app| program(app))
            .collect();
        ui.paragraph(&format!(
            "{} : {}",
            core.text("clipboard.excluded"),
            apps.join(", ")
        ))
    })
}

fn clip_row(ui: &mut Ui<'_>, state: &mut State, (core, entry): (&Core, &Entry)) -> Out {
    let height = 52.0;
    if !ui.visible(height) {
        ui.space(height + 4.0);
        return Ok(());
    }
    let id = entry.id;
    let copied = entry.clone();
    let row = [ui.left, ui.y, ui.width, height];
    ui.row(
        row,
        Rc::new(move |state, core| {
            if let Some(store) = &core.modules.clipboard
                && store.copy(&copied)
            {
                state.messages.push(core.text("page.copied"));
            }
        }),
    );
    let middle = ui.y + height / 2.0;
    let (text, size) = match &entry.content {
        Content::Text(text) => {
            let cell = if entry.is_link() {
                icon::LINK
            } else {
                icon::TYPE
            };
            ui.icon(cell, (ui.left + 38.0, middle), (0.95, MUTED));
            let count = text.chars().count().to_string();
            (
                entry.preview(),
                core.format("clipboard.chars", &[("n", &count)]),
            )
        }
        Content::Image { png, width, height } => {
            if let Some(image) = thumbnail(state, id, png) {
                let area = [ui.left + 10.0, middle - 18.0, 56.0, 36.0];
                crate::shell_icon_cache::draw_icon_rgba(&mut ui.canvas.target, image, area, 1.0);
            }
            (core.text("clipboard.image"), format!("{width}×{height}"))
        }
    };
    let ink = if entry.is_link() { BLUE } else { WHITE };
    let room = ui.width - 160.0;
    ui.canvas
        .left(&text, (ui.left + 76.0, middle - 9.0, room), (13.0, ink))?;
    let today = entry.created >= day_start(0);
    let when = local_time(entry.created, if today { "%H:%M" } else { "%d/%m %H:%M" });
    let source = program(&entry.source);
    let details = if source.is_empty() {
        format!("{when} · {size}")
    } else {
        format!("{when} · {source} · {size}")
    };
    ui.canvas.left(
        &details,
        (ui.left + 76.0, middle + 10.0, room),
        (11.5, MUTED),
    )?;
    let pinned = entry.pinned;
    let pin = Button::new("", move |state: &mut State, core: &mut Core| {
        if let Some(store) = &core.modules.clipboard {
            store.set_pinned(id, !pinned);
        }
        state.clips = None;
    })
    .icon(icon::PIN)
    .chosen(pinned);
    let delete = Button::new("", move |state: &mut State, core: &mut Core| {
        if let Some(store) = &core.modules.clipboard {
            store.delete(id);
        }
        state.clips = None;
    })
    .icon(icon::TRASH);
    ui.button(ui.left + ui.width - 82.0, middle - 17.0, &pin)?;
    ui.button(ui.left + ui.width - 42.0, middle - 17.0, &delete)?;
    ui.space(height + 4.0);
    Ok(())
}

/// A name, a value on the right, and a bar below.
fn figure(ui: &mut Ui<'_>, (name, value): (&str, &str), amount: Option<f64>) -> Out {
    let middle = ui.y + 12.0;
    let width = ui.measure(value, 13.0)?.min(ui.width * 0.6);
    ui.canvas.left(
        name,
        (ui.left, middle, ui.width - width - 16.0),
        (13.5, TEXT),
    )?;
    ui.canvas.left(
        value,
        (ui.left + ui.width - width, middle, width + 2.0),
        (13.0, MUTED),
    )?;
    ui.space(26.0);
    if let Some(amount) = amount {
        let ink = if amount >= 0.9 { DANGER } else { ui.accent };
        ui.meter([ui.left, ui.y, ui.width, 4.0], amount, ink);
        ui.space(14.0);
    }
    Ok(())
}

fn system(ui: &mut Ui<'_>, core: &Core) -> Out {
    let data = core.modules.system.get();
    ui.intro(&core.text("page.system"))?;
    ui.card(|ui| {
        let cpu = f64::from(data.cpu);
        figure(
            ui,
            (&core.text("indicator.cpu"), &format!("{cpu:.0} %")),
            Some(cpu / 100.0),
        )?;
        let ram = f64::from(data.ram_percent());
        let used = format!(
            "{} / {} · {ram:.0} %",
            format_bytes(data.ram_used),
            format_bytes(data.ram_total)
        );
        figure(ui, (&core.text("indicator.ram"), &used), Some(ram / 100.0))?;
        let battery = match data.battery.percent.filter(|_| data.battery.present) {
            Some(percent) if data.battery.on_ac => {
                format!("{percent} % · {}", core.text("system.onac"))
            }
            Some(percent) => format!("{percent} %"),
            None => core.text("system.nobattery"),
        };
        figure(ui, (&core.text("indicator.battery"), &battery), None)
    })?;
    ui.card(|ui| {
        let wifi = match &data.wifi {
            Some(wifi) if wifi.connected => {
                let name = if wifi.ssid.is_empty() {
                    "Wi-Fi"
                } else {
                    &wifi.ssid
                };
                format!("{name} · {} % · {} Mb/s", wifi.signal, wifi.rx_mbps)
            }
            _ => core.text("system.offline"),
        };
        figure(ui, (&core.text("indicator.wifi"), &wifi), None)?;
        let bluetooth = if data.bluetooth.connected.is_empty() {
            "—".to_owned()
        } else {
            data.bluetooth.connected.join(", ")
        };
        figure(ui, (&core.text("indicator.bluetooth"), &bluetooth), None)?;
        let volume = data.volume.as_ref().map_or_else(
            || "—".to_owned(),
            |volume| {
                if volume.muted {
                    core.text("system.muted")
                } else {
                    format!("{:.0} %", volume.level * 100.0)
                }
            },
        );
        figure(ui, (&core.text("indicator.volume"), &volume), None)
    })
}

fn resources(ui: &mut Ui<'_>, state: &State, core: &Core) -> Out {
    ui.intro(&core.text("res.intro"))?;
    let (window, sort) = (state.resource_window, state.resource_sort);
    let (points, cores, processor, top, peaks) = core.modules.resources.with(|history| {
        (
            history.window(window),
            history.cores.clone(),
            history.cpu_name.clone(),
            history.top(window, sort, 15),
            history
                .peaks
                .iter()
                .rev()
                .take(5)
                .cloned()
                .collect::<Vec<_>>(),
        )
    });
    let now = points.last().copied().unwrap_or_default();
    let mut spans = Vec::new();
    for (samples, name) in [(30, "1 min"), (150, "5 min"), (1800, "1 h")] {
        spans.push(
            Button::new(name, move |state, _| state.resource_window = samples)
                .chosen(window == samples),
        );
    }
    ui.buttons(spans)?;
    ui.card(|ui| {
        ui.heading(&processor)?;
        for (name, value, ink, pick) in [
            (
                "CPU",
                now.cpu,
                WHITE,
                (|point| point.cpu) as fn(&halo_modules::resources::Point) -> f32,
            ),
            ("RAM", now.ram, BLUE, |point| point.ram),
            ("GPU", now.gpu, GOOD, |point| point.gpu),
        ] {
            ui.line(&format!("{name} · {value:.0} %"), (12.5, MUTED))?;
            let values: Vec<_> = points
                .iter()
                .map(|point| f64::from(pick(point)) / 100.0)
                .collect();
            ui.chart([ui.left, ui.y, ui.width, 64.0], &values, ink);
            ui.space(78.0);
        }
        let count = cores.len().to_string();
        ui.line(&core.format("res.cores", &[("n", &count)]), (12.5, MUTED))?;
        let columns = 8;
        let width = (ui.width + 8.0) / 8.0;
        for (index, load) in cores.iter().enumerate() {
            let x = ui.left + width * layout_count(index % columns);
            let y = ui.y + 6.0 + 14.0 * layout_count(index / columns);
            ui.meter([x, y, width - 8.0, 5.0], f64::from(*load) / 100.0, WHITE);
        }
        ui.space(10.0 + 14.0 * layout_count(cores.len().div_ceil(columns)));
        Ok(())
    })?;
    ui.card(|ui| {
        ui.heading(&core.text("res.top"))?;
        let mut sorts = Vec::new();
        for (by, name) in [
            (SortBy::Cpu, "CPU"),
            (SortBy::Gpu, "GPU"),
            (SortBy::Mem, "RAM"),
        ] {
            sorts.push(
                Button::new(name, move |state, _| state.resource_sort = by).chosen(sort == by),
            );
        }
        ui.buttons(sorts)?;
        for process in &top {
            let value = format!(
                "CPU {:.1} % · GPU {:.1} % · {}",
                process.avg_cpu,
                process.avg_gpu,
                format_bytes(process.mem)
            );
            figure(ui, (program(&process.name), &value), None)?;
        }
        Ok(())
    })?;
    ui.card(|ui| {
        ui.heading(&core.text("res.peaks"))?;
        if peaks.is_empty() {
            return ui.paragraph(&core.text("res.no_peaks"));
        }
        for peak in &peaks {
            let value = format!("{} · {:.0} %", local_time(peak.at, "%H:%M:%S"), peak.cpu);
            figure(ui, (program(&peak.name), &value), None)?;
        }
        Ok(())
    })
}

fn activity(ui: &mut Ui<'_>, state: &State, core: &Core) -> Out {
    ui.intro(&core.text("activity.intro"))?;
    if !core.running("activity") {
        return opt_in(ui, core, ("activity", "activity.what"));
    }
    let Some(tracker) = core.modules.activity.clone() else {
        return ui.paragraph(&core.text("db.unavailable"));
    };
    let week = state.activity_week;
    let from = day_start(if week { 6 } else { 0 });
    let to = halo_modules::store::now() + 1;
    let (apps, categories) = (tracker.totals(from, to), tracker.by_category(from, to));
    let total: i64 = apps.iter().map(|app| app.seconds).sum();
    let share = |seconds: i64| seconds as f64 / total.max(1) as f64;
    let paused = tracker.paused();
    let pause = if paused {
        "activity.resume"
    } else {
        "activity.pause"
    };
    let erase = ui.confirm_label("activity", &core.text("activity.erase"));
    ui.buttons(vec![
        Button::new(core.text("activity.today"), |state, _| {
            state.activity_week = false;
        })
        .chosen(!week),
        Button::new(core.text("activity.week"), |state, _| {
            state.activity_week = true;
        })
        .chosen(week),
        Button::new(core.text(pause), move |_, core| {
            if let Some(tracker) = &core.modules.activity {
                tracker.set_paused(!paused);
            }
        }),
        Button::danger("activity", erase, |_, core| {
            if let Some(tracker) = &core.modules.activity {
                tracker.erase();
            }
        }),
    ])?;
    ui.card(|ui| {
        ui.line(&format_duration(total), (30.0, WHITE))?;
        ui.line(&core.text("activity.total"), (12.5, MUTED))?;
        ui.space(8.0);
        for (name, seconds) in &categories {
            figure(
                ui,
                (name, &format_duration(*seconds)),
                Some(share(*seconds).min(0.89)),
            )?;
        }
        Ok(())
    })?;
    ui.card(|ui| {
        ui.heading(&core.text("activity.apps"))?;
        if apps.is_empty() {
            return ui.paragraph(&core.text("activity.none"));
        }
        for app in apps.iter().take(15) {
            let value = format!("{} · {}", app.category, format_duration(app.seconds));
            figure(ui, (program(&app.app), &value), None)?;
        }
        Ok(())
    })?;
    ui.card(|ui| {
        ui.heading(&core.text("clipboard.privacy"))?;
        ui.switch(
            &core.text("activity.titles"),
            core.config.settings.activity_titles,
            |config, on| config.settings.activity_titles = on,
        )?;
        ui.paragraph(&core.text("activity.guarantees"))
    })
}

fn picker(ui: &mut Ui<'_>, core: &Core) -> Out {
    ui.intro(&core.text("picker.intro"))?;
    ui.buttons(vec![
        Button::new(
            format!("{} · Ctrl+Alt+C", core.text("picker.launch")),
            |state, _| state.requests.push(Command::PickColor),
        )
        .icon(icon::PIPETTE)
        .strong(),
    ])?;
    let store = core.modules.picker.get();
    ui.card(|ui| {
        ui.heading(&core.text("picker.format"))?;
        let mut formats = Vec::new();
        for format in Format::ALL {
            let label = format!("{format:?}").to_uppercase();
            formats.push(
                Button::new(label, move |_, core| {
                    core.modules.picker.update(|store| store.format = format);
                })
                .chosen(store.format == format),
            );
        }
        ui.buttons(formats)
    })?;
    ui.card(|ui| {
        ui.heading(&core.text("picker.history"))?;
        if store.history.is_empty() {
            return ui.paragraph(&core.text("picker.empty"));
        }
        let columns = 4;
        let width = (ui.width + 10.0) / 4.0;
        for (index, color) in store.history.iter().enumerate() {
            let x = ui.left + width * layout_count(index % columns);
            let y = ui.y + 82.0 * layout_count(index / columns);
            let text = color.format(store.format);
            let copied = text.clone();
            let rect = [x, y, width - 10.0, 74.0];
            ui.row(
                rect,
                Rc::new(move |state, core| {
                    if halo_modules::clipboard::copy_text(&copied) {
                        state.messages.push(core.text("page.copied"));
                    }
                }),
            );
            let swatch = [x + 6.0, y + 6.0, rect[2] - 12.0, 40.0];
            ui.canvas.fill(swatch, 7.0, [color.0, color.1, color.2]);
            ui.canvas
                .left(&text, (x + 8.0, y + 60.0, rect[2] - 14.0), (11.5, WHITE))?;
        }
        ui.space(82.0 * layout_count(store.history.len().div_ceil(columns)));
        Ok(())
    })
}

impl State {
    /// Files dropped on the window, or chosen in a Windows dialog.
    pub fn receive(&mut self, picked: Picked, core: &mut Core) {
        match picked {
            Picked::MusicFolder(folder) => super::playlists_page::add_folder(core, &folder),
            Picked::Images(files) => self
                .image_files
                .extend(files.into_iter().filter(|file| is_image(file))),
            Picked::VaultAdd(files) => {
                let vault = core.secure.vault.clone();
                if vault.unlocked().is_some() {
                    run_vault(&self.vault, move || {
                        for file in files {
                            vault
                                .add_file(&file)
                                .map_err(|error| format!("{}: {error}", file.display()))?;
                        }
                        Ok(None)
                    });
                }
            }
        }
    }
}

/// Windows' file dialog blocks, so it gets a thread of its own.
fn choose_files(state: &State, wrap: fn(Vec<PathBuf>) -> Picked) {
    let picked = state.picked.clone();
    std::thread::spawn(move || {
        // The window may have been closed in the meantime; the choice is then dropped.
        let _ = picked.send(wrap(halo_platform::dialogs::files()));
    });
}

fn images(ui: &mut Ui<'_>, state: &State, core: &Core) -> Out {
    ui.intro(&core.text("images.intro"))?;
    let job = &state.image_job;
    let batch = core.modules.images.get();
    ui.card(|ui| {
        ui.heading(&format!(
            "{} ({})",
            core.text("images.queue"),
            state.image_files.len()
        ))?;
        ui.paragraph(&core.text("images.drop"))?;
        saved_in(ui, core, &core.folders().images)?;
        ui.space(8.0);
        for file in state.image_files.iter().take(8) {
            let name = file.file_name().unwrap_or_default().to_string_lossy();
            ui.line(&name, (12.5, WHITE))?;
        }
        ui.space(4.0);
        let mut buttons = vec![
            Button::new(core.text("images.pick"), |state, _| {
                choose_files(state, Picked::Images);
            })
            .icon(icon::FOLDER),
        ];
        if !state.image_files.is_empty() && !batch.running {
            buttons.push(
                Button::new(core.text("images.run"), |state, core| {
                    let files = std::mem::take(&mut state.image_files);
                    let mut job = state.image_job.clone();
                    job.out_dir = Some(core.folders().images);
                    core.modules.images.run(files, job);
                })
                .icon(icon::PLAY)
                .strong(),
            );
        }
        buttons.push(folder_button(core, |folders| folders.images));
        ui.buttons(buttons)
    })?;
    ui.card(|ui| {
        ui.heading(&core.text("images.size"))?;
        let fit = |side| Resize::Fit {
            max_w: side,
            max_h: side,
        };
        let mut sizes = Vec::new();
        for (label, resize) in [
            ("100 %", Resize::None),
            ("3840 px", fit(3840)),
            ("1920 px", fit(1920)),
            ("1280 px", fit(1280)),
            ("50 %", Resize::Percent(50.0)),
        ] {
            sizes.push(
                Button::new(label, move |state, _| state.image_job.resize = resize)
                    .chosen(job.resize == resize),
            );
        }
        ui.buttons(sizes)?;
        ui.heading(&core.text("images.format"))?;
        let mut formats = Vec::new();
        for (label, format) in [
            ("WebP", OutFormat::Webp),
            ("JPEG", OutFormat::Jpeg),
            ("PNG", OutFormat::Png),
            ("AVIF", OutFormat::Avif),
            ("=", OutFormat::Same),
        ] {
            formats.push(
                Button::new(label, move |state, _| state.image_job.format = format)
                    .chosen(job.format == format),
            );
        }
        ui.buttons(formats)?;
        ui.heading(&core.text("images.quality"))?;
        let mut qualities = Vec::new();
        for quality in [60, 75, 82, 90] {
            qualities.push(
                Button::new(quality.to_string(), move |state, _| {
                    state.image_job.quality = quality;
                })
                .chosen(job.quality == quality),
            );
        }
        ui.buttons(qualities)?;
        ui.paragraph(&core.text("images.meta"))
    })?;
    if batch.total == 0 {
        return Ok(());
    }
    ui.card(|ui| {
        let progress = layout_count(batch.done) / layout_count(batch.total.max(1));
        ui.line(&format!("{} / {}", batch.done, batch.total), (13.0, TEXT))?;
        ui.meter([ui.left, ui.y, ui.width, 5.0], progress, GOOD);
        ui.space(16.0);
        for result in &batch.results {
            match result {
                Ok(done) => {
                    let path = done.dst.clone();
                    let row = [ui.left - 6.0, ui.y - 2.0, ui.width + 12.0, 28.0];
                    ui.hit(row, Rc::new(move |_, _| reveal(&path)));
                    let name = done.dst.file_name().unwrap_or_default().to_string_lossy();
                    let value = format!(
                        "{}×{} · {} → {}",
                        done.size.0,
                        done.size.1,
                        format_bytes(done.before),
                        format_bytes(done.after)
                    );
                    figure(ui, (&name, &value), None)?;
                }
                Err(error) => ui.colored_paragraph(error, DANGER)?,
            }
        }
        Ok(())
    })
}

fn capture(ui: &mut Ui<'_>, state: &mut State, core: &Core) -> Out {
    ui.intro(&core.text("capture.intro"))?;
    let settings = &core.config.settings;
    let (video, audio) = (core.capture.video.state(), core.capture.audio.state());
    ui.card(|ui| {
        ui.heading(&core.text("capture.screenshot"))?;
        ui.paragraph(&core.text("capture.screenshot.hint"))?;
        saved_in(ui, core, &core.folders().captures)?;
        ui.space(8.0);
        ui.buttons(vec![
            Button::new(
                format!("{} · Ctrl+Alt+S", core.text("capture.region")),
                |state, _| state.requests.push(Command::Screenshot),
            )
            .icon(icon::SCAN)
            .strong(),
            Button::new(core.text("capture.fullscreen"), |state, _| {
                state.requests.push(Command::FullScreenshot);
            })
            .icon(icon::MONITOR),
            folder_button(core, |folders| folders.captures),
        ])
    })?;
    ui.card(|ui| {
        ui.heading(&core.text("capture.video"))?;
        ui.paragraph(&core.text("capture.video.hint"))?;
        saved_in(ui, core, &core.folders().captures)?;
        ui.space(8.0);
        let buttons = if video.recording {
            let elapsed = super::page::clock(video.elapsed.as_secs());
            let paused = video.paused;
            let (pause, cell) = if paused {
                ("capture.resume", icon::PLAY)
            } else {
                ("capture.pause", icon::PAUSE)
            };
            vec![
                Button::new(
                    format!("{} · {elapsed}", core.text("capture.stop")),
                    |state, _| state.requests.push(Command::ToggleVideo),
                )
                .icon(icon::SQUARE)
                .strong(),
                Button::new(core.text(pause), move |_, core| {
                    if paused {
                        core.capture.video.resume();
                    } else {
                        core.capture.video.pause();
                    }
                })
                .icon(cell),
            ]
        } else {
            vec![
                Button::new(core.text("capture.region"), |state, _| {
                    state.requests.push(Command::ToggleVideo);
                })
                .icon(icon::SCAN)
                .strong(),
                Button::new(core.text("capture.fullscreen"), |state, _| {
                    state.requests.push(Command::FullVideo);
                })
                .icon(icon::MONITOR),
                folder_button(core, |folders| folders.captures),
            ]
        };
        ui.buttons(buttons)?;
        if let Some(error) = &video.error {
            ui.colored_paragraph(error, DANGER)?;
        }
        ui.switch(
            &core.text("capture.system_audio"),
            settings.capture_system,
            |config, on| config.settings.capture_system = on,
        )?;
        ui.switch(
            &core.text("capture.mic"),
            settings.capture_mic,
            |config, on| config.settings.capture_mic = on,
        )?;
        ui.switch(
            &core.text("capture.cursor"),
            settings.capture_cursor,
            |config, on| config.settings.capture_cursor = on,
        )?;
        ui.space(4.0);
        let mut rates = Vec::new();
        for rate in [15, 30, 60] {
            let chosen = settings.capture_fps == rate;
            let label = format!("{rate} fps");
            rates.push(Button::setting(label, chosen, move |config| {
                config.settings.capture_fps = rate;
            }));
        }
        ui.buttons(rates)?;
        ui.line(&core.text("capture.clicks"), (12.5, MUTED))?;
        let mut clicks = Vec::new();
        for (id, name) in [
            ("off", "capture.clicks.off"),
            ("ring", "capture.clicks.ring"),
            ("flash", "capture.clicks.flash"),
        ] {
            let chosen = settings.capture_clicks == id;
            clicks.push(Button::setting(core.text(name), chosen, move |config| {
                id.clone_into(&mut config.settings.capture_clicks);
            }));
        }
        ui.buttons(clicks)
    })?;
    ui.card(|ui| {
        ui.heading(&core.text("capture.audio"))?;
        saved_in(ui, core, &core.folders().audio)?;
        ui.space(8.0);
        let record = if audio.recording {
            let elapsed = super::page::clock(audio.elapsed.as_secs());
            Button::new(
                format!("{} · {elapsed}", core.text("capture.stop")),
                |state: &mut State, _: &mut Core| state.requests.push(Command::ToggleAudio),
            )
            .icon(icon::SQUARE)
        } else {
            Button::new(core.text("capture.record"), |state, _| {
                state.requests.push(Command::ToggleAudio);
            })
            .icon(icon::MIC)
        };
        ui.buttons(vec![
            record.strong(),
            folder_button(core, |folders| folders.audio),
        ])?;
        if audio.recording {
            let level = f64::from(audio.level.peak);
            ui.meter([ui.left, ui.y, ui.width, 5.0], level, GOOD);
            ui.space(16.0);
        }
        if let Some(error) = &audio.error {
            ui.colored_paragraph(error, DANGER)?;
        }
        ui.switch(
            &core.text("capture.mic"),
            settings.audio_mic,
            |config, on| config.settings.audio_mic = on,
        )?;
        ui.switch(
            &core.text("capture.system_audio"),
            settings.audio_system,
            |config, on| config.settings.audio_system = on,
        )?;
        ui.space(4.0);
        let mut formats = Vec::new();
        for (id, name) in [("wav", "WAV"), ("flac", "FLAC")] {
            let chosen = settings.audio_format == id;
            formats.push(Button::setting(name, chosen, move |config| {
                id.clone_into(&mut config.settings.audio_format);
            }));
        }
        ui.buttons(formats)
    })?;
    microphone(ui, state, core)
}

fn microphone(ui: &mut Ui<'_>, state: &mut State, core: &Core) -> Out {
    let names = state
        .microphones
        .get_or_insert_with(halo_capture::microphones)
        .clone();
    let level = state.mic_test.as_ref().map(|test| f64::from(test.level()));
    let current = &core.config.settings.mic_device;
    ui.card(|ui| {
        ui.heading(&core.text("capture.mic.title"))?;
        ui.paragraph(&core.text("capture.mic.hint"))?;
        ui.space(8.0);
        let choose = |label: String, name: String| {
            let chosen = *current == name;
            Button::new(label, move |_, core| {
                core.update(|config| config.settings.mic_device.clone_from(&name));
                halo_capture::set_microphone(Some(name.clone()));
            })
            .chosen(chosen)
        };
        let mut buttons = vec![choose(core.text("capture.mic.default"), String::new())];
        buttons.extend(names.into_iter().map(|name| choose(name.clone(), name)));
        ui.buttons(buttons)?;
        let test = if level.is_some() {
            "capture.mic.stop_test"
        } else {
            "capture.mic.test"
        };
        ui.buttons(vec![
            Button::new(core.text(test), |state, core| {
                if state.mic_test.take().is_some() {
                    return;
                }
                let name = &core.config.settings.mic_device;
                match halo_capture::MicTest::start((!name.is_empty()).then_some(name)) {
                    Ok(test) => state.mic_test = Some(test),
                    Err(error) => state.messages.push(format!("{error:#}")),
                }
            })
            .icon(icon::MIC),
            Button::new(core.text("capture.mic.refresh"), |state, _| {
                state.microphones = None;
            })
            .icon(icon::REFRESH),
        ])?;
        if let Some(level) = level {
            ui.meter([ui.left, ui.y, ui.width, 6.0], level, GOOD);
            ui.space(16.0);
            ui.paragraph(&core.text("capture.mic.speak"))?;
        }
        Ok(())
    })
}

/// Key derivation takes about a second on purpose: run it away from the window.
fn run_vault(
    job: &Arc<parking_lot::Mutex<VaultJob>>,
    work: impl FnOnce() -> std::result::Result<Option<Zeroizing<String>>, String> + Send + 'static,
) {
    {
        let mut job = job.lock();
        if job.busy {
            return;
        }
        job.busy = true;
        job.message = None;
    }
    let job = Arc::clone(job);
    std::thread::spawn(move || {
        let result = work();
        let mut job = job.lock();
        job.busy = false;
        match result {
            Ok(Some(key)) => job.recovery = Some(key),
            Ok(None) => {}
            Err(error) => job.message = Some(error),
        }
    });
}

fn vault(ui: &mut Ui<'_>, state: &State, core: &Core) -> Out {
    ui.intro(&core.text("vault.intro"))?;
    if !core.running("vault") {
        return opt_in(ui, core, ("vault", "vault.what"));
    }
    let (busy, message, recovery) = {
        let job = state.vault.lock();
        (job.busy, job.message.clone(), job.recovery.clone())
    };
    if let Some(key) = recovery {
        return recovery_key(ui, core, &key);
    }
    if busy {
        ui.card(|ui| ui.paragraph(&core.text("vault.working")))?;
    }
    if let Some(message) = message.or_else(|| core.secure.vault.last_error()) {
        ui.card(|ui| ui.colored_paragraph(&message, DANGER))?;
    }
    match core.secure.vault.unlocked() {
        Some(name) => open_vault(ui, core, &name),
        None => locked_vaults(ui, state, core),
    }
}

fn recovery_key(ui: &mut Ui<'_>, core: &Core, key: &Zeroizing<String>) -> Out {
    ui.card(|ui| {
        ui.heading(&core.text("vault.recovery_title"))?;
        ui.paragraph(&core.text("vault.recovery_hint"))?;
        ui.space(10.0);
        ui.colored_paragraph(key, WHITE)?;
        ui.space(10.0);
        let copied = key.clone();
        ui.buttons(vec![
            Button::new(core.text("common.copy"), move |_, _| {
                halo_modules::clipboard::copy_secret(&copied);
            })
            .icon(icon::COPY),
            Button::new(core.text("vault.recovery_done"), |state, _| {
                state.vault.lock().recovery = None;
            })
            .strong(),
        ])
    })
}

fn open_vault(ui: &mut Ui<'_>, core: &Core, name: &str) -> Out {
    ui.card(|ui| {
        ui.heading(name)?;
        ui.paragraph(&core.text("vault.autolock"))?;
        ui.space(8.0);
        ui.buttons(vec![
            Button::new(core.text("vault.add"), |state, _| {
                choose_files(state, Picked::VaultAdd);
            })
            .icon(icon::PLUS),
            Button::new(core.text("vault.lock"), |_, core| core.secure.vault.lock())
                .icon(icon::LOCK)
                .strong(),
        ])?;
        for entry in core.secure.vault.list() {
            let middle = ui.y + 20.0;
            ui.canvas
                .fill([ui.left, ui.y, ui.width, 40.0], 10.0, [20; 3]);
            ui.icon(icon::FILE, (ui.left + 18.0, middle), (0.9, MUTED));
            ui.canvas.left(
                &entry.name,
                (ui.left + 36.0, middle, ui.width - 250.0),
                (13.0, TEXT),
            )?;
            let end = ui.left + ui.width;
            ui.canvas.left(
                &format_bytes(entry.size),
                (end - 210.0, middle, 84.0),
                (12.0, MUTED),
            )?;
            let view = entry.id.clone();
            let view = Button::new("", move |state, core| {
                match core.secure.vault.extract_temp(&view) {
                    Ok(path) => open(&path),
                    Err(error) => state.messages.push(error.to_string()),
                }
            })
            .icon(icon::EYE);
            let save = entry.id.clone();
            let save = Button::new("", move |state, core| {
                let (vault, id) = (core.secure.vault.clone(), save.clone());
                run_vault(&state.vault, move || {
                    let Some(folder) = halo_platform::dialogs::folder() else {
                        return Ok(None);
                    };
                    vault
                        .extract(&id, &folder)
                        .map(|_| None)
                        .map_err(|error| error.to_string())
                });
            })
            .icon(icon::DOWNLOAD);
            let remove = entry.id.clone();
            let mut remove = Button::new("", move |state, core| {
                // One armed marker per window is enough: any other click clears it.
                if state.confirmed("vault-file")
                    && let Err(error) = core.secure.vault.remove(&remove)
                {
                    state.messages.push(error.to_string());
                }
            })
            .icon(icon::TRASH);
            remove.look = super::tools::Tone::Danger;
            for (index, button) in [view, save, remove].iter().enumerate() {
                let x = end - 114.0 + 38.0 * layout_count(index);
                ui.button(x, middle - 17.0, button)?;
            }
            ui.space(44.0);
        }
        Ok(())
    })
}

fn locked_vaults(ui: &mut Ui<'_>, state: &State, core: &Core) -> Out {
    let names = core.secure.vault.vaults();
    let password = core.text("page.password");
    let nothing: Action = Rc::new(|_, _| {});
    let width = 340.0;
    ui.card(|ui| {
        ui.heading(&core.text("vault.unlock_title"))?;
        if names.is_empty() {
            return ui.paragraph(&core.text("vault.none"));
        }
        ui.field(
            (Field::VaultPassword, &password),
            (state, true),
            (width, Rc::clone(&nothing)),
        )?;
        for name in &names {
            let (by_password, by_key) = (name.clone(), name.clone());
            ui.line(name, (13.5, TEXT))?;
            ui.buttons(vec![
                Button::new(core.text("vault.unlock"), move |state, core| {
                    let (vault, name) = (core.secure.vault.clone(), by_password.clone());
                    let password = Zeroizing::new(state.text(Field::VaultPassword).to_owned());
                    state.clear(Field::VaultPassword);
                    run_vault(&state.vault, move || {
                        vault
                            .unlock(&name, &password)
                            .map(|()| None)
                            .map_err(|error| error.to_string())
                    });
                })
                .icon(icon::LOCK)
                .strong(),
                Button::new(core.text("vault.use_recovery"), move |state, core| {
                    let (vault, name) = (core.secure.vault.clone(), by_key.clone());
                    let key = Zeroizing::new(state.text(Field::VaultRecovery).to_owned());
                    state.clear(Field::VaultRecovery);
                    run_vault(&state.vault, move || {
                        vault
                            .unlock_with_recovery(&name, &key)
                            .map(|()| None)
                            .map_err(|error| error.to_string())
                    });
                }),
            ])?;
        }
        let hint = core.text("vault.recovery_input");
        ui.field(
            (Field::VaultRecovery, &hint),
            (state, false),
            (width, Rc::clone(&nothing)),
        )
    })?;
    ui.card(|ui| {
        ui.heading(&core.text("vault.create"))?;
        let hint = core.text("page.vault_name");
        ui.field(
            (Field::VaultName, &hint),
            (state, false),
            (width, Rc::clone(&nothing)),
        )?;
        ui.field(
            (Field::VaultPassword, &password),
            (state, true),
            (width, nothing),
        )?;
        let strength = password_strength(state.text(Field::VaultPassword)).min(4);
        let ink = if strength < 2 { DANGER } else { GOOD };
        ui.meter([ui.left, ui.y, width, 5.0], f64::from(strength) / 4.0, ink);
        ui.space(10.0);
        ui.line(&core.text(&format!("vault.pw.{strength}")), (12.5, MUTED))?;
        ui.paragraph(&core.text("vault.warning"))?;
        ui.space(8.0);
        ui.buttons(vec![
            Button::new(core.text("vault.create"), |state, core| {
                let name = state.text(Field::VaultName).trim().to_owned();
                let password = Zeroizing::new(state.text(Field::VaultPassword).to_owned());
                if name.is_empty() || password.chars().count() < 8 {
                    state.vault.lock().message = Some(core.text("page.vault_rules"));
                    return;
                }
                state.clear(Field::VaultName);
                state.clear(Field::VaultPassword);
                let vault = core.secure.vault.clone();
                run_vault(&state.vault, move || {
                    vault
                        .create(&name, &password)
                        .map(|key| Some(Zeroizing::new(key.as_str().to_owned())))
                        .map_err(|error| error.to_string())
                });
            })
            .icon(icon::PLUS)
            .strong(),
        ])
    })
}

fn network(ui: &mut Ui<'_>, core: &Core) -> Out {
    ui.intro(&core.text("net.intro"))?;
    if !core.running("netlimit") {
        return opt_in(ui, core, ("netlimit", "net.what"));
    }
    let net = &core.secure.net;
    let traffic = net.traffic();
    let top = traffic.peak.max(64 * 1024) as f64;
    let direction = |down: bool| -> Vec<f64> {
        traffic
            .live
            .iter()
            .map(|(rx, tx)| *(if down { rx } else { tx }) as f64 / top)
            .collect()
    };
    ui.card(|ui| {
        ui.heading(&match &traffic.connection {
            Some(name) => format!("{} · {name}", core.text("net.live")),
            None => core.text("net.live"),
        })?;
        for (name, rate, session, down, ink) in [
            (
                "net.download",
                traffic.rate.0,
                traffic.session.0,
                true,
                BLUE,
            ),
            ("net.upload", traffic.rate.1, traffic.session.1, false, GOOD),
        ] {
            let session = format_bytes(session);
            let value = format!(
                "{} · {}",
                format_rate(rate),
                core.format("net.session", &[("v", &session)])
            );
            figure(ui, (&core.text(name), &value), None)?;
            ui.chart([ui.left, ui.y, ui.width, 56.0], &direction(down), ink);
            ui.space(70.0);
        }
        let peak = format_rate(traffic.peak);
        ui.line(
            &format!(
                "{} · {}",
                core.text("net.last5"),
                core.format("net.peak", &[("v", &peak)])
            ),
            (12.5, MUTED),
        )?;
        if !traffic.available {
            ui.paragraph(&core.text("net.no_counters"))?;
        }
        Ok(())
    })?;
    ui.card(|ui| {
        ui.heading(&core.text("net.usage"))?;
        let mut periods = Vec::new();
        for period in Period::ALL {
            periods.push(
                Button::new(core.text(period.key()), move |_, core| {
                    core.secure.net.set_period(period);
                })
                .chosen(traffic.period == period),
            );
        }
        ui.buttons(periods)?;
        ui.line(
            &format!(
                "↓ {} · ↑ {}",
                format_bytes(traffic.total.0),
                format_bytes(traffic.total.1)
            ),
            (13.5, TEXT),
        )?;
        if traffic.buckets.is_empty() {
            let reason = if traffic.history_error.is_some() {
                "net.no_history"
            } else {
                "common.loading"
            };
            return ui.paragraph(&core.text(reason));
        }
        usage_bars(ui, &traffic.buckets, traffic.hourly)
    })?;
    applications(ui, core)?;
    limiter(ui, core)
}

fn usage_bars(ui: &mut Ui<'_>, buckets: &[(i64, u64, u64)], hourly: bool) -> Out {
    let height = 110.0;
    let most = buckets.iter().map(|(_, rx, tx)| rx + tx).max();
    let most = most.unwrap_or(0).max(1) as f64;
    let step = ui.width / layout_count(buckets.len());
    let every = buckets.len().div_ceil(6).max(1);
    let base = ui.y + height;
    for (index, (start, rx, tx)) in buckets.iter().enumerate() {
        let x = ui.left + step * layout_count(index);
        let (down, up) = (*rx as f64 / most * height, *tx as f64 / most * height);
        ui.canvas
            .fill([x, base - down, step - 2.0, down], 0.0, BLUE);
        ui.canvas
            .fill([x, base - down - up, step - 2.0, up], 0.0, GOOD);
        if index % every == 0 {
            let when = local_time(*start, if hourly { "%H:00" } else { "%d/%m" });
            ui.canvas
                .left(&when, (x, base + 12.0, 60.0), (11.0, MUTED))?;
        }
    }
    ui.canvas.fill([ui.left, base, ui.width, 1.0], 0.0, [52; 3]);
    ui.space(height + 24.0);
    Ok(())
}

fn applications(ui: &mut Ui<'_>, core: &Core) -> Out {
    let net = &core.secure.net;
    let rules = net.rules();
    ui.card(|ui| {
        ui.heading(&core.text("net.apps"))?;
        if !net.snapshot().bytes_available {
            ui.paragraph(&core.text("net.bytes_admin"))?;
            ui.space(6.0);
        }
        for app in net.app_traffic().into_iter().take(APPS) {
            let height = 38.0;
            if !ui.visible(height) {
                ui.space(height);
                continue;
            }
            let middle = ui.y + 17.0;
            let name = if app.name.is_empty() {
                core.text("net.system")
            } else {
                app.name.clone()
            };
            ui.canvas
                .left(&name, (ui.left, middle, 190.0), (13.5, TEXT))?;
            let mut value = format!("↓ {} · ↑ {}", format_bytes(app.rx), format_bytes(app.tx));
            if let (Some(down), Some(up)) = (app.rate_in, app.rate_out) {
                value = format!("{} · {} · {value}", format_rate(down), format_rate(up));
            }
            ui.canvas
                .left(&value, (ui.left + 200.0, middle, 185.0), (12.0, MUTED))?;
            if let Some(exe) = app.exe {
                let rule = rules.iter().find(|rule| rule.matches(&exe));
                let blocked = rule.is_some_and(|rule| rule.block);
                let limit = rule.and_then(|rule| rule.down_kbps);
                rule_buttons(ui, (exe, blocked, limit), middle)?;
            }
            ui.space(height);
        }
        Ok(())
    })
}

fn rule_buttons(
    ui: &mut Ui<'_>,
    (exe, blocked, limit): (String, bool, Option<u32>),
    middle: f64,
) -> Out {
    let save = |state: &mut State, core: &mut Core, rule| {
        if let Err(error) = core.secure.net.set_rule(rule) {
            state.messages.push(error.to_string());
        }
    };
    let label = match limit {
        Some(rate) if rate >= 1024 => format!("{} Mb/s", rate / 1024),
        Some(rate) => format!("{rate} kb/s"),
        None => String::new(),
    };
    let program = exe.clone();
    let slow = Button::new(label, move |state, core| {
        // Each click: no limit, 1 Mb/s, 256 kb/s, then no limit again.
        let next = match limit {
            None => Some(1024),
            Some(1024) => Some(256),
            Some(_) => None,
        };
        let rule = Rule {
            exe: program.clone(),
            down_kbps: next,
            up_kbps: next,
            block: blocked,
        };
        save(state, core, rule);
    })
    .icon(icon::GAUGE)
    .chosen(limit.is_some());
    let mut block = Button::new("", move |state, core| {
        let rule = Rule {
            exe: exe.clone(),
            down_kbps: limit,
            up_kbps: limit,
            block: !blocked,
        };
        save(state, core, rule);
    })
    .icon(icon::BAN);
    if blocked {
        block.look = super::tools::Tone::Danger;
    }
    let end = ui.left + ui.width;
    ui.button(end - 150.0, middle - 17.0, &slow)?;
    ui.button(end - 36.0, middle - 17.0, &block)?;
    Ok(())
}

fn limiter(ui: &mut Ui<'_>, core: &Core) -> Out {
    let net = &core.secure.net;
    let status = net.limiter_status();
    ui.card(|ui| {
        ui.heading(&core.text("net.limiter"))?;
        let (name, ink) = match &status {
            LimiterStatus::DriverMissing => ("net.driver_missing", MUTED),
            LimiterStatus::NeedsElevation => ("net.needs_admin", MUTED),
            LimiterStatus::Ready => ("net.ready", GOOD),
            LimiterStatus::Running => ("net.running", GOOD),
            LimiterStatus::Error(_) => ("net.error", DANGER),
        };
        ui.line(&core.text(name), (13.0, ink))?;
        if let LimiterStatus::Error(error) = &status {
            ui.colored_paragraph(error, DANGER)?;
        }
        ui.paragraph(&core.text("net.limiter_hint"))?;
        ui.space(8.0);
        match status {
            LimiterStatus::Ready => ui.buttons(vec![
                Button::new(core.text("net.start"), |state, core| {
                    if let Err(status) = core.secure.net.start_limiter() {
                        state.messages.push(format!("{status:?}"));
                    }
                })
                .strong(),
            ])?,
            LimiterStatus::Running => {
                ui.buttons(vec![Button::new(core.text("net.stop"), |_, core| {
                    core.secure.net.stop_limiter();
                })])?;
            }
            _ => {}
        }
        if !net.is_elevated() {
            elevate(ui, core)?;
        }
        Ok(())
    })?;
    let events = net.events();
    if events.is_empty() {
        return Ok(());
    }
    ui.card(|ui| {
        ui.heading(&core.text("net.events"))?;
        for event in events.iter().rev().take(8) {
            let when = local_time(event.at, "%H:%M:%S");
            figure(ui, (program(&event.exe), &when), None)?;
        }
        Ok(())
    })
}

fn wifi_keys(ui: &mut Ui<'_>, state: &mut State, core: &Core) -> Out {
    ui.intro(&core.text("wifikeys.intro"))?;
    if !core.running("wifikeys") {
        return opt_in(ui, core, ("wifikeys", "wifikeys.what"));
    }
    ui.paragraph(&core.text("wifikeys.local"))?;
    ui.space(8.0);
    ui.buttons(vec![
        Button::new(core.text("wifikeys.refresh"), |state, _| state.wifi = None)
            .icon(icon::REFRESH),
        Button::new(core.text("wifikeys.hide_all"), |state, _| {
            state.wifi_shown.clear();
        })
        .icon(icon::EYE_OFF),
    ])?;
    let networks = state
        .wifi
        .take()
        .unwrap_or_else(halo_modules::wifikeys::saved);
    if networks.iter().any(|network| network.protected) {
        ui.card(|ui| {
            ui.paragraph(&core.text("wifikeys.need_admin"))?;
            ui.space(8.0);
            elevate(ui, core)
        })?;
    }
    if networks.is_empty() {
        ui.card(|ui| ui.paragraph(&core.text("page.no_wifi")))?;
    }
    let current = core
        .modules
        .system
        .get()
        .wifi
        .filter(|wifi| wifi.connected && !wifi.ssid.is_empty())
        .map(|wifi| wifi.ssid);
    for network in &networks {
        let height = 50.0;
        if !ui.visible(height) {
            ui.space(height + 4.0);
            continue;
        }
        let connected = current.as_ref() == Some(&network.ssid);
        ui.canvas
            .fill([ui.left, ui.y, ui.width, height], 12.0, [20; 3]);
        let middle = ui.y + height / 2.0;
        let ink = if connected { GOOD } else { MUTED };
        ui.icon(icon::WIFI, (ui.left + 24.0, middle), (1.0, ink));
        ui.canvas.left(
            &network.ssid,
            (ui.left + 46.0, middle - 9.0, 230.0),
            (13.5, TEXT),
        )?;
        let kind = if connected {
            format!(
                "{} · {}",
                network.security(),
                core.text("wifikeys.connected")
            )
        } else {
            network.security().to_owned()
        };
        ui.canvas
            .left(&kind, (ui.left + 46.0, middle + 10.0, 230.0), (11.5, MUTED))?;
        let shown = state.wifi_shown.contains(&network.name);
        let secret = match &network.key {
            Some(key) if shown => key.clone(),
            Some(_) => "•".repeat(10),
            None if network.protected => core.text("wifikeys.encrypted"),
            None => core.text("wifikeys.no_password"),
        };
        let ink = if shown { WHITE } else { MUTED };
        ui.canvas
            .left(&secret, (ui.left + 290.0, middle, 215.0), (13.0, ink))?;
        if let Some(key) = network.key.clone().map(Zeroizing::new) {
            let name = network.name.clone();
            let eye = Button::new("", move |state, _| {
                if !state.wifi_shown.remove(&name) {
                    state.wifi_shown.insert(name.clone());
                }
            })
            .icon(if shown { icon::EYE_OFF } else { icon::EYE });
            let copy = Button::new("", move |state, core| {
                if halo_modules::clipboard::copy_secret(&key) {
                    state.messages.push(core.text("page.copied"));
                }
            })
            .icon(icon::COPY);
            let end = ui.left + ui.width;
            ui.button(end - 84.0, middle - 17.0, &eye)?;
            ui.button(end - 44.0, middle - 17.0, &copy)?;
        }
        ui.space(height + 4.0);
    }
    state.wifi = Some(networks);
    Ok(())
}

fn accent(ui: &mut Ui<'_>, core: &Core) -> Out {
    ui.intro(&core.text("accent.intro"))?;
    let settings = &core.config.settings;
    ui.card(|ui| {
        module_switch(ui, core, "accent")?;
        ui.space(6.0);
        ui.heading(&core.text("accent.activation"))?;
        let mut keys = Vec::new();
        for (id, name) in [
            ("space", "accent.space"),
            ("arrows", "accent.arrows"),
            ("both", "accent.both"),
        ] {
            let chosen = settings.accent_activation == id;
            keys.push(Button::setting(core.text(name), chosen, move |config| {
                id.clone_into(&mut config.settings.accent_activation);
            }));
        }
        ui.buttons(keys)?;
        ui.heading(&core.text("accent.delay"))?;
        ui.paragraph(&core.text("accent.delay.hint"))?;
        ui.space(6.0);
        let mut delays = Vec::new();
        for delay in [0, 200, 300, 500, 800] {
            let chosen = settings.accent_delay_ms == delay;
            let label = format!("{delay} ms");
            delays.push(Button::setting(label, chosen, move |config| {
                config.settings.accent_delay_ms = delay;
            }));
        }
        ui.buttons(delays)?;
        ui.heading(&core.text("accent.charset"))?;
        let mut sets = Vec::new();
        for (all, name) in [(false, "accent.fr"), (true, "accent.all")] {
            let chosen = settings.accent_all_languages == all;
            sets.push(Button::setting(core.text(name), chosen, move |config| {
                config.settings.accent_all_languages = all;
            }));
        }
        ui.buttons(sets)
    })?;
    let set = if settings.accent_all_languages {
        CharSet::All
    } else {
        CharSet::Fr
    };
    ui.card(|ui| {
        for (letter, choices) in
            ('a'..='z').filter_map(|letter| variants(letter, set).map(|choices| (letter, choices)))
        {
            let choices: Vec<_> = choices.iter().map(char::to_string).collect();
            figure(ui, (&letter.to_string(), &choices.join("   ")), None)?;
        }
        Ok(())
    })
}

const AMBER: crate::canvas::Color = [224, 163, 48];

fn shortcuts(ui: &mut Ui<'_>, core: &Core) -> Out {
    ui.intro(&core.text("keys.intro"))?;
    let (notch, tools) = (0..NOTCH_KEYS, NOTCH_KEYS..KEYS.len());
    for (title, places) in [("keys.notch", notch), ("keys.tools", tools)] {
        ui.card(|ui| {
            ui.heading(&core.text(title))?;
            for place in places {
                shortcut(ui, core, place)?;
            }
            Ok(())
        })?;
    }
    let label = ui.confirm_label("keys-reset", &core.text("keys.reset"));
    ui.buttons(vec![
        Button::danger("keys-reset", label, |_, core| keys::reset(core)).icon(icon::RESET),
    ])
}

/// One shortcut: its name, its keys, and what is wrong with them.
fn shortcut(ui: &mut Ui<'_>, core: &Core, place: usize) -> Out {
    let recording = core
        .keys
        .recording
        .as_ref()
        .filter(|recording| recording.place == place);
    let chosen = keys::chord(&core.config, place);
    let space = core.text("accent.space");
    let label = match (recording, chosen) {
        (Some(recording), _) if recording.held != 0 => keys::held_label(recording.held) + "…",
        (Some(_), _) => core.text("keys.press"),
        (None, Some(chord)) => chord.label(&space),
        (None, None) => core.text("keys.add"),
    };
    let mut button = Button::new(label, move |_, core| core.keys.record(place));
    if recording.is_some() {
        // The click has already stopped the choice.
        button = Button::new(button.label, |_, _| {}).strong();
    }
    let (left, right, y) = (ui.left, ui.left + ui.width, ui.y);
    let x = right - BUTTON - 8.0 - ui.button_width(&button)?;
    ui.canvas.left(
        &core.text(KEYS[place].name),
        (left, y + BUTTON / 2.0, x - left - 12.0),
        (14.0, TEXT),
    )?;
    ui.button(x, y, &button)?;
    if chosen.is_some() && recording.is_none() {
        let remove = Button::new("", move |_, core| keys::assign(core, place, None));
        ui.button(right - BUTTON, y, &remove.icon(icon::CROSS))?;
    }
    ui.y += BUTTON + 6.0;
    let answer = core
        .keys
        .answer
        .filter(|&(asked, _)| asked == place)
        .map(|(_, answer)| answer);
    match answer {
        Some(Answer::Refused(refusal, wanted)) => {
            let text = core.format(refusal.text(), &[("keys", &wanted.label(&space))]);
            note(ui, &text, DANGER)?;
        }
        Some(Answer::Used(other, wanted)) => {
            let name = core.text(KEYS[other].name);
            let values = [("keys", &*wanted.label(&space)), ("name", &*name)];
            note(ui, &core.format("keys.used", &values), AMBER)?;
            ui.buttons(vec![
                Button::new(core.text("keys.take"), move |_, core| {
                    keys::take(core, (place, other), wanted);
                })
                .strong(),
                Button::new(core.text("keys.keep"), |_, core| core.keys.leave()),
            ])?;
            ui.space(4.0);
        }
        None if recording.is_some() => {}
        None if core.keys.taken.contains(&place) => {
            let keys = chosen.map(|chord| chord.label(&space)).unwrap_or_default();
            note(ui, &core.format("keys.taken", &[("keys", &keys)]), DANGER)?;
        }
        None => match chosen.and_then(keys::overlap) {
            Some(Overlap::Types(letter)) => {
                let text = core.format("keys.types", &[("char", &letter.to_string())]);
                note(ui, &text, AMBER)?;
            }
            Some(Overlap::Notes) => note(ui, &core.text("keys.notes"), MUTED)?,
            Some(Overlap::Common) => note(ui, &core.text("keys.common"), AMBER)?,
            None => {}
        },
    }
    Ok(())
}

fn note(ui: &mut Ui<'_>, text: &str, ink: crate::canvas::Color) -> Out {
    ui.colored_paragraph(text, ink)?;
    ui.space(8.0);
    Ok(())
}

fn module_switch(ui: &mut Ui<'_>, core: &Core, id: &'static str) -> Out {
    ui.switch(
        &core.text("page.enabled"),
        core.running(id),
        move |config, on| {
            config.modules.insert(id.into(), on);
        },
    )
}

fn spotlight(ui: &mut Ui<'_>, core: &Core) -> Out {
    ui.intro(&core.text("spotlight.intro"))?;
    let settings = &core.config.settings;
    ui.card(|ui| {
        module_switch(ui, core, "spotlight")?;
        ui.space(6.0);
        ui.buttons(vec![
            Button::new(core.text("spotlight.test"), |state, _| {
                state.requests.push(Command::Spotlight);
            })
            .strong(),
        ])?;
        ui.heading(&core.text("spotlight.sensitivity"))?;
        let mut levels = Vec::new();
        for level in 1..=5 {
            let chosen = settings.spotlight_sensitivity == level;
            levels.push(Button::setting(level.to_string(), chosen, move |config| {
                config.settings.spotlight_sensitivity = level;
            }));
        }
        ui.buttons(levels)?;
        ui.heading(&core.text("spotlight.radius"))?;
        let mut sizes = Vec::new();
        for radius in [80.0_f32, 110.0, 150.0] {
            let chosen = (settings.spotlight_radius - radius).abs() < 0.5;
            let label = format!("{radius:.0} px");
            sizes.push(Button::setting(label, chosen, move |config| {
                config.settings.spotlight_radius = radius;
            }));
        }
        ui.buttons(sizes)?;
        ui.heading(&core.text("spotlight.dim"))?;
        let mut dims = Vec::new();
        for dim in [40, 60, 80] {
            let chosen = settings.spotlight_dim == dim;
            let label = format!("{dim} %");
            dims.push(Button::setting(label, chosen, move |config| {
                config.settings.spotlight_dim = dim;
            }));
        }
        ui.buttons(dims)
    })
}

#[cfg(test)]
mod tests {
    use super::icon;

    #[test]
    fn icon_numbers_match_the_atlas_list() {
        let names: Vec<_> = include_str!("icons.txt").split_whitespace().collect();
        for (cell, name) in [
            (icon::PLAY, "play"),
            (icon::PAUSE, "pause"),
            (icon::RESET, "rotate-ccw"),
            (icon::PLUS, "plus"),
            (icon::COPY, "copy"),
            (icon::TRASH, "trash-2"),
            (icon::PIN, "pin"),
            (icon::EYE, "eye"),
            (icon::EYE_OFF, "eye-off"),
            (icon::LOCK, "lock"),
            (icon::DOWNLOAD, "download"),
            (icon::FILE, "file"),
            (icon::FOLDER, "folder-open"),
            (icon::MIC, "mic"),
            (icon::SCAN, "scan"),
            (icon::MONITOR, "monitor"),
            (icon::SQUARE, "square"),
            (icon::CIRCLE, "circle"),
            (icon::CIRCLE_CHECK, "circle-check"),
            (icon::BAN, "ban"),
            (icon::REFRESH, "refresh-cw"),
            (icon::LINK, "link"),
            (icon::TYPE, "type"),
            (icon::PIPETTE, "pipette"),
            (icon::GAUGE, "gauge"),
            (icon::WIFI, "wifi"),
        ] {
            assert_eq!(names[cell as usize], name);
        }
    }
}
