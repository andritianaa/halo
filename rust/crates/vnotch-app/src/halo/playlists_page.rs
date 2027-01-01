//! The playlists page of Settings: the music folders, the playlists and what is in them.
use super::{
    playlists::{Press, count, icon, press},
    runtime::Core,
    tools::{Action, BLUE, BUTTON, Button, DANGER, Field, MUTED, Picked, State, TEXT, Ui},
};
use crate::{
    Result,
    canvas::{WHITE, layout_count},
};
use halo_modules::{
    media::mmss,
    music::{Playlist, Repeat, Track},
};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    rc::Rc,
};

type Out = Result<()>;

/// Tracks of the library shown at once; a search narrows them down.
const SHOWN: usize = 200;
const ROW: f64 = 46.0;

/// The tracks of the open playlist, kept until something changes.
struct Open {
    id: i64,
    scanned: usize,
    tracks: Rc<Vec<Track>>,
    files: HashSet<PathBuf>,
}

/// What a search found: for which words and state of the scan, the first tracks, and how many
/// there are in all.
type Found = ((String, usize, bool), Rc<Vec<Track>>, usize);

/// What the page remembers between two draws.
#[derive(Default)]
pub struct Memory {
    open: Option<i64>,
    renaming: bool,
    tracks: Option<Open>,
    library: Option<Found>,
}

impl Memory {
    pub fn close(&mut self) {
        *self = Self::default();
    }

    #[cfg(test)]
    pub fn show(&mut self, id: Option<i64>) {
        *self = Self {
            open: id,
            ..Self::default()
        };
    }
}

fn folders(core: &Core) -> Vec<PathBuf> {
    let folders = &core.config.settings.music_folders;
    folders.iter().map(PathBuf::from).collect()
}

pub fn add_folder(core: &mut Core, folder: &Path) {
    let name = folder.to_string_lossy().into_owned();
    let known = &core.config.settings.music_folders;
    if known.iter().any(|old| old.eq_ignore_ascii_case(&name)) {
        return;
    }
    core.update(|config| config.settings.music_folders.push(name));
    scan(core, false);
}

fn scan(core: &Core, fresh: bool) {
    core.modules.music.scan_in_background(folders(core), fresh);
}

pub fn draw(ui: &mut Ui<'_>, state: &mut State, core: &Core) -> Out {
    let lists = core.modules.music.playlists();
    let open = state.music.open;
    match lists.iter().find(|list| Some(list.id) == open) {
        Some(list) => playlist(ui, state, (core, list)),
        None => overview(ui, state, (core, &lists)),
    }
}

fn pressed(what: Press) -> impl Fn(&mut State, &mut Core) + 'static {
    move |_, core| press(core, what)
}

/// What plays, and how the playlists are played.
fn player(ui: &mut Ui<'_>, core: &Core) -> Out {
    let now = core.modules.music.playing();
    ui.card(|ui| {
        let mut buttons = Vec::new();
        if let Some(track) = &now.track {
            ui.line(&track.title, (14.0, TEXT))?;
            if !track.artist.is_empty() {
                ui.line(&track.artist, (12.5, MUTED))?;
            }
            ui.space(6.0);
            let cell = if now.playing { icon::PAUSE } else { icon::PLAY };
            buttons.extend([
                Button::new("", pressed(Press::Previous)).icon(icon::PREVIOUS),
                Button::new("", pressed(Press::PlayPause)).icon(cell),
                Button::new("", pressed(Press::Stop)).icon(icon::STOP),
                Button::new("", pressed(Press::Next)).icon(icon::NEXT),
            ]);
        } else if now.no_sound {
            ui.colored_paragraph(&core.text("playlists.no_sound"), DANGER)?;
            ui.space(8.0);
        }
        let (cell, name) = if now.repeat == Repeat::One {
            (icon::REPEAT_ONE, "playlists.repeat_one")
        } else {
            (icon::REPEAT, "playlists.repeat")
        };
        buttons.extend([
            Button::new(core.text("music.shuffle"), pressed(Press::Shuffle))
                .icon(icon::SHUFFLE)
                .chosen(now.shuffle),
            Button::new(core.text(name), pressed(Press::Repeat))
                .icon(cell)
                .chosen(now.repeat != Repeat::Off),
        ]);
        ui.buttons(buttons)
    })
}

