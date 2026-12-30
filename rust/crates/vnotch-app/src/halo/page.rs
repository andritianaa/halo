//! The notch page: system gauges, and the focus timer with today's tasks.
use super::{
    runtime::{Command, MAX_TASKS, Snapshot},
    tools::Section,
};
use crate::{
    Result,
    canvas::{Canvas, Color, Rect, Target, WHITE, layout_count},
    text::Font,
};
use halo_core::i18n;
use image::GrayImage;
use std::sync::OnceLock;

pub const WIDTH: f64 = 518.0;
const TOP: f64 = 48.0;
const HEIGHT: f64 = 260.0;
const SYSTEM: Rect = [20.0, TOP, 206.0, HEIGHT];
const TODAY: Rect = [236.0, TOP, 262.0, HEIGHT];
const CARD: Color = [22; 3];
const RAISED: Color = [38; 3];
const TRACK: Color = [52; 3];
const MUTED: Color = [140; 3];
const RECORDING: Color = [235, 95, 85];
const TASK_TOP: f64 = TOP + 142.0;
const TASK_ROW: f64 = 27.0;

/// Cells of `icons.png`, in the order of `icons.txt`.
mod icon {
    pub const PLAY: u32 = 16;
    pub const PAUSE: u32 = 17;
    pub const RESET: u32 = 18;
    pub const WIFI: u32 = 11;
    pub const CIRCLE: u32 = 38;
    pub const CIRCLE_CHECK: u32 = 39;
    pub const BATTERY: u32 = 53;
}

static ICONS: OnceLock<GrayImage> = OnceLock::new();

pub fn icons() -> Result<&'static GrayImage> {
    if let Some(icons) = ICONS.get() {
        return Ok(icons);
    }
    let rgba = image::load_from_memory(include_bytes!("icons.png"))?.into_rgba8();
    let mask = GrayImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        image::Luma([rgba.get_pixel(x, y)[3]])
    });
    Ok(ICONS.get_or_init(|| mask))
}

/// What the page shows, and the control under the pointer.
#[derive(Default)]
pub struct Page {
    pub data: Snapshot,
    hover: Option<Command>,
}

impl Page {
    pub fn update(&mut self, data: Snapshot) -> bool {
        let changed = self.data != data;
        self.data = data;
        changed
    }

    pub fn set_hover(&mut self, point: Option<(f64, f64)>) -> bool {
        let hover = point.and_then(|point| self.hit(point));
        std::mem::replace(&mut self.hover, hover) != hover
    }

    /// The control under the pointer on the media page, while nothing plays.
    pub fn set_rest_hover(&mut self, point: Option<(f64, f64)>) -> bool {
        let hover = point.and_then(super::rest::hit);
        std::mem::replace(&mut self.hover, hover) != hover
    }

    /// The button that stops a recording, on the closed notch.
    pub fn set_stop_hover(&mut self, hover: Option<Command>) -> bool {
        std::mem::replace(&mut self.hover, hover) != hover
    }

    pub fn hovered(&self, command: Command) -> bool {
        self.hover == Some(command)
    }

    /// The screen or the sound is being recorded.
    pub fn recording(&self) -> bool {
        self.data.video.is_some() || self.data.audio.is_some()
    }

    /// Every control, in reading order.
    pub fn controls(&self) -> Vec<(Rect, Command)> {
        if !self.data.ready {
            return Vec::new();
        }
        let mut controls = vec![
            (SYSTEM, Command::Tools(Some(Section::System))),
            (
                [TODAY[0] + 168.0, TOP + 38.0, 36.0, 36.0],
                Command::ToggleFocus,
            ),
            (
                [TODAY[0] + 210.0, TOP + 38.0, 36.0, 36.0],
                Command::ResetFocus,
            ),
        ];
        controls.extend(
            self.data
                .tasks
                .iter()
                .take(MAX_TASKS)
                .enumerate()
                .map(|(row, task)| {
                    let y = TASK_TOP + TASK_ROW * layout_count(row);
                    let rect = [TODAY[0] + 8.0, y, TODAY[2] - 16.0, TASK_ROW - 2.0];
                    (rect, Command::CompleteTask(task.id))
                }),
        );
        controls
    }

    pub fn hit(&self, (x, y): (f64, f64)) -> Option<Command> {
        self.controls()
            .into_iter()
            .find(|([left, top, width, height], _)| {
                (*left..left + width).contains(&x) && (*top..top + height).contains(&y)
            })
            .map(|(_, command)| command)
    }
}

pub struct PageView {
    font: Font,
}

impl PageView {
    pub fn new(dpi: u32) -> Result<Self> {
        Ok(Self {
            font: Font::new(dpi)?,
        })
    }

