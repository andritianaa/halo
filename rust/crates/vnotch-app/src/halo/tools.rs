//! Halo's pages in the Settings window. They live on the Halo thread: Settings sends what the
//! user does and copies the pictures drawn here, so a slow module never blocks a window.
//! Everything is redrawn from the modules' state; each control registers the area it covers.
use super::{
    page::icons,
    runtime::{Command, Core},
    sections,
};
use crate::{
    Result,
    canvas::{Canvas, Color, Rect, Target, WHITE, layout_count, pixel_bound, tint},
    clock::Clip,
    settings_view::{feedback::Feedback, layout::Layout},
    text::Font,
};
use halo_core::config::Config;
use image::{GrayImage, RgbaImage};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    rc::Rc,
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

// The grid of the smallest settings window; `Layout` gives that of the current one.
/// The columns this page covers. Below its cards, the page fades out.
const PANE: (f64, f64) = (209.0, 861.0);
const FADE: f64 = 14.0;
const LEFT: f64 = 229.0;
const CONTENT: f64 = 601.2;
const GAP: f64 = 14.0;
const PADDING: f64 = 25.0;
pub const BUTTON: f64 = 34.0;
/// Live figures refresh once a second while the window is open.
const REFRESH: Duration = Duration::from_secs(1);
pub const TEXT: Color = [200; 3];
pub const MUTED: Color = [155, 164, 174];
const INK: Color = [34, 37, 45];
const CARD: Color = [8; 3];
const CARD_EDGE: Color = [22; 3];
const TRACK: Color = [46, 46, 50];
pub const DANGER: Color = [235, 95, 85];
pub const GOOD: Color = [90, 200, 130];
pub const BLUE: Color = [90, 160, 250];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Section {
    Productivity,
    Clipboard,
    System,
    Resources,
    Activity,
    Picker,
    Images,
    Capture,
    Vault,
    Network,
    WifiKeys,
    Accent,
    Spotlight,
    Shortcuts,
    Playlists,
    Ai,
}

/// Every page, in the order of `Section`.
pub const SECTIONS: [Section; 16] = [
    Section::Productivity,
    Section::Clipboard,
    Section::System,
    Section::Resources,
    Section::Activity,
    Section::Picker,
    Section::Images,
    Section::Capture,
    Section::Vault,
    Section::Network,
    Section::WifiKeys,
    Section::Accent,
    Section::Spotlight,
    Section::Shortcuts,
    Section::Playlists,
    Section::Ai,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Field {
    ClipSearch,
    NewTask,
    VaultPassword,
    VaultName,
    VaultRecovery,
    PlaylistName,
    MusicSearch,
    AiKey,
    AiAddress,
    AiModel,
}

pub type Action = Rc<dyn Fn(&mut State, &mut Core)>;

/// Files chosen in a Windows dialog, and what they are for.
pub enum Picked {
    Images(Vec<PathBuf>),
    VaultAdd(Vec<PathBuf>),
    MusicFolder(PathBuf),
}

/// Progress of a slow vault operation, shared with the thread that runs it.
#[derive(Default)]
pub struct VaultJob {
    pub busy: bool,
    pub message: Option<String>,
    /// The new vault's recovery key, until the user says it is saved.
    pub recovery: Option<Zeroizing<String>>,
}

/// What the pages remember between two draws.
pub struct State {
    pub section: Section,
    /// Work for the runtime, such as starting the colour picker.
    pub requests: Vec<Command>,
    /// Short texts for the pill at the top of the screen.
    pub messages: Vec<String>,
    pub focus: Option<Field>,
    texts: HashMap<Field, Zeroizing<String>>,
    /// A destructive button waiting for its second click.
    pub armed: Option<&'static str>,
    pub clip_filter: u8,
    pub clips: Option<Vec<halo_modules::clipboard::Entry>>,
    pub thumbnails: HashMap<i64, Option<RgbaImage>>,
    pub image_files: Vec<PathBuf>,
    pub image_job: halo_modules::images::Job,
    pub activity_week: bool,
    pub resource_window: usize,
    pub resource_sort: halo_modules::resources::SortBy,
    pub wifi: Option<Vec<halo_modules::wifikeys::WifiKey>>,
    pub wifi_shown: HashSet<String>,
    pub vault: Arc<parking_lot::Mutex<VaultJob>>,
    pub microphones: Option<Vec<String>>,
    pub mic_test: Option<halo_capture::MicTest>,
    pub picked: mpsc::Sender<Picked>,
    pub music: super::playlists_page::Memory,
}

impl State {
    pub fn text(&self, field: Field) -> &str {
        self.texts.get(&field).map_or("", |text| text.as_str())
    }

    pub fn write(&mut self, field: Field, text: &str) {
        self.texts.insert(field, Zeroizing::new(text.to_owned()));
    }

    pub fn clear(&mut self, field: Field) {
        self.texts.remove(&field);
    }

    /// Returns `true` on the second click in a row on the same destructive button.
    pub fn confirmed(&mut self, id: &'static str) -> bool {
        let confirmed = self.armed == Some(id);
        self.armed = (!confirmed).then_some(id);
        confirmed
    }

    pub fn open(&mut self, section: Section) {
        self.section = section;
        self.focus = None;
        self.armed = None;
        // Passwords and revealed keys never outlive the page that showed them.
        for field in [
            Field::VaultPassword,
            Field::VaultRecovery,
            Field::AiKey,
            Field::AiAddress,
            Field::AiModel,
        ] {
            self.clear(field);
        }
        for field in [Field::PlaylistName, Field::MusicSearch] {
            self.clear(field);
        }
        self.music.close();
        self.wifi = None;
        self.wifi_shown.clear();
        self.mic_test = None;
    }
}

/// How Settings wants the page drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    /// The settings window, told when a new picture is ready.
    pub window: isize,
    pub scale: f64,
    /// The size of the settings window.
    pub layout: Layout,
    /// Where the page starts, lower while a notice is shown above it.
    pub top: f64,
    pub accent: String,
    pub reduced: bool,
    /// Arabic mirrors the settings window; these pages stay readable in it.
    pub mirrored: bool,
}