/// A text box with a button at its end.
fn named(
    ui: &mut Ui<'_>,
    (state, core): (&State, &Core),
    (label, cell): (&str, u32),
    save: Action,
) -> Out {
    let run = Rc::clone(&save);
    let button = Button::new(core.text(label), move |state, core| run(state, core))
        .icon(cell)
        .strong();
    let width = ui.button_width(&button)?;
    let y = ui.y + (38.0 - BUTTON) / 2.0;
    ui.button(ui.left + ui.width - width, y, &button)?;
    let hint = core.text("playlists.name");
    let room = ui.width - width - 10.0;
    ui.field((Field::PlaylistName, &hint), (state, false), (room, save))
}

/// The name typed, unless there is none.
fn typed(state: &mut State) -> Option<String> {
    let name = state.text(Field::PlaylistName).trim().to_owned();
    if name.is_empty() {
        state.focus = Some(Field::PlaylistName);
        return None;
    }
    state.clear(Field::PlaylistName);
    state.focus = None;
    Some(name)
}

fn show(state: &mut State, id: Option<i64>) {
    state.music.open = id;
    state.music.renaming = false;
    state.music.tracks = None;
    state.focus = None;
    state.clear(Field::PlaylistName);
    state.clear(Field::MusicSearch);
}

fn overview(ui: &mut Ui<'_>, state: &State, (core, lists): (&Core, &[Playlist])) -> Out {
    ui.intro(&core.text("playlists.intro"))?;
    if !lists.is_empty() {
        player(ui, core)?;
    }
    let now = core.modules.music.playing();
    ui.card(|ui| {
        ui.heading(&core.text("music.playlists"))?;
        if lists.is_empty() {
            ui.paragraph(&core.text("playlists.none"))?;
            ui.space(8.0);
        }
        for list in lists {
            let id = list.id;
            let row = [ui.left, ui.y, ui.width, ROW];
            ui.row(row, Rc::new(move |state, _| show(state, Some(id))));
            let middle = ui.y + ROW / 2.0;
            let playing = now.playing && now.list == Some(id);
            let cell = if playing { icon::PAUSE } else { icon::PLAY };
            if list.count > 0 {
                let play = Button::new("", pressed(Press::List(id))).icon(cell);
                ui.button(ui.left + 6.0, middle - BUTTON / 2.0, &play)?;
            }
            let room = ui.width - 220.0;
            ui.canvas
                .left(&list.name, (ui.left + 52.0, middle, room), (13.5, WHITE))?;
            let number = count(core.config.lang, list.count);
            let width = ui.measure(&number, 12.0)?;
            let end = ui.left + ui.width - 38.0;
            ui.canvas
                .left(&number, (end - width, middle, width + 2.0), (12.0, MUTED))?;
            ui.icon(icon::RIGHT, (end + 18.0, middle), (0.8, MUTED));
            ui.space(ROW + 4.0);
        }
        ui.space(4.0);
        named(
            ui,
            (state, core),
            ("playlists.create", icon::PLUS),
            Rc::new(|state, core| {
                if let Some(name) = typed(state) {
                    let id = core.modules.music.create_playlist(&name);
                    show(state, id);
                }
            }),
        )
    })?;
    folders_card(ui, core)
}

