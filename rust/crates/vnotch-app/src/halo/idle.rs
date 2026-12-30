//! The closed notch while nothing plays: two or three small readings side by side, or one
//! above the other when the notch stands on a side of the screen.
use super::page::{clock, icons};
use crate::{
    Result,
    canvas::{Canvas, Color, Target, WHITE},
    clock::Clip,
    motion::{Frame, MainView},
    text::Font,
    widgets::{Content, Widgets, calendar_culture, date_label, time_text, weather_enabled},
};
use image::{Rgba, RgbaImage, imageops};
use vnotch_core::{
    i18n::LocaleService, platform::NotchView, platform::round_to_i32_ties_even,
    power::weather_icon, settings::RestItem,
};
use windows_sys::Win32::Foundation::SYSTEMTIME;

/// Between two readings, between an icon and its value, and at both ends of the notch.
const GAP: f64 = 14.0;
const NEAR: f64 = 4.0;
const END: f64 = 14.0;
/// The privacy dot sits at the end of the notch.
const DOT: f64 = 32.0;
const ICON: f64 = 14.0;
const SIZE: f32 = 13.0;
/// The room of a task's or a device's name.
const NAME: f64 = 116.0;
/// The notch grows up to here for its readings; the middle one gives way first.
const LONGEST: f64 = 360.0;

/// Standing on a side: gaps, line heights and text sizes.
const STAND_GAP: f64 = 11.0;
const STAND_NEAR: f64 = 2.0;
const LINE: f64 = 12.0;
const TALL_LINE: f64 = 15.0;
const SMALL: f32 = 10.0;
/// Free space on both sides of a standing line.
const SIDE: f64 = 3.0;

/// Cells of `icons.png`, in the order of `icons.txt`.
mod cell {
    pub const TIMER: u32 = 0;
    pub const LIST: u32 = 1;
    pub const CPU: u32 = 14;
    pub const MEMORY: u32 = 15;
    pub const CIRCLE: u32 = 38;
    pub const DOWN: u32 = 42;
    pub const BELL: u32 = 49;
    pub const BATTERY: u32 = 53;
    pub const VOLUME: u32 = 54;
    pub const CHARGING: u32 = 57;
}

/// The headphones in the icons of the Bluetooth menu.
const HEADPHONES: u32 = 1;

/// What is read only while the closed notch shows it.
#[derive(Default)]
pub struct Data {
    /// The headset's name, and its battery when it says it.
    pub headset: Option<(String, Option<String>)>,
    /// The subscription's place in the icons, and its percentage.
    pub usage: Option<(u32, f64)>,
    /// Halo looks for the next reminder.
    pub watching: bool,
    last: Vec<Reading>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mark {
    Tool(u32),
    Weather(&'static str),
    Headset,
    Subscription(u32),
}

/// One reading, ready to be drawn.
#[derive(Clone, Debug, PartialEq)]
struct Reading {
    place: usize,
    item: RestItem,
    mark: Option<Mark>,
    text: String,
    /// The widest value it can take, so that nothing moves when a number changes.
    widest: String,
    /// The value cut for a standing notch. A name has none: it is turned instead.
    lines: Vec<String>,
}

impl Reading {
    fn new(item: RestItem, mark: Option<Mark>, text: String) -> Self {
        Self {
            place: 0,
            item,
            mark,
            lines: vec![text.clone()],
            text,
            widest: String::new(),
        }
    }

    fn within(mut self, widest: String) -> Self {
        self.widest = widest;
        self
    }

    fn cut(mut self, lines: Vec<String>) -> Self {
        self.lines = lines;
        self
    }

    /// The roll of the digits, kept for what changes once a minute at most.
    fn flow(&self) -> Option<usize> {
        match self.item {
            RestItem::Time => Some(0),
            RestItem::Weather => Some(1),
            _ => None,
        }
    }
}

enum Found {
    Reading(Reading),
    /// There is nothing to show: no headset, no task.
    Nothing,
    /// The first value is on its way.
    Later,
}

fn percent(locale: &LocaleService, item: RestItem, mark: Mark, value: f64) -> Reading {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Clamped to a percentage"
    )]
    let value = value.clamp(0.0, 100.0).round() as u8;
    let text = |value| crate::bluetooth::percent(locale, value);
    Reading::new(item, Some(mark), text(value)).within(text(100))
}

/// A download rate in its shortest form, as a number and a unit.
fn rate(bytes: f64) -> (String, &'static str) {
    let kilo = (bytes.max(0.0) / 1024.0).round();
    if kilo < 1000.0 {
        return (format!("{kilo:.0}"), "KB/s");
    }
    let mega = bytes / 1_048_576.0;
    if mega < 99.95 {
        (format!("{mega:.1}"), "MB/s")
    } else {
        (format!("{mega:.0}"), "MB/s")
    }
}