    pub fn draw(&mut self, target: Target<'_>, page: &Page) -> Result<()> {
        let mut panel = Panel {
            canvas: Canvas {
                target,
                font: &mut self.font,
            },
            icons: icons()?,
            page,
        };
        for card in [SYSTEM, TODAY] {
            let opens = card == SYSTEM && panel.hovered(Command::Tools(Some(Section::System)));
            panel
                .canvas
                .fill(card, 18.0, if opens { [30; 3] } else { CARD });
        }
        if !page.data.ready {
            let text = panel.text("common.loading");
            return panel
                .canvas
                .label(text, (WIDTH / 2.0, TOP + HEIGHT / 2.0), (13.0, MUTED));
        }
        panel.system()?;
        panel.focus()?;
        panel.tasks()
    }
}

pub fn clock(seconds: u64) -> String {
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

/// Points along a clockwise arc from twelve o'clock.
fn arc((x, y): (f64, f64), radius: f64, amount: f64) -> Vec<[f64; 2]> {
    (0..=48_u32)
        .map(|step| {
            let angle = std::f64::consts::TAU * amount * f64::from(step) / 48.0;
            [x + radius * angle.sin(), y - radius * angle.cos()]
        })
        .collect()
}

struct Panel<'a> {
    canvas: Canvas<'a>,
    icons: &'a GrayImage,
    page: &'a Page,
}

