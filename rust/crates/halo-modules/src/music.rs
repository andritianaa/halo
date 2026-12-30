//! M15 — Local music player: MP3/FLAC/WAV/OGG/M4A, library, playlists, queue,
//! shuffle/repeat, tags + cover art, mini-controls in the notch, files opened from
//! Explorer (`halo.exe --play <files>`).
//!
//! Audio runs on its own thread (rodio); the UI talks to it through commands and a
//! shared state snapshot.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use halo_core::config::ModuleSettings;
use halo_core::module::{Category, Manifest, Module, ModuleContext};
use lofty::prelude::*;
use rand::seq::SliceRandom;
use rusqlite::params;

use crate::store::Db;

pub const MANIFEST: Manifest = Manifest {
    id: "music",
    cdc: "M15",
    name_key: "module.music",
    category: Category::Media,
    icon: "music",
    permissions: &[],
    opt_in: false,
    default_enabled: true,
};

pub const AUDIO_EXT: &[&str] = &["mp3", "flac", "wav", "ogg", "m4a"];

pub fn is_audio(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| AUDIO_EXT.contains(&e.to_lowercase().as_str()))
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Track {
    pub path: PathBuf,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_s: f64,
}

/// A file without tags goes by its name.
fn file_title(path: &Path) -> String {
    path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

impl Track {
    /// Read tags (falls back to the file name).
    pub fn read(path: &Path) -> Track {
        let mut t = Track { path: path.to_path_buf(), title: file_title(path), ..Default::default() };
        if let Ok(f) = lofty::read_from_path(path) {
            t.duration_s = f.properties().duration().as_secs_f64();
            if let Some(tag) = f.primary_tag().or_else(|| f.first_tag()) {
                if let Some(v) = tag.title().filter(|v| !v.trim().is_empty()) {
                    t.title = v.to_string();
                }
                t.artist = tag.artist().map(|v| v.to_string()).unwrap_or_default();
                t.album = tag.album().map(|v| v.to_string()).unwrap_or_default();
            }
        }
        t
    }

    pub fn cover(path: &Path) -> Option<Vec<u8>> {
        let f = lofty::read_from_path(path).ok()?;
        let tag = f.primary_tag().or_else(|| f.first_tag())?;
        tag.pictures().first().map(|p| p.data().to_vec())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Repeat {
    #[default]
    Off,
    All,
    One,
}

impl Repeat {
    pub fn next(self) -> Self {
        match self {
            Repeat::Off => Repeat::All,
            Repeat::All => Repeat::One,
            Repeat::One => Repeat::Off,
        }
    }

    /// How the choice is saved; never rename one.
    pub fn name(self) -> &'static str {
        match self {
            Repeat::Off => "off",
            Repeat::All => "all",
            Repeat::One => "one",
        }
    }

    pub fn parse(name: &str) -> Self {
        [Repeat::All, Repeat::One].into_iter().find(|r| r.name() == name).unwrap_or_default()
    }
}

/// Pure queue logic (tested): order, shuffle, repeat, next/previous.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Queue {
    pub tracks: Vec<Track>,
    /// Play order (indices into `tracks`), shuffled or identity.
    pub order: Vec<usize>,
    /// Position in `order`.
    pub pos: usize,
    pub shuffle: bool,
    pub repeat: Repeat,
}

impl Queue {
    pub fn set(&mut self, tracks: Vec<Track>, start: usize) {
        self.tracks = tracks;
        self.order = (0..self.tracks.len()).collect();
        self.pos = start.min(self.tracks.len().saturating_sub(1));
        if self.shuffle {
            self.reshuffle();
        }
    }

    /// The playlist was changed while it plays: the current track goes on.
    pub fn replace(&mut self, tracks: Vec<Track>) {
        let playing = self.current().map(|t| t.path.clone());
        let place = tracks.iter().position(|t| Some(&t.path) == playing.as_ref());
        // Without its track, the place in the list stays: "next" goes on from there.
        let start = place.unwrap_or_else(|| self.order.get(self.pos).copied().unwrap_or(0));
        self.set(tracks, start);
    }

    fn reshuffle(&mut self) {
        let cur = self.order.get(self.pos).copied();
        let mut rest: Vec<usize> = (0..self.tracks.len()).filter(|i| Some(*i) != cur).collect();
        rest.shuffle(&mut rand::rng());
        self.order = cur.into_iter().chain(rest).collect();
        self.pos = 0;
    }

    pub fn set_shuffle(&mut self, on: bool) {
        self.shuffle = on;
        if on {
            self.reshuffle();
        } else {
            let cur = self.order.get(self.pos).copied().unwrap_or(0);
            self.order = (0..self.tracks.len()).collect();
            self.pos = cur;
        }
    }

    pub fn current(&self) -> Option<&Track> {
        self.order.get(self.pos).and_then(|i| self.tracks.get(*i))
    }

    /// Advance after a track ended (`auto`) or on "next". None = stop.
    pub fn next(&mut self, auto: bool) -> Option<&Track> {
        if auto && self.repeat == Repeat::One {
            return self.current();
        }
        if self.pos + 1 < self.order.len() {
            self.pos += 1;
        } else if self.repeat == Repeat::All {
            self.pos = 0;
        } else {
            return None;
        }
        self.current()
    }

    pub fn previous(&mut self) -> Option<&Track> {
        self.pos = self.pos.saturating_sub(1);
        self.current()
    }
}

/// What plays, as the screens show it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Playing {
    /// Loaded, playing or paused. `None` once the queue has ended.
    pub track: Option<Track>,
    /// The playlist it comes from.
    pub list: Option<i64>,
    pub playing: bool,
    pub position_s: f64,
    pub shuffle: bool,
    pub repeat: Repeat,
    pub cover: Option<Arc<Vec<u8>>>,
    /// Windows gave no sound output.
    pub no_sound: bool,
}

