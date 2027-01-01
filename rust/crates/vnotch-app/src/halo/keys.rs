//! Halo's keyboard shortcuts: which there are, how one is chosen by pressing its keys, and what
//! else already answers to them.
use super::{
    runtime::{Command, Core},
    shortcuts::TOOLS,
};
use crate::navigation::Tab;
use halo_core::config::Config;
use halo_platform::hooks::{self, HookThread};
use parking_lot::Mutex;
use std::{
    ptr::null_mut,
    sync::{
        LazyLock,
        mpsc::{Receiver, channel},
    },
    time::{Duration, Instant},
};
use vnotch_core::platform::{NotchView, is_os_reserved_hotkey, parse_hotkey_modifiers_utf8};
use windows_sys::Win32::UI::{
    Input::KeyboardAndMouse::{
        GetKeyboardLayout, MAPVK_VK_TO_CHAR, MAPVK_VK_TO_VSC, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
        MOD_SHIFT, MOD_WIN, MapVirtualKeyW, RegisterHotKey, ToUnicodeEx, UnregisterHotKey, VK_BACK,
        VK_CONTROL, VK_DELETE, VK_ESCAPE, VK_F1, VK_F4, VK_F24, VK_LWIN, VK_MENU, VK_RWIN,
        VK_SHIFT, VK_SPACE, VK_TAB,
    },
    WindowsAndMessaging::{PostMessageW, WM_APP},
};

/// Tells the notch window to run a `Notch` command, or that the shortcuts have changed.
pub const MESSAGE: u32 = WM_APP + 29;
/// How long a shortcut can stay open without a key.
const PATIENCE: Duration = Duration::from_secs(20);

/// What the notch window does itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Notch {
    Changed,
    Search,
    Clipboard,
    Invisible,
    Playlists,
    Media,
    Timer,
    Mixer,
    Camera,
    AiUsage,
    Halo,
    StopMusic,
}

impl Notch {
    pub fn from_message(value: usize) -> Option<Self> {
        [
            Self::Changed,
            Self::Search,
            Self::Clipboard,
            Self::Invisible,
            Self::Playlists,
            Self::Media,
            Self::Timer,
            Self::Mixer,
            Self::Camera,
            Self::AiUsage,
            Self::Halo,
            Self::StopMusic,
        ]
        .into_iter()
        .find(|&item| item as usize == value)
    }