impl Panel<'_> {
    fn text(&self, key: &str) -> &'static str {
        i18n::t(self.page.data.lang, key)
    }

    fn icon(&mut self, index: u32, center: (f64, f64), (size, ink): (f64, Color)) {
        self.canvas
            .icon((self.icons, index), center, (size, 0.0, ink));
    }

    fn hovered(&self, command: Command) -> bool {
        self.page.hover == Some(command)
    }

    fn gauge(&mut self, center: (f64, f64), (percent, name): (f64, &str)) -> Result<()> {
        let radius = 34.0;
        let ring = [
            center.0 - radius - 3.0,
            center.1 - radius - 3.0,
            2.0 * radius + 6.0,
            2.0 * radius + 6.0,
        ];
        self.canvas.rounded_ring(ring, radius + 3.0, (6.0, TRACK));
        let amount = (percent / 100.0).clamp(0.0, 1.0);
        if amount > 0.005 {
            let ink = if percent >= 90.0 { RECORDING } else { WHITE };
            self.canvas
                .stroke_polyline(&arc(center, radius, amount), 6.0, ink);
        }
        self.canvas
            .label(&format!("{percent:.0}%"), center, (15.0, WHITE))?;
        self.canvas
            .label(name, (center.0, center.1 + 53.0), (12.0, MUTED))
    }

    fn system(&mut self) -> Result<()> {
        let data = &self.page.data;
        let [x, y, width, _] = SYSTEM;
        self.gauge((x + 57.0, y + 58.0), (data.cpu, "CPU"))?;
        self.gauge((x + width - 57.0, y + 58.0), (data.ram, "RAM"))?;
        self.canvas
            .label(&data.ram_text, (x + width / 2.0, y + 142.0), (12.0, MUTED))?;
        let wifi = match &data.wifi {
            Some(name) if name.is_empty() => "Wi-Fi",
            Some(name) => name,
            None => self.text("system.offline"),
        };
        let battery = data.battery.map_or_else(
            || self.text("system.nobattery").to_owned(),
            |(percent, charging)| {
                if charging {
                    format!("{percent}% · {}", self.text("system.onac"))
                } else {
                    format!("{percent}%")
                }
            },
        );
        for (row, (cell, text)) in [(icon::WIFI, wifi), (icon::BATTERY, battery.as_str())]
            .into_iter()
            .enumerate()
        {
            let row_y = y + 184.0 + 34.0 * layout_count(row);
            self.icon(cell, (x + 26.0, row_y), (1.0, MUTED));
            self.canvas
                .left(text, (x + 44.0, row_y, width - 58.0), (13.0, WHITE))?;
        }
        Ok(())
    }

    fn round_button(&mut self, rect: Rect, cell: u32, command: Command) {
        let hovered = self.hovered(command);
        let fill = if hovered { [62; 3] } else { RAISED };
        self.canvas.fill(rect, rect[3] / 2.0, fill);
        self.icon(
            cell,
            (rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0),
            (0.95, WHITE),
        );
    }

    fn focus(&mut self) -> Result<()> {
        let data = &self.page.data;
        let [x, y, width, _] = TODAY;
        let phase = if data.focus_break {
            "prod.break"
        } else {
            "prod.focus"
        };
        let phase = self.text(phase);
        self.canvas
            .left(phase, (x + 16.0, y + 22.0, width - 32.0), (12.0, MUTED))?;
        self.canvas.left(
            &clock(data.focus_seconds),
            (x + 16.0, y + 56.0, 140.0),
            (34.0, WHITE),
        )?;
        for (rect, command) in self.page.controls() {
            match command {
                Command::ToggleFocus => {
                    let cell = if data.focus_running {
                        icon::PAUSE
                    } else {
                        icon::PLAY
                    };
                    self.round_button(rect, cell, command);
                }
                Command::ResetFocus => self.round_button(rect, icon::RESET, command),
                _ => {}
            }
        }
        let bar = [x + 16.0, y + 88.0, width - 32.0, 4.0];
        self.canvas.fill(bar, 2.0, TRACK);
        let done = bar[2] * data.focus_progress.clamp(0.0, 1.0);
        if done >= 1.0 {
            self.canvas
                .fill([bar[0], bar[1], done.max(4.0), 4.0], 2.0, WHITE);
        }
        let stats = format!(
            "{} {} · {} min",
            data.sessions,
            self.text("prod.sessions"),
            data.minutes
        );
        self.canvas
            .left(&stats, (x + 16.0, y + 106.0, width - 32.0), (12.0, MUTED))
    }

    fn tasks(&mut self) -> Result<()> {
        let data = &self.page.data;
        let [x, y, width, _] = TODAY;
        let title = self.text("dash.today");
        self.canvas
            .left(title, (x + 16.0, y + 130.0, 150.0), (13.0, WHITE))?;
        if data.pending > MAX_TASKS {
            let more = format!("+{}", data.pending - MAX_TASKS);
            self.canvas
                .label(&more, (x + width - 26.0, y + 130.0), (12.0, MUTED))?;
        }
        if data.tasks.is_empty() {
            let empty = self.text("page.no_tasks");
            return self
                .canvas
                .left(empty, (x + 16.0, y + 160.0, width - 32.0), (12.5, MUTED));
        }
        for (rect, command) in self.page.controls() {
            let Command::CompleteTask(id) = command else {
                continue;
            };
            let Some(task) = data.tasks.iter().find(|task| task.id == id) else {
                continue;
            };
            let hovered = self.hovered(command);
            if hovered {
                self.canvas.fill(rect, 8.0, RAISED);
            }
            let middle = rect[1] + rect[3] / 2.0;
            let cell = if hovered {
                icon::CIRCLE_CHECK
            } else {
                icon::CIRCLE
            };
            self.icon(cell, (rect[0] + 15.0, middle), (0.85, MUTED));
            self.canvas.left(
                &task.text,
                (rect[0] + 30.0, middle, rect[2] - 40.0),
                (13.0, WHITE),
            )?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::halo::runtime::TaskLine;

    fn page() -> Page {
        let tasks = (1..=4)
            .map(|id| TaskLine {
                id,
                text: format!("Task {id}"),
            })
            .collect();
        Page {
            data: Snapshot {
                ready: true,
                tasks,
                ..Snapshot::default()
            },
            hover: None,
        }
    }

    #[test]
    fn controls_stay_inside_their_cards_and_never_overlap() {
        let controls = page().controls();
        assert_eq!(controls.len(), 3 + MAX_TASKS);
        for (index, ([x, y, w, h], command)) in controls.iter().enumerate() {
            let inside = [SYSTEM, TODAY].iter().any(|card| {
                *x >= card[0]
                    && *y >= card[1]
                    && x + w <= card[0] + card[2]
                    && y + h <= card[1] + card[3]
            });
            assert!(inside, "{command:?} leaves its card");
            for ([ox, oy, ow, oh], other) in &controls[index + 1..] {
                let apart = x + w <= *ox || ox + ow <= *x || y + h <= *oy || oy + oh <= *y;
                assert!(apart, "{command:?} overlaps {other:?}");
            }
        }
    }

    #[test]
    fn a_loading_page_has_no_controls() {
        assert!(Page::default().controls().is_empty());
        assert_eq!(Page::default().hit((420.0, 100.0)), None);
    }

    #[test]
    fn hover_reports_only_real_changes() {
        let mut page = page();
        assert!(page.set_hover(Some((420.0, 100.0))));
        assert_eq!(page.hover, Some(Command::ToggleFocus));
        assert!(!page.set_hover(Some((421.0, 101.0))));
        assert!(page.set_hover(None));
    }

    #[test]
    fn every_label_exists_and_icons_match_their_list() -> Result<()> {
        for key in [
            "common.loading",
            "system.offline",
            "system.nobattery",
            "system.onac",
            "prod.break",
            "prod.focus",
            "prod.sessions",
            "dash.today",
            "page.no_tasks",
            "page.copied",
            "capture.region_hint",
            "capture.kind.image",
            "capture.kind.video",
            "capture.fullscreen",
            "capture.saved",
            "capture.video_saved",
            "capture.audio_saved",
            "capture.stop",
        ] {
            assert_ne!(i18n::t(i18n::Lang::Fr, key), key, "{key} is not translated");
        }
        let names: Vec<_> = include_str!("icons.txt").split_whitespace().collect();
        assert_eq!(
            icons()?.dimensions(),
            (u32::try_from(names.len())? * 80, 80)
        );
        for (cell, name) in [
            (icon::PLAY, "play"),
            (icon::PAUSE, "pause"),
            (icon::RESET, "rotate-ccw"),
            (icon::WIFI, "wifi"),
            (icon::CIRCLE, "circle"),
            (icon::CIRCLE_CHECK, "circle-check"),
            (icon::BATTERY, "battery"),
        ] {
            assert_eq!(names.get(usize::try_from(cell)?), Some(&name));
        }
        Ok(())
    }
}