/// What Settings passes on. Points are in the window's own units.
#[derive(Debug, PartialEq)]
pub enum Input {
    Open(Section, Look),
    Close,
    Press((f64, f64)),
    Release,
    Move((f64, f64)),
    Leave,
    Wheel(i32),
    Character(u16),
    Drop(Vec<PathBuf>),
}

/// One picture of a page, placed at `origin` in the settings window.
#[derive(Clone)]
pub struct Frame {
    pub section: Section,
    pub image: Arc<RgbaImage>,
    pub origin: (u32, u32),
    pub scale: f64,
    /// The pointer is over something to click.
    pub hand: bool,
    /// A text box has the keyboard.
    pub typing: bool,
}

pub struct Tools {
    /// How the open page is drawn; nothing is while Settings shows another one.
    look: Option<Look>,
    shell: RgbaImage,
    /// The scale and the size `shell` and `heights` were made for.
    shaped: Option<(f64, Layout)>,
    feedback: Feedback,
    accent: (Color, Color),
    green: Color,
    pressed: bool,
    font: Font,
    pub state: State,
    chosen: mpsc::Receiver<Picked>,
    hits: Vec<(Rect, Action)>,
    submit: Option<Action>,
    heights: HashMap<(Section, usize), f64>,
    scroll: f64,
    /// Where a turn of the wheel is taking the page.
    scroll_to: f64,
    /// The pointer and the page when the scrollbar was taken.
    dragged: Option<(f64, f64)>,
    content: f64,
    pointer: Option<(f64, f64)>,
    surrogate: Option<u16>,
    image: RgbaImage,
    drawn: Option<Instant>,
}

impl Tools {
    pub fn new() -> Result<Self> {
        let (picked, chosen) = mpsc::channel();
        Ok(Self {
            look: None,
            shell: RgbaImage::new(1, 1),
            shaped: None,
            feedback: Feedback::default(),
            accent: (WHITE, WHITE),
            green: WHITE,
            pressed: false,
            font: Font::new(96)?,
            state: State {
                section: Section::Productivity,
                requests: Vec::new(),
                messages: Vec::new(),
                focus: None,
                texts: HashMap::new(),
                armed: None,
                clip_filter: 0,
                clips: None,
                thumbnails: HashMap::new(),
                image_files: Vec::new(),
                image_job: halo_modules::images::Job::default(),
                activity_week: false,
                resource_window: 150,
                resource_sort: halo_modules::resources::SortBy::Cpu,
                wifi: None,
                wifi_shown: HashSet::new(),
                vault: Arc::default(),
                microphones: None,
                mic_test: None,
                picked,
                music: Default::default(),
            },
            chosen,
            hits: Vec::new(),
            submit: None,
            heights: HashMap::new(),
            scroll: 0.0,
            scroll_to: 0.0,
            dragged: None,
            content: 0.0,
            pointer: None,
            surrogate: None,
            image: RgbaImage::new(1, 1),
            drawn: None,
        })
    }

    /// The settings window, while it shows one of these pages.
    pub fn window(&self) -> Option<isize> {
        self.look.as_ref().map(|look| look.window)
    }