    /// The page of the notch it opens.
    pub fn page(self) -> Option<NotchView> {
        Some(match self {
            Self::Clipboard => NotchView::Secondary,
            Self::Playlists => NotchView::Playlists,
            Self::Media => NotchView::Media,
            Self::Timer => NotchView::Timer,
            Self::Mixer => NotchView::AudioMixer,
            Self::Camera => NotchView::Camera,
            Self::AiUsage => NotchView::AiUsage,
            Self::Halo => NotchView::Halo,
            Self::Changed | Self::Search | Self::Invisible | Self::StopMusic => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Run {
    Halo(Command),
    Notch(Notch),
}

#[derive(Clone, Copy, Debug)]
pub struct Key {
    /// How the choice is saved; never rename one.
    pub id: &'static str,
    pub name: &'static str,
    pub run: Run,
    default: &'static str,
}

const fn key(id: &'static str, name: &'static str, run: Run, default: &'static str) -> Key {
    Key {
        id,
        name,
        run,
        default,
    }
}

const fn tool(place: usize, default: &'static str) -> Key {
    let tool = TOOLS[place];
    key(tool.key, tool.name, Run::Halo(tool.command), default)
}

/// How many of `KEYS`, from the first, belong to the notch and the search.
pub const NOTCH_KEYS: usize = 12;
pub const SEARCH: usize = 0;
pub const CLIPBOARD: usize = 1;
const INVISIBLE: usize = 2;

/// The page `Notch` opens, by a digit: the letters are for the tools.
const fn page(id: &'static str, name: &'static str, what: Notch, default: &'static str) -> Key {
    key(id, name, Run::Notch(what), default)
}

/// Everything has a shortcut at first. Those with Shift and a letter or a digit were added in
/// 1.0.4: other apps seldom use them, and `FIRST` moves those the user's keyboard types with.
pub const KEYS: [Key; 31] = [
    key(
        "Search",
        "keys.search",
        Run::Notch(Notch::Search),
        "Alt+Space",
    ),
    key(
        "NotchClipboard",
        "keys.clipboard",
        Run::Notch(Notch::Clipboard),
        "Ctrl+Alt+V",
    ),
    key(
        "Invisible",
        "keys.invisible",
        Run::Notch(Notch::Invisible),
        "Ctrl+Alt+Shift+I",
    ),
    key(
        "Settings",
        "keys.settings",
        Run::Halo(Command::Tools(None)),
        "Ctrl+Alt+H",
    ),
    page("Media", "keys.media", Notch::Media, "Ctrl+Alt+Shift+D1"),
    page("Timer", "keys.timer", Notch::Timer, "Ctrl+Alt+Shift+D2"),
    page(
        "AudioMixer",
        "keys.mixer",
        Notch::Mixer,
        "Ctrl+Alt+Shift+D3",
    ),
    page("Camera", "keys.camera", Notch::Camera, "Ctrl+Alt+Shift+D4"),
    page(
        "AiUsage",
        "keys.ai_usage",
        Notch::AiUsage,
        "Ctrl+Alt+Shift+D5",
    ),
    page("HaloPage", "keys.halo", Notch::Halo, "Ctrl+Alt+Shift+D6"),
    page(
        "Playlists",
        "keys.playlists",
        Notch::Playlists,
        "Ctrl+Alt+Shift+D7",
    ),
    key(
        "StopMusic",
        "keys.stop_music",
        Run::Notch(Notch::StopMusic),
        "Ctrl+Alt+Shift+X",
    ),
    tool(0, "Ctrl+Alt+Shift+N"),
    tool(1, "Ctrl+Alt+S"),
    tool(2, "Ctrl+Alt+Shift+S"),
    tool(3, "Ctrl+Alt+R"),
    tool(4, "Ctrl+Alt+Shift+R"),
    tool(5, "Ctrl+Alt+Shift+A"),
    tool(6, "Ctrl+Alt+C"),
    tool(7, "Ctrl+Alt+Shift+M"),
    key(
        "Focus",
        "keys.focus",
        Run::Halo(Command::ToggleFocus),
        "Ctrl+Alt+Shift+F",
    ),
    tool(8, "Ctrl+Alt+Shift+B"),
    tool(9, "Ctrl+Alt+Shift+P"),
    tool(10, "Ctrl+Alt+Shift+G"),
    tool(11, "Ctrl+Alt+Shift+T"),
    tool(12, "Ctrl+Alt+Shift+D"),
    tool(13, "Ctrl+Alt+Shift+L"),
    tool(14, "Ctrl+Alt+Shift+U"),
    tool(15, "Ctrl+Alt+Shift+W"),
    tool(16, "Ctrl+Alt+Shift+E"),
    key(
        "Mop",
        "keys.mop",
        Run::Halo(Command::Mop),
        "Ctrl+Alt+Shift+K",
    ),
];

/// The first shortcuts on this keyboard. AltGr is Ctrl+Alt to Windows: where AltGr+Shift types a
/// character with the key of a shortcut nobody chose, Win is added so that typing still works.
static FIRST: LazyLock<[Option<Chord>; KEYS.len()]> = LazyLock::new(|| {
    KEYS.map(|key| {
        let chord = Chord::parse(key.default)?;
        let added = chord.modifiers == MOD_CONTROL | MOD_ALT | MOD_SHIFT && key.id != "Invisible";
        Some(if added {
            spare(chord, typed(chord))
        } else {
            chord
        })
    })
});

fn spare(chord: Chord, typed: Option<char>) -> Chord {
    let win = if typed.is_some() { MOD_WIN } else { 0 };
    Chord {
        modifiers: chord.modifiers | win,
        ..chord
    }
}

/// A key and what is held with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chord {
    modifiers: u32,
    key: u32,
}

const MODIFIERS: [(u32, &str); 4] = [
    (MOD_WIN, "Win"),
    (MOD_CONTROL, "Ctrl"),
    (MOD_ALT, "Alt"),
    (MOD_SHIFT, "Shift"),
];

fn held_names(modifiers: u32) -> impl Iterator<Item = &'static str> {
    MODIFIERS
        .into_iter()
        .filter(move |(flag, _)| modifiers & flag != 0)
        .map(|(_, name)| name)
}

/// What is held so far, as the button shows it while the keys are pressed.
pub fn held_label(modifiers: u32) -> String {
    held_names(modifiers).fold(String::new(), |label, name| label + name + " + ")
}

impl Chord {
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        if !text.contains('+') {
            let key = virtual_key(text).filter(|&key| function_key(key))?;
            return Some(Self { modifiers: 0, key });
        }
        let parsed = parse_hotkey_modifiers_utf8(text);
        if !parsed.valid {
            // Shift alone goes with a function key only, which the parser does not know.
            let key = virtual_key(text.strip_prefix("Shift+")?).filter(|&key| function_key(key))?;
            return Some(Self {
                modifiers: MOD_SHIFT,
                key,
            });
        }
        let token = &text[parsed.key_start..parsed.key_start + parsed.key_len];
        Some(Self {
            modifiers: parsed.modifiers,
            key: virtual_key(token)?,
        })
    }

    /// As it is saved. `None` for a key that has no name here.
    fn stored(self) -> Option<String> {
        let key = key_name(self.key)?;
        Some(held_names(self.modifiers).fold(String::new(), |text, name| text + name + "+") + &key)
    }

    /// As it is shown. `space` is the name of that key in the user's language.
    pub fn label(self, space: &str) -> String {
        held_label(self.modifiers) + &key_label(self.key, space)
    }
}

fn function_key(key: u32) -> bool {
    (u32::from(VK_F1)..=u32::from(VK_F24)).contains(&key)
}

/// The keys with a name of their own, as `virtual_key` reads them.
const NAMED: [&str; 45] = [
    "Space",
    "Enter",
    "Tab",
    "Back",
    "Pause",
    "PageUp",
    "PageDown",
    "End",
    "Home",
    "Left",
    "Up",
    "Right",
    "Down",
    "PrintScreen",
    "Insert",
    "Delete",
    "Apps",
    "Multiply",
    "Add",
    "Subtract",
    "Decimal",
    "Divide",
    "BrowserBack",
    "BrowserForward",
    "VolumeMute",
    "VolumeDown",
    "VolumeUp",
    "MediaNextTrack",
    "MediaPreviousTrack",
    "MediaStop",
    "MediaPlayPause",
    "LaunchMail",
    "LaunchApplication2",
    "OemSemicolon",
    "OemPlus",
    "OemComma",
    "OemMinus",
    "OemPeriod",
    "OemQuestion",
    "OemTilde",
    "OemOpenBrackets",
    "OemPipe",
    "OemCloseBrackets",
    "OemQuotes",
    "Oem8",
];

fn key_name(key: u32) -> Option<String> {
    Some(match (u8::try_from(key).ok()?, key) {
        (letter @ b'A'..=b'Z', _) => char::from(letter).to_string(),
        (digit @ b'0'..=b'9', _) => format!("D{}", char::from(digit)),
        (0x60..=0x69, _) => format!("NumPad{}", key - 0x60),
        (_, key) if function_key(key) => format!("F{}", key - u32::from(VK_F1) + 1),
        (0xe2, _) => "Oem102".into(),
        _ => (*NAMED.iter().find(|name| virtual_key(name) == Some(key))?).to_owned(),
    })
}

fn key_label(key: u32, space: &str) -> String {
    match key {
        _ if key == u32::from(VK_SPACE) => space.to_owned(),
        0x25 => "\u{2190}".into(),
        0x26 => "\u{2191}".into(),
        0x27 => "\u{2192}".into(),
        0x28 => "\u{2193}".into(),
        0x30..=0x39 => (key - 0x30).to_string(),
        0x60..=0x69 => format!("Num {}", key - 0x60),
        0xba..=0xe2 => {
            // What is printed on the key depends on the keyboard.
            // SAFETY: Only reads the keyboard layout of this thread.
            let typed = unsafe { MapVirtualKeyW(key, MAPVK_VK_TO_CHAR) } & 0x7fff_ffff;
            char::from_u32(typed)
                .filter(|letter| *letter > ' ')
                .map_or_else(
                    || key_name(key).unwrap_or_default(),
                    |letter| letter.to_uppercase().collect(),
                )
        }
        _ => key_name(key).unwrap_or_default(),
    }
}

/// Why a shortcut cannot be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// It would answer while the user types.
    NoModifier,
    Windows,
    /// Windows has already given it to another app.
    Taken,
    /// The key has no name to save it under.
    Unknown,
}