/// The day and the month, with the day of the week where that is usual.
fn date(time: &SYSTEMTIME, locale: &LocaleService, weekday: bool) -> Result<String> {
    let name = locale.current_culture();
    let pattern = match name.get(..2) {
        Some("ja" | "zh") => "M月d日",
        Some("ko") => "M월 d일",
        _ if weekday => "ddd d MMM",
        _ => "d MMM",
    };
    date_label(time, &calendar_culture(&name), pattern)
}

/// The same for a standing notch, one above the other.
fn date_lines(time: &SYSTEMTIME, locale: &LocaleService) -> Result<Vec<String>> {
    let culture = calendar_culture(&locale.current_culture());
    Ok(vec![
        time.wDay.to_string(),
        date_label(time, &culture, "MMM")?,
    ])
}

fn time_reading(
    time: &SYSTEMTIME,
    locale: &LocaleService,
    (seconds, with_date): (bool, bool),
) -> Result<Reading> {
    let two = |value: u16| format!("{value:02}");
    let mut lines = vec![two(time.wHour), two(time.wMinute)];
    if seconds {
        lines.push(two(time.wSecond));
    }
    if with_date {
        lines.extend(date_lines(time, locale)?);
    }
    let text = time_text(time, (seconds, with_date))?;
    Ok(Reading::new(RestItem::Time, None, text).cut(lines))
}

/// The hour of a reminder of the coming day, the date of a later one.
fn due_label(due: i64, now: i64, locale: &LocaleService) -> Option<String> {
    let at = crate::settings_editor::local_system_time(due.saturating_mul(1000))?;
    Some(if due - now < 86_400 {
        format!("{:02}:{:02}", at.wHour, at.wMinute)
    } else {
        date(&at, locale, false).ok()?
    })
}

fn weather(view: &MainView) -> Option<Reading> {
    if !weather_enabled(&view.settings, false) {
        return None;
    }
    let forecast = view.forecast.as_ref()?;
    let mark = Mark::Weather(weather_icon(forecast.weather_code, forecast.is_day));
    let text = format!("{}°", forecast.temperature);
    Some(Reading::new(RestItem::Weather, Some(mark), text))
}

fn battery(view: &MainView, locale: &LocaleService) -> Option<Reading> {
    let reading = view.battery.reading()?;
    if !reading.has_battery || reading.percentage < 0 {
        return None;
    }
    let mark = if reading.is_charging {
        cell::CHARGING
    } else {
        cell::BATTERY
    };
    let value = f64::from(reading.percentage);
    Some(percent(locale, RestItem::Battery, Mark::Tool(mark), value))
}

fn system(view: &MainView, locale: &LocaleService, item: RestItem) -> Option<Reading> {
    let load = view.system.load()?;
    Some(match item {
        RestItem::Cpu => percent(locale, item, Mark::Tool(cell::CPU), load.cpu),
        RestItem::Memory => percent(locale, item, Mark::Tool(cell::MEMORY), load.memory),
        _ => {
            let (number, unit) = rate(load.down);
            Reading::new(
                item,
                Some(Mark::Tool(cell::DOWN)),
                format!("{number} {unit}"),
            )
            .within("99.9 MB/s".into())
            .cut(vec![number, unit.into()])
        }
    })
}

/// What comes from Halo's own tools.
fn tool(view: &MainView, locale: &LocaleService, item: RestItem) -> Option<Reading> {
    let data = &view.halo.data;
    let named = |mark, name: &str| {
        // A title may hold line breaks and runs of spaces.
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        Reading::new(item, Some(Mark::Tool(mark)), name).cut(Vec::new())
    };
    match item {
        RestItem::NextTask => data
            .tasks
            .first()
            .map(|task| named(cell::CIRCLE, &task.text)),
        RestItem::Tasks => (data.pending > 0).then(|| {
            Reading::new(item, Some(Mark::Tool(cell::LIST)), data.pending.to_string())
                .within("00".into())
        }),
        RestItem::Focus => {
            // A session in pause keeps its time.
            (data.focus_running || data.focus_progress > 0.0).then(|| {
                let left = clock(data.focus_seconds);
                Reading::new(item, Some(Mark::Tool(cell::TIMER)), left).within("00:00".into())
            })
        }
        RestItem::Reminder => {
            let reminder = data.reminder.as_ref()?;
            let now = crate::usage_view::now_seconds().ok()?;
            let when = due_label(reminder.due, now, locale)?;
            let reading = named(cell::BELL, &format!("{when} {}", reminder.text));
            Some(reading.cut(vec![when]))
        }
        RestItem::Volume => data
            .volume
            .map(|level| percent(locale, item, Mark::Tool(cell::VOLUME), f64::from(level))),
        _ => None,
    }
}

