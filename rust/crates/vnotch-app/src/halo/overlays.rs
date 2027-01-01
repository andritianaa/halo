//! What Halo floats over the desktop: messages, the accent chooser, the mouse spotlight, the
//! colour picker, the area selector and the cover of a locked keyboard. Drawn with the notch's own canvas, in its black style.
use super::layer::{self, Hole, Input, Layer, Solid};
use crate::{
    Result,
    canvas::{Color, WHITE, layout_count},
    text::Font,
};
use halo_core::overlay::Rect;
use halo_modules::{
    accent::Chooser,
    colorpicker::{Format, Rgb},
    spotlight::{SPOT_CLOSE, SpotlightHandle},
};
use halo_platform::{
    Monitor,
    capture::{self, Image},
    hooks::{HookThread, InputLock, MouseEvent, RELEASED},
};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::Receiver,
    },
    time::{Duration, Instant},
};

const INK: Color = [0; 3];
const MUTED: Color = [160; 3];
const SELECTED: Color = [70; 3];
/// The choice in force: the pale pill and the dark text of the settings window.
const CHOSEN: Color = [215, 217, 222];
/// A key already pressed: the green of the switches.
const LIT: Color = crate::settings_view::SWITCH_ON;
const ON_CHOSEN: Color = [28; 3];
/// The bar of choices above the area selector, and the line of help under it.
const BAR: f64 = 46.0;
const BELOW_BAR: f64 = BELOW_NOTCH + BAR + 10.0;
/// Distance from the top of the screen that clears the notch.
const BELOW_NOTCH: f64 = 56.0;
const MESSAGE_TIME: Duration = Duration::from_secs(5);
/// Longer: there is something to click.
const SAVED_TIME: Duration = Duration::from_secs(8);
const FADE: Duration = Duration::from_millis(180);
/// Lets Windows remove the selector from the screen before the capture starts.
const SETTLE: Duration = Duration::from_millis(180);
/// The click that opened a tool must not also be its first pick.
const ARMING: Duration = Duration::from_millis(150);
/// The search closes and gives the keyboard back to the window before it.
const SEARCH_LEAVES: Duration = Duration::from_millis(600);
/// The least Windows still counts as something under the pointer.
const FAINT: f64 = 1.0 / 255.0;
const MINIMUM_AREA: i32 = 4;
const ESCAPE: i32 = 0x1B;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    Screenshot,
    Video,
}