    fn open(&mut self, section: Section, look: Look) -> Result<()> {
        if self.look.is_none() || self.state.section != section {
            self.state.open(section);
            (self.scroll, self.scroll_to) = (0.0, 0.0);
            (self.pointer, self.pressed, self.dragged) = (None, false, None);
        }
        let scaled = self.look.as_ref().is_none_or(|old| old.scale != look.scale);
        if scaled {
            self.font = Font::new(font_dpi(look.scale))?;
        }
        let [accent, strong, _] = crate::settings_view::dialog_palette(&look.accent);
        self.accent = (accent, strong);
        self.look = Some(look);
        self.drawn = None;
        Ok(())
    }

    /// Prepares the empty page when the window has another size or scale.
    fn shape(&mut self) -> Result<()> {
        let Some(look) = &self.look else {
            return Ok(());
        };
        let (scale, layout) = (look.scale, look.layout);
        if self.shaped == Some((scale, layout)) {
            return Ok(());
        }
        self.heights.clear();
        let size = |value: f64| pixel_bound((value * scale).round()).max(1);
        let whole = crate::settings_view::window_shell(layout, scale)?;
        let (left, right) = (size(PANE.0), size(layout.right(PANE.1)));
        let bottom = size(layout.content_end() + FADE);
        self.shell = image::imageops::crop_imm(&whole, left, 0, right - left, bottom).to_image();
        self.shaped = Some((scale, layout));
        Ok(())
    }

    /// Forgets the picture, and what should not outlive the page: passwords and revealed keys.
    fn close(&mut self) {
        self.state.open(self.state.section);
        self.state.clips = None;
        self.state.thumbnails.clear();
        self.look = None;
        self.shaped = None;
        self.shell = RgbaImage::new(1, 1);
        self.image = RgbaImage::new(1, 1);
        self.hits.clear();
        self.submit = None;
    }

    /// Repaints when something changed. The picture is new when this returns one.
    pub fn tick(&mut self, core: &mut Core) -> Result<Option<Frame>> {
        while let Ok(picked) = self.chosen.try_recv() {
            self.state.receive(picked, core);
            self.drawn = None;
        }
        if self.look.is_none() {
            return Ok(None);
        }
        if core.ai.changed() {
            self.drawn = None;
        }
        let period = if self.moving() {
            Duration::ZERO
        } else if self.state.mic_test.is_some() {
            Duration::from_millis(50)
        } else {
            REFRESH
        };
        if self.drawn.is_some_and(|drawn| drawn.elapsed() < period) {
            return Ok(None);
        }
        if period > Duration::ZERO {
            self.state.clips = None;
        }
        self.paint(core).map(Some)
    }

    /// Something is animating, so the caller should come back for the next frame.
    pub fn moving(&self) -> bool {
        self.look.is_some() && (self.feedback.animating() || self.scroll != self.scroll_to)
    }

    /// Draws the page again soon, for a change that did not come from it.
    pub fn refresh(&mut self) {
        self.drawn = None;
    }

    fn top(&self) -> f64 {
        self.look.as_ref().map_or(0.0, |look| look.top)
    }

    fn layout(&self) -> Layout {
        self.look
            .as_ref()
            .map_or_else(Layout::default, |look| look.layout)
    }

    /// The height the cards show through.
    fn viewport(&self) -> f64 {
        self.layout().content_end() - self.top()
    }

    /// The scrollbar, and how far the page moves for each unit of its travel.
    fn scrollbar(&self) -> Option<(Rect, f64)> {
        let viewport = self.viewport();
        let farthest = self.content - viewport;
        if farthest <= 0.0 {
            return None;
        }
        let track = viewport + FADE - 16.0;
        let thumb = track * viewport / self.content;
        let y = self.top() + 8.0 + (track - thumb) * (self.scroll / farthest).min(1.0);
        let x = self.layout().right(845.2);
        Some(([x, y, 14.8, thumb], farthest / (track - thumb)))
    }

    fn scroll_by(&mut self, amount: f64, smooth: bool) {
        let farthest = (self.content - self.viewport()).max(0.0);
        self.scroll_to = (self.scroll_to + amount).clamp(0.0, farthest);
        if !smooth || self.look.as_ref().is_some_and(|look| look.reduced) {
            self.scroll = self.scroll_to;
        }
        self.drawn = None;
    }

    /// Undoes the mirroring of the window around this page.
    fn unmirror(&self, (x, y): (f64, f64)) -> (f64, f64) {
        let mirrored = self.look.as_ref().is_some_and(|look| look.mirrored);
        let ends = PANE.0 + self.layout().right(PANE.1);
        (if mirrored { ends - x } else { x }, y)
    }