fn find(
    item: RestItem,
    view: &MainView,
    (time, locale): (Option<&SYSTEMTIME>, &LocaleService),
) -> Result<Found> {
    let options = view.settings.notch_appearance();
    let reading = match item {
        RestItem::None => return Ok(Found::Nothing),
        RestItem::Time | RestItem::Date => {
            let Some(time) = time else {
                return Ok(Found::Later);
            };
            Some(if item == RestItem::Time {
                time_reading(time, locale, (options.show_seconds, options.show_date))?
            } else {
                Reading::new(item, None, date(time, locale, true)?).cut(date_lines(time, locale)?)
            })
        }
        // As before 1.0.2, a missing forecast leaves the place empty.
        RestItem::Weather => match weather(view) {
            Some(reading) => Some(reading),
            None => return Ok(Found::Later),
        },
        RestItem::Battery => battery(view, locale),
        RestItem::Cpu | RestItem::Memory | RestItem::Network => match system(view, locale, item) {
            Some(reading) => Some(reading),
            None => return Ok(Found::Later),
        },
        RestItem::Headset => view.idle.headset.as_ref().map(|(name, value)| match value {
            Some(value) => Reading::new(item, Some(Mark::Headset), value.clone())
                .within(crate::bluetooth::percent(locale, 100)),
            None => Reading::new(item, Some(Mark::Headset), name.clone()).cut(Vec::new()),
        }),
        RestItem::AiUsage => view
            .idle
            .usage
            .map(|(account, value)| percent(locale, item, Mark::Subscription(account), value)),
        _ if !view.halo.data.ready => return Ok(Found::Later),
        _ => tool(view, locale, item),
    };
    Ok(reading.map_or(Found::Nothing, Found::Reading))
}

/// The readings from left to right. When every chosen thing has nothing to show, the time
/// takes their place.
fn readings(
    view: &MainView,
    (time, locale): (Option<&SYSTEMTIME>, &LocaleService),
) -> Result<Vec<Reading>> {
    let items = view.settings.rest_items();
    let (mut found, mut waits) = (Vec::new(), false);
    for (place, item) in items.into_iter().enumerate() {
        match find(item, view, (time, locale))? {
            Found::Reading(mut reading) => {
                reading.place = place;
                found.push(reading);
            }
            Found::Later => waits = true,
            Found::Nothing => {}
        }
    }
    if found.is_empty()
        && !waits
        && view.settings.rests()
        && let Some(time) = time
    {
        found.push(time_reading(time, locale, (false, false))?);
    }
    Ok(found)
}

/// Leaves out the middle reading when the notch would become too long. Returns the length.
fn fit(readings: &mut Vec<Reading>, lengths: &mut Vec<f64>, (gap, room): (f64, f64)) -> f64 {
    let total = |lengths: &[f64]| {
        lengths.iter().sum::<f64>() + gap * crate::canvas::layout_count(lengths.len().max(1) - 1)
    };
    if total(lengths) > room
        && readings.len() > 1
        && let Some(middle) = readings.iter().position(|reading| reading.place == 1)
    {
        readings.remove(middle);
        lengths.remove(middle);
    }
    total(lengths)
}

impl MainView {
    /// The closed notch is showing its readings now, or would without a recording.
    pub fn idle_shown(&self) -> bool {
        let data = &self.settings;
        self.target() == NotchView::Compact
            && data.rests()
            && (!data.idle_hover_only || self.hovered)
            && data.idle_opacity > 0.0
            && !self.music.active()
            && !self.halo.recording()
    }

    pub fn idle_shows(&self, items: &[RestItem]) -> bool {
        self.idle_shown()
            && self
                .settings
                .rest_items()
                .iter()
                .any(|item| items.contains(item))
    }

    /// How often the readings may change, `None` when they come by themselves.
    pub fn idle_pace(&self) -> Option<std::time::Duration> {
        use RestItem::{
            AiUsage, Cpu, Focus, Headset, Memory, Network, NextTask, Reminder, Tasks, Volume,
        };
        if self.halo.data.focus_running && self.idle_shows(&[Focus]) {
            return Some(std::time::Duration::from_millis(500));
        }
        self.idle_shows(&[
            Cpu, Memory, Network, NextTask, Tasks, Focus, Reminder, Volume, Headset, AiUsage,
        ])
        .then_some(std::time::Duration::from_secs(1))
    }

    /// The seconds and the minutes have to be followed.
    pub fn idle_clock(&self) -> (bool, bool) {
        // The time also stands in for what has nothing to show.
        let minutes = self.idle_shows(&[RestItem::Time, RestItem::Date])
            || self.idle_shown() && self.settings.rest_chosen();
        let seconds = self.settings.idle_show_seconds && self.idle_shows(&[RestItem::Time]);
        (minutes, seconds)
    }