#[derive(Default)]
struct PlayerState {
    queue: Queue,
    list: Option<i64>,
    loaded: bool,
    playing: bool,
    position_s: f64,
    cover: Option<Arc<Vec<u8>>>,
    no_sound: bool,
}

/// How far the reading of the music folders is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Scan {
    pub running: bool,
    pub done: usize,
    pub total: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Playlist {
    pub id: i64,
    pub name: String,
    pub count: usize,
}

enum Cmd {
    PlayQueue(Vec<Track>, usize, Option<i64>),
    /// The playlist has other tracks now.
    Refresh(i64, Vec<Track>),
    Toggle,
    Play,
    Pause,
    Next,
    Previous,
    Seek(f64),
    Shuffle(bool),
    Repeat(Repeat),
    Stop,
    Quit,
}

#[derive(Clone)]
pub struct MusicHandle {
    state: Arc<Mutex<PlayerState>>,
    tx: Arc<Mutex<Option<Sender<Cmd>>>>,
    db: Option<Db>,
    lists: Arc<Mutex<Arc<Vec<Playlist>>>>,
    scan: Arc<Mutex<Scan>>,
    /// Files that were not there when last looked for.
    missing: Arc<Mutex<HashSet<PathBuf>>>,
}

impl MusicHandle {
    pub fn playing(&self) -> Playing {
        let s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        Playing {
            track: s.queue.current().filter(|_| s.loaded).cloned(),
            list: s.list.filter(|_| s.loaded),
            playing: s.playing,
            position_s: s.position_s,
            shuffle: s.queue.shuffle,
            repeat: s.queue.repeat,
            cover: s.cover.clone(),
            no_sound: s.no_sound,
        }
    }

    fn send(&self, c: Cmd) {
        if let Some(tx) = self.tx.lock().ok().and_then(|t| t.clone()) {
            let _ = tx.send(c);
        }
    }

    pub fn play_tracks(&self, tracks: Vec<Track>, start: usize, list: Option<i64>) {
        if !tracks.is_empty() {
            self.send(Cmd::PlayQueue(tracks, start, list));
        }
    }

    /// From its first track, or from any one when shuffled.
    pub fn play_playlist(&self, id: i64) {
        let tracks = self.playlist_tracks(id);
        let shuffle = self.playing().shuffle;
        let start = if shuffle && !tracks.is_empty() { rand::random_range(0..tracks.len()) } else { 0 };
        self.play_tracks(tracks, start, Some(id));
    }

    pub fn play_files(&self, files: &[PathBuf]) {
        let tracks: Vec<Track> = files.iter().filter(|f| is_audio(f)).map(|f| Track::read(f)).collect();
        self.play_tracks(tracks, 0, None);
    }

    pub fn toggle(&self) {
        self.send(Cmd::Toggle)
    }
    pub fn play(&self) {
        self.send(Cmd::Play)
    }
    pub fn pause(&self) {
        self.send(Cmd::Pause)
    }
    pub fn next(&self) {
        self.send(Cmd::Next)
    }
    pub fn previous(&self) {
        self.send(Cmd::Previous)
    }
    pub fn seek(&self, s: f64) {
        self.send(Cmd::Seek(s))
    }
    pub fn set_shuffle(&self, on: bool) {
        self.send(Cmd::Shuffle(on))
    }
    pub fn set_repeat(&self, r: Repeat) {
        self.send(Cmd::Repeat(r))
    }
    pub fn stop(&self) {
        self.send(Cmd::Stop)
    }

    // ── Library & playlists (SQLite) ────────────────────────────────────────

    pub fn scanning(&self) -> Scan {
        self.scan.lock().map(|s| *s).unwrap_or_default()
    }

    /// Reads the music folders on a thread of its own. `fresh` also reads the known files again.
    pub fn scan_in_background(&self, dirs: Vec<PathBuf>, fresh: bool) {
        {
            let mut scan = self.scan.lock().unwrap_or_else(|e| e.into_inner());
            if scan.running {
                return;
            }
            *scan = Scan { running: true, ..Default::default() };
        }
        let handle = self.clone();
        let started = std::thread::Builder::new().name("halo-music-scan".into()).spawn(move || {
            handle.scan(&dirs, fresh);
            handle.report(|s| s.running = false);
        });
        if started.is_err() {
            self.report(|s| s.running = false);
        }
    }