    pub fn handle(&mut self, input: Input, core: &mut Core) -> Result<()> {
        match input {
            Input::Open(section, look) => return self.open(section, look),
            Input::Close => self.close(),
            // The page was closed while this was on its way.
            _ if self.look.is_none() => {}
            Input::Leave => {
                self.pointer = None;
                self.drawn = None;
            }
            Input::Move(point) => {
                let point = self.unmirror(point);
                let before = self.hovered();
                self.pointer = Some(point);
                if let (Some((from, scroll)), Some((_, ratio))) = (self.dragged, self.scrollbar()) {
                    self.scroll_to = scroll;
                    self.scroll_by((point.1 - from) * ratio, false);
                } else if self.hovered() != before {
                    self.drawn = None;
                }
            }
            Input::Press(point) => {
                self.pointer = Some(self.unmirror(point));
                self.pressed = true;
                self.press(core);
            }
            Input::Release => {
                self.pressed = false;
                self.dragged = None;
                self.drawn = None;
            }
            Input::Wheel(delta) => self.scroll_by(f64::from(delta) / -120.0 * 60.0, true),
            Input::Character(unit) => self.type_unit(unit, core),
            Input::Drop(files) => {
                let picked = match self.state.section {
                    Section::Images => Picked::Images(files),
                    Section::Vault => Picked::VaultAdd(files),
                    _ => return Ok(()),
                };
                self.state.receive(picked, core);
                self.drawn = None;
            }
        }
        Ok(())
    }

    fn hovered(&self) -> Option<usize> {
        let point = self.pointer?;
        self.hits
            .iter()
            .rposition(|(rect, _)| contains(*rect, point))
    }

    fn press(&mut self, core: &mut Core) {
        let armed = self.state.armed;
        if let (Some(point), Some((thumb, _))) = (self.pointer, self.scrollbar())
            && point.0 >= thumb[0]
            && (self.top()..self.layout().content_end() + FADE).contains(&point.1)
        {
            self.drawn = None;
            // Beside the thumb, the page moves by most of what it shows.
            let page = self.viewport() * 0.85;
            if point.1 < thumb[1] {
                self.scroll_by(-page, true);
            } else if point.1 >= thumb[1] + thumb[3] {
                self.scroll_by(page, true);
            } else {
                self.dragged = Some((point.1, self.scroll));
            }
            return;
        }
        if let Some(index) = self.hovered() {
            let action = Rc::clone(&self.hits[index].1);
            action(&mut self.state, core);
        } else {
            self.state.focus = None;
        }
        // Any other click disarms a pending destructive button.
        if self.state.armed == armed {
            self.state.armed = None;
        }
        self.drawn = None;
    }

    fn type_unit(&mut self, unit: u16, core: &mut Core) {
        self.drawn = None;
        let Some(field) = self.state.focus else {
            return;
        };
        match unit {
            0x1B | 0x09 => self.state.focus = None,
            0x0D => {
                if let Some(submit) = self.submit.clone() {
                    submit(&mut self.state, core);
                }
            }
            0x08 => {
                self.state.texts.entry(field).or_default().pop();
            }
            // Ctrl+Backspace empties the field.
            0x7F => self.state.clear(field),
            // Ctrl+V.
            0x16 => {
                if let Some(text) = halo_modules::clipboard::paste_text() {
                    let text = Zeroizing::new(text);
                    let line = text.lines().next().unwrap_or_default();
                    self.state.texts.entry(field).or_default().push_str(line);
                }
            }
            0..0x20 => {}
            0xD800..0xDC00 => self.surrogate = Some(unit),
            _ => {
                let units = self.surrogate.take().into_iter().chain([unit]);
                let text = self.state.texts.entry(field).or_default();
                text.extend(char::decode_utf16(units).filter_map(std::result::Result::ok));
            }
        }
    }

    fn paint(&mut self, core: &mut Core) -> Result<Frame> {
        let elapsed = self
            .drawn
            .map_or(0.0, |drawn| drawn.elapsed().as_secs_f64().min(0.05));
        let hovered = self.hovered().map(|index| self.hits[index].0);
        self.feedback
            .point(hovered, hovered.filter(|_| self.pressed));
        self.feedback.advance(elapsed);
        let left = self.scroll_to - self.scroll;
        self.scroll = if left.abs() < 0.5 {
            self.scroll_to
        } else {
            // The first frame after a turn of the wheel counts as one at sixty per second.
            self.scroll + left * (1.0 - (-18.0 * elapsed.max(1.0 / 60.0)).exp())
        };
        self.shape()?;
        // Cards learn their height by being drawn once; a second pass uses the right one.
        for _ in 0..3 {
            if self.draw(core)? {
                break;
            }
        }
        self.drawn = Some(Instant::now());
        Ok(self.frame())
    }

