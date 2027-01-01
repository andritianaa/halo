//! Owns every Halo module on one background thread. The notch only sends commands and
//! reads a snapshot, so a slow module can never stall an animation.
use super::{
    ai::Ai,
    keys::{self, Keys},
    now_playing::NowPlaying,
    overlays::{MopWords, Outcome, Overlays, Purpose, Words},
    playlists::{self, Music},
    tools::{Frame, Input, Section, Tools},
};
use crate::Result;
use crossbeam_channel::{Receiver, Sender, TryRecvError, unbounded};
use halo_core::overlay::Rect;
use halo_core::{
    bus::Bus,
    config::Config,
    i18n::{self, Lang},
    module::{ModuleState, Registry},
};
use halo_modules::focus::Phase;
use parking_lot::Mutex;
use std::{
    os::windows::io::AsRawHandle,
    path::PathBuf,
    ptr::null_mut,
    sync::Arc,
    thread::JoinHandle,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    System::Threading::GetThreadId,
    UI::WindowsAndMessaging::{
        DispatchMessageW, MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx, PM_REMOVE,
        PeekMessageW, PostMessageW, PostThreadMessageW, QS_ALLINPUT, SW_HIDE, SW_SHOW,
        ShowWindowAsync, TranslateMessage, WM_APP, WM_CLOSE, WM_HOTKEY,
    },
};

const TICK: Duration = Duration::from_millis(250);
/// How soon a mouse shake or an accent key shows on screen.
const POLL: Duration = Duration::from_millis(50);
/// Pointer-following overlays move at about sixty frames per second.
const FRAME: Duration = Duration::from_millis(15);
const WAKE: u32 = WM_APP;
/// Tells the settings window that a page has a new picture.
pub const PAGE_DRAWN: u32 = WM_APP + 26;
/// Asks the notch to open Settings on a page: its place in `tools::SECTIONS`.
pub const OPEN_PAGE: u32 = WM_APP + 27;
/// Posted to the notch window when a recording starts, goes on for one more second, or ends.
pub const RECORDING: u32 = WM_APP + 31;
/// Tells the notch that the AI setup changed.
pub const AI_CHANGED: u32 = WM_APP + 61;
/// How long Windows needs to take the settings window off the screen before a capture.
const HIDE: Duration = Duration::from_millis(250);
const REMINDERS: Duration = Duration::from_secs(2);
/// How often to look for a list of models that is a day old.
const OLD_LISTS: Duration = Duration::from_secs(60 * 60);
const DISTRACTION_COOLDOWN: Duration = Duration::from_secs(90);
/// The notch already shows media and notifications, and follows its own start-up setting.
const REPLACED_BY_NOTCH: [&str; 3] = ["media", "notifications", "autostart"];
pub const MAX_TASKS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    ToggleFocus,
    ResetFocus,
    CompleteTask(i64),
    Screenshot,
    ToggleVideo,
    ToggleAudio,
    PickColor,
    Spotlight,
    Notes,
    /// Opens Settings on one of Halo's pages, the given one or the last one shown.
    Tools(Option<Section>),
    FullScreenshot,
    FullVideo,
    /// Starts the whole app again with administrator rights.
    Elevate,
    Music(playlists::Press),
    /// The search follows a change of the AI setup.
    AiChanged,
    /// Locks the keyboard and the mouse, to clean them.
    Mop,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskLine {
    pub id: i64,
    pub text: String,
}

/// Everything the page draws. Comparing two of them tells the notch whether to repaint.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub ready: bool,
    pub lang: Lang,
    pub cpu: f64,
    pub ram: f64,
    pub ram_text: String,
    pub wifi: Option<String>,
    pub battery: Option<(u8, bool)>,
    pub focus_break: bool,
    pub focus_running: bool,
    pub focus_seconds: u64,
    pub focus_progress: f64,
    pub sessions: u32,
    pub minutes: u32,
    pub tasks: Vec<TaskLine>,
    pub pending: usize,
    pub video: Option<u64>,
    pub audio: Option<u64>,
    pub music: Music,
    /// Sound volume in percent, 0 when muted.
    pub volume: Option<u8>,
    /// Only read while the closed notch shows it.
    pub reminder: Option<Reminder>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reminder {
    /// Unix seconds.
    pub due: i64,
    pub text: String,
}