    fn report(&self, change: impl FnOnce(&mut Scan)) {
        if let Ok(mut s) = self.scan.lock() {
            change(&mut s);
        }
    }

    /// Scan folders recursively (≤ [`MAX_FILES`]), store the tags and forget the files that are
    /// gone, unless a playlist still names them. Runs synchronously.
    pub fn scan(&self, dirs: &[PathBuf], fresh: bool) -> usize {
        let Some(db) = &self.db else { return 0 };
        let mut files = Vec::new();
        for d in dirs {
            collect(d, &mut files, 0);
        }
        files.sort();
        files.dedup();
        let known: HashSet<PathBuf> = db
            .with(|c| {
                let mut st = c.prepare("SELECT path FROM music_tracks")?;
                let r = st.query_map([], |r| r.get::<_, String>(0).map(PathBuf::from))?;
                r.collect()
            })
            .unwrap_or_default();
        let wanted: Vec<&PathBuf> = files.iter().filter(|f| fresh || !known.contains(*f)).collect();
        self.report(|s| s.total = wanted.len());
        // In small steps: the other tools use the same database meanwhile.
        for part in wanted.chunks(50) {
            let tracks: Vec<Track> = part.iter().map(|f| Track::read(f)).collect();
            let _ = in_one_go(db, |c| {
                for t in &tracks {
                    c.execute(
                        "INSERT OR REPLACE INTO music_tracks (path, title, artist, album, duration) VALUES (?1, ?2, ?3, ?4, ?5)",
                        params![t.path.to_string_lossy(), t.title, t.artist, t.album, t.duration_s],
                    )?;
                }
                Ok(())
            });
            self.report(|s| s.done += part.len());
        }
        let found: HashSet<&PathBuf> = files.iter().collect();
        // A folder that cannot be opened now, such as one on a USB stick, keeps its tracks.
        let away: Vec<&PathBuf> = dirs.iter().filter(|d| !d.is_dir()).collect();
        let gone: Vec<&PathBuf> =
            known.iter().filter(|f| !found.contains(f) && !away.iter().any(|d| f.starts_with(d))).collect();
        for part in gone.chunks(200) {
            let _ = in_one_go(db, |c| {
                for f in part {
                    c.execute(
                        "DELETE FROM music_tracks WHERE path = ?1 AND path NOT IN (SELECT path FROM music_playlist_items)",
                        [f.to_string_lossy()],
                    )?;
                }
                Ok(())
            });
        }
        files.len()
    }

    /// The tracks with these words in their title, artist or album, up to `limit`, and how many
    /// there are in all.
    pub fn library(&self, query: &str, limit: usize) -> (Vec<Track>, usize) {
        let Some(db) = &self.db else { return Default::default() };
        let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        db.with(|c| {
            let mut st = c.prepare(
                "SELECT path, title, artist, album, duration FROM music_tracks ORDER BY artist, album, path",
            )?;
            let mut rows = st.query([])?;
            let (mut tracks, mut count) = (Vec::new(), 0);
            while let Some(r) = rows.next()? {
                let t = track(r)?;
                // SQLite only knows the capitals of English.
                if !words.is_empty() {
                    let text = format!("{} {} {}", t.title, t.artist, t.album).to_lowercase();
                    if !words.iter().all(|w| text.contains(w)) {
                        continue;
                    }
                }
                count += 1;
                if tracks.len() < limit {
                    tracks.push(t);
                }
            }
            Ok((tracks, count))
        })
        .unwrap_or_default()
    }

    /// Every playlist, by name. Kept in memory: the notch asks often.
    pub fn playlists(&self) -> Arc<Vec<Playlist>> {
        self.lists.lock().map(|l| l.clone()).unwrap_or_default()
    }

    fn reload(&self) {
        let Some(db) = &self.db else { return };
        let mut lists = db
            .with(|c| {
                let mut st = c.prepare(
                    "SELECT p.id, p.name, COUNT(i.path) FROM music_playlists p
                     LEFT JOIN music_playlist_items i ON i.playlist = p.id GROUP BY p.id",
                )?;
                let r = st.query_map([], |r| {
                    Ok(Playlist { id: r.get(0)?, name: r.get(1)?, count: r.get::<_, i64>(2)? as usize })
                })?;
                r.collect::<Result<Vec<_>, _>>()
            })
            .unwrap_or_default();
        lists.sort_by_cached_key(|l| (l.name.to_lowercase(), l.id));
        if let Ok(mut l) = self.lists.lock() {
            *l = Arc::new(lists);
        }
    }

    /// After a change to a playlist: the lists on show and the queue follow.
    fn changed(&self, id: i64) {
        self.reload();
        if self.playing().list == Some(id) {
            self.send(Cmd::Refresh(id, self.playlist_tracks(id)));
        }
    }

    pub fn create_playlist(&self, name: &str) -> Option<i64> {
        let id = self
            .db
            .as_ref()?
            .with(|c| {
                c.execute("INSERT INTO music_playlists (name) VALUES (?1)", [name])?;
                Ok(c.last_insert_rowid())
            })
            .ok()?;
        self.reload();
        Some(id)
    }