    fn frame(&self) -> Frame {
        let (scale, top, mirrored) = self.look.as_ref().map_or((1.0, 0.0, false), |look| {
            (look.scale, look.top, look.mirrored)
        });
        let size = |value: f64| pixel_bound((value * scale).round());
        let (width, top) = (self.image.width(), size(top));
        let mut image =
            image::imageops::crop_imm(&self.image, 0, top, width, self.image.height() - top)
                .to_image();
        if mirrored {
            image::imageops::flip_horizontal_in_place(&mut image);
        }
        let over_scrollbar = self.dragged.is_some()
            || self
                .pointer
                .zip(self.scrollbar())
                .is_some_and(|(point, (thumb, _))| contains(thumb, point));
        Frame {
            section: self.state.section,
            image: Arc::new(image),
            origin: (size(PANE.0), top),
            scale,
            hand: over_scrollbar || self.hovered().is_some(),
            typing: self.state.focus.is_some(),
        }
    }

    /// Draws one frame. Returns `false` when a card changed height, so the frame is stale.
    fn draw(&mut self, core: &mut Core) -> Result<bool> {
        let Some(look) = &self.look else {
            return Ok(true);
        };
        let (scale, top, reduced) = (look.scale, look.top, look.reduced);
        let (layout, end) = (look.layout, look.layout.content_end());
        let pixel = |value: f64| pixel_bound((value * scale).round());
        if self.image.dimensions() != self.shell.dimensions() {
            self.image = self.shell.clone();
        } else {
            self.image.copy_from_slice(&self.shell);
        }
        self.feedback.begin(None, reduced);
        self.hits.clear();
        self.submit = None;
        let whole = Clip {
            left: 0,
            top: pixel(top),
            right: self.image.width(),
            bottom: self.image.height(),
        };
        // Text and edges fall on the same pixels as in the window this is copied to.
        let origin = (-f64::from(pixel(PANE.0)) / scale, 0.0);
        let mut ui = Ui {
            canvas: Canvas {
                target: Target {
                    clip: Clip {
                        bottom: pixel(end),
                        ..whole
                    },
                    image: &mut self.image,
                    origin,
                    scale,
                    opacity: 1.0,
                },
                font: &mut self.font,
            },
            icons: icons()?,
            hits: &mut self.hits,
            submit: &mut self.submit,
            heights: &mut self.heights,
            section: self.state.section,
            card: 0,
            stable: true,
            pointer: self.pointer,
            focus: self.state.focus,
            armed: self.state.armed,
            view: (top, end),
            feedback: &mut self.feedback,
            accent: self.accent.0,
            strong: self.accent.1,
            green: self.green,
            left: LEFT + layout.shift(),
            width: layout.wide(CONTENT),
            y: top - self.scroll,
        };
        sections::draw(&mut ui, &mut self.state, core)?;
        // The space under the last card is not worth a scrollbar.
        let content = ui.y + self.scroll - top - GAP;
        let stable = ui.stable;
        self.content = content;
        let farthest = (content - (end - top)).max(0.0);
        self.scroll_to = self.scroll_to.min(farthest);
        if self.scroll > farthest {
            self.scroll = farthest;
            return Ok(false);
        }
        if let Some((bounds, _)) = self.scrollbar() {
            let grey = if self.dragged.is_some() {
                154
            } else if self.pointer.is_some_and(|point| contains(bounds, point)) {
                122
            } else {
                90
            };
            let ends = [
                (top, 8, self.scroll),
                (end + FADE - 24.0, 24, farthest - self.scroll),
            ];
            let mut canvas = Canvas {
                target: Target {
                    clip: whole,
                    image: &mut self.image,
                    origin,
                    scale,
                    opacity: 1.0,
                },
                font: &mut self.font,
            };
            canvas.fill(bounds, 3.0, [grey; 3]);
            let width = layout.right(PANE.1) - PANE.0;
            for (y, height, distance) in ends {
                let opacity = (distance / 24.0).clamp(0.0, 1.0);
                for row in 0..height {
                    let part = (f64::from(row) + 0.5) / f64::from(height);
                    let part = if height == 8 { 1.0 - part } else { part };
                    canvas.target.opacity = opacity * part;
                    canvas.fill([PANE.0, y + f64::from(row), width, 1.0], 0.0, [0; 3]);
                }
            }
        }
        Ok(stable)
    }
}

fn font_dpi(scale: f64) -> u32 {
    pixel_bound((96.0 * scale).round()).max(48)
}

fn contains([x, y, width, height]: Rect, (px, py): (f64, f64)) -> bool {
    (x..x + width).contains(&px) && (y..y + height).contains(&py)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Plain,
    /// The main action, or the chosen option.
    Strong,
    Danger,
}