impl Refusal {
    pub fn text(self) -> &'static str {
        match self {
            Self::NoModifier => "keys.no_modifier",
            Self::Windows => "keys.windows",
            Self::Taken => "keys.taken",
            Self::Unknown => "keys.unknown",
        }
    }
}

pub fn refusal(chord: Chord) -> Option<Refusal> {
    let Chord { modifiers, key } = chord;
    if modifiers & !MOD_SHIFT == 0 && !function_key(key) {
        return Some(Refusal::NoModifier);
    }
    let (tab, escape) = (u32::from(VK_TAB), u32::from(VK_ESCAPE));
    let without_shift = modifiers & !MOD_SHIFT;
    let windows = is_os_reserved_hotkey(modifiers, key)
        || (matches!(without_shift, MOD_ALT | MOD_CONTROL) && key == escape)
        || (without_shift & MOD_ALT != 0 && key == tab)
        || (modifiers == MOD_ALT && key == u32::from(VK_F4))
        || (without_shift == MOD_CONTROL | MOD_ALT && key == u32::from(VK_DELETE))
        || (modifiers == MOD_WIN && key == u32::from(b'L'));
    if windows {
        return Some(Refusal::Windows);
    }
    chord.stored().is_none().then_some(Refusal::Unknown)
}

/// What a shortcut takes away elsewhere, though it works.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overlap {
    /// AltGr types this character with the same keys.
    Types(char),
    Notes,
    /// Most apps use such keys: Ctrl+C, F5...
    Common,
}

/// The letters and digits Halo notes uses with Ctrl+Alt, in `notes/src/editor/keymap.rs`,
/// `board/keys.rs` and `app.rs`.
const NOTES: &str = "0123456789ABCHMNSTVW";

pub fn overlap(chord: Chord) -> Option<Overlap> {
    let Chord { modifiers, key } = chord;
    if modifiers & (MOD_CONTROL | MOD_ALT | MOD_WIN) == MOD_CONTROL | MOD_ALT {
        if let Some(letter) = typed(chord) {
            return Some(Overlap::Types(letter));
        }
        let letter = char::from_u32(key).unwrap_or_default();
        if modifiers & MOD_SHIFT == 0 && NOTES.contains(letter) {
            return Some(Overlap::Notes);
        }
    }
    matches!(modifiers & !MOD_SHIFT, 0 | MOD_CONTROL).then_some(Overlap::Common)
}

/// The character AltGr gives with this key on the user's keyboard: Windows reads it as Ctrl+Alt.
fn typed(chord: Chord) -> Option<char> {
    let mut held = [0_u8; 256];
    held[usize::from(VK_CONTROL)] = 0x80;
    held[usize::from(VK_MENU)] = 0x80;
    if chord.modifiers & MOD_SHIFT != 0 {
        held[usize::from(VK_SHIFT)] = 0x80;
    }
    let mut text = [0_u16; 8];
    // SAFETY: The buffers live through the call, and flag 4 leaves the keyboard's own state alone.
    let count = unsafe {
        ToUnicodeEx(
            chord.key,
            MapVirtualKeyW(chord.key, MAPVK_VK_TO_VSC),
            held.as_ptr(),
            text.as_mut_ptr(),
            8,
            4,
            GetKeyboardLayout(0),
        )
    };
    // A negative count is an accent waiting for its letter.
    let letter = char::from_u32(u32::from(text[0]))?;
    (count != 0 && letter > ' ' && !letter.is_control()).then_some(letter)
}

/// What the keys pressed so far amount to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Held(u32),
    Chord(Chord),
    Clear,
    Cancel,
}

#[derive(Default)]
struct Recorder {
    held: u32,
}

impl Recorder {
    fn press(&mut self, key: u32, down: bool) -> Option<Step> {
        let flag = match key {
            0x10 | 0xa0 | 0xa1 => MOD_SHIFT,
            0x11 | 0xa2 | 0xa3 => MOD_CONTROL,
            0x12 | 0xa4 | 0xa5 => MOD_ALT,
            _ if key == u32::from(VK_LWIN) || key == u32::from(VK_RWIN) => MOD_WIN,
            _ if !down => return None,
            _ => {
                let alone = |name: u16| self.held == 0 && key == u32::from(name);
                return Some(if alone(VK_ESCAPE) {
                    Step::Cancel
                } else if alone(VK_BACK) || alone(VK_DELETE) {
                    Step::Clear
                } else {
                    Step::Chord(Chord {
                        modifiers: self.held,
                        key,
                    })
                });
            }
        };
        let before = self.held;
        if down {
            self.held |= flag;
        } else {
            self.held &= !flag;
        }
        (self.held != before).then_some(Step::Held(self.held))
    }
}

/// A shortcut being chosen.
pub struct Recording {
    pub place: usize,
    pub held: u32,
    steps: Receiver<Step>,
    since: Instant,
    /// Keeps the keys from every app, Halo's own shortcuts included, until one is chosen.
    _hook: Option<HookThread>,
}