    pub fn rename_playlist(&self, id: i64, name: &str) {
        if let Some(db) = &self.db {
            let _ = db.with(|c| c.execute("UPDATE music_playlists SET name = ?2 WHERE id = ?1", params![id, name]));
        }
        self.reload();
    }

    /// Forgets the playlist. The music files stay.
    pub fn delete_playlist(&self, id: i64) {
        if let Some(db) = &self.db {
            let _ = in_one_go(db, |c| {
                c.execute("DELETE FROM music_playlist_items WHERE playlist = ?1", [id])?;
                c.execute("DELETE FROM music_playlists WHERE id = ?1", [id])
            });
        }
        self.reload();
    }

    /// Adds the files at the end. A file is only once in a playlist.
    pub fn add_to_playlist(&self, id: i64, files: &[PathBuf]) {
        if let Some(db) = &self.db {
            let _ = in_one_go(db, |c| {
                for f in files {
                    c.execute(
                        "INSERT INTO music_playlist_items (playlist, pos, path)
                         SELECT ?1, (SELECT COALESCE(MAX(pos) + 1, 0) FROM music_playlist_items WHERE playlist = ?1), ?2
                         WHERE NOT EXISTS (SELECT 1 FROM music_playlist_items WHERE playlist = ?1 AND path = ?2)",
                        params![id, f.to_string_lossy()],
                    )?;
                }
                Ok(())
            });
        }
        self.changed(id);
    }

    pub fn remove_from_playlist(&self, id: i64, file: &Path) {
        if let Some(db) = &self.db {
            let _ = db.with(|c| {
                c.execute(
                    "DELETE FROM music_playlist_items WHERE playlist = ?1 AND path = ?2",
                    params![id, file.to_string_lossy()],
                )
            });
        }
        self.changed(id);
    }

    /// Swaps two tracks of a playlist.
    pub fn swap_in_playlist(&self, id: i64, a: &Path, b: &Path) {
        if let Some(db) = &self.db {
            let _ = in_one_go(db, |c| {
                let place = |f: &Path| {
                    c.query_row(
                        "SELECT pos FROM music_playlist_items WHERE playlist = ?1 AND path = ?2",
                        params![id, f.to_string_lossy()],
                        |r| r.get::<_, i64>(0),
                    )
                };
                let (pa, pb) = (place(a)?, place(b)?);
                for (f, pos) in [(a, pb), (b, pa)] {
                    c.execute(
                        "UPDATE music_playlist_items SET pos = ?3 WHERE playlist = ?1 AND path = ?2",
                        params![id, f.to_string_lossy(), pos],
                    )?;
                }
                Ok(())
            });
        }
        self.changed(id);
    }

    /// The tracks in order, those whose file is gone included.
    pub fn playlist_tracks(&self, id: i64) -> Vec<Track> {
        let Some(db) = &self.db else { return vec![] };
        db.with(|c| {
            let mut st = c.prepare(
                "SELECT i.path, t.title, t.artist, t.album, t.duration FROM music_playlist_items i
                 LEFT JOIN music_tracks t ON t.path = i.path WHERE i.playlist = ?1 ORDER BY i.pos",
            )?;
            let r = st.query_map([id], track)?;
            r.collect()
        })
        .unwrap_or_default()
    }

    /// Looks for these files on a thread of its own: a sleeping disk can take seconds to answer.
    pub fn look_for(&self, files: Vec<PathBuf>) {
        let missing = self.missing.clone();
        let _ = std::thread::Builder::new().name("halo-music-files".into()).spawn(move || {
            let gone: HashSet<PathBuf> = files.into_iter().filter(|f| !f.exists()).collect();
            if let Ok(mut m) = missing.lock() {
                *m = gone;
            }
        });
    }

    pub fn missing(&self) -> HashSet<PathBuf> {
        self.missing.lock().map(|m| m.clone()).unwrap_or_default()
    }
}

/// Most files read from the music folders.
const MAX_FILES: usize = 20_000;

fn in_one_go<R>(db: &Db, f: impl FnOnce(&rusqlite::Connection) -> rusqlite::Result<R>) -> anyhow::Result<R> {
    db.with(|c| {
        // Rolled back when dropped before the commit.
        let t = c.unchecked_transaction()?;
        let r = f(&t)?;
        t.commit()?;
        Ok(r)
    })
}

/// A row of path, title, artist, album and duration; a file never read has only its name.
fn track(r: &rusqlite::Row<'_>) -> rusqlite::Result<Track> {
    let path = PathBuf::from(r.get::<_, String>(0)?);
    let text = |i| r.get::<_, Option<String>>(i).map(Option::unwrap_or_default);
    let title = text(1)?;
    Ok(Track {
        title: if title.is_empty() { file_title(&path) } else { title },
        artist: text(2)?,
        album: text(3)?,
        duration_s: r.get::<_, Option<f64>>(4)?.unwrap_or_default(),
        path,
    })
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>, depth: u32) {
    if depth > 8 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        if out.len() >= MAX_FILES {
            return;
        }
        let p = e.path();
        if p.is_dir() {
            collect(&p, out, depth + 1);
        } else if is_audio(&p) {
            out.push(p);
        }
    }
}