enum Message {
    Command(Command),
    Page(Input),
    Language(Lang),
    Notch(bool),
    Say(String),
    /// The search is on or off in the notch's settings.
    Search(bool),
    /// The closed notch shows the next reminder, or stops showing it.
    Reminder(bool),
    /// The shortcut chosen for the clipboard in 1.0.0.
    Clipboard(String),
    /// A shortcut is chosen in the list of icons of Settings.
    Key(keys::RowInput),
    Quit,
}

/// Settings' side of the pages: what the user does goes out, pictures come back.
#[derive(Clone)]
pub struct Pages {
    messages: Sender<Message>,
    thread: u32,
    frame: Arc<Mutex<Option<Frame>>>,
}

impl Pages {
    pub fn send(&self, input: Input) {
        self.post(Message::Page(input));
    }

    pub fn key(&self, input: keys::RowInput) {
        self.post(Message::Key(input));
    }

    /// The latest picture, once.
    pub fn frame(&self) -> Option<Frame> {
        self.frame.lock().take()
    }

    fn post(&self, message: Message) {
        // Once the thread has stopped there is nothing left to tell it.
        if self.messages.send(message).is_ok() {
            // SAFETY: The thread waits for window messages, so one tells it to look at its
            // own. A failed post only delays it until the next tick.
            unsafe { PostThreadMessageW(self.thread, WAKE, 0, 0) };
        }
    }
}

pub struct Runtime {
    pages: Pages,
    shared: Arc<Mutex<Snapshot>>,
    thread: Option<JoinHandle<()>>,
}

impl Runtime {
    /// `owner` is the notch window, asked to close when the app restarts elevated.
    pub fn start(owner: isize) -> Result<Self> {
        let (messages, inbox) = unbounded();
        let frame = Arc::new(Mutex::new(None));
        let drawn = Arc::clone(&frame);
        let shared = Arc::new(Mutex::new(Snapshot::default()));
        let publish = Arc::clone(&shared);
        let thread = std::thread::Builder::new()
            .name("halo".into())
            .spawn(move || Engine::load((publish, drawn), owner).run(&inbox))?;
        // SAFETY: The join handle keeps the thread's handle valid.
        let id = unsafe { GetThreadId(thread.as_raw_handle()) };
        Ok(Self {
            pages: Pages {
                messages,
                thread: id,
                frame,
            },
            shared,
            thread: Some(thread),
        })
    }

    pub fn send(&self, command: Command) {
        self.pages.post(Message::Command(command));
    }

    /// Halo's own texts follow the language of the notch.
    pub fn speak(&self, lang: Lang) {
        self.pages.post(Message::Language(lang));
    }

    /// Without the notch, Halo says itself that a recording has started.
    pub fn show_notch(&self, shown: bool) {
        self.pages.post(Message::Notch(shown));
    }

    /// Shows a short message on the screen.
    pub fn say(&self, text: String) {
        self.pages.post(Message::Say(text));
    }

    /// While the search is off, its shortcut is left to other apps.
    pub fn search(&self, on: bool) {
        self.pages.post(Message::Search(on));
    }

    pub fn watch_reminder(&self, on: bool) {
        self.pages.post(Message::Reminder(on));
    }

    pub fn adopt_clipboard_key(&self, text: String) {
        self.pages.post(Message::Clipboard(text));
    }

    pub fn pages(&self) -> Pages {
        self.pages.clone()
    }

    pub fn snapshot(&self) -> Snapshot {
        self.shared.lock().clone()
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        // The loop finalizes recordings before it ends.
        self.pages.post(Message::Quit);
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            crate::media::report(format_args!("Halo runtime stopped unexpectedly"));
        }
    }
}