/// What came of the last choice, shown under its shortcut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Refused(Refusal, Chord),
    /// Another of Halo's shortcuts has it. The user says which one keeps it.
    Used(usize, Chord),
}

#[derive(Default)]
pub struct Keys {
    /// The notch window. Without one, as in the tests, nothing is asked of Windows.
    owner: Option<isize>,
    search_off: bool,
    active: Vec<(usize, Chord)>,
    /// Those Windows has given to another app.
    pub taken: Vec<usize>,
    pub recording: Option<Recording>,
    pub answer: Option<(usize, Answer)>,
    /// The Settings window, while the choice is made in its list of icons.
    row: Option<isize>,
}

/// What the user does with a shortcut in the list of icons of Settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowInput {
    /// Listens to the keys for what an icon opens; the window is that of Settings.
    Record(Run, isize),
    /// The keys go to this shortcut and leave the other one.
    Take,
    Leave,
}

/// How far the choice of a shortcut is, in the list of icons.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asking {
    pub run: Run,
    /// On the button, instead of the shortcut.
    pub label: Option<String>,
    pub note: Option<String>,
    /// The button takes the keys from the other shortcut.
    pub take: bool,
}

/// Stands for the space bar in `Status`: the notch speaks more languages than Halo's pages.
const SPACE: &str = "{space}";

/// What the notch's own pages say about the shortcuts. Nothing until they are registered.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    pub search: Option<String>,
    /// Another app has the keys of the search, which then needs the keyboard hook.
    pub search_taken: bool,
    pub invisible: Option<String>,
    /// What each registered shortcut opens, and its keys.
    pub active: Vec<(Run, String)>,
    /// Everything that can have a shortcut, with the keys chosen, even when they do not work.
    pub chosen: Vec<(Run, Option<String>)>,
    pub asking: Option<Asking>,
}

static STATUS: Mutex<Status> = Mutex::new(Status {
    search: None,
    search_taken: false,
    invisible: None,
    active: Vec::new(),
    chosen: Vec::new(),
    asking: None,
});

/// `text`, one of the shortcuts of `Status`, in the language of the notch.
pub fn localized(text: &str, locale: &vnotch_core::i18n::LocaleService) -> String {
    text.replace(SPACE, &locale.get("settings.spaceKey"))
}

/// What the shortcut of an icon of the notch runs.
pub fn run_of(tab: Tab) -> Option<Run> {
    match tab {
        Tab::Page(page) => KEYS
            .iter()
            .map(|key| key.run)
            .find(|run| matches!(run, Run::Notch(what) if what.page() == Some(page))),
        Tab::Tool(tool) => Some(Run::Halo(TOOLS.get(tool)?.command)),
    }
}

/// The keys that open an icon of the notch, if it has some that work.
pub fn of_tab(tab: Tab, status: &Status) -> Option<&str> {
    let run = run_of(tab)?;
    let found = status.active.iter().find(|(what, _)| *what == run)?;
    Some(&found.1)
}

/// Every shortcut as it is at first, for pictures of the settings.
#[cfg(test)]
pub fn first() -> Status {
    let config = Config::default();
    let chosen = chosen(&config);
    Status {
        active: chosen
            .iter()
            .filter_map(|(run, keys)| Some((*run, keys.clone()?)))
            .collect(),
        chosen,
        ..Status::default()
    }
}

fn chosen(config: &Config) -> Vec<(Run, Option<String>)> {
    (0..KEYS.len())
        .map(|place| {
            let keys = chord(config, place).map(|chord| chord.label(SPACE));
            (KEYS[place].run, keys)
        })
        .collect()
}

pub fn status() -> Status {
    STATUS.lock().clone()
}

/// The keyboard hook of the search answers to Alt+Space only.
pub fn search_needs_hook() -> bool {
    STATUS.lock().search_taken
}

pub fn chord(config: &Config, place: usize) -> Option<Chord> {
    let keys = &config.hotkeys.keys;
    let read = |text: &str| Chord::parse(text).filter(|&chord| refusal(chord).is_none());
    match keys.get(KEYS[place].id) {
        Some(text) => read(text),
        // Keys the user gave to something else stay there.
        None => FIRST[place].filter(|&first| {
            !KEYS
                .iter()
                .filter_map(|key| keys.get(key.id))
                .any(|text| read(text) == Some(first))
        }),
    }
}

/// The other shortcut of Halo with the same keys.
pub fn user(config: &Config, place: usize, wanted: Chord) -> Option<usize> {
    (0..KEYS.len()).find(|&other| other != place && chord(config, other) == Some(wanted))
}

fn id(place: usize) -> i32 {
    i32::try_from(place + 1).unwrap_or_default()
}

impl Keys {
    pub fn start(&mut self, owner: isize, config: &Config) {
        self.owner = Some(owner);
        self.register(config);
    }

    pub fn search(&mut self, on: bool, config: &Config) {
        if self.search_off == on {
            self.search_off = !on;
            self.register(config);
        }
    }

    /// Asks Windows for the shortcuts as they are chosen now.
    pub fn register(&mut self, config: &Config) {
        let wanted: Vec<_> = (0..KEYS.len())
            .filter(|&place| place != SEARCH || !self.search_off)
            .filter_map(|place| chord(config, place).map(|chord| (place, chord)))
            .collect();
        let Some(owner) = self.owner else {
            return;
        };
        self.active.retain(|item| {
            let kept = wanted.contains(item);
            if !kept {
                // SAFETY: Releases what this thread registered below.
                unsafe { UnregisterHotKey(null_mut(), id(item.0)) };
            }
            kept
        });
        self.taken.clear();
        for item in wanted {
            if self.active.contains(&item) {
                continue;
            }
            let (place, Chord { modifiers, key }) = item;
            // SAFETY: Registers for this thread, whose loop receives WM_HOTKEY.
            let given =
                unsafe { RegisterHotKey(null_mut(), id(place), modifiers | MOD_NOREPEAT, key) };
            if given == 0 {
                self.taken.push(place);
            } else {
                self.active.push(item);
            }
        }
        let shown = |place: usize| {
            chord(config, place).map_or_else(|| "–".to_owned(), |chord| chord.label(SPACE))
        };
        let next = Status {
            search: Some(shown(SEARCH)),
            search_taken: self.taken.contains(&SEARCH)
                && chord(config, SEARCH) == Chord::parse(KEYS[SEARCH].default),
            invisible: (!self.taken.contains(&INVISIBLE)).then(|| shown(INVISIBLE)),
            active: (0..KEYS.len())
                .filter_map(|place| {
                    let (_, chord) = self.active.iter().find(|item| item.0 == place)?;
                    Some((KEYS[place].run, chord.label(SPACE)))
                })
                .collect(),
            chosen: chosen(config),
            asking: STATUS.lock().asking.clone(),
        };
        Self::publish(owner, next);
    }