/// What the area selector says.
pub struct Words {
    pub hint: String,
    /// Picture, video, and the whole screen. Without them the purpose is settled.
    pub choices: Option<[String; 3]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Choice {
    Take(Purpose),
    Everything,
}

const CHOICES: [Choice; 3] = [
    Choice::Take(Purpose::Screenshot),
    Choice::Take(Purpose::Video),
    Choice::Everything,
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outcome {
    Picked(Rgb),
    Selected(Purpose, Rect),
}

#[derive(Default)]
pub struct Overlays {
    fonts: HashMap<u32, Font>,
    message: Option<(Layer, Instant)>,
    /// The file the message is about; a click on the message shows it.
    saved: Option<PathBuf>,
    chooser: Option<(Layer, Chooser)>,
    spotlight: Option<Spotlight>,
    picker: Option<Picker>,
    region: Option<Region>,
    selected: Option<(Purpose, Rect, Instant)>,
    mop: Option<Mop>,
}

struct Spotlight {
    dim: Solid,
    ring: Layer,
    opened: Instant,
    pressed: bool,
}

/// The keyboard and the mouse are locked while the user cleans them.
struct Mop {
    lock: InputLock,
    /// Belongs to the cover, so it goes first.
    card: Layer,
    cover: Solid,
    area: Rect,
    /// The number of lit keys on the card.
    drawn: Option<u8>,
    started: Instant,
    /// The window that was active before the cover, once the cover took its place.
    before: Option<windows_sys::Win32::Foundation::HWND>,
    words: MopWords,
}

pub struct MopWords {
    pub title: String,
    pub hint: String,
    pub keys: [String; 3],
}

struct Picker {
    layer: Layer,
    capture: Arc<AtomicBool>,
    _hook: HookThread,
    clicks: Receiver<MouseEvent>,
    started: Instant,
    format: Format,
}

struct Region {
    purpose: Purpose,
    screen: Rect,
    scale: f64,
    dim: Solid,
    /// Takes the pointer, in front of everything and too faint to be seen: the notch and the
    /// settings are not darkened, but an area can start over them.
    catch: Solid,
    frame: Solid,
    area: Option<Rect>,
    label: Layer,
    bar: Layer,
    /// Where each choice was drawn, on the screen.
    spots: Vec<Rect>,
    start: Option<(i32, i32)>,
    words: Words,
}

fn cursor() -> (i32, i32) {
    halo_platform::cursor_pos().unwrap_or_default()
}

/// The monitor under a point: its whole area, and its display scale.
fn screen_at((x, y): (i32, i32)) -> (Rect, f64) {
    let monitor = halo_platform::monitors()
        .into_iter()
        .find(|monitor| monitor.work_area.contains(x, y))
        .unwrap_or_else(|| halo_platform::monitor_for(0));
    let Monitor {
        work_area, scale, ..
    } = monitor;
    let area = halo_capture::screenshot::monitor_bounds()
        .into_iter()
        .find(|bounds| bounds.contains(work_area.x, work_area.y))
        .unwrap_or(work_area);
    (area, f64::from(scale))
}

fn smooth(value: f64) -> f64 {
    let value = value.clamp(0.0, 1.0);
    value * value * (3.0 - 2.0 * value)
}

fn round(value: f64) -> i32 {
    vnotch_core::platform::round_to_i32_ties_even(value)
}

/// The rectangle between two corners dragged in any direction, or `None` for a mere click.
fn dragged((ax, ay): (i32, i32), (bx, by): (i32, i32)) -> Option<Rect> {
    let area = Rect::new(ax.min(bx), ay.min(by), (ax - bx).abs(), (ay - by).abs());
    (area.w >= MINIMUM_AREA && area.h >= MINIMUM_AREA).then_some(area)
}

/// Keeps the magnifier beside the cursor and inside the screen.
fn beside(
    (x, y): (i32, i32),
    (width, height): (i32, i32),
    (screen, gap): (Rect, i32),
) -> (i32, i32) {
    let place = |at: i32, size: i32, end: i32| {
        if at + gap + size > end {
            at - gap - size
        } else {
            at + gap
        }
    };
    (
        place(x, width, screen.x + screen.w),
        place(y, height, screen.y + screen.h),
    )
}

fn font(fonts: &mut HashMap<u32, Font>, scale: f64) -> Result<&mut Font> {
    let dpi = round(96.0 * scale).max(96).unsigned_abs();
    Ok(match fonts.entry(dpi) {
        std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
        std::collections::hash_map::Entry::Vacant(entry) => entry.insert(Font::new(dpi)?),
    })
}

/// A black pill with one line of text, as wide as the text needs.
/// The message about a saved file, with what a click on it does.
fn saved_pill(font: &mut Font, scale: f64, (text, open): (&str, &str)) -> Result<image::RgbaImage> {
    let long = (font.label(text, 13.5)?.advance / scale).min(560.0) + 4.0;
    let button = font.label(open, 12.5)?.advance / scale + 26.0;
    let width = 20.0 + long + 14.0 + button + 7.0;
    layer::card((width, 42.0), (21.0, INK), (font, scale), |canvas| {
        canvas.left(text, (20.0, 21.0, long), (13.5, WHITE))?;
        let left = width - 7.0 - button;
        canvas.fill([left, 7.0, button, 28.0], 14.0, CHOSEN);
        canvas.left(open, (left + 13.0, 21.0, button), (12.5, ON_CHOSEN))
    })
}

fn pill(font: &mut Font, scale: f64, text: &str) -> Result<image::RgbaImage> {
    let width = (font.label(text, 13.5)?.advance / scale).min(520.0) + 40.0;
    layer::card((width, 38.0), (19.0, INK), (font, scale), |canvas| {
        canvas.left(text, (20.0, 19.0, width - 40.0), (13.5, WHITE))
    })
}

/// The choices side by side on a black pill, and where each one lies in the picture.
fn choices(
    font: &mut Font,
    scale: f64,
    (words, purpose, hovered): (&[String; 3], Purpose, Option<Choice>),
) -> Result<(image::RgbaImage, Vec<Rect>)> {
    let mut places = Vec::new();
    let mut x = 5.0;
    for (choice, word) in CHOICES.into_iter().zip(words) {
        if choice == Choice::Everything {
            x += 11.0;
        }
        let width = font.label(word, 13.5)?.advance / scale + 32.0;
        places.push((choice, word, [x, 5.0, width, BAR - 10.0]));
        x += width;
    }
    let image = layer::card((x + 5.0, BAR), (BAR / 2.0, INK), (font, scale), |canvas| {
        for (choice, word, at) in &places {
            let [x, y, width, height] = *at;
            if *choice == Choice::Everything {
                canvas.fill([x - 6.0, 14.0, 1.0, BAR - 28.0], 0.0, SELECTED);
            }
            let color = if *choice == Choice::Take(purpose) {
                canvas.fill(*at, height / 2.0, CHOSEN);
                ON_CHOSEN
            } else {
                if hovered == Some(*choice) {
                    canvas.fill(*at, height / 2.0, SELECTED);
                }
                WHITE
            };
            canvas.label(word, (x + width / 2.0, y + height / 2.0), (13.5, color))?;
        }
        Ok(())
    })?;
    let spots = places
        .iter()
        .map(|(_, _, at)| {
            let [x, y, width, height] = at.map(|value| round(value * scale));
            Rect::new(x, y, width, height)
        })
        .collect();
    Ok((image, spots))
}

/// The smallest rectangle around every screen.
fn around(screens: &[Rect]) -> Option<Rect> {
    let left = screens.iter().map(|screen| screen.x).min()?;
    let top = screens.iter().map(|screen| screen.y).min()?;
    let right = screens.iter().map(|screen| screen.x + screen.w).max()?;
    let bottom = screens.iter().map(|screen| screen.y + screen.h).max()?;
    Some(Rect::new(left, top, right - left, bottom - top))
}

/// What to press to end the lock, with the keys already pressed lit.
fn mop_card(
    font: &mut Font,
    scale: f64,
    (words, lit): (&MopWords, u8),
) -> Result<image::RgbaImage> {
    const GAP: f64 = 34.0;
    let mut width =
        |text: &str, size| -> Result<f64> { Ok(font.label(text, size)?.advance / scale) };
    let text = width(&words.title, 20.0)?.max(width(&words.hint, 13.5)?);
    let mut keys = Vec::new();
    for key in &words.keys {
        keys.push(width(key, 15.0)?.max(24.0) + 36.0);
    }
    let row = keys.iter().sum::<f64>() + 2.0 * GAP;
    let whole = text.max(row) + 72.0;
    layer::card((whole, 196.0), (26.0, INK), (font, scale), |canvas| {
        let middle = whole / 2.0;
        canvas.label(&words.title, (middle, 44.0), (20.0, WHITE))?;
        canvas.label(&words.hint, (middle, 74.0), (13.5, MUTED))?;
        let mut x = middle - row / 2.0;
        for (index, (key, width)) in words.keys.iter().zip(&keys).enumerate() {
            let on = index < usize::from(lit);
            let (back, ink) = if on {
                (LIT, ON_CHOSEN)
            } else {
                (SELECTED, WHITE)
            };
            canvas.fill([x, 108.0, *width, 48.0], 12.0, back);
            canvas.label(key, (x + width / 2.0, 132.0), (15.0, ink))?;
            x += width;
            if index < 2 {
                canvas.label("→", (x + GAP / 2.0, 132.0), (15.0, MUTED))?;
                x += GAP;
            }
        }
        Ok(())
    })
}

/// The bar and its line of help, as the area selector shows them.
#[cfg(test)]
pub fn sample(
    scale: f64,
    (choices_, hint): (&[String; 3], &str),
    purpose: Purpose,
) -> Result<[image::RgbaImage; 2]> {
    let mut fonts = HashMap::new();
    let font = font(&mut fonts, scale)?;
    let (bar, _) = choices(font, scale, (choices_, purpose, None))?;
    Ok([bar, pill(font, scale, hint)?])
}

fn centered(screen: Rect, width: u32, top: f64) -> (i32, i32) {
    let width = i32::try_from(width).unwrap_or(screen.w);
    (screen.x + (screen.w - width) / 2, screen.y + round(top))
}

impl Overlays {
    /// Something moves with the pointer, so the caller should come back every frame.
    pub fn active(&self) -> bool {
        self.spotlight.is_some()
            || self.picker.is_some()
            || self.region.is_some()
            || self.selected.is_some()
            || self.mop.is_some()
            || self
                .message
                .as_ref()
                .is_some_and(|(_, until)| until.saturating_duration_since(Instant::now()) < FADE)
    }

    /// The user is picking a colour or an area of the screen.
    pub fn choosing(&self) -> bool {
        self.picker.is_some() || self.region.is_some() || self.selected.is_some()
    }

    /// Shows a message on the screen, left out of the recording under way.
    pub fn say(&mut self, text: &str, recording: bool) -> Result<()> {
        let (screen, scale) = screen_at(cursor());
        let image = pill(font(&mut self.fonts, scale)?, scale, text)?;
        let before = self.message.take();
        let mut layer = match before {
            Some((layer, _)) if self.saved.is_none() => layer,
            _ => Layer::new()?,
        };
        self.saved = None;
        layer.hide_from_captures(recording);
        layer.present(
            &image,
            centered(screen, image.width(), BELOW_NOTCH * scale),
            1.0,
        )?;
        self.message = Some((layer, Instant::now() + MESSAGE_TIME));
        Ok(())
    }

    /// Says that `file` is saved; `open` is what the message offers to do.
    pub fn say_saved(
        &mut self,
        (text, open): (&str, &str),
        file: PathBuf,
        recording: bool,
    ) -> Result<()> {
        let (screen, scale) = screen_at(cursor());
        let image = saved_pill(font(&mut self.fonts, scale)?, scale, (text, open))?;
        (self.message, self.saved) = (None, None);
        let mut layer = Layer::button()?;
        layer.hide_from_captures(recording);
        layer.present(
            &image,
            centered(screen, image.width(), BELOW_NOTCH * scale),
            1.0,
        )?;
        self.message = Some((layer, Instant::now() + SAVED_TIME));
        self.saved = Some(file);
        Ok(())
    }

    /// The file whose message was just clicked. The message goes away.
    pub fn clicked(&mut self) -> Option<PathBuf> {
        if !layer::take_click() {
            return None;
        }
        let file = self.saved.take()?;
        self.message = None;
        Some(file)
    }

    pub fn choose(&mut self, chooser: &Chooser) -> Result<()> {
        if !chooser.visible {
            self.chooser = None;
            return Ok(());
        }
        if self
            .chooser
            .as_ref()
            .is_some_and(|(_, shown)| shown == chooser)
        {
            return Ok(());
        }
        let (screen, scale) = screen_at(cursor());
        let width = 16.0 + 40.0 * layout_count(chooser.options.len());
        let font = font(&mut self.fonts, scale)?;
        let image = layer::card((width, 52.0), (18.0, INK), (font, scale), |canvas| {
            for (index, letter) in chooser.options.iter().enumerate() {
                let x = 8.0 + 40.0 * layout_count(index);
                if index == chooser.index {
                    canvas.fill([x + 2.0, 8.0, 36.0, 36.0], 11.0, SELECTED);
                }
                canvas.label(&letter.to_string(), (x + 20.0, 26.0), (19.0, WHITE))?;
            }
            Ok(())
        })?;
        let mut layer = match self.chooser.take() {
            Some((layer, _)) => layer,
            None => Layer::new()?,
        };
        layer.present(
            &image,
            centered(screen, image.width(), BELOW_NOTCH * scale),
            1.0,
        )?;
        self.chooser = Some((layer, chooser.clone()));
        Ok(())
    }

    pub fn start_picker(&mut self, format: Format) -> Result<()> {
        if self.picker.is_some() || self.region.is_some() {
            return Ok(());
        }
        let layer = Layer::new()?;
        let capture = Arc::new(AtomicBool::new(true));
        let (hook, clicks) = halo_platform::hooks::mouse(Arc::clone(&capture));
        self.picker = Some(Picker {
            layer,
            capture,
            _hook: hook,
            clicks,
            started: Instant::now(),
            format,
        });
        Ok(())
    }

    pub fn start_region(&mut self, purpose: Purpose, words: Words) -> Result<()> {
        if self.picker.is_some() || self.region.is_some() {
            return Ok(());
        }
        layer::clear_input();
        let (screen, scale) = screen_at(cursor());
        let mut region = Region {
            purpose,
            screen,
            scale,
            dim: Solid::new(false, [0; 3])?,
            catch: Solid::new(true, [0; 3])?,
            frame: Solid::new(false, WHITE)?,
            area: None,
            label: Layer::new()?,
            bar: Layer::new()?,
            spots: Vec::new(),
            start: None,
            words,
        };
        region.catch.show(screen, Hole::None, FAINT);
        region.draw(None, &mut self.fonts)?;
        self.region = Some(region);
        Ok(())
    }

    /// Locks the keyboard and the mouse. False when Windows refuses.
    pub fn start_mop(&mut self, words: MopWords) -> Result<bool> {
        if self.mop.is_some() {
            return Ok(true);
        }
        // The windows first: nothing may fail once the lock is on.
        let (cover, card) = (Solid::new(true, [0; 3])?, Layer::new()?);
        card.keep_above(&cover);
        let Some(lock) = InputLock::new() else {
            return Ok(false);
        };
        (self.picker, self.region) = (None, None);
        self.mop = Some(Mop {
            lock,
            cover,
            area: Rect::new(0, 0, 0, 0),
            card,
            drawn: None,
            started: Instant::now(),
            before: None,
            words,
        });
        Ok(true)
    }

    fn tick_mop(&mut self) -> Result<()> {
        let Some(mop) = &mut self.mop else {
            return Ok(());
        };
        let step = mop.lock.step();
        // Esc never reaches Windows under the lock. If it does, the lock does not hold.
        if step == RELEASED
            || mop.started.elapsed() > SEARCH_LEAVES && halo_platform::key_down(ESCAPE)
        {
            let before = mop.before;
            self.mop = None;
            if let Some(before) = before {
                layer::reactivate(before);
            }
            return Ok(());
        }
        if mop.before.is_none() && mop.started.elapsed() > SEARCH_LEAVES {
            mop.before = mop.cover.activate();
        }
        if mop.drawn != Some(step) {
            let (screen, scale) = screen_at(cursor());
            let screens = halo_capture::screenshot::monitor_bounds();
            mop.area = around(&screens).unwrap_or(screen);
            let image = mop_card(font(&mut self.fonts, scale)?, scale, (&mop.words, step))?;
            let height = i32::try_from(image.height())?;
            let (x, _) = centered(screen, image.width(), 0.0);
            mop.card
                .present(&image, (x, screen.y + (screen.h - height) / 2), 1.0)?;
            mop.drawn = Some(step);
        }
        mop.cover.shade(mop.area, Hole::None, 0.86);
        layer::keep_picture_in_front(&mop.card);
        Ok(())
    }

    /// Advances everything on screen by one step.
    pub fn tick(
        &mut self,
        spotlight: &SpotlightHandle,
        (radius, dim): (f64, f64),
    ) -> Result<Option<Outcome>> {
        if let Err(error) = self.tick_mop() {
            // A lock nobody can see would look like a frozen PC.
            self.mop = None;
            return Err(error);
        }
        self.tick_message()?;
        self.tick_spotlight(spotlight, (radius, dim))?;
        if let Some(picked) = self.tick_picker()? {
            return Ok(Some(picked));
        }
        self.tick_region()?;
        if let Some((purpose, area, since)) = self.selected
            && since.elapsed() >= SETTLE
        {
            self.selected = None;
            return Ok(Some(Outcome::Selected(purpose, area)));
        }
        Ok(None)
    }

    fn tick_message(&mut self) -> Result<()> {
        if self
            .message
            .as_ref()
            .is_some_and(|(_, until)| Instant::now() >= *until)
        {
            (self.message, self.saved) = (None, None);
        }
        Ok(())
    }

    fn tick_spotlight(
        &mut self,
        handle: &SpotlightHandle,
        (radius, dim): (f64, f64),
    ) -> Result<()> {
        let now = Instant::now();
        let Some(until) = handle.get().active_until.filter(|until| now < *until) else {
            self.spotlight = None;
            return Ok(());
        };
        let pressed = halo_platform::key_down(1) || halo_platform::key_down(2);
        if self.spotlight.is_none() {
            self.spotlight = Some(Spotlight {
                dim: Solid::new(false, [0; 3])?,
                ring: Layer::new()?,
                opened: now,
                // A button already held while shaking is not a click.
                pressed,
            });
        }
        let Some(view) = &mut self.spotlight else {
            return Ok(());
        };
        if pressed && !view.pressed {
            handle.close_soon();
        }
        view.pressed = pressed;
        let (x, y) = cursor();
        let (screen, scale) = screen_at((x, y));
        let open = smooth(now.duration_since(view.opened).as_secs_f64() / 0.28);
        let left = until.saturating_duration_since(now).as_secs_f64();
        let close = smooth(1.0 - left / SPOT_CLOSE.as_secs_f64());
        let visible = open * (1.0 - close);
        let radius = radius * scale * (1.0 + 1.2 * (1.0 - open) + 0.5 * close);
        let hole = Hole::Circle {
            x,
            y,
            radius: round(radius),
        };
        let image = ring(radius, 3.0 * scale);
        let half = i32::try_from(image.width() / 2)?;
        view.ring.present(&image, (x - half, y - half), visible)?;
        view.dim.shade(screen, hole, dim * visible);
        Ok(())
    }

    fn tick_picker(&mut self) -> Result<Option<Outcome>> {
        let Some(picker) = &mut self.picker else {
            return Ok(None);
        };
        let mut done = halo_platform::key_down(ESCAPE).then_some(None);
        while let Ok(event) = picker.clicks.try_recv() {
            if picker.started.elapsed() < ARMING {
                continue;
            }
            done = Some(match event {
                MouseEvent::LeftDown { x, y } => capture::pixel(x, y),
                MouseEvent::RightDown { .. } => None,
            });
        }
        if let Some(color) = done {
            picker.capture.store(false, Ordering::Relaxed);
            self.picker = None;
            return Ok(color.map(|(r, g, b)| Outcome::Picked(Rgb(r, g, b))));
        }
        let (x, y) = cursor();
        let (screen, scale) = screen_at((x, y));
        // The magnifier sits beside the cursor, so it never photographs itself.
        let Some(sample) = capture::grab(Rect::new(x - 4, y - 4, 9, 9)) else {
            return Ok(None);
        };
        let image = magnifier(
            font(&mut self.fonts, scale)?,
            scale,
            (&sample, picker.format),
        )?;
        let size = (
            i32::try_from(image.width())?,
            i32::try_from(image.height())?,
        );
        let at = beside((x, y), size, (screen, round(24.0 * scale)));
        picker.layer.present(&image, at, 1.0)?;
        Ok(None)
    }

    fn tick_region(&mut self) -> Result<()> {
        let mut finished = halo_platform::key_down(ESCAPE).then_some(None);
        let Some(region) = &mut self.region else {
            return Ok(());
        };
        let mut moved = false;
        while let Some(input) = layer::take_input() {
            match input {
                Input::Press => match region.choice(cursor()) {
                    Some(Choice::Take(purpose)) => region.purpose = purpose,
                    Some(Choice::Everything) => finished = Some(Some(region.screen)),
                    None => region.start = Some(cursor()),
                },
                Input::Move => {}
                Input::Release => {
                    if let Some(start) = region.start.take() {
                        finished = Some(dragged(start, cursor()));
                    }
                }
                Input::Cancel => finished = Some(None),
            }
            moved = true;
        }
        if let Some(area) = finished {
            let purpose = region.purpose;
            self.region = None;
            self.selected = area.map(|area| (purpose, area, Instant::now()));
            return Ok(());
        }
        if moved {
            let area = region.start.and_then(|start| dragged(start, cursor()));
            region.draw(area, &mut self.fonts)?;
        }
        region.order();
        Ok(())
    }
}

impl Region {
    fn choice(&self, (x, y): (i32, i32)) -> Option<Choice> {
        let spot = self.spots.iter().position(|spot| spot.contains(x, y))?;
        CHOICES.get(spot).copied()
    }

    /// The veil behind the windows of Halo, the words and the choices in front of them.
    fn order(&self) {
        let hole = self.area.map_or(Hole::None, Hole::Box);
        self.dim.shade(self.screen, hole, 0.45);
        layer::keep_in_front(&self.catch, &[&self.label, &self.bar]);
    }

    /// The bar leaves while an area is being dragged: it may be in the way.
    fn draw_bar(&mut self, dragging: bool, fonts: &mut HashMap<u32, Font>) -> Result<()> {
        let Some(words) = &self.words.choices else {
            return Ok(());
        };
        let hovered = self.choice(cursor());
        let font = font(fonts, self.scale)?;
        let (image, spots) = choices(font, self.scale, (words, self.purpose, hovered))?;
        let (left, top) = centered(self.screen, image.width(), BELOW_NOTCH * self.scale);
        self.spots = spots
            .into_iter()
            .map(|spot| Rect::new(left + spot.x, top + spot.y, spot.w, spot.h))
            .collect();
        let visible = if dragging { 0.0 } else { 1.0 };
        self.bar.present(&image, (left, top), visible)
    }

    fn draw(&mut self, area: Option<Rect>, fonts: &mut HashMap<u32, Font>) -> Result<()> {
        self.draw_bar(area.is_some(), fonts)?;
        self.area = area;
        let text = area.map_or_else(
            || self.words.hint.clone(),
            |area| format!("{} × {}", area.w, area.h),
        );
        let image = pill(font(fonts, self.scale)?, self.scale, &text)?;
        let gap = round(8.0 * self.scale);
        let at = match area {
            Some(area) => {
                let border = round(2.0 * self.scale).max(1);
                let outer = Rect::new(
                    area.x - border,
                    area.y - border,
                    area.w + 2 * border,
                    area.h + 2 * border,
                );
                self.frame.show(outer, Hole::Box(area), 1.0);
                let height = i32::try_from(image.height())?;
                let above = outer.y - gap - height;
                (
                    area.x,
                    if above < self.screen.y {
                        area.y + gap
                    } else {
                        above
                    },
                )
            }
            None => {
                let top = if self.words.choices.is_some() {
                    BELOW_BAR
                } else {
                    BELOW_NOTCH
                };
                centered(self.screen, image.width(), top * self.scale)
            }
        };
        self.label.present(&image, at, 1.0)
    }
}

/// A smooth white circle that hides the hard edge Windows gives the cut-out.
fn ring(radius: f64, thickness: f64) -> image::RgbaImage {
    let half = (radius + thickness).ceil();
    let side = crate::canvas::pixel_bound(half * 2.0).max(1);
    image::RgbaImage::from_fn(side, side, |x, y| {
        let distance = (f64::from(x) + 0.5 - half).hypot(f64::from(y) + 0.5 - half);
        let coverage = (thickness / 2.0 + 0.5 - (distance - radius).abs()).clamp(0.0, 1.0);
        image::Rgba([crate::render::byte(255.0 * coverage); 4])
    })
}

fn magnifier(
    font: &mut Font,
    scale: f64,
    (sample, format): (&Image, Format),
) -> Result<image::RgbaImage> {
    const CELL: f64 = 16.0;
    let (cells, _) = sample.rgba.as_chunks::<4>();
    let center = cells.get(cells.len() / 2).copied().unwrap_or_default();
    let color = [center[0], center[1], center[2]];
    let text = Rgb(color[0], color[1], color[2]).format(format);
    layer::card((168.0, 200.0), (18.0, INK), (font, scale), |canvas| {
        for (index, [r, g, b, _]) in cells.iter().enumerate() {
            let x = 12.0 + CELL * layout_count(index % 9);
            let y = 12.0 + CELL * layout_count(index / 9);
            canvas.fill([x, y, CELL, CELL], 0.0, [*r, *g, *b]);
        }
        let middle = 12.0 + 4.0 * CELL;
        let outline = [middle - 1.0, middle - 1.0, CELL + 2.0, CELL + 2.0];
        canvas.rounded_ring(outline, 3.0, (2.0, WHITE));
        canvas.fill([12.0, 167.0, 20.0, 20.0], 6.0, MUTED);
        canvas.fill([13.0, 168.0, 18.0, 18.0], 5.0, color);
        canvas.left(&text, (40.0, 177.0, 116.0), (12.5, WHITE))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn areas_can_be_dragged_in_any_direction_but_a_click_is_not_one() {
        let area = Some(Rect::new(10, 20, 30, 40));
        assert_eq!(dragged((10, 20), (40, 60)), area);
        assert_eq!(dragged((40, 60), (10, 20)), area);
        assert_eq!(dragged((10, 20), (12, 60)), None);
    }

    #[test]
    fn each_choice_has_its_own_place_on_the_bar() -> Result<()> {
        let words = ["Image", "Video", "Full screen"].map(String::from);
        for scale in [1.0, 1.5, 2.0] {
            let mut fonts = HashMap::new();
            let font = font(&mut fonts, scale)?;
            let (image, spots) = choices(font, scale, (&words, Purpose::Video, None))?;
            assert_eq!(spots.len(), CHOICES.len());
            assert!(
                spots
                    .windows(2)
                    .all(|pair| pair[0].x + pair[0].w <= pair[1].x + 1)
            );
            let shade = |spot: &Rect| -> Result<[u8; 4]> {
                let x = u32::try_from(spot.x + round(10.0 * scale))?;
                Ok(image.get_pixel(x, image.height() / 2).0)
            };
            assert_eq!(shade(&spots[0])?, [0, 0, 0, 255]);
            assert_eq!(
                shade(&spots[1])?,
                [215, 217, 222, 255],
                "the choice in force"
            );
        }
        Ok(())
    }

    #[test]
    fn the_cover_goes_around_every_screen() {
        let screens = [
            Rect::new(0, 0, 1920, 1080),
            Rect::new(-1280, 200, 1280, 1024),
        ];
        assert_eq!(around(&screens), Some(Rect::new(-1280, 0, 3200, 1224)));
        assert_eq!(around(&[]), None);
    }

    #[test]
    fn the_card_of_the_lock_lights_the_keys_pressed() -> Result<()> {
        for scale in [1.0, 1.5] {
            let mut font = Font::new(if scale > 1.0 { 144 } else { 96 })?;
            let text = r"Enregistrement audio sauvegardé · Documents\Halo\Enregistrements audio";
            let image = saved_pill(&mut font, scale, (text, "Ouvrir le dossier"))?;
            assert!(f64::from(image.width()) < 760.0 * scale);
            if let Some(folder) = std::env::var_os("HALO_MOP_PICTURE") {
                image.save(std::path::Path::new(&folder).join(format!("saved-{scale}.png")))?;
            }
        }
        let words = MopWords {
            title: "Clavier et souris bloqués".into(),
            hint: "Pour débloquer, appuyez sur ces touches l’une après l’autre".into(),
            keys: ["Ctrl", "Maj", "Échap"].map(String::from),
        };
        for scale in [1.0, 1.5] {
            let mut fonts = HashMap::new();
            let font = font(&mut fonts, scale)?;
            let green = |image: &image::RgbaImage| {
                let [r, g, b] = LIT;
                image.pixels().filter(|p| p.0 == [r, g, b, 255]).count()
            };
            let none = mop_card(font, scale, (&words, 0))?;
            let two = mop_card(font, scale, (&words, 2))?;
            if let Some(folder) = std::env::var_os("HALO_MOP_PICTURE") {
                two.save(std::path::Path::new(&folder).join(format!("mop-{scale}.png")))?;
            }
            assert_eq!(green(&none), 0);
            assert!(green(&two) > 1000);
            assert_eq!(none.dimensions(), two.dimensions());
        }
        Ok(())
    }

    #[test]
    fn the_magnifier_flips_at_the_screen_edges() {
        let screen = (Rect::new(0, 0, 1000, 800), 24);
        assert_eq!(beside((100, 100), (168, 200), screen), (124, 124));
        assert_eq!(beside((990, 790), (168, 200), screen), (798, 566));
    }

    #[test]
    fn overlays_draw_at_every_display_scale() -> Result<()> {
        for scale in [1.0, 1.5, 2.0] {
            let mut fonts = HashMap::new();
            let font = font(&mut fonts, scale)?;
            let text = pill(font, scale, "Halo")?;
            assert!(text.pixels().any(|pixel| pixel.0[0] > 200), "text is drawn");
            let sample = Image {
                width: 9,
                height: 9,
                rgba: [200, 30, 60, 255].repeat(81),
            };
            let zoom = magnifier(font, scale, (&sample, Format::Hex))?;
            let at = crate::canvas::pixel_bound(20.0 * scale);
            assert_eq!(zoom.get_pixel(at, at).0, [200, 30, 60, 255]);
        }
        let circle = ring(20.0, 3.0);
        assert_eq!(
            circle.get_pixel(circle.width() / 2, circle.height() / 2).0,
            [0; 4]
        );
        Ok(())
    }
}