/// Halo's settings and modules, as the engine and its pages use them.
pub struct Core {
    pub config: Config,
    config_path: PathBuf,
    registry: Registry,
    pub modules: halo_modules::Handles,
    pub capture: halo_capture::Handles,
    pub secure: halo_secure::Handles,
    pub keys: Keys,
    pub ai: Ai,
}

impl Core {
    pub fn open() -> Self {
        let config_path = Config::default_path();
        let mut config = Config::load_or_default(&config_path);
        if !config_path.exists() {
            config.lang = Lang::from_locale(&halo_platform::user_locale());
        }
        let mut registry = Registry::new(Bus::new());
        let modules = halo_modules::register_all(&mut registry, &config);
        let capture = halo_capture::register(&mut registry, &config);
        let secure = halo_secure::register(&mut registry, &config);
        halo_capture::set_microphone(Some(config.settings.mic_device.clone()));
        let mut core = Self {
            config,
            config_path,
            registry,
            modules,
            capture,
            secure,
            keys: Keys::default(),
            ai: Ai::load(),
        };
        core.apply();
        core.sync_focus_lengths();
        core
    }

    #[cfg(test)]
    pub fn enable(&mut self, modules: &[&str]) {
        for id in modules {
            self.config.modules.insert((*id).into(), true);
        }
        self.apply();
    }

    #[cfg(test)]
    pub fn tick(&mut self) {
        self.registry.tick();
    }

    #[cfg(test)]
    pub fn close(&mut self) {
        self.registry.shutdown();
    }

    pub fn text(&self, key: &str) -> String {
        i18n::t(self.config.lang, key).to_string()
    }

    pub fn format(&self, key: &str, values: &[(&str, &str)]) -> String {
        i18n::tf(self.config.lang, key, values)
    }

    pub fn running(&self, module: &str) -> bool {
        self.registry.state(module) == Some(ModuleState::Running)
    }

    /// Changes the settings, applies them to the modules and saves them.
    pub fn update(&mut self, change: impl FnOnce(&mut Config)) {
        change(&mut self.config);
        self.apply();
        if let Err(error) = self.config.save(&self.config_path) {
            crate::media::report(format_args!("Saving Halo settings: {error:#}"));
        }
    }

    /// Where screenshots, recordings and converted images are saved.
    pub fn folders(&self) -> halo_capture::Folders {
        halo_capture::Folders::new(self.config.lang)
    }

    fn apply(&mut self) {
        // Applied to a copy: the user's saved choices stay untouched.
        let mut active = self.config.clone();
        for id in REPLACED_BY_NOTCH {
            active.modules.insert(id.into(), false);
        }
        self.registry.apply(&active);
        self.capture.set_folders(&self.folders());
    }

    pub fn toggle_focus(&self) {
        self.modules
            .focus
            .with(|focus| focus.toggle(Instant::now()));
    }

    /// New lengths apply at once, unless a session is under way.
    pub fn sync_focus_lengths(&self) {
        let settings = &self.config.settings;
        let minutes = |value: u32| Duration::from_secs(u64::from(value.max(1)) * 60);
        self.modules.focus.with(|focus| {
            focus.focus_len = minutes(settings.focus_minutes);
            focus.break_len = minutes(settings.break_minutes);
            if focus.phase() == Phase::Idle {
                focus.reset();
            }
        });
    }
}

struct Engine {
    core: Core,
    owner: isize,
    notch: bool,
    shared: Arc<Mutex<Snapshot>>,
    frame: Arc<Mutex<Option<Frame>>>,
    overlays: Overlays,
    tools: Option<Tools>,
    hidden: Option<Instant>,
    section: Section,
    distraction: Option<(String, Instant)>,
    playing: NowPlaying,
    cover: playlists::Cover,
    reminder: Option<Reminder>,
    watch_reminder: bool,
}