    fn publish(owner: isize, next: Status) {
        let changed = std::mem::replace(&mut *STATUS.lock(), next.clone()) != next;
        if changed {
            Self::post(owner, Notch::Changed);
        }
    }

    /// Whether a shortcut is being chosen in the list of icons.
    pub fn in_row(&self) -> bool {
        self.row.is_some()
    }

    pub fn stop(&mut self) {
        self.recording = None;
        for (place, _) in self.active.drain(..) {
            // SAFETY: Releases what this thread registered.
            unsafe { UnregisterHotKey(null_mut(), id(place)) };
        }
    }

    fn post(owner: isize, what: Notch) {
        // SAFETY: Posting to a window that is gone only fails.
        unsafe { PostMessageW(owner as *mut _, MESSAGE, what as usize, 0) };
    }

    /// The shortcut Windows reports. The notch window does its own part.
    pub fn pressed(&self, message: usize) -> Option<Command> {
        match KEYS.get(message.checked_sub(1)?)?.run {
            Run::Halo(command) => Some(command),
            Run::Notch(what) => {
                Self::post(self.owner?, what);
                None
            }
        }
    }

    /// Listens to the next keys, for one shortcut.
    pub fn record(&mut self, place: usize) {
        let (sender, steps) = channel();
        let mut recorder = Recorder::default();
        let hook = self.owner.map(|_| {
            hooks::keyboard(Box::new(move |event| {
                if let Some(step) = recorder.press(event.vk, event.down) {
                    // The page may have closed; its hook is about to go.
                    let _ = sender.send(step);
                }
                event.down
            }))
        });
        self.answer = None;
        self.recording = Some(Recording {
            place,
            held: 0,
            steps,
            since: Instant::now(),
            _hook: hook,
        });
    }

    /// A click elsewhere, or another page, leaves the shortcut as it was.
    pub fn leave(&mut self) {
        self.recording = None;
        self.answer = None;
        self.row = None;
    }
}

/// A click on a shortcut in the list of icons, or beside it.
pub fn row(core: &mut Core, input: RowInput) {
    match input {
        RowInput::Record(run, window) => {
            let Some(place) = KEYS.iter().position(|key| key.run == run) else {
                return;
            };
            // Another app may have closed and left its keys free.
            core.keys.register(&core.config);
            core.keys.record(place);
            core.keys.row = Some(window);
        }
        RowInput::Take => {
            let Some((place, Answer::Used(other, wanted))) = core.keys.answer else {
                return;
            };
            take(core, (place, other), wanted);
        }
        RowInput::Leave => core.keys.leave(),
    }
    show_row(core);
}

/// Follows the keys pressed for a shortcut of the list. Another window ends the choice.
pub fn follow_row(core: &mut Core, active: isize) {
    let Some(window) = core.keys.row else {
        return;
    };
    let changed = if window == active {
        follow(core, true)
    } else {
        core.keys.leave();
        true
    };
    if changed {
        show_row(core);
    }
}

fn show_row(core: &Core) {
    let Some(owner) = core.keys.owner else {
        return;
    };
    let next = Status {
        asking: core.keys.row.and_then(|_| asking(core)),
        ..status()
    };
    Keys::publish(owner, next);
}

fn asking(core: &Core) -> Option<Asking> {
    let space = core.text("accent.space");
    let keys = &core.keys;
    if let Some(recording) = &keys.recording {
        let note = keys.answer.map(|(_, answer)| explain(core, answer, &space));
        return Some(Asking {
            run: KEYS[recording.place].run,
            label: Some(if recording.held == 0 {
                core.text("keys.press")
            } else {
                held_label(recording.held) + "…"
            }),
            note,
            take: false,
        });
    }
    let (place, answer) = keys.answer?;
    let take = matches!(answer, Answer::Used(..));
    Some(Asking {
        run: KEYS[place].run,
        label: take.then(|| core.text("keys.take")),
        note: Some(explain(core, answer, &space)),
        take,
    })
}

/// In the few words a row has room for.
fn explain(core: &Core, answer: Answer, space: &str) -> String {
    match answer {
        Answer::Refused(refusal, wanted) => {
            let text = match refusal {
                Refusal::NoModifier => "keys.row.no_modifier",
                Refusal::Taken => "keys.row.taken",
                Refusal::Windows | Refusal::Unknown => refusal.text(),
            };
            core.format(text, &[("keys", &wanted.label(space))])
        }
        Answer::Used(other, wanted) => {
            let name = core.text(KEYS[other].name);
            let values = [("keys", &*wanted.label(space)), ("name", &*name)];
            core.format("keys.used", &values)
        }
    }
}

/// Saves one shortcut, or none. Refused when another app holds the keys.
pub fn assign(core: &mut Core, place: usize, wanted: Option<Chord>) {
    let id = KEYS[place].id;
    let before = core.config.hotkeys.keys.get(id).cloned();
    let text = wanted.and_then(Chord::stored).unwrap_or_default();
    core.update(|config| {
        config.hotkeys.keys.insert(id.into(), text);
    });
    core.keys.register(&core.config);
    if let Some(wanted) = wanted
        && core.keys.taken.contains(&place)
    {
        core.update(|config| {
            match before {
                Some(before) => config.hotkeys.keys.insert(id.into(), before),
                None => config.hotkeys.keys.remove(id),
            };
        });
        core.keys.register(&core.config);
        core.keys.answer = Some((place, Answer::Refused(Refusal::Taken, wanted)));
    }
}