/// Why a track does not start.
enum Fail {
    File,
    Device,
}

/// Where the sound goes: Windows, or nowhere in the tests.
trait Output {
    fn load(&mut self, path: &Path, at: f64) -> Result<(), Fail>;
    fn resume(&mut self);
    fn pause(&mut self);
    fn seek(&mut self, at: f64);
    fn position(&self) -> f64;
    fn ended(&self) -> bool;
    /// The headphones or the speakers were taken away.
    fn lost(&self) -> bool;
    fn close(&mut self);
}

/// The default sound output, open only while something plays.
#[derive(Default)]
struct Speakers {
    open: Option<(rodio::MixerDeviceSink, rodio::Player)>,
    lost: Arc<AtomicBool>,
}

impl Speakers {
    fn player(&mut self) -> Option<&rodio::Player> {
        if self.open.is_none() {
            self.lost.store(false, Ordering::Relaxed);
            let lost = self.lost.clone();
            let sink = rodio::DeviceSinkBuilder::from_default_device().and_then(|b| {
                b.with_error_callback(move |e: rodio::cpal::Error| {
                    use rodio::cpal::ErrorKind::{DeviceNotAvailable, HostUnavailable, StreamInvalidated};
                    if matches!(e.kind(), DeviceNotAvailable | HostUnavailable | StreamInvalidated) {
                        lost.store(true, Ordering::Relaxed);
                    }
                })
                .open_stream()
            });
            match sink {
                Ok(mut sink) => {
                    sink.log_on_drop(false);
                    let player = rodio::Player::connect_new(sink.mixer());
                    self.open = Some((sink, player));
                }
                Err(e) => log::warn!("music output: {e}"),
            }
        }
        self.open.as_ref().map(|(_, p)| p)
    }
}

impl Output for Speakers {
    fn load(&mut self, path: &Path, at: f64) -> Result<(), Fail> {
        let source = std::fs::File::open(path)
            .map_err(|e| e.to_string())
            .and_then(|f| rodio::Decoder::try_from(f).map_err(|e| e.to_string()))
            .map_err(|e| {
                log::warn!("{}: {e}", path.display());
                Fail::File
            })?;
        let player = self.player().ok_or(Fail::Device)?;
        player.clear();
        player.append(source);
        if at > 0.0 {
            let _ = player.try_seek(Duration::from_secs_f64(at));
        }
        player.play();
        Ok(())
    }

    fn resume(&mut self) {
        if let Some((_, p)) = &self.open {
            p.play();
        }
    }

    fn pause(&mut self) {
        if let Some((_, p)) = &self.open {
            p.pause();
        }
    }

    fn seek(&mut self, at: f64) {
        if let Some((_, p)) = &self.open {
            let _ = p.try_seek(Duration::from_secs_f64(at));
        }
    }

    fn position(&self) -> f64 {
        self.open.as_ref().map_or(0.0, |(_, p)| p.get_pos().as_secs_f64())
    }

    fn ended(&self) -> bool {
        self.open.as_ref().is_some_and(|(_, p)| p.empty())
    }

    fn lost(&self) -> bool {
        self.lost.load(Ordering::Relaxed)
    }

    fn close(&mut self) {
        self.open = None;
    }
}

/// A paused output is given back to Windows after this long, so that the PC can sleep.
const PATIENCE: Duration = Duration::from_secs(10);

struct Engine<O> {
    out: O,
    /// The output holds the current track.
    open: bool,
    paused: Option<Instant>,
    state: Arc<Mutex<PlayerState>>,
}

impl<O: Output> Engine<O> {
    fn new(out: O, state: Arc<Mutex<PlayerState>>) -> Self {
        Self { out, open: false, paused: None, state }
    }

    fn state(&self) -> std::sync::MutexGuard<'_, PlayerState> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Starts the current track, or the first one after it that can be played.
    fn start(&mut self, at: f64, mut back: bool) {
        let mut at = at;
        let tries = self.state().queue.tracks.len();
        for _ in 0..tries {
            let Some(path) = self.state().queue.current().map(|t| t.path.clone()) else { break };
            match self.out.load(&path, at) {
                Ok(()) => {
                    let cover = Track::cover(&path).map(Arc::new);
                    (self.open, self.paused) = (true, None);
                    let mut s = self.state();
                    (s.loaded, s.playing, s.no_sound) = (true, true, false);
                    (s.cover, s.position_s) = (cover, at);
                    return;
                }
                Err(Fail::Device) => {
                    self.stop();
                    self.state().no_sound = true;
                    return;
                }
                Err(Fail::File) => {}
            }
            at = 0.0;
            let mut s = self.state();
            // Going back over a missing file goes on to the one before it.
            back &= s.queue.pos > 0;
            let next = if back { s.queue.previous() } else { s.queue.next(false) };
            if next.is_none() {
                break;
            }
        }
        self.stop();
    }