impl Engine {
    fn load(
        (shared, frame): (Arc<Mutex<Snapshot>>, Arc<Mutex<Option<Frame>>>),
        owner: isize,
    ) -> Self {
        Self {
            core: Core::open(),
            owner,
            notch: true,
            shared,
            frame,
            overlays: Overlays::default(),
            tools: None,
            hidden: None,
            section: Section::Productivity,
            distraction: None,
            playing: NowPlaying::default(),
            cover: playlists::Cover::default(),
            reminder: None,
            watch_reminder: false,
        }
    }

    fn run(mut self, inbox: &Receiver<Message>) {
        if !self.core.config_path.exists()
            && let Err(error) = self.core.config.save(&self.core.config_path)
        {
            crate::media::report(format_args!("Saving Halo settings: {error:#}"));
        }
        self.core.keys.start(self.owner, &self.core.config);
        let mut reminders = Instant::now();
        let mut lists: Option<Instant> = None;
        let mut slow: Option<Instant> = None;
        while self.receive(inbox) {
            if slow.is_none_or(|last| last.elapsed() >= TICK) {
                slow = Some(Instant::now());
                self.core.registry.tick();
                self.advance_focus();
                if reminders.elapsed() >= REMINDERS {
                    reminders = Instant::now();
                    self.remind();
                    self.read_reminder();
                    self.watch_distractions();
                }
                self.playing.follow(&self.core.modules.music);
                if lists.is_none_or(|last| last.elapsed() >= OLD_LISTS) {
                    lists = Some(Instant::now());
                    self.core.ai.refresh_old();
                }
                self.publish();
            }
            self.float();
            keys::follow_row(&mut self.core, halo_platform::proc::foreground_window());
            self.run_tools();
            self.wait();
        }
        self.core.keys.stop();
        self.core.registry.shutdown();
    }

    /// Handles everything that is waiting. Returns `false` once the notch is closing.
    fn receive(&mut self, inbox: &Receiver<Message>) -> bool {
        loop {
            match inbox.try_recv() {
                Ok(Message::Command(command)) => {
                    self.handle(command);
                    self.publish();
                }
                Ok(Message::Page(input)) => self.page(input),
                Ok(Message::Language(lang)) => self.speak(lang),
                Ok(Message::Notch(shown)) => self.notch = shown,
                Ok(Message::Say(text)) => self.say(text),
                Ok(Message::Key(input)) => keys::row(&mut self.core, input),
                Ok(Message::Search(on)) => self.core.keys.search(on, &self.core.config),
                Ok(Message::Reminder(on)) => {
                    self.watch_reminder = on;
                    self.read_reminder();
                    self.publish();
                }
                Ok(Message::Clipboard(text)) => {
                    keys::adopt(&mut self.core, &text);
                    self.core.keys.register(&self.core.config);
                }
                Err(TryRecvError::Empty) => return true,
                Ok(Message::Quit) | Err(TryRecvError::Disconnected) => return false,
            }
        }
    }

    fn speak(&mut self, lang: Lang) {
        if self.core.config.lang == lang {
            return;
        }
        self.core.update(|config| config.lang = lang);
        if let Some(tools) = &mut self.tools {
            tools.refresh();
        }
        self.publish();
    }

    fn page(&mut self, input: Input) {
        if let Input::Open(section, _) = &input {
            if self.section != *section {
                self.core.keys.leave();
            }
            self.section = *section;
            if *section == Section::Shortcuts {
                // Another app may have closed and left its keys free.
                self.core.keys.register(&self.core.config);
            } else if *section == Section::Ai {
                self.core.ai.refresh_old();
            }
            // A picture nobody took belongs to a window that is gone.
            *self.frame.lock() = None;
        }
        if matches!(input, Input::Press(_)) {
            self.core.keys.recording = None;
        } else if matches!(input, Input::Close) {
            self.core.keys.leave();
        }
        if self.tools.is_none() {
            match Tools::new() {
                Ok(tools) => self.tools = Some(tools),
                Err(error) => return self.say(error.to_string()),
            }
        }
        if let Some(tools) = &mut self.tools
            && let Err(error) = tools.handle(input, &mut self.core)
        {
            crate::media::report(format_args!("Halo page: {error}"));
        }
    }