/// Gives a shortcut the keys of another one, which loses them.
pub fn take(core: &mut Core, (place, other): (usize, usize), chord: Chord) {
    core.keys.answer = None;
    assign(core, other, None);
    assign(core, place, Some(chord));
}

pub fn reset(core: &mut Core) {
    core.keys.leave();
    core.update(|config| {
        config.hotkeys.keys.clear();
        // The key chosen in 1.0.0 must not come back at the next start.
        let key = KEYS[CLIPBOARD];
        config
            .hotkeys
            .keys
            .insert(key.id.into(), key.default.into());
    });
    core.keys.register(&core.config);
}

/// The clipboard had its own setting in 1.0.0.
pub fn adopt(core: &mut Core, clipboard: &str) {
    let id = KEYS[CLIPBOARD].id;
    if core.config.hotkeys.keys.contains_key(id) {
        return;
    }
    if let Some(text) = Chord::parse(clipboard)
        .filter(|&chord| refusal(chord).is_none())
        .and_then(Chord::stored)
    {
        core.update(|config| {
            config.hotkeys.keys.insert(id.into(), text);
        });
    }
}

/// Follows the keys pressed for a shortcut. Returns whether the page has something new to show.
pub fn follow(core: &mut Core, front: bool) -> bool {
    let Some(recording) = &mut core.keys.recording else {
        return false;
    };
    if !front || recording.since.elapsed() > PATIENCE {
        core.keys.recording = None;
        return true;
    }
    let steps: Vec<_> = recording.steps.try_iter().collect();
    let place = recording.place;
    for step in &steps {
        recording.since = Instant::now();
        if let Step::Held(held) = step {
            recording.held = *held;
        }
    }
    let Some(last) = steps
        .iter()
        .find(|step| !matches!(step, Step::Held(_)))
        .copied()
    else {
        return !steps.is_empty();
    };
    settle(core, place, last);
    true
}