    /// Whether a reading other than the time changed since the last call.
    pub fn idle_changed(&mut self, locale: &LocaleService) -> Result<bool> {
        let now = readings(self, (None, locale))?;
        let changed = self.idle.last != now;
        self.idle.last = now;
        Ok(changed)
    }
}

/// The fonts, the ink and the scale shared by the readings of one frame.
struct Pen<'a> {
    text: &'a mut Font,
    glyphs: &'a mut Font,
    scale: f64,
    ink: Color,
}

impl Pen<'_> {
    fn advance(&mut self, text: &str, size: f32) -> Result<f64> {
        Ok(self.text.label(text, size)?.advance / self.scale)
    }

    fn mark_width(&mut self, mark: Mark) -> Result<f64> {
        Ok(match mark {
            Mark::Weather(glyph) => self.glyphs.label(glyph, SIZE)?.advance / self.scale,
            _ => ICON,
        })
    }

    /// Cuts a name to its room. A value is never cut.
    fn trim(&mut self, reading: &mut Reading) -> Result<()> {
        if matches!(reading.item, RestItem::NextTask | RestItem::Reminder)
            || reading.lines.is_empty()
        {
            reading.text = self
                .text
                .trimmed_string(&reading.text, NAME * self.scale, SIZE)?;
        }
        Ok(())
    }

    fn value_width(&mut self, reading: &Reading) -> Result<f64> {
        let value = self.advance(&reading.text, SIZE)?;
        Ok(value.max(self.advance(&reading.widest, SIZE)?))
    }

    fn width(&mut self, reading: &Reading) -> Result<f64> {
        let mark = match reading.mark {
            Some(mark) => self.mark_width(mark)? + NEAR,
            None => 0.0,
        };
        Ok(mark + self.value_width(reading)?)
    }

    fn mark(
        &mut self,
        target: &mut Target<'_>,
        mark: Mark,
        (center, zoom): ((f64, f64), f64),
    ) -> Result<()> {
        let (atlas, size) = match mark {
            Mark::Weather(glyph) => {
                let label = self.glyphs.label(glyph, em(SIZE, zoom))?;
                return target.draw_label(label, center, self.ink);
            }
            Mark::Tool(cell) => ((icons()?, cell), 0.74),
            Mark::Headset => (
                (crate::bluetooth_view::bluetooth_icons(false)?, HEADPHONES),
                0.8,
            ),
            Mark::Subscription(index) => ((crate::usage_view::provider_icons()?, index), 0.7),
        };
        let mut canvas = Canvas {
            target: reborrow(target),
            font: self.text,
        };
        canvas.icon(atlas, center, (size * zoom, 0.0, self.ink));
        Ok(())
    }

    /// The height a reading takes on a standing notch.
    fn height(&mut self, reading: &Reading) -> Result<f64> {
        let mark = reading.mark.map_or(0.0, |_| ICON + STAND_NEAR);
        Ok(mark
            + if reading.lines.is_empty() {
                self.advance(&reading.text, SIZE)? + STAND_NEAR
            } else {
                (0..reading.lines.len())
                    .map(|line| line_style(reading, line).0)
                    .sum()
            })
    }
}

/// The height and the text size of one line of a standing reading: hours and minutes are the
/// largest.
fn line_style(reading: &Reading, line: usize) -> (f64, f32) {
    let large = match reading.item {
        RestItem::Time => line < 2,
        RestItem::Date => line == 0,
        _ => false,
    };
    if large {
        (TALL_LINE, SIZE)
    } else {
        (LINE, SMALL)
    }
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "Text sizes stay far below the limits of f32"
)]
fn em(size: f32, zoom: f64) -> f32 {
    (f64::from(size) * zoom) as f32
}

fn reborrow<'a>(target: &'a mut Target<'_>) -> Target<'a> {
    Target {
        clip: target.clip,
        image: &mut *target.image,
        origin: target.origin,
        scale: target.scale,
        opacity: target.opacity,
    }
}