    fn stop(&mut self) {
        self.out.close();
        (self.open, self.paused) = (false, None);
        let mut s = self.state();
        (s.loaded, s.playing, s.position_s, s.cover) = (false, false, 0.0, None);
    }

    fn pause(&mut self) {
        if self.open && self.paused.is_none() {
            self.out.pause();
            self.paused = Some(Instant::now());
            let at = self.out.position();
            let mut s = self.state();
            (s.playing, s.position_s) = (false, at);
        }
    }

    fn resume(&mut self) {
        let (loaded, at) = {
            let s = self.state();
            (s.loaded, s.position_s)
        };
        if !self.open && loaded {
            self.start(at, false);
        } else if self.paused.take().is_some() {
            self.out.resume();
            self.state().playing = true;
        }
    }

    fn handle(&mut self, cmd: Cmd) {
        match cmd {
            Cmd::PlayQueue(tracks, start, list) => {
                {
                    let mut s = self.state();
                    s.queue.set(tracks, start);
                    s.list = list;
                }
                self.start(0.0, false);
            }
            Cmd::Refresh(id, tracks) => {
                let mut s = self.state();
                if s.list == Some(id) {
                    s.queue.replace(tracks);
                }
            }
            Cmd::Toggle if self.open && self.paused.is_none() => self.pause(),
            Cmd::Toggle | Cmd::Play => self.resume(),
            Cmd::Pause => self.pause(),
            Cmd::Next => self.skip(false),
            Cmd::Previous if !self.state().loaded => {}
            Cmd::Previous if self.state().position_s > 3.0 => self.seek(0.0),
            Cmd::Previous => {
                self.state().queue.previous();
                self.start(0.0, true);
            }
            Cmd::Seek(at) => self.seek(at.max(0.0)),
            Cmd::Shuffle(on) => self.state().queue.set_shuffle(on),
            Cmd::Repeat(repeat) => self.state().queue.repeat = repeat,
            Cmd::Stop | Cmd::Quit => self.stop(),
        }
    }

    fn skip(&mut self, auto: bool) {
        if !self.state().loaded {
            return;
        }
        let more = self.state().queue.next(auto).is_some();
        if more {
            self.start(0.0, false);
        } else {
            self.stop();
        }
    }

    fn seek(&mut self, at: f64) {
        self.out.seek(at);
        let mut s = self.state();
        if s.loaded {
            s.position_s = at;
        }
    }

    /// Follows what plays. Returns `false` when there is nothing to follow until the next command.
    fn tick(&mut self) -> bool {
        if !self.open {
            return false;
        }
        if self.out.lost() {
            // As other players do when the headphones are unplugged.
            self.pause();
            self.out.close();
            self.open = false;
        } else if self.paused.is_some_and(|since| since.elapsed() >= PATIENCE) {
            self.out.close();
            self.open = false;
        } else if self.paused.is_none() {
            if self.out.ended() {
                self.skip(true);
            } else {
                let at = self.out.position();
                self.state().position_s = at;
            }
        }
        self.open
    }
}

fn audio_thread(rx: Receiver<Cmd>, state: Arc<Mutex<PlayerState>>) {
    let mut engine = Engine::new(Speakers::default(), state);
    loop {
        let cmd = if engine.tick() {
            match rx.recv_timeout(Duration::from_millis(200)) {
                Err(RecvTimeoutError::Timeout) => continue,
                other => other.ok(),
            }
        } else {
            rx.recv().ok()
        };
        match cmd {
            Some(Cmd::Quit) | None => return engine.stop(),
            Some(cmd) => engine.handle(cmd),
        }
    }
}

pub struct Music {
    handle: MusicHandle,
    join: Option<std::thread::JoinHandle<()>>,
}

impl Music {
    pub fn new(db: &Db, settings: &ModuleSettings) -> Self {
        let ok = db
            .with(|c| {
                c.execute_batch(
                    "CREATE TABLE IF NOT EXISTS music_tracks (path TEXT PRIMARY KEY, title TEXT, artist TEXT, album TEXT, duration REAL);
                     CREATE TABLE IF NOT EXISTS music_playlists (id INTEGER PRIMARY KEY, name TEXT NOT NULL);
                     CREATE TABLE IF NOT EXISTS music_playlist_items (playlist INTEGER NOT NULL, pos INTEGER NOT NULL, path TEXT NOT NULL);
                     CREATE INDEX IF NOT EXISTS music_playlist_paths ON music_playlist_items (path, playlist);",
                )
            })
            .map_err(|e| log::error!("music db: {e:#}"))
            .is_ok();
        let queue = Queue {
            shuffle: settings.music_shuffle,
            repeat: Repeat::parse(&settings.music_repeat),
            ..Default::default()
        };
        let handle = MusicHandle {
            state: Arc::new(Mutex::new(PlayerState { queue, ..Default::default() })),
            tx: Arc::default(),
            db: ok.then(|| db.clone()),
            lists: Arc::default(),
            scan: Arc::default(),
            missing: Arc::default(),
        };
        handle.reload();
        Self { handle, join: None }
    }

    pub fn handle(&self) -> MusicHandle {
        self.handle.clone()
    }
}