fn settle(core: &mut Core, place: usize, step: Step) {
    let Step::Chord(wanted) = step else {
        core.keys.leave();
        if step == Step::Clear {
            assign(core, place, None);
        }
        return;
    };
    if let Some(refusal) = refusal(wanted) {
        // The user can try again at once.
        core.keys.answer = Some((place, Answer::Refused(refusal, wanted)));
        return;
    }
    let row = core.keys.row;
    core.keys.leave();
    core.keys.row = row;
    if let Some(other) = user(&core.config, place, wanted) {
        core.keys.answer = Some((place, Answer::Used(other, wanted)));
    } else if chord(&core.config, place) != Some(wanted) || core.keys.taken.contains(&place) {
        assign(core, place, Some(wanted));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Chord {
        Chord::parse(text).unwrap_or_else(|| panic!("{text}"))
    }

    #[test]
    fn saved_shortcuts_are_read_back() {
        for (input, modifiers, key) in [
            (" Ctrl + Alt + v ", 3, 0x56),
            ("ALT+F24", 1, 0x87),
            ("Ctrl+shift+NumPad9", 6, 0x69),
            ("Ctrl+D0", 2, 0x30),
            ("Ctrl+OemSemicolon", 2, 0xba),
            ("Ctrl+PageUp", 2, 0x21),
            ("Win+MediaPlayPause", 8, 0xb3),
            ("F6", 0, 0x75),
            ("Shift+F6", 4, 0x75),
        ] {
            assert_eq!(
                Chord::parse(input),
                Some(Chord { modifiers, key }),
                "{input}"
            );
        }
        for value in [
            "",
            "Ctrl+Ctrl+V",
            "Shift+V",
            "Ctrl+F25",
            "Alt+4",
            "V",
            "Ctrl+",
        ] {
            assert_eq!(Chord::parse(value), None, "{value}");
        }
        for key in 1..=254 {
            let chord = Chord { modifiers: 3, key };
            if let Some(text) = chord.stored() {
                assert_eq!(Chord::parse(&text), Some(chord), "{text}");
            }
        }
        for name in NAMED {
            assert!(virtual_key(name).is_some(), "{name}");
        }
        assert_eq!(
            read("Ctrl+Alt+Space").label("Espace"),
            "Ctrl + Alt + Espace"
        );
        assert_eq!(read("Shift+Win+D2").label(""), "Win + Shift + 2");
    }

    #[test]
    fn an_icon_tells_the_keys_that_open_it() {
        let label = |text: &str| read(text).label(SPACE);
        let status = Status {
            active: vec![
                (Run::Notch(Notch::Clipboard), label("Ctrl+Alt+V")),
                (Run::Halo(Command::Screenshot), label("Ctrl+Alt+S")),
            ],
            ..Status::default()
        };
        let keys = |tab| of_tab(tab, &status);
        assert_eq!(keys(Tab::Tool(1)), Some("Ctrl + Alt + S"));
        assert_eq!(
            keys(Tab::Page(NotchView::Secondary)),
            Some("Ctrl + Alt + V")
        );
        // One that Windows refused.
        assert_eq!(keys(Tab::Page(NotchView::Timer)), None);
        assert_eq!(keys(Tab::Tool(3)), None);
    }

    #[test]
    fn the_first_shortcuts_are_free_of_each_other() {
        let config = Config::default();
        let mut ids: Vec<_> = KEYS.iter().map(|key| key.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), KEYS.len());
        for (place, key) in KEYS.iter().enumerate() {
            let chord = chord(&config, place).unwrap_or_else(|| panic!("{} has no keys", key.id));
            assert_eq!(user(&config, place, chord), None, "{}", key.id);
        }
        assert_eq!(chord(&config, CLIPBOARD), Some(read("Ctrl+Alt+V")));
        for tool in TOOLS {
            assert!(KEYS.iter().any(|key| key.id == tool.key), "{}", tool.key);
        }
    }

    #[test]
    fn every_icon_of_the_notch_has_a_shortcut() {
        let status = first();
        for index in 0..crate::navigation::TABS {
            let tab = Tab::at(index);
            assert!(of_tab(tab, &status).is_some(), "{tab:?}");
        }
        for (value, page) in (0..12).filter_map(|value| {
            let what = Notch::from_message(value)?;
            Some((value, what.page()?))
        }) {
            let run = run_of(Tab::Page(page));
            assert!(matches!(run, Some(Run::Notch(what)) if what as usize == value));
        }
    }

    #[test]
    fn first_keys_give_way_to_typing_and_to_the_users_choice() {
        let first = read("Ctrl+Alt+Shift+S");
        assert_eq!(spare(first, None), first);
        assert_eq!(spare(first, Some('Ś')), read("Win+Ctrl+Alt+Shift+S"));

        let mut config = Config::default();
        let place = |id| KEYS.iter().position(|key| key.id == id).unwrap();
        let (notes, vault) = (place("Notes"), place("Vault"));
        let keys = chord(&config, notes).unwrap();
        config
            .hotkeys
            .keys
            .insert("Vault".into(), keys.stored().unwrap());
        assert_eq!(chord(&config, vault), Some(keys));
        assert_eq!(chord(&config, notes), None);
        config.hotkeys.keys.insert("Vault".into(), String::new());
        assert_eq!(chord(&config, vault), None);
        assert_eq!(chord(&config, notes), Some(keys));
    }

    #[test]
    fn a_shortcut_is_chosen_in_the_list_of_icons() {
        let mut core = Core::open();
        core.config.hotkeys.keys.clear();
        let place = |id| KEYS.iter().position(|key| key.id == id).unwrap();
        let (vault, shot) = (place("Vault"), place("Screenshot"));
        let used = read("Ctrl+Alt+S");

        row(&mut core, RowInput::Record(KEYS[vault].run, 7));
        let shown = asking(&core).unwrap();
        assert_eq!(shown.run, KEYS[vault].run);
        assert_eq!(shown.label, Some(core.text("keys.press")));
        settle(&mut core, vault, Step::Chord(used));
        let shown = asking(&core).unwrap();
        assert!(shown.take && shown.note.is_some());
        row(&mut core, RowInput::Take);
        assert_eq!(chord(&core.config, vault), Some(used));
        assert_eq!(chord(&core.config, shot), None);
        assert_eq!(asking(&core), None);

        row(&mut core, RowInput::Record(KEYS[shot].run, 7));
        follow_row(&mut core, 7);
        assert!(core.keys.recording.is_some());
        // Another window came in front.
        follow_row(&mut core, 8);
        assert!(core.keys.recording.is_none() && !core.keys.in_row());
        core.close();
    }

    #[test]
    fn keys_that_windows_or_typing_needs_are_refused() {
        for text in ["Win+V", "Alt+F4", "Alt+Tab", "Ctrl+Escape", "Win+L"] {
            assert_eq!(refusal(read(text)), Some(Refusal::Windows), "{text}");
        }
        let alone = |modifiers| Chord {
            modifiers,
            key: u32::from(b'S'),
        };
        assert_eq!(refusal(alone(0)), Some(Refusal::NoModifier));
        assert_eq!(refusal(alone(MOD_SHIFT)), Some(Refusal::NoModifier));
        let unknown = Chord {
            modifiers: MOD_CONTROL,
            key: 0xff,
        };
        assert_eq!(refusal(unknown), Some(Refusal::Unknown));
        for text in ["F9", "Alt+Space", "Ctrl+Alt+S", "Ctrl+Shift+F5"] {
            assert_eq!(refusal(read(text)), None, "{text}");
        }
        assert_eq!(overlap(read("Ctrl+C")), Some(Overlap::Common));
        assert_eq!(overlap(read("F5")), Some(Overlap::Common));
        assert_eq!(overlap(read("Win+Alt+K")), None);
        assert!(overlap(read("Ctrl+Alt+B")).is_some());
    }

    #[test]
    fn a_shortcut_is_what_is_pressed_with_what_is_held() {
        let mut recorder = Recorder::default();
        assert_eq!(recorder.press(0xa2, true), Some(Step::Held(MOD_CONTROL)));
        assert_eq!(recorder.press(0xa2, true), None);
        assert_eq!(recorder.press(0xa5, true), Some(Step::Held(3)));
        assert_eq!(
            recorder.press(0x4b, true),
            Some(Step::Chord(read("Ctrl+Alt+K")))
        );
        assert_eq!(recorder.press(0x4b, false), None);
        assert_eq!(recorder.press(0xa2, false), Some(Step::Held(MOD_ALT)));
        assert_eq!(recorder.press(0xa5, false), Some(Step::Held(0)));
        assert_eq!(recorder.press(0x1b, true), Some(Step::Cancel));
        assert_eq!(recorder.press(0x08, true), Some(Step::Clear));
    }

    #[test]
    fn keys_in_use_wait_for_the_users_answer() {
        let mut core = Core::open();
        core.config.hotkeys.keys.clear();
        let place = |id| KEYS.iter().position(|key| key.id == id).unwrap();
        let (video, color) = (place("Video"), place("Color"));
        let taken = read("Ctrl+Alt+C");
        settle(&mut core, video, Step::Chord(taken));
        assert_eq!(core.keys.answer, Some((video, Answer::Used(color, taken))));
        assert_eq!(chord(&core.config, video), Some(read("Ctrl+Alt+R")));
        take(&mut core, (video, color), taken);
        assert_eq!(chord(&core.config, video), Some(taken));
        assert_eq!(chord(&core.config, color), None);
        assert_eq!(core.keys.answer, None);

        let free = read("Win+Alt+K");
        settle(&mut core, color, Step::Chord(free));
        assert_eq!(chord(&core.config, color), Some(free));
        settle(&mut core, color, Step::Clear);
        assert_eq!(chord(&core.config, color), None);
        let plain = Chord {
            modifiers: 0,
            key: 0x41,
        };
        settle(&mut core, color, Step::Chord(plain));
        assert_eq!(
            core.keys.answer,
            Some((color, Answer::Refused(Refusal::NoModifier, plain)))
        );

        adopt(&mut core, "Alt+F9");
        assert_eq!(chord(&core.config, CLIPBOARD), Some(read("Alt+F9")));
        adopt(&mut core, "Alt+F8");
        assert_eq!(chord(&core.config, CLIPBOARD), Some(read("Alt+F9")));
        reset(&mut core);
        adopt(&mut core, "Alt+F9");
        assert_eq!(chord(&core.config, CLIPBOARD), Some(read("Ctrl+Alt+V")));
        assert_eq!(chord(&core.config, video), Some(read("Ctrl+Alt+R")));
        core.close();
    }

    #[test]
    fn every_name_and_message_is_translated() {
        use halo_core::i18n::{Lang, t};
        let messages = [
            Refusal::NoModifier,
            Refusal::Windows,
            Refusal::Taken,
            Refusal::Unknown,
        ]
        .map(Refusal::text);
        for key in KEYS.iter().map(|key| key.name).chain(messages) {
            assert_ne!(t(Lang::Fr, key), key);
        }
    }
}