impl Widgets {
    fn pen(&mut self, ink: Color) -> Pen<'_> {
        Pen {
            text: &mut self.font,
            glyphs: &mut self.icons,
            scale: self.scale,
            ink,
        }
    }

    /// The readings that fit, with the length of each and of all of them.
    fn lay_out(
        &mut self,
        view: &MainView,
        (time, locale): (&SYSTEMTIME, &LocaleService),
        stands: bool,
    ) -> Result<(Vec<Reading>, Vec<f64>, f64)> {
        let mut readings = readings(view, (Some(time), locale))?;
        let mut pen = self.pen(WHITE);
        let mut lengths = Vec::with_capacity(readings.len());
        for reading in &mut readings {
            pen.trim(reading)?;
            lengths.push(if stands {
                pen.height(reading)?
            } else {
                pen.width(reading)?
            });
        }
        let gap = if stands { STAND_GAP } else { GAP };
        let room = LONGEST.max(view.closed_width()) - 2.0 * END;
        let total = fit(&mut readings, &mut lengths, (gap, room));
        Ok((readings, lengths, total))
    }

    /// How long the closed notch has to be for its readings, 0 when any length will do.
    pub fn idle_length(
        &mut self,
        (view, frame): (&MainView, &Frame),
        (time, locale): (&SYSTEMTIME, &LocaleService),
        stands: bool,
    ) -> Result<f64> {
        let data = &view.settings;
        // The look of 1.0.1 shrank its text instead; it stays the same until places are chosen.
        // Upright text needs its length in any case.
        if !(data.rest_chosen() || stands)
            || view.target() == NotchView::Compact && !view.idle_shown()
        {
            return Ok(0.0);
        }
        let (readings, _, total) = self.lay_out(view, (time, locale), stands)?;
        if readings.is_empty() || view.music.active() {
            return Ok(0.0);
        }
        let dot = if frame.privacy.is_some() { DOT } else { 0.0 };
        Ok((total + 2.0 * END + dot).ceil())
    }

    /// Side by side, centered on the origin of `target`.
    pub fn compact(
        &mut self,
        mut target: Target<'_>,
        frame: &Frame,
        content: &Content<'_>,
    ) -> Result<()> {
        let view = content.view;
        let look = view.settings.notch_appearance();
        if (look.hover_only && !view.hovered) || look.widget_opacity <= 0.0 {
            return Ok(());
        }
        target.opacity *= look.widget_opacity;
        let (readings, lengths, total) =
            self.lay_out(view, (content.time, content.locale), false)?;
        for reading in &readings {
            if let Some(flow) = reading.flow() {
                self.idle_flows[flow].sync(&reading.text, '.', (frame.now, view.reduced()));
            }
        }
        if total <= 0.0 {
            return Ok(());
        }
        let margins = if frame.privacy.is_some() { 48.0 } else { 16.0 };
        let zoom = ((frame.width - margins) / total).clamp(0.0, 1.0) * frame.idle_scale;
        let flows = &mut self.idle_flows;
        let mut pen = Pen {
            text: &mut self.font,
            glyphs: &mut self.icons,
            scale: self.scale,
            ink: ink(look.dark_ink),
        };
        let mut left = -total / 2.0;
        for (reading, length) in readings.iter().zip(&lengths) {
            let mut x = left;
            if let Some(mark) = reading.mark {
                let width = pen.mark_width(mark)?;
                let center = ((x + width / 2.0) * zoom, 0.0);
                pen.mark(&mut target, mark, (center, zoom))?;
                x += width + NEAR;
            }
            let center = (x + pen.advance(&reading.text, SIZE)? / 2.0) * zoom;
            let size = em(SIZE, zoom);
            if let Some(flow) = reading
                .flow()
                .filter(|&flow| flows[flow].animating(frame.now))
            {
                let mut canvas = Canvas {
                    target: reborrow(&mut target),
                    font: pen.text,
                };
                flows[flow].draw(&mut canvas, (center, 0.0, size, pen.ink), (frame.now, 0))?;
            } else {
                target.draw_label(pen.text.label(&reading.text, size)?, (center, 0.0), pen.ink)?;
            }
            left += length + GAP;
        }
        Ok(())
    }

    /// One above the other on `image`, a picture of the whole standing notch.
    pub fn standing(
        &mut self,
        image: &mut RgbaImage,
        frame: &Frame,
        content: &Content<'_>,
    ) -> Result<()> {
        let view = content.view;
        let look = view.settings.notch_appearance();
        if (look.hover_only && !view.hovered) || look.widget_opacity <= 0.0 {
            return Ok(());
        }
        let (readings, lengths, total) =
            self.lay_out(view, (content.time, content.locale), true)?;
        let scale = self.scale;
        let (thick, long) = (frame.height, frame.width);
        let dot = if frame.privacy.is_some() { DOT } else { 0.0 };
        let opacity = frame.idle_alpha * look.widget_opacity;
        let clip = Clip {
            left: 0,
            top: 0,
            right: image.width(),
            bottom: image.height(),
        };
        let mut pen = self.pen(ink(look.dark_ink));
        let mut top = (long - dot - total) / 2.0;
        for (reading, length) in readings.iter().zip(&lengths) {
            let mut target = Target {
                clip,
                image: &mut *image,
                origin: (thick / 2.0, 0.0),
                scale,
                opacity,
            };
            let mut y = top;
            if let Some(mark) = reading.mark {
                pen.mark(&mut target, mark, ((0.0, y + ICON / 2.0), 1.0))?;
                y += ICON + STAND_NEAR;
            }
            for (index, line) in reading.lines.iter().enumerate() {
                let (height, size) = line_style(reading, index);
                // The widest value sets the size, so that it does not change with the number.
                let widest = pen.advance(line, size)?.max(if reading.lines.len() == 1 {
                    pen.advance(&reading.widest, size)?
                } else {
                    0.0
                });
                let zoom = ((thick - 2.0 * SIDE) / widest.max(1.0)).min(1.0);
                let label = pen.text.label(line, em(size, zoom))?;
                target.draw_label(label, (0.0, y + height / 2.0), pen.ink)?;
                y += height;
            }
            if reading.lines.is_empty() {
                pen.turned(image, &reading.text, ((thick / 2.0, y), opacity))?;
            }
            top += length + STAND_GAP;
        }
        Ok(())
    }
}