pub struct Button {
    pub label: String,
    pub icon: Option<u32>,
    pub look: Tone,
    pub action: Action,
}

impl Button {
    pub fn new(label: impl Into<String>, action: impl Fn(&mut State, &mut Core) + 'static) -> Self {
        Self {
            label: label.into(),
            icon: None,
            look: Tone::Plain,
            action: Rc::new(action),
        }
    }

    pub fn icon(mut self, icon: u32) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn strong(self) -> Self {
        self.chosen(true)
    }

    pub fn chosen(mut self, chosen: bool) -> Self {
        self.look = if chosen { Tone::Strong } else { Tone::Plain };
        self
    }

    /// One value of a setting: saved and applied when clicked.
    pub fn setting(
        label: impl Into<String>,
        chosen: bool,
        change: impl Fn(&mut Config) + 'static,
    ) -> Self {
        Self::new(label, move |_, core| core.update(&change)).chosen(chosen)
    }

    /// Asks for a second click before doing something that cannot be undone.
    pub fn danger(
        id: &'static str,
        label: impl Into<String>,
        action: impl Fn(&mut State, &mut Core) + 'static,
    ) -> Self {
        let mut button = Self::new(label, move |state, core| {
            if state.confirmed(id) {
                action(state, core);
            }
        });
        button.look = Tone::Danger;
        button
    }
}

/// Lays out one section from top to bottom and collects what can be clicked.
pub struct Ui<'a> {
    pub canvas: Canvas<'a>,
    icons: &'a GrayImage,
    hits: &'a mut Vec<(Rect, Action)>,
    submit: &'a mut Option<Action>,
    heights: &'a mut HashMap<(Section, usize), f64>,
    section: Section,
    card: usize,
    stable: bool,
    pointer: Option<(f64, f64)>,
    focus: Option<Field>,
    armed: Option<&'static str>,
    view: (f64, f64),
    feedback: &'a mut Feedback,
    pub accent: Color,
    strong: Color,
    /// A switch that is on.
    green: Color,
    pub left: f64,
    pub width: f64,
    pub y: f64,
}