// Named aliases and single numeric enum tokens follow the installed WindowsBase
// Key enum. In particular, digits on the top row use D0..D9, not enum ordinals.
#[allow(
    clippy::too_many_lines,
    reason = "WPF key aliases share one virtual-key table"
)]
fn virtual_key(name: &str) -> Option<u32> {
    let normalized = name.to_ascii_lowercase();
    match normalized.as_bytes() {
        [letter @ b'a'..=b'z'] => return Some(u32::from(letter.to_ascii_uppercase())),
        [b'd', digit @ b'0'..=b'9'] => return Some(u32::from(*digit)),
        [b'n', b'u', b'm', b'p', b'a', b'd', digit @ b'0'..=b'9'] => {
            return Some(0x60 + u32::from(digit - b'0'));
        }
        [b'f', b'1'..=b'9', ..] => {
            let index = normalized[1..].parse::<u32>().ok()?;
            return (index <= 24).then(|| 0x6f + index);
        }
        _ => {}
    }
    Some(match normalized.as_str() {
        "cancel" | "1" => 3,
        "back" | "2" => 8,
        "tab" | "3" => 9,
        "clear" | "5" => 12,
        "return" | "enter" | "6" => 13,
        "pause" | "7" => 19,
        "capital" | "capslock" | "8" => 20,
        "kanamode" | "hangulmode" | "9" => 21,
        "junjamode" => 23,
        "finalmode" => 24,
        "hanjamode" | "kanjimode" => 25,
        "escape" => 27,
        "imeconvert" => 28,
        "imenonconvert" => 29,
        "imeaccept" => 30,
        "imemodechange" => 31,
        "space" => 32,
        "prior" | "pageup" => 33,
        "next" | "pagedown" => 34,
        "end" => 35,
        "home" => 36,
        "left" => 37,
        "up" => 38,
        "right" => 39,
        "down" => 40,
        "select" => 41,
        "print" => 42,
        "execute" => 43,
        "snapshot" | "printscreen" => 44,
        "insert" => 45,
        "delete" => 46,
        "help" => 47,
        "lwin" => 91,
        "rwin" => 92,
        "apps" => 93,
        "sleep" => 95,
        "multiply" => 106,
        "add" => 107,
        "separator" => 108,
        "subtract" => 109,
        "decimal" => 110,
        "divide" => 111,
        "numlock" => 144,
        "scroll" => 145,
        "leftshift" => 160,
        "rightshift" => 161,
        "leftctrl" => 162,
        "rightctrl" => 163,
        "leftalt" => 164,
        "rightalt" => 165,
        "browserback" => 166,
        "browserforward" => 167,
        "browserrefresh" => 168,
        "browserstop" => 169,
        "browsersearch" => 170,
        "browserfavorites" => 171,
        "browserhome" => 172,
        "volumemute" => 173,
        "volumedown" => 174,
        "volumeup" => 175,
        "medianexttrack" => 176,
        "mediaprevioustrack" => 177,
        "mediastop" => 178,
        "mediaplaypause" => 179,
        "launchmail" => 180,
        "selectmedia" => 181,
        "launchapplication1" => 182,
        "launchapplication2" => 183,
        "oem1" | "oemsemicolon" => 186,
        "oemplus" => 187,
        "oemcomma" => 188,
        "oemminus" => 189,
        "oemperiod" => 190,
        "oem2" | "oemquestion" => 191,
        "oem3" | "oemtilde" => 192,
        "abntc1" => 193,
        "abntc2" => 194,
        "oem4" | "oemopenbrackets" => 219,
        "oem5" | "oempipe" => 220,
        "oem6" | "oemclosebrackets" => 221,
        "oem7" | "oemquotes" => 222,
        "oem8" => 223,
        "oem102" | "oembackslash" => 226,
        "imeprocessed" => 229,
        "oemattn" | "dbealphanumeric" => 240,
        "oemfinish" | "dbekatakana" => 241,
        "oemcopy" | "dbehiragana" => 242,
        "oemauto" | "dbesbcschar" => 243,
        "oemenlw" | "dbedbcschar" => 244,
        "oembacktab" | "dberoman" => 245,
        "attn" | "dbenoroman" => 246,
        "crsel" | "dbeenterwordregistermode" => 247,
        "exsel" | "dbeenterimeconfiguremode" => 248,
        "eraseeof" | "dbeflushstring" => 249,
        "play" | "dbecodeinput" => 250,
        "zoom" | "dbenocodeinput" => 251,
        "noname" | "dbedeterminestring" => 252,
        "pa1" | "dbeenterdialogconversionmode" => 253,
        "oemclear" => 254,
        _ => return None,
    })
}