impl Pen<'_> {
    /// A name read from top to bottom, from `(middle, top)`.
    fn turned(
        &mut self,
        image: &mut RgbaImage,
        text: &str,
        ((middle, top), opacity): ((f64, f64), f64),
    ) -> Result<()> {
        let pixels = |dip: f64| crate::canvas::pixel_bound((dip * self.scale).round());
        let width = pixels(self.text.label(text, SIZE)?.advance / self.scale + 2.0);
        let height = pixels(20.0);
        let (x, y) = (pixels(middle - 10.0), pixels(top));
        if x + height > image.width() || y + width > image.height() {
            return Ok(());
        }
        let under = imageops::crop_imm(image, x, y, height, width).to_image();
        let mut line = imageops::rotate270(&under);
        let label = self.text.label(text, SIZE)?;
        let mut target = Target {
            clip: Clip {
                left: 0,
                top: 0,
                right: width,
                bottom: height,
            },
            image: &mut line,
            origin: (0.0, 0.0),
            scale: self.scale,
            opacity,
        };
        let center = (label.advance / self.scale / 2.0, 10.0);
        target.draw_label(label, center, self.ink)?;
        imageops::replace(image, &imageops::rotate90(&line), x.into(), y.into());
        Ok(())
    }
}

fn ink(dark: bool) -> Color {
    if dark { [34, 37, 45] } else { WHITE }
}