fn folders_card(ui: &mut Ui<'_>, core: &Core) -> Out {
    let scanned = core.modules.music.scanning();
    ui.card(|ui| {
        ui.heading(&core.text("playlists.folders"))?;
        ui.paragraph(&core.text("playlists.folders_hint"))?;
        ui.space(8.0);
        let folders = &core.config.settings.music_folders;
        for (place, folder) in folders.iter().enumerate() {
            let middle = ui.y + 19.0;
            ui.icon(icon::FOLDER, (ui.left + 10.0, middle), (0.9, MUTED));
            let room = ui.width - 80.0;
            ui.canvas
                .left(folder, (ui.left + 28.0, middle, room), (13.0, WHITE))?;
            if !scanned.running {
                let remove = Button::new("", move |_, core: &mut Core| {
                    core.update(|config| {
                        config.settings.music_folders.remove(place);
                    });
                    scan(core, false);
                })
                .icon(icon::CROSS);
                ui.button(ui.left + ui.width - BUTTON, middle - BUTTON / 2.0, &remove)?;
            }
            ui.space(42.0);
        }
        if scanned.running {
            let (done, total) = (scanned.done.to_string(), scanned.total.to_string());
            // The files are being counted.
            let text = if scanned.total == 0 {
                core.text("common.loading")
            } else {
                core.format("playlists.reading", &[("done", &done), ("total", &total)])
            };
            ui.line(&text, (12.5, MUTED))?;
            let part = layout_count(scanned.done) / layout_count(scanned.total.max(1));
            ui.meter([ui.left, ui.y, ui.width, 5.0], part, BLUE);
            ui.space(14.0);
            return Ok(());
        }
        let mut buttons = vec![
            Button::new(core.text("music.add_folder"), |state, _| {
                let picked = state.picked.clone();
                std::thread::spawn(move || {
                    if let Some(folder) = halo_platform::dialogs::folder() {
                        // The window may have been closed in the meantime.
                        let _ = picked.send(Picked::MusicFolder(folder));
                    }
                });
            })
            .icon(icon::FOLDER),
        ];
        let home = std::env::var_os("USERPROFILE").map(|home| Path::new(&home).join("Music"));
        if folders.is_empty()
            && let Some(music) = home
        {
            buttons.push(
                Button::new(core.text("playlists.music_folder"), move |_, core| {
                    add_folder(core, &music);
                })
                .icon(icon::PLUS),
            );
        }
        if !folders.is_empty() {
            buttons.push(
                Button::new(core.text("playlists.refresh"), |_, core| scan(core, true))
                    .icon(icon::REFRESH),
            );
        }
        ui.buttons(buttons)
    })
}

/// Reads the open playlist again when it, or the library, has changed.
fn read(state: &mut State, core: &Core, id: i64) -> Rc<Vec<Track>> {
    let music = &core.modules.music;
    let scanned = music.scanning().done;
    if let Some(open) = &state.music.tracks
        && (open.id, open.scanned) == (id, scanned)
    {
        return Rc::clone(&open.tracks);
    }
    let tracks = Rc::new(music.playlist_tracks(id));
    let files: HashSet<_> = tracks.iter().map(|track| track.path.clone()).collect();
    music.look_for(files.iter().cloned().collect());
    state.music.tracks = Some(Open {
        id,
        scanned,
        tracks: Rc::clone(&tracks),
        files,
    });
    tracks
}