    fn float(&mut self) {
        if let Some(file) = self.overlays.clicked() {
            super::sections::reveal(&file);
        }
        let settings = &self.core.config.settings;
        let look = (
            f64::from(settings.spotlight_radius),
            f64::from(settings.spotlight_dim) / 100.0,
        );
        let chooser = self.core.modules.accent.get();
        let outcome = self
            .overlays
            .choose(&chooser)
            .and_then(|()| self.overlays.tick(&self.core.modules.spotlight, look));
        match outcome {
            Ok(Some(Outcome::Picked(color))) => {
                let text = color.format(self.core.modules.picker.get().format);
                self.core.modules.picker.update(|store| store.push(color));
                if halo_modules::clipboard::copy_text(&text) {
                    self.say(text);
                }
            }
            Ok(Some(Outcome::Selected(Purpose::Screenshot, area))) => {
                match self.core.capture.screenshot.capture_region(area) {
                    Ok(path) => self.say_saved("capture.saved", path.as_deref()),
                    Err(error) => self.say(format!("{error:#}")),
                }
            }
            Ok(Some(Outcome::Selected(Purpose::Video, area))) => {
                // The recording should show the desktop, not the window that started it.
                self.close_tools();
                self.start_video(area);
            }
            Ok(None) => {}
            Err(error) => crate::media::report(format_args!("Halo overlay: {error}")),
        }
    }

    fn wait(&mut self) {
        let tools = self.hidden.is_none() && self.tools.as_ref().is_some_and(Tools::moving);
        let pause = if tools || self.overlays.active() || self.core.keys.recording.is_some() {
            FRAME
        } else {
            POLL
        };
        let pause = u32::try_from(pause.as_millis()).unwrap_or(u32::MAX);
        let mut message = Default::default();
        // SAFETY: Waits on this thread's own queue and writes into a live message.
        unsafe {
            MsgWaitForMultipleObjectsEx(
                0,
                std::ptr::null(),
                pause,
                QS_ALLINPUT,
                MWMO_INPUTAVAILABLE,
            );
        }
        // SAFETY: As above; dispatching runs the procedures of this thread's windows.
        while unsafe { PeekMessageW(&raw mut message, null_mut(), 0, 0, PM_REMOVE) } != 0 {
            if message.message == WM_HOTKEY {
                if let Some(command) = self.core.keys.pressed(message.wParam) {
                    self.handle(command);
                }
                continue;
            }
            // SAFETY: `message` was just filled by PeekMessageW.
            unsafe {
                TranslateMessage(&raw const message);
                DispatchMessageW(&raw const message);
            }
        }
    }

    /// The settings window belongs to the notch's thread, which opens it on the page.
    fn open_tools(&self, section: Option<Section>) {
        let place = section.unwrap_or(self.section) as usize;
        // SAFETY: Posting to a window that is gone only fails.
        unsafe { PostMessageW(self.owner as *mut _, OPEN_PAGE, place, 0) };
    }

    fn window(&self) -> Option<isize> {
        self.tools.as_ref().and_then(Tools::window)
    }

    /// Takes Settings off the screen until the picker or the selection is over. It stays when
    /// it shows one of the notch's own pages: the capture was not started from it.
    fn hide_tools(&mut self) {
        if let Some(window) = self.window() {
            // SAFETY: Queued to the thread that owns the window; fails if it is gone.
            unsafe { ShowWindowAsync(window as *mut _, SW_HIDE) };
            self.hidden = Some(Instant::now());
        }
    }

    /// Closes Settings before a recording, without showing how it leaves.
    fn close_tools(&mut self) {
        if let Some(window) = self.window() {
            self.hide_tools();
            // SAFETY: As in `hide_tools`.
            unsafe { PostMessageW(window as *mut _, WM_CLOSE, 0, 0) };
            self.hidden = None;
        }
    }