/// An empty picture of the standing notch, in its own color.
pub fn sheet(frame: &Frame, scale: f64, [r, g, b]: [u8; 3]) -> RgbaImage {
    let pixels = |dip: f64| round_to_i32_ties_even((dip * scale).ceil()).unsigned_abs();
    RgbaImage::from_pixel(
        pixels(frame.height),
        pixels(frame.width),
        Rgba([r, g, b, 255]),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        halo::runtime::{Reminder, TaskLine},
        render::Renderer,
    };
    use vnotch_core::{power::WeatherForecast, settings::NotchSettings};

    const TIME: SYSTEMTIME = SYSTEMTIME {
        wYear: 2026,
        wMonth: 12,
        wDayOfWeek: 3,
        wDay: 30,
        wHour: 9,
        wMinute: 41,
        wSecond: 7,
        wMilliseconds: 0,
    };

    fn french() -> LocaleService {
        let locale = LocaleService::new(&[]);
        locale.set_language("fr");
        locale
    }

    fn view(items: [RestItem; 3]) -> Result<MainView> {
        let mut view = MainView::new(crate::Layout {
            island: false,
            widget: true,
        })?;
        for (place, item) in items.into_iter().enumerate() {
            view.settings.set_rest_item(place, item);
        }
        view.halo.data.ready = true;
        Ok(view)
    }

    /// Every reading has something to show.
    fn full(items: [RestItem; 3]) -> Result<MainView> {
        let mut view = view(items)?;
        view.settings.enable_weather = true;
        view.forecast = Some(WeatherForecast {
            city: "Lyon".into(),
            temperature: 26,
            high: 29,
            low: 12,
            weather_code: 0,
            condition: "Clear".into(),
            localization_key: "weather.clear".into(),
            is_day: true,
        });
        view.system.apply_sample(
            crate::system_monitor::Reading::sample(23.0, 61.0, 1_300_000.0),
            0.0,
            true,
        );
        view.halo.data.tasks = vec![TaskLine {
            id: 1,
            text: "Relire la maquette du site avec Camille".into(),
        }];
        view.halo.data.pending = 3;
        view.halo.data.focus_running = true;
        view.halo.data.focus_seconds = 1122;
        view.halo.data.volume = Some(35);
        view.halo.data.reminder = Some(Reminder {
            due: crate::usage_view::now_seconds()? + 3600,
            text: "Réunion d’équipe, salle bleue".into(),
        });
        view.idle.headset = Some(("WH-1000XM5".into(), Some("82 %".into())));
        view.idle.usage = Some((1, 42.0));
        Ok(view)
    }

    fn texts(view: &MainView) -> Result<Vec<String>> {
        let locale = french();
        let readings = readings(view, (Some(&TIME), &locale))?;
        Ok(readings.into_iter().map(|reading| reading.text).collect())
    }

    #[test]
    fn a_missing_thing_leaves_its_place_and_the_time_stands_in_for_all() -> Result<()> {
        use RestItem::{Battery, Cpu, Date, Headset, NextTask, None, Weather};
        assert_eq!(texts(&view([Headset, NextTask, Battery])?)?, ["09:41"]);
        assert_eq!(texts(&view([Headset, None, Date])?)?.len(), 1);
        assert!(texts(&view([None, None, None])?)?.is_empty());
        assert!(texts(&view([None, None, Weather])?)?.is_empty());
        assert!(texts(&view([Cpu, None, None])?)?.is_empty(), "it is coming");
        assert_eq!(
            texts(&full([Cpu, None, Headset])?)?,
            ["23 %".to_owned(), "82 %".to_owned()]
        );
        Ok(())
    }

    #[test]
    fn a_value_keeps_its_room_and_a_long_name_is_cut() -> Result<()> {
        use RestItem::{Cpu, Network, NextTask, None};
        let locale = french();
        let mut widgets = Widgets::new(96)?;
        let mut view = full([Cpu, None, Network])?;
        let mut length = |view: &MainView| widgets.lay_out(view, (&TIME, &locale), false);
        let (_, _, before) = length(&view)?;
        for (cpu, down) in [(3.0, 0.0), (100.0, 1_020_000.0), (47.0, 48_000_000.0)] {
            let sample = crate::system_monitor::Reading::sample(cpu, 61.0, down);
            view.system.apply_sample(sample, 0.0, true);
            assert!((length(&view)?.2 - before).abs() < 0.01, "{cpu} {down}");
        }
        view.settings.set_rest_item(0, NextTask);
        let (readings, lengths, _) = length(&view)?;
        assert!(readings[0].text.ends_with('…'), "{}", readings[0].text);
        assert!(lengths[0] <= ICON + NEAR + NAME + 0.5);
        Ok(())
    }

    #[test]
    fn the_middle_gives_way_when_the_notch_would_be_too_long() -> Result<()> {
        use RestItem::{Cpu, Memory, NextTask, Reminder, Time};
        let locale = french();
        let mut widgets = Widgets::new(96)?;
        let mut places = |items| -> Result<Vec<usize>> {
            let (readings, _, _) = widgets.lay_out(&full(items)?, (&TIME, &locale), false)?;
            Ok(readings.iter().map(|reading| reading.place).collect())
        };
        assert_eq!(places([Time, Cpu, Memory])?, [0, 1, 2]);
        assert_eq!(places([NextTask, Cpu, Reminder])?, [0, 2]);
        Ok(())
    }

    #[test]
    fn download_rates_stay_short() {
        for (bytes, shown) in [
            (-1.0, "0 KB/s"),
            (1536.0, "2 KB/s"),
            (1_023_400.0, "999 KB/s"),
            (1_024_000.0, "1.0 MB/s"),
            (12_900_000.0, "12.3 MB/s"),
            (125_000_000.0, "119 MB/s"),
        ] {
            let (number, unit) = rate(bytes);
            assert_eq!(format!("{number} {unit}"), shown);
        }
    }

    #[test]
    fn the_closed_notch_grows_for_its_readings_and_only_reads_what_it_shows() -> Result<()> {
        use RestItem::{Cpu, NextTask, None, Reminder, Time, Weather};
        let mut view = full([NextTask, None, Reminder])?;
        view.frame(1000.0);
        let mut renderer = Renderer::new(96, false)?;
        renderer.configure(&view.settings);
        let frame = view.frame(1010.0);
        let needed = renderer.idle_length(&frame, &TIME, &view)?;
        assert!(needed > 230.0 && needed <= LONGEST + DOT, "{needed}");
        assert!(view.sync_rest_width(needed));
        assert!(!view.sync_rest_width(needed));
        assert!((view.frame(2000.0).width - needed).abs() < 1.0);
        // The settings may be saved again without a jump.
        view.load_settings(&view.settings.clone_clean());
        assert!((view.frame(2010.0).width - needed).abs() < 1.0);
        assert!(view.sync_rest_width(0.0));
        assert!((view.frame(4000.0).width - 230.0).abs() < 0.01);

        assert!(view.idle_pace().is_some() && !view.idle_shows(&[Cpu]));
        view.settings.idle_hover_only = true;
        assert!(view.idle_pace().is_none());
        view.hovered = true;
        assert!(view.idle_pace().is_some());
        view.settings.idle_hover_only = false;
        for (place, item) in [Time, None, Weather].into_iter().enumerate() {
            view.settings.set_rest_item(place, item);
        }
        assert!(view.idle_pace().is_none(), "these come by themselves");
        view.toggle(5000.0);
        assert!(!view.idle_shown());
        Ok(())
    }

    /// `HALO_PREVIEW=<folder>`: the choice in the settings, in several languages.
    #[test]
    #[ignore = "writes pictures"]
    fn settings_pictures() -> Result<()> {
        use crate::settings_editor::{Action, Choice, Editor, Section};
        let folder = std::path::PathBuf::from(std::env::var("HALO_PREVIEW")?);
        for language in ["fr", "en", "de", "ru"] {
            let mut data = NotchSettings {
                language: language.into(),
                ..NotchSettings::default()
            };
            data.set_rest_item(0, RestItem::Reminder);
            data.set_rest_item(1, RestItem::Focus);
            data.set_rest_item(2, RestItem::Headset);
            let mut editor = Editor::new(&data, Section::Appearance);
            let mut ui = crate::settings_view::SettingsView::new(96)?;
            ui.reduced_motion = true;
            for scroll in (1600..4000).step_by(20) {
                editor.scroll = f64::from(scroll);
                ui.draw(&editor)?;
                let combo = |action| matches!(action, Action::Dropdown(Choice::Idle(2)));
                if ui.content_rect(combo).is_some_and(|rect| rect[1] < 300.0) {
                    break;
                }
            }
            ui.image
                .save(folder.join(format!("settings-{language}.png")))?;
            if language == "fr" {
                editor.edit(Action::Dropdown(Choice::Idle(2)), 0.0);
                for _ in 0..40 {
                    ui.draw(&editor)?;
                    ui.update_dropdown(&mut editor, 1.0 / 60.0, false)?;
                }
                ui.draw(&editor)?;
                ui.image.save(folder.join("settings-fr-menu.png"))?;
            }
        }
        Ok(())
    }

    /// `HALO_PREVIEW=<folder>`: the closed notch with many pairs, on every kind of edge.
    #[test]
    #[ignore = "writes pictures"]
    fn pictures() -> Result<()> {
        use RestItem::{
            AiUsage, Cpu, Date, Focus, Headset, Memory, Network, NextTask, None, Reminder, Tasks,
            Time, Volume, Weather,
        };
        let folder = std::path::PathBuf::from(std::env::var("HALO_PREVIEW")?);
        let sets = [
            [Time, None, Weather],
            [Cpu, None, Memory],
            [Time, None, Headset],
            [Date, None, Focus],
            [Network, None, Volume],
            [Tasks, None, AiUsage],
            [Time, Date, Weather],
            [Cpu, Memory, Network],
            [NextTask, None, Time],
            [Time, None, Reminder],
            [NextTask, Cpu, Reminder],
        ];
        for (dock, island, dark) in [
            ("top", false, true),
            ("top", true, true),
            ("top", false, false),
            ("left", false, true),
            ("right", true, true),
        ] {
            let side = dock != "top";
            let (cell, dpi) = (if side { (140, 800) } else { (840, 110) }, 192);
            let count = u32::try_from(sets.len())?;
            let size = if side {
                (cell.0 * count, cell.1)
            } else {
                (cell.0, cell.1 * count)
            };
            let mut sheet = RgbaImage::from_pixel(size.0, size.1, Rgba([96, 125, 160, 255]));
            for (index, items) in sets.into_iter().enumerate() {
                let mut view = full(items)?;
                let mut settings = view.settings.clone_clean();
                dock.clone_into(&mut settings.notch_dock);
                settings.enable_dynamic_island_mode = island;
                if !dark {
                    settings.notch_fill_color = "#F4F4F4".into();
                }
                settings.language = "fr".into();
                view.load_settings(&settings);
                let mut notch = Renderer::new(dpi, island)?;
                notch.configure(&settings);
                let mut frame = view.frame(1000.0);
                let needed = notch.idle_length(&frame, &TIME, &view)?;
                view.sync_rest_width(needed);
                for step in 1..6 {
                    frame = view.frame(f64::from(step).mul_add(200.0, 1000.0));
                    notch.draw(&frame, &TIME, &view)?;
                }
                if notch.redraws() {
                    notch.redraw_docked(&frame);
                }
                let picture = notch.output();
                let index = u32::try_from(index)?;
                let crop = imageops::crop_imm(
                    picture,
                    (picture.width() - cell.0) / 2,
                    0,
                    cell.0,
                    cell.1.min(picture.height()),
                )
                .to_image();
                let at = if side {
                    (cell.0 * index, 0)
                } else {
                    (0, cell.1 * index)
                };
                imageops::overlay(&mut sheet, &crop, at.0.into(), at.1.into());
            }
            let kind = if island { "island" } else { "notch" };
            let tone = if dark { "" } else { "-clear" };
            sheet.save(folder.join(format!("rest-{dock}-{kind}{tone}.png")))?;
        }
        Ok(())
    }
}