impl Ui<'_> {
    /// Registers a clickable area; returns whether the pointer is over it.
    pub fn hit(&mut self, [x, y, width, height]: Rect, action: Action) -> bool {
        let top = y.max(self.view.0);
        let bottom = (y + height).min(self.view.1);
        if bottom <= top {
            return false;
        }
        let visible = [x, top, width, bottom - top];
        self.hits.push((visible, action));
        self.pointer.is_some_and(|point| contains(visible, point))
    }

    /// Whether a row is on screen, so long lists only draw what is seen.
    pub fn visible(&self, height: f64) -> bool {
        self.y + height > self.view.0 && self.y < self.view.1
    }

    pub fn icon(&mut self, index: u32, center: (f64, f64), (size, ink): (f64, Color)) {
        self.canvas
            .icon((self.icons, index), center, (size, 0.0, ink));
    }

    pub fn measure(&mut self, text: &str, size: f32) -> Result<f64> {
        Ok(self.canvas.font.label(text, size)?.advance / self.canvas.target.scale)
    }

    pub fn space(&mut self, height: f64) {
        self.y += height;
    }

    /// The sentence that opens a page; its name is in the title bar.
    pub fn intro(&mut self, text: &str) -> Result<()> {
        self.left += PADDING;
        self.width -= 2.0 * PADDING;
        self.y += 2.0;
        let result = self.paragraph(text);
        self.left -= PADDING;
        self.width += 2.0 * PADDING;
        self.y += 12.0;
        result
    }

    /// One line of text on the current row.
    pub fn line(&mut self, text: &str, style: (f32, Color)) -> Result<()> {
        let height = f64::from(style.0) + 9.0;
        self.canvas
            .left(text, (self.left, self.y + height / 2.0, self.width), style)?;
        self.y += height;
        Ok(())
    }

    pub fn heading(&mut self, text: &str) -> Result<()> {
        self.line(text, (14.0, TEXT))?;
        self.y += 4.0;
        Ok(())
    }

    pub fn paragraph(&mut self, text: &str) -> Result<()> {
        self.colored_paragraph(text, MUTED)
    }

    pub fn colored_paragraph(&mut self, text: &str, ink: Color) -> Result<()> {
        let limit = self.width * self.canvas.target.scale;
        for line in self.canvas.font.wrap_lines(text, limit, 12.0)? {
            // `Canvas::left` cuts at 96 characters; a wrapped line may be longer and always fits.
            let label = self.canvas.font.label(&line, 12.0)?;
            let half = label.advance / (2.0 * self.canvas.target.scale);
            let center = (self.left + half, self.y + 9.0);
            self.canvas.target.draw_label(label, center, ink)?;
            self.y += 18.0;
        }
        Ok(())
    }

    /// A rounded panel around `content`, as tall as what it holds.
    pub fn card(&mut self, content: impl FnOnce(&mut Self) -> Result<()>) -> Result<()> {
        let key = (self.section, self.card);
        self.card += 1;
        let known = self.heights.get(&key).copied().unwrap_or(0.0);
        let top = self.y;
        self.canvas
            .fill([self.left, top, self.width, known], 18.0, CARD_EDGE);
        let inner = [
            self.left + 1.0,
            top + 1.0,
            self.width - 2.0,
            (known - 2.0).max(0.0),
        ];
        self.canvas.fill(inner, 17.0, CARD);
        self.left += PADDING;
        self.width -= 2.0 * PADDING;
        self.y += PADDING - 7.0;
        let result = content(self);
        self.left -= PADDING;
        self.width += 2.0 * PADDING;
        let height = self.y + PADDING - 9.0 - top;
        if (height - known).abs() > 0.5 {
            self.heights.insert(key, height);
            self.stable = false;
        }
        self.y = top + height + GAP;
        result
    }

    pub fn button_width(&mut self, button: &Button) -> Result<f64> {
        let text = if button.label.is_empty() {
            0.0
        } else {
            self.measure(&button.label, 13.0)?
        };
        Ok(match (button.icon.is_some(), text > 0.0) {
            (true, false) => BUTTON,
            (true, true) => text + 52.0,
            _ => text + 36.0,
        })
    }

    pub fn button(&mut self, x: f64, y: f64, button: &Button) -> Result<f64> {
        let width = self.button_width(button)?;
        let rect = [x, y, width, BUTTON];
        self.hit(rect, Rc::clone(&button.action));
        let center = (x + width * 0.5, y + BUTTON * 0.5);
        let strong = button.look == Tone::Strong;
        let key = format!("{}{:?}", button.label, button.icon);
        let (hover, press, _) = self.feedback.button(&key, center, strong);
        let scale = 1.0 - press * 0.014;
        let (w, h) = (width * scale, BUTTON * scale);
        let bounds = [center.0 - w * 0.5, center.1 - h * 0.5, w, h];
        let (base, ink) = match button.look {
            Tone::Strong => (self.accent, INK),
            Tone::Danger => ([20; 3], DANGER),
            Tone::Plain => ([20; 3], TEXT),
        };
        self.canvas.glass_pill(bounds, h * 0.5, (base, 1.0));
        if hover > 0.0 {
            let opacity = self.canvas.target.opacity;
            if strong {
                self.canvas.target.opacity = opacity * hover;
                self.canvas.glass_pill(bounds, h * 0.5, (self.strong, 1.0));
            } else {
                self.canvas.target.opacity = opacity * hover * 14.0 / 255.0;
                self.canvas.fill(bounds, h * 0.5, WHITE);
            }
            self.canvas.target.opacity = opacity;
        }
        let mut text = x + 18.0;
        if let Some(icon) = button.icon {
            let middle = if button.label.is_empty() {
                center.0
            } else {
                x + 22.0
            };
            self.icon(icon, (middle, center.1), (0.8, ink));
            text = x + 36.0;
        }
        self.canvas
            .left(&button.label, (text, center.1, width), (13.0, ink))?;
        Ok(width)
    }

    /// Buttons from left to right, wrapping when the row is full.
    pub fn buttons(&mut self, buttons: Vec<Button>) -> Result<()> {
        let mut x = self.left;
        for button in &buttons {
            let width = self.button_width(button)?;
            if x > self.left && x + width > self.left + self.width {
                x = self.left;
                self.y += BUTTON + 8.0;
            }
            x += self.button(x, self.y, button)? + 8.0;
        }
        self.y += BUTTON + 8.0;
        Ok(())
    }

    /// A label for a destructive button: it turns into a question once armed.
    pub fn confirm_label(&self, id: &'static str, label: &str) -> String {
        if self.armed == Some(id) {
            format!("{label} ?")
        } else {
            label.to_owned()
        }
    }

    pub fn switch(
        &mut self,
        label: &str,
        on: bool,
        change: impl Fn(&mut Config, bool) + 'static,
    ) -> Result<()> {
        let rect = [self.left, self.y, self.width, 38.0];
        self.hit(
            rect,
            Rc::new(move |_, core| core.update(|config| change(config, !on))),
        );
        let middle = self.y + 19.0;
        self.canvas
            .left(label, (self.left, middle, self.width - 70.0), (14.0, TEXT))?;
        let x = self.left + self.width - 26.0;
        let ([offset, sx, sy, amount], hover, _) = self.feedback.switch(label, (x, middle), on);
        let track = tint(TRACK, WHITE, 20.0 / 255.0 * hover);
        self.canvas.fill(
            [x - 26.0, middle - 13.0, 52.0, 26.0],
            13.0,
            tint(track, self.green, amount),
        );
        let thumb = x - 13.0 + offset;
        self.canvas.fill(
            [thumb - 11.0 * sx, middle - 11.0 * sy, 22.0 * sx, 22.0 * sy],
            11.0 * sy,
            WHITE,
        );
        self.y += 42.0;
        Ok(())
    }

    pub fn meter(&mut self, [x, y, width, height]: Rect, amount: f64, ink: Color) {
        self.canvas.fill([x, y, width, height], height / 2.0, TRACK);
        let filled = width * amount.clamp(0.0, 1.0);
        if filled >= 1.0 {
            self.canvas
                .fill([x, y, filled.max(height), height], height / 2.0, ink);
        }
    }

    /// A line of values between 0 and 1, oldest first.
    pub fn chart(&mut self, [x, y, width, height]: Rect, values: &[f64], ink: Color) {
        for step in 0..=2 {
            let grid = y + height * f64::from(step) / 2.0;
            self.canvas.fill([x, grid, width, 1.0], 0.0, [38; 3]);
        }
        // One point every two pixels is as much as the eye can follow.
        let most = pixel_bound(width / 2.0).max(2) as usize;
        let group = values.len().div_ceil(most).max(1);
        let peaks: Vec<f64> = values
            .chunks(group)
            .map(|chunk| chunk.iter().copied().fold(0.0, f64::max))
            .collect();
        if peaks.len() < 2 {
            return;
        }
        let step = width / layout_count(peaks.len() - 1);
        let points: Vec<[f64; 2]> = peaks
            .iter()
            .enumerate()
            .map(|(index, value)| {
                [
                    x + step * layout_count(index),
                    y + height * (1.0 - value.clamp(0.0, 1.0)),
                ]
            })
            .collect();
        self.canvas.stroke_polyline(&points, 1.6, ink);
    }

    /// A single-line text box. `masked` hides what is typed.
    pub fn field(
        &mut self,
        (field, hint): (Field, &str),
        (state, masked): (&State, bool),
        (width, submit): (f64, Action),
    ) -> Result<()> {
        let rect = [self.left, self.y, width, 38.0];
        self.entry((rect, submit), (field, hint), (state, masked))?;
        self.y += 46.0;
        Ok(())
    }

    fn entry(
        &mut self,
        (rect, submit): (Rect, Action),
        (field, hint): (Field, &str),
        (state, masked): (&State, bool),
    ) -> Result<()> {
        let [left, y, width, height] = rect;
        let focused = self.focus == Some(field);
        self.hit(rect, Rc::new(move |state, _| state.focus = Some(field)));
        let middle = y + height / 2.0;
        let (hover, focus) = self
            .feedback
            .input_box(hint, (left + width / 2.0, middle), focused);
        let edge = tint(tint([68; 3], [86; 3], hover), self.accent, focus);
        let fill = tint(tint([39; 3], [46; 3], hover), [50; 3], focus);
        self.canvas.fill(rect, 10.0, edge);
        let inner = [left + 1.0, y + 1.0, width - 2.0, height - 2.0];
        self.canvas.fill(inner, 9.0, fill);
        let value = state.text(field);
        let shown = if masked {
            Zeroizing::new("•".repeat(value.chars().count()))
        } else {
            Zeroizing::new(value.to_owned())
        };
        let room = width - 28.0;
        if shown.is_empty() && !focused {
            self.canvas
                .left(hint, (left + 14.0, middle, room), (12.5, [185; 3]))?;
        } else {
            // Keep the end of a long text, where typing happens, in view.
            let mut visible = shown.as_str();
            while self.measure(visible, 13.0)? > room {
                let mut rest = visible.chars();
                rest.next();
                visible = rest.as_str();
            }
            self.canvas
                .left(visible, (left + 14.0, middle, room + 4.0), (13.0, WHITE))?;
            if focused {
                let end = left + 15.0 + self.measure(visible, 13.0)?;
                self.canvas.fill([end, middle - 8.0, 1.5, 16.0], 0.0, WHITE);
            }
        }
        if focused {
            *self.submit = Some(submit);
        }
        Ok(())
    }

    /// A list row's background, brighter under the pointer.
    pub fn row(&mut self, rect: Rect, action: Action) -> bool {
        let hovered = self.hit(rect, action);
        self.canvas
            .fill(rect, 10.0, if hovered { [34; 3] } else { [20; 3] });
        hovered
    }
}