    fn run_tools(&mut self) {
        if let Some(since) = self.hidden {
            if self.overlays.choosing() || since.elapsed() < HIDE {
                return;
            }
            self.hidden = None;
            if let Some(window) = self.window() {
                // SAFETY: As in `hide_tools`.
                unsafe { ShowWindowAsync(window as *mut _, SW_SHOW) };
            }
        }
        let Some(tools) = &mut self.tools else {
            return;
        };
        let front = tools.window() == Some(halo_platform::proc::foreground_window());
        if !self.core.keys.in_row() && keys::follow(&mut self.core, front) {
            tools.refresh();
        }
        let drawn = tools.tick(&mut self.core);
        let requests = std::mem::take(&mut tools.state.requests);
        let messages = std::mem::take(&mut tools.state.messages);
        match (drawn, tools.window()) {
            (Ok(Some(frame)), Some(window)) => {
                // One message is enough for every picture drawn before Settings takes one.
                if self.frame.lock().replace(frame).is_none() {
                    // SAFETY: As in `hide_tools`.
                    unsafe { PostMessageW(window as *mut _, PAGE_DRAWN, 0, 0) };
                }
            }
            (Err(error), _) => crate::media::report(format_args!("Halo page: {error}")),
            _ => {}
        }
        for message in messages {
            self.say(message);
        }
        for request in requests {
            self.handle(request);
        }
    }

    fn say(&mut self, text: String) {
        let recording = self.core.capture.video.state().recording;
        if let Err(error) = self.overlays.say(&text, recording) {
            crate::media::report(format_args!("Halo message \"{text}\": {error}"));
        }
    }

    /// Says that a file is saved, and in which folder.
    fn say_saved(&mut self, key: &str, path: Option<&std::path::Path>) {
        let text = self.core.text(key);
        let Some((path, folder)) = path.and_then(|path| Some((path, path.parent()?))) else {
            return self.say(text);
        };
        let text = format!("{text} · {}", super::sections::place(folder));
        let open = self.core.text("capture.open_folder");
        let recording = self.core.capture.video.state().recording;
        let said = self
            .overlays
            .say_saved((&text, &open), path.to_path_buf(), recording);
        if let Err(error) = said {
            crate::media::report(format_args!("Halo message \"{text}\": {error}"));
        }
    }

    fn handle(&mut self, command: Command) {
        let now = Instant::now();
        match command {
            Command::ToggleFocus => self.core.modules.focus.with(|focus| focus.toggle(now)),
            Command::ResetFocus => self.core.modules.focus.with(|focus| focus.reset()),
            Command::CompleteTask(id) => {
                if let Some(tasks) = &self.core.modules.tasks {
                    tasks.toggle(id);
                }
            }
            Command::Screenshot => self.select(Purpose::Screenshot),
            Command::FullScreenshot => {
                self.hide_tools();
                std::thread::sleep(HIDE);
                match self.core.capture.screenshot.capture_screen(None) {
                    Ok(path) => self.say_saved("capture.saved", path.as_deref()),
                    Err(error) => self.say(format!("{error:#}")),
                }
            }
            Command::FullVideo => {
                self.close_tools();
                let (x, y) = halo_platform::cursor_pos().unwrap_or_default();
                let screens = halo_capture::screenshot::monitor_bounds();
                let screen = screens.iter().find(|screen| screen.contains(x, y));
                if let Some(area) = screen.or(screens.first()) {
                    self.start_video(*area);
                }
            }
            Command::Tools(section) => self.open_tools(section),
            Command::Music(press) => playlists::press(&mut self.core, press),
            Command::AiChanged => {
                // SAFETY: Posting to a window that is gone only fails.
                unsafe { PostMessageW(self.owner as *mut _, AI_CHANGED, 0, 0) };
            }
            Command::Elevate => {
                if halo_platform::relaunch_elevated("--restart") {
                    // The new process waits for this one to release the profile.
                    // SAFETY: Posting to a window that is gone only fails.
                    unsafe { PostMessageW(self.owner as *mut _, WM_CLOSE, 0, 0) };
                }
            }
            Command::PickColor => {
                self.hide_tools();
                let format = self.core.modules.picker.get().format;
                if let Err(error) = self.overlays.start_picker(format) {
                    self.say(error.to_string());
                }
            }
            Command::Spotlight => {
                if let Some(point) = halo_platform::cursor_pos() {
                    self.core.modules.spotlight.trigger(point);
                }
            }
            Command::Mop => {
                let words = MopWords {
                    title: self.core.text("mop.title"),
                    hint: self.core.text("mop.hint"),
                    keys: ["mop.ctrl", "mop.shift", "mop.esc"].map(|key| self.core.text(key)),
                };
                match self.overlays.start_mop(words) {
                    Ok(true) => {}
                    Ok(false) => self.say(self.core.text("mop.refused")),
                    Err(error) => self.say(error.to_string()),
                }
            }
            Command::ToggleVideo => self.toggle_video(),
            Command::ToggleAudio => self.toggle_audio(),
            Command::Notes => {
                if let Err(error) = super::notes::open() {
                    self.say(error.to_string());
                }
            }
        }
    }

