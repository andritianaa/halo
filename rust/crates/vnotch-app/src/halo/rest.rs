//! What the media page shows while nothing plays: a greeting, the next task of the day
//! and three tools, where the player would only have empty controls.
use super::{
    page::{Page, clock, icons},
    runtime::Command,
};
use crate::{
    Result,
    canvas::{Canvas, Color, Rect, Target, WHITE, layout_count},
    text::Font,
};
use halo_core::i18n;

/// The room the player takes, from the left edge of the page to the widgets.
const LEFT: f64 = 22.0;
const WIDTH: f64 = 278.0;
const GAP: f64 = 8.0;
const TILE: (f64, f64) = ((WIDTH - 2.0 * GAP) / 3.0, 48.0);
const TOP: f64 = 87.0;
const CARD: Color = [28; 3];
const HOVER: Color = [46; 3];
const MUTED: Color = [150; 3];

/// Cells of `icons.png`, in the order of `icons.txt`.
const NOTES: u32 = 13;
const CAPTURE: u32 = 8;
const PLAY: u32 = 16;
const PAUSE: u32 = 17;

const COMMANDS: [Command; 3] = [Command::Notes, Command::ToggleFocus, Command::Screenshot];

/// The three tools, in reading order.
pub fn controls() -> [(Rect, Command); 3] {
    std::array::from_fn(|index| {
        let x = LEFT + layout_count(index) * (TILE.0 + GAP);
        ([x, TOP, TILE.0, TILE.1], COMMANDS[index])
    })
}

pub fn hit((x, y): (f64, f64)) -> Option<Command> {
    controls()
        .into_iter()
        .find(|([left, top, width, height], _)| {
            (*left..left + width).contains(&x) && (*top..top + height).contains(&y)
        })
        .map(|(_, command)| command)
}

fn greeting(hour: u16) -> &'static str {
    match hour {
        5..12 => "rest.morning",
        12..18 => "rest.afternoon",
        _ => "rest.evening",
    }
}

pub fn draw(target: Target<'_>, font: &mut Font, (page, hour): (&Page, u16)) -> Result<()> {
    let data = &page.data;
    let text = |key| i18n::t(data.lang, key);
    let icons = icons()?;
    let mut canvas = Canvas { target, font };
    canvas.left(text(greeting(hour)), (LEFT, 49.0, WIDTH), (18.0, WHITE))?;
    let next = match data.tasks.first() {
        Some(task) if data.pending > 1 => format!("{}  +{}", task.text, data.pending - 1),
        Some(task) => task.text.clone(),
        None => text("page.no_tasks").to_owned(),
    };
    canvas.left(&next, (LEFT, 70.0, WIDTH), (12.0, MUTED))?;
    for (rect, command) in controls() {
        let fill = if page.hovered(command) { HOVER } else { CARD };
        canvas.fill(rect, 14.0, fill);
        let time;
        let (cell, label) = match command {
            Command::Notes => (NOTES, text("module.notes")),
            Command::ToggleFocus if data.focus_running => {
                time = clock(data.focus_seconds);
                (PAUSE, time.as_str())
            }
            Command::ToggleFocus => (PLAY, text("rest.focus")),
            _ => (CAPTURE, text("module.capture")),
        };
        let center = rect[0] + rect[2] / 2.0;
        canvas.icon((icons, cell), (center, rect[1] + 17.0), (0.95, 0.0, WHITE));
        canvas.label(label, (center, rect[1] + 36.0), (11.0, WHITE))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use halo_core::i18n::Lang;

    #[test]
    fn three_tools_side_by_side_each_answer_to_a_click() {
        let controls = controls();
        for pair in controls.windows(2) {
            assert!(pair[0].0[0] + pair[0].0[2] < pair[1].0[0]);
        }
        for (rect, command) in controls {
            assert!(rect[0] >= LEFT && rect[0] + rect[2] <= LEFT + WIDTH + 1e-9);
            let center = (rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0);
            assert_eq!(hit(center), Some(command));
        }
        assert_eq!(hit((LEFT + 10.0, 50.0)), None);
    }

    #[test]
    fn the_labels_fit_their_tile_in_every_language() -> Result<()> {
        let mut font = Font::new(96)?;
        for lang in Lang::ALL {
            for key in ["module.notes", "rest.focus", "module.capture"] {
                let width = font.label(i18n::t(lang, key), 11.0)?.advance;
                assert!(width <= TILE.0 - 8.0, "{lang:?} {key}: {width}");
            }
            for hour in 0..24 {
                assert_ne!(i18n::t(lang, greeting(hour)), greeting(hour));
            }
        }
        Ok(())
    }
}