fn playlist(ui: &mut Ui<'_>, state: &mut State, (core, list): (&Core, &Playlist)) -> Out {
    let id = list.id;
    let tracks = read(state, core, id);
    let missing = core.modules.music.missing();
    let now = core.modules.music.playing();
    ui.buttons(vec![
        Button::new(core.text("music.playlists"), |state, _| show(state, None)).icon(icon::BACK),
    ])?;
    ui.space(4.0);
    player(ui, core)?;
    ui.card(|ui| {
        header(ui, state, (core, list))?;
        if tracks.is_empty() {
            return ui.paragraph(&core.text("playlists.empty"));
        }
        for (place, track) in tracks.iter().enumerate() {
            if !ui.visible(ROW) {
                ui.space(ROW + 4.0);
                continue;
            }
            let all = Rc::clone(&tracks);
            let start: Action = Rc::new(move |_, core| {
                core.modules
                    .music
                    .play_tracks(all.to_vec(), place, Some(id));
            });
            let current = now.list == Some(id)
                && now.track.as_ref().is_some_and(|now| now.path == track.path);
            let gone = missing.contains(&track.path);
            let absent = gone.then(|| core.text("playlists.missing"));
            track_row(ui, (track, absent), (current, 150.0), start)?;
            let middle = ui.y + ROW / 2.0 - BUTTON / 2.0;
            let mut x = ui.left + ui.width - 3.0 * (BUTTON + 4.0) - 2.0;
            let swap = |other: Option<&Track>, cell| {
                let pair = other.map(|other| (track.path.clone(), other.path.clone()));
                Button::new("", move |state: &mut State, core: &mut Core| {
                    if let Some((file, other)) = &pair {
                        core.modules.music.swap_in_playlist(id, file, other);
                        state.music.tracks = None;
                    }
                })
                .icon(cell)
            };
            let above = place.checked_sub(1).and_then(|above| tracks.get(above));
            let file = track.path.clone();
            for button in [
                swap(above, icon::ARROW_UP),
                swap(tracks.get(place + 1), icon::ARROW_DOWN),
                Button::new("", move |state: &mut State, core: &mut Core| {
                    core.modules.music.remove_from_playlist(id, &file);
                    state.music.tracks = None;
                })
                .icon(icon::CROSS),
            ] {
                ui.button(x, middle, &button)?;
                x += BUTTON + 4.0;
            }
            ui.space(ROW + 4.0);
        }
        Ok(())
    })?;
    library(ui, state, (core, id))
}

fn header(ui: &mut Ui<'_>, state: &mut State, (core, list): (&Core, &Playlist)) -> Out {
    let id = list.id;
    if state.music.renaming {
        return named(
            ui,
            (state, core),
            ("playlists.save", icon::CHECK),
            Rc::new(move |state, core| {
                if let Some(name) = typed(state) {
                    core.modules.music.rename_playlist(id, &name);
                    state.music.renaming = false;
                }
            }),
        );
    }
    ui.line(&list.name, (17.0, WHITE))?;
    ui.line(&count(core.config.lang, list.count), (12.5, MUTED))?;
    ui.space(6.0);
    let now = core.modules.music.playing();
    let mut buttons = Vec::new();
    if list.count > 0 {
        let (cell, name) = if now.playing && now.list == Some(id) {
            (icon::PAUSE, "playlists.pause")
        } else {
            (icon::PLAY, "playlists.play")
        };
        let play = Button::new(core.text(name), pressed(Press::List(id)));
        buttons.push(play.icon(cell).strong());
    }
    let name = list.name.clone();
    buttons.push(
        Button::new(core.text("playlists.rename"), move |state, _| {
            state.music.renaming = true;
            state.write(Field::PlaylistName, &name);
            state.focus = Some(Field::PlaylistName);
        })
        .icon(icon::PENCIL),
    );
    let delete = ui.confirm_label(DELETE, &core.text("common.delete"));
    buttons.push(
        Button::danger(DELETE, delete, move |state, core| {
            core.modules.music.delete_playlist(id);
            show(state, None);
        })
        .icon(icon::TRASH),
    );
    ui.buttons(buttons)?;
    if state.armed == Some(DELETE) {
        ui.paragraph(&core.text("playlists.keep_files"))?;
    }
    ui.space(4.0);
    Ok(())
}

const DELETE: &str = "playlist";