    fn select(&mut self, purpose: Purpose) {
        self.hide_tools();
        // One recording at a time: while it runs, only pictures can be taken.
        let recording = self.core.capture.video.state().recording;
        let words = Words {
            hint: self.core.text("capture.region_hint"),
            choices: (!recording).then(|| {
                [
                    "capture.kind.image",
                    "capture.kind.video",
                    "capture.fullscreen",
                ]
                .map(|key| self.core.text(key))
            }),
        };
        if let Err(error) = self.overlays.start_region(purpose, words) {
            self.say(error.to_string());
        }
    }

    fn toggle_video(&mut self) {
        if !self.core.capture.video.state().recording {
            return self.select(Purpose::Video);
        }
        match self.core.capture.video.stop() {
            Ok(path) => self.say_saved("capture.video_saved", Some(&path)),
            Err(error) => self.say(format!("{error:#}")),
        }
    }

    fn start_video(&mut self, area: Rect) {
        let settings = &self.core.config.settings;
        let audio = halo_capture::AudioOpts {
            mic: settings.capture_mic,
            system: settings.capture_system,
        };
        let effects = halo_capture::Effects {
            cursor: settings.capture_cursor,
            clicks: halo_capture::ClickStyle::parse(&settings.capture_clicks),
        };
        let started = self
            .core
            .capture
            .video
            .start(area, settings.capture_fps, audio, effects);
        match started {
            Err(error) => self.say(format!("{error:#}")),
            Ok(_) => {
                self.say(self.core.text("capture.video_started"));
                self.publish();
            }
        }
    }

    fn toggle_audio(&mut self) {
        let audio = self.core.capture.audio.clone();
        let settings = &self.core.config.settings;
        let result = if audio.state().recording {
            audio
                .stop()
                .map(|path| self.say_saved("capture.audio_saved", Some(&path)))
        } else {
            let source = halo_capture::Source {
                mic: settings.audio_mic,
                system: settings.audio_system,
            };
            let format = if settings.audio_format == "flac" {
                halo_capture::Format::Flac
            } else {
                halo_capture::Format::Wav
            };
            audio.start(source, format).map(|_| ())
        };
        if let Err(error) = result {
            self.say(format!("{error:#}"));
        }
    }

    fn advance_focus(&mut self) {
        let Some(ended) = self
            .core
            .modules
            .focus
            .with(|focus| focus.tick(Instant::now()))
        else {
            return;
        };
        if ended == Phase::Focus {
            if let Some(tasks) = &self.core.modules.tasks {
                tasks.log_focus(self.core.config.settings.focus_minutes);
            }
            self.say(self.core.text("prod.break"));
        } else {
            self.say(self.core.text("prod.focus"));
        }
    }

    fn remind(&mut self) {
        let due = self
            .core
            .modules
            .tasks
            .as_ref()
            .map(|tasks| tasks.take_due_reminders(halo_modules::store::now()))
            .unwrap_or_default();
        for task in due {
            self.say(task.text);
        }
    }