impl Module for Music {
    fn manifest(&self) -> &Manifest {
        &MANIFEST
    }

    fn start(&mut self, _: &ModuleContext) -> anyhow::Result<()> {
        let (tx, rx) = channel();
        *self.handle.tx.lock().unwrap() = Some(tx);
        let state = self.handle.state.clone();
        self.join = Some(std::thread::Builder::new().name("halo-music".into()).spawn(move || audio_thread(rx, state))?);
        Ok(())
    }

    fn stop(&mut self) {
        self.handle.send(Cmd::Quit);
        *self.handle.tx.lock().unwrap() = None;
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

/// Explorer "Lire avec Halo" for audio files (HKCU, current user only).
pub fn register_explorer_verb(exe: &Path) -> bool {
    AUDIO_EXT.iter().all(|ext| {
        let key = format!("Software\\Classes\\SystemFileAssociations\\.{ext}\\shell\\HaloPlay");
        halo_platform::registry::set_string(&key, "", "Lire avec Halo")
            && halo_platform::registry::set_string(&key, "Icon", &format!("\"{}\"", exe.display()))
            && halo_platform::registry::set_string(&format!("{key}\\command"), "", &format!("\"{}\" --play \"%1\"", exe.display()))
    })
}

pub fn unregister_explorer_verb() {
    for ext in AUDIO_EXT {
        halo_platform::registry::delete_tree(&format!("Software\\Classes\\SystemFileAssociations\\.{ext}\\shell\\HaloPlay"));
    }
}

pub fn explorer_verb_registered() -> bool {
    halo_platform::registry::get_string("Software\\Classes\\SystemFileAssociations\\.mp3\\shell\\HaloPlay\\command", "").is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tr(n: &str) -> Track {
        Track { path: PathBuf::from(format!("{n}.mp3")), title: n.into(), ..Default::default() }
    }

    #[test]
    fn queue_order_repeat_shuffle() {
        let mut q = Queue::default();
        q.set(vec![tr("a"), tr("b"), tr("c")], 1);
        assert_eq!(q.current().unwrap().title, "b");
        assert_eq!(q.next(true).unwrap().title, "c");
        assert!(q.next(true).is_none(), "repeat off ends");
        q.repeat = Repeat::All;
        assert_eq!(q.next(true).unwrap().title, "a");
        q.repeat = Repeat::One;
        assert_eq!(q.next(true).unwrap().title, "a");
        assert_eq!(q.next(false).unwrap().title, "b", "manual next ignores repeat-one");
        assert_eq!(q.previous().unwrap().title, "a");
        q.set_shuffle(true);
        assert_eq!(q.current().unwrap().title, "a", "shuffle keeps current first");
        let mut seen: Vec<usize> = q.order.clone();
        seen.sort();
        assert_eq!(seen, vec![0, 1, 2]);
        q.set_shuffle(false);
        assert_eq!(q.current().unwrap().title, "a");
    }

    #[test]
    fn decodes_and_tags_a_generated_wav() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("tone.wav");
        // 0.5 s of silence, 8 kHz mono 16-bit.
        let data = vec![0u8; 8000];
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&8000u32.to_le_bytes());
        wav.extend_from_slice(&16000u32.to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&(data.len() as u32).to_le_bytes());
        wav.extend_from_slice(&data);
        std::fs::write(&p, wav).unwrap();
        let t = Track::read(&p);
        assert_eq!(t.title, "tone");
        assert!((t.duration_s - 0.5).abs() < 0.05, "{}", t.duration_s);
        assert!(rodio::Decoder::try_from(std::fs::File::open(&p).unwrap()).is_ok());
    }

    fn open(tracks: &[Track]) -> MusicHandle {
        let db = Db::memory();
        let h = Music::new(&db, &ModuleSettings::default()).handle();
        db.with(|c| {
            for t in tracks {
                c.execute(
                    "INSERT INTO music_tracks VALUES (?1, ?2, ?3, '', 1)",
                    params![t.path.to_string_lossy(), t.title, t.artist],
                )?;
            }
            Ok(())
        })
        .unwrap();
        h
    }

    #[test]
    fn playlists_are_edited_without_touching_the_files() {
        let h = open(&[tr("Été"), tr("b"), tr("c")]);
        assert_eq!(h.library("été", 10).1, 1, "capitals of every language");
        let (some, all) = h.library("", 2);
        assert_eq!((some.len(), all), (2, 3));
        let id = h.create_playlist("Zen").unwrap();
        let other = h.create_playlist("alpha").unwrap();
        let files: Vec<PathBuf> = ["Été", "b", "c", "b"].iter().map(|n| tr(n).path).collect();
        h.add_to_playlist(id, &files);
        let titles = || h.playlist_tracks(id).into_iter().map(|t| t.title).collect::<Vec<_>>();
        assert_eq!(titles(), ["Été", "b", "c"], "a file is only once in a playlist");
        h.swap_in_playlist(id, &files[0], &files[1]);
        assert_eq!(titles(), ["b", "Été", "c"]);
        h.remove_from_playlist(id, &files[0]);
        assert_eq!(titles(), ["b", "c"]);
        h.add_to_playlist(id, &[PathBuf::from("unread.mp3")]);
        assert_eq!(titles(), ["b", "c", "unread"]);
        h.rename_playlist(id, "Calm");
        let lists: Vec<_> = h.playlists().iter().map(|l| (l.name.clone(), l.count)).collect();
        assert_eq!(lists, [("alpha".into(), 0), ("Calm".into(), 3)]);
        h.delete_playlist(id);
        assert_eq!(h.playlists().iter().map(|l| l.id).collect::<Vec<_>>(), [other]);
        assert_eq!(h.library("", 10).1, 3, "the library keeps the tracks");
    }