/// A track with `room` left at its end for buttons.
fn track_row(
    ui: &mut Ui<'_>,
    (track, missing): (&Track, Option<String>),
    (current, room): (bool, f64),
    action: Action,
) -> Out {
    ui.row([ui.left, ui.y, ui.width, ROW], action);
    let middle = ui.y + ROW / 2.0;
    let ink = if current { WHITE } else { MUTED };
    let cell = if current { icon::PLAY } else { icon::MUSIC };
    ui.icon(cell, (ui.left + 20.0, middle), (0.85, ink));
    let room = ui.width - 40.0 - room;
    let ink = if missing.is_some() { MUTED } else { WHITE };
    ui.canvas.left(
        &track.title,
        (ui.left + 40.0, middle - 9.0, room),
        (13.0, ink),
    )?;
    let (details, ink) = match missing {
        Some(text) => (text, DANGER),
        None if track.artist.is_empty() => (mmss(track.duration_s), MUTED),
        None => (
            format!("{} · {}", track.artist, mmss(track.duration_s)),
            MUTED,
        ),
    };
    ui.canvas
        .left(&details, (ui.left + 40.0, middle + 10.0, room), (11.5, ink))
}

/// Everything found in the music folders, to add to the playlist.
fn library(ui: &mut Ui<'_>, state: &mut State, (core, id): (&Core, i64)) -> Out {
    let music = &core.modules.music;
    let scanned = music.scanning();
    let query = state.text(Field::MusicSearch).trim().to_owned();
    let key = (query, scanned.done, scanned.running);
    if state
        .music
        .library
        .as_ref()
        .is_none_or(|(old, ..)| *old != key)
    {
        let (tracks, all) = music.library(&key.0, SHOWN);
        state.music.library = Some((key.clone(), Rc::new(tracks), all));
    }
    let Some((_, tracks, all)) = &state.music.library else {
        return Ok(());
    };
    let (tracks, all) = (Rc::clone(tracks), *all);
    if all == 0 && key.0.is_empty() {
        return folders_card(ui, core);
    }
    ui.card(|ui| {
        let title = core.text("playlists.add");
        let query = key.0.clone();
        let add_all = Button::new(core.text("playlists.add_all"), move |state, core| {
            let music = &core.modules.music;
            let (found, _) = music.library(&query, usize::MAX);
            let files: Vec<_> = found.into_iter().map(|track| track.path).collect();
            music.add_to_playlist(id, &files);
            state.music.tracks = None;
        })
        .icon(icon::PLUS);
        if all > 0 {
            let width = ui.button_width(&add_all)?;
            ui.button(ui.left + ui.width - width, ui.y - 4.0, &add_all)?;
        }
        ui.heading(&title)?;
        ui.space(10.0);
        let hint = core.text("page.search");
        let nothing: Action = Rc::new(|_, _| {});
        let width = ui.width;
        ui.field(
            (Field::MusicSearch, &hint),
            (state, false),
            (width, nothing),
        )?;
        if all == 0 {
            return ui.paragraph(&core.text("playlists.no_result"));
        }
        for track in tracks.iter() {
            if !ui.visible(ROW) {
                ui.space(ROW + 4.0);
                continue;
            }
            let open = state.music.tracks.as_ref();
            let inside = open.is_some_and(|open| open.files.contains(&track.path));
            let file = track.path.clone();
            let change: Action = Rc::new(move |state, core| {
                let music = &core.modules.music;
                if inside {
                    music.remove_from_playlist(id, &file);
                } else {
                    music.add_to_playlist(id, std::slice::from_ref(&file));
                }
                state.music.tracks = None;
            });
            track_row(ui, (track, None), (false, 60.0), change)?;
            let (cell, ink) = if inside {
                (icon::CHECK, super::tools::GOOD)
            } else {
                (icon::PLUS, TEXT)
            };
            let x = ui.left + ui.width - 22.0;
            ui.icon(cell, (x, ui.y + ROW / 2.0), (0.9, ink));
            ui.space(ROW + 4.0);
        }
        if all > tracks.len() {
            let (shown, n) = (tracks.len().to_string(), all.to_string());
            ui.paragraph(&core.format("playlists.some", &[("shown", &shown), ("n", &n)]))?;
        }
        Ok(())
    })
}