    fn read_reminder(&mut self) {
        let tasks = self.core.modules.tasks.as_ref();
        self.reminder = tasks
            .filter(|_| self.watch_reminder)
            .and_then(|tasks| tasks.next_reminder(halo_modules::store::now()))
            .and_then(|task| {
                Some(Reminder {
                    due: task.due?,
                    text: task.text,
                })
            });
    }

    fn watch_distractions(&mut self) {
        let focusing = self
            .core
            .modules
            .focus
            .with(|focus| focus.phase() == Phase::Focus && focus.running());
        if !focusing {
            return;
        }
        let window = halo_platform::proc::foreground_window();
        let Some(app) = halo_platform::proc::process_exe(halo_platform::proc::window_pid(window))
        else {
            return;
        };
        let apps = &self.core.config.settings.distraction_apps;
        let warned = self
            .distraction
            .as_ref()
            .is_some_and(|(last, at)| *last == app && at.elapsed() < DISTRACTION_COOLDOWN);
        if warned || !apps.iter().any(|listed| listed.eq_ignore_ascii_case(&app)) {
            return;
        }
        let name = app.trim_end_matches(".exe").to_owned();
        self.distraction = Some((app, Instant::now()));
        self.say(i18n::tf(
            self.core.config.lang,
            "toast.distraction",
            &[("app", &name)],
        ));
    }

    fn publish(&mut self) {
        let system = self.core.modules.system.get();
        let now = Instant::now();
        let day = halo_modules::activity::day_start(0);
        let (tasks, stats) = self.core.modules.tasks.as_ref().map_or_else(
            || (Vec::new(), (0, 0)),
            |tasks| {
                let open = tasks.today(day, day + 86_400);
                (open, tasks.focus_stats(day))
            },
        );
        let open: Vec<_> = tasks.into_iter().filter(|task| !task.done).collect();
        let focus = self.core.modules.focus.with(|focus| {
            (
                focus.phase() == Phase::Break,
                focus.running(),
                focus.remaining(now).as_secs_f64().ceil() as u64,
                f64::from(focus.progress(now)),
            )
        });
        let (video, audio) = (
            self.core.capture.video.state(),
            self.core.capture.audio.state(),
        );
        let bytes = halo_modules::system::format_bytes;
        let next = Snapshot {
            ready: true,
            lang: self.core.config.lang,
            cpu: f64::from(system.cpu).round(),
            ram: f64::from(system.ram_percent()).round(),
            ram_text: format!("{} / {}", bytes(system.ram_used), bytes(system.ram_total)),
            wifi: system
                .wifi
                .filter(|wifi| wifi.connected)
                .map(|wifi| wifi.ssid),
            battery: system
                .battery
                .percent
                .filter(|_| system.battery.present)
                .map(|percent| (percent, system.battery.charging)),
            focus_break: focus.0,
            focus_running: focus.1,
            focus_seconds: focus.2,
            focus_progress: focus.3,
            sessions: stats.0,
            minutes: stats.1,
            pending: open.len(),
            tasks: open
                .into_iter()
                .take(MAX_TASKS)
                .map(|task| TaskLine {
                    id: task.id,
                    text: task.text,
                })
                .collect(),
            video: video.recording.then_some(video.elapsed.as_secs()),
            audio: audio.recording.then_some(audio.elapsed.as_secs()),
            music: Music::read(&self.core.modules.music, &mut self.cover),
            volume: system.volume.map(|volume| {
                if volume.muted {
                    0
                } else {
                    (volume.level.clamp(0.0, 1.0) * 100.0).round() as u8
                }
            }),
            reminder: self.reminder.clone(),
        };
        let recorded = (next.video, next.audio);
        let last = std::mem::replace(&mut *self.shared.lock(), next);
        if (last.video, last.audio) != recorded {
            // SAFETY: Posting to a window that is gone only fails.
            unsafe { PostMessageW(self.owner as *mut _, RECORDING, 0, 0) };
        }
    }
}