    #[test]
    fn scanning_forgets_only_what_is_really_gone() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("a.mp3"), dir.path().join("b.mp3"));
        for f in [&a, &b] {
            std::fs::write(f, "not music").unwrap();
        }
        let dirs = [dir.path().to_path_buf()];
        let h = open(&[]);
        assert_eq!(h.scan(&dirs, false), 2);
        assert_eq!(h.scan(&dirs, false), 2);
        let id = h.create_playlist("x").unwrap();
        h.add_to_playlist(id, std::slice::from_ref(&a));
        std::fs::remove_file(&a).unwrap();
        std::fs::remove_file(&b).unwrap();
        h.scan(&dirs, false);
        assert_eq!(h.library("", 10).0.len(), 1, "a playlist still names it");
        std::fs::write(&b, "").unwrap();
        h.scan(&dirs, false);
        drop(dir);
        h.scan(&dirs, false);
        assert_eq!(h.library("", 10).0.len(), 2, "the folder is away, not empty");
        h.scan(&[], false);
        assert_eq!(h.library("", 10).0.len(), 1, "the folder is no longer wanted");
    }

    /// Plays without a sound; files called "gone" do not open.
    #[derive(Default)]
    struct Silent {
        loaded: Vec<(PathBuf, f64)>,
        position: f64,
        ended: bool,
        lost: bool,
        no_device: bool,
    }

    impl Output for Silent {
        fn load(&mut self, path: &Path, at: f64) -> Result<(), Fail> {
            if path.to_string_lossy().contains("gone") {
                return Err(Fail::File);
            }
            if self.no_device {
                return Err(Fail::Device);
            }
            self.loaded.push((path.to_path_buf(), at));
            (self.position, self.ended, self.lost) = (at, false, false);
            Ok(())
        }
        fn resume(&mut self) {}
        fn pause(&mut self) {}
        fn seek(&mut self, at: f64) {
            self.position = at;
        }
        fn position(&self) -> f64 {
            self.position
        }
        fn ended(&self) -> bool {
            self.ended
        }
        fn lost(&self) -> bool {
            self.lost
        }
        fn close(&mut self) {}
    }

    fn engine() -> Engine<Silent> {
        Engine::new(Silent::default(), Arc::default())
    }

    fn shown(e: &Engine<Silent>) -> (String, bool) {
        let s = e.state();
        (s.queue.current().filter(|_| s.loaded).map(|t| t.title.clone()).unwrap_or_default(), s.playing)
    }

    #[test]
    fn missing_files_are_skipped_both_ways_and_never_loop() {
        let mut e = engine();
        assert!(!e.tick(), "nothing plays by itself");
        e.handle(Cmd::PlayQueue(vec![tr("gone1"), tr("a"), tr("gone2"), tr("b")], 0, Some(1)));
        assert_eq!(shown(&e), ("a".into(), true));
        e.out.ended = true;
        e.tick();
        assert_eq!(shown(&e), ("b".into(), true));
        e.handle(Cmd::Previous);
        assert_eq!(shown(&e), ("a".into(), true));
        e.handle(Cmd::Previous);
        assert_eq!(shown(&e), ("a".into(), true), "nothing to play before it");
        e.handle(Cmd::Repeat(Repeat::All));
        e.handle(Cmd::PlayQueue(vec![tr("gone1"), tr("gone2")], 0, None));
        assert_eq!(shown(&e), (String::new(), false));
        e.out.no_device = true;
        e.handle(Cmd::PlayQueue(vec![tr("a"), tr("b")], 0, None));
        assert!(e.state().no_sound && !e.state().playing);
        assert_eq!(e.state().queue.pos, 0, "tracks are not to blame");
    }

    #[test]
    fn a_lost_output_pauses_and_the_track_goes_on_from_there() {
        let mut e = engine();
        e.handle(Cmd::PlayQueue(vec![tr("a"), tr("b")], 0, Some(7)));
        e.out.position = 42.0;
        assert!(e.tick());
        e.out.lost = true;
        assert!(!e.tick());
        assert_eq!(shown(&e), ("a".into(), false));
        e.handle(Cmd::Toggle);
        assert_eq!(e.out.loaded.last(), Some(&(tr("a").path, 42.0)));
        e.handle(Cmd::Refresh(7, vec![tr("c"), tr("a")]));
        assert_eq!(shown(&e), ("a".into(), true));
        e.handle(Cmd::Next);
        assert_eq!(shown(&e), (String::new(), false), "a is now the last one");
    }
}
