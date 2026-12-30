//! The closed notch while Halo records the screen or the sound: a red dot, the time, and a
//! button that stops the recording.
use super::{
    page::{Page, clock},
    runtime::Command,
};
use crate::{
    Result,
    canvas::{Canvas, Color, Rect, Target, WHITE},
    compact_music::compact_row_center_y,
    motion::Frame,
    text::Font,
};
use vnotch_core::platform::NotchView;

const RED: Color = [255, 69, 58];
const RED_HOVER: Color = [255, 112, 103];
/// The dot is dimmer every other second.
const RED_DIM: Color = [118, 34, 30];
const BUTTON: f64 = 22.0;
/// The button answers a little beyond its edge.
const REACH: f64 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub alpha: f64,
    seconds: u64,
    /// What the button sends.
    pub stop: Command,
    hovered: bool,
}

impl Pose {
    /// `None` while nothing is recorded. The screen comes before the sound.
    pub fn new(page: &Page, alpha: f64) -> Option<Self> {
        let video = page.data.video.map(|time| (time, Command::ToggleVideo));
        let audio = page.data.audio.map(|time| (time, Command::ToggleAudio));
        let (seconds, stop) = video.or(audio)?;
        Some(Self {
            alpha,
            seconds,
            stop,
            hovered: page.hovered(stop),
        })
    }
}

fn inset(island: bool) -> f64 {
    if island { 14.0 } else { 10.0 }
}

/// The button, from the top left corner of the notch.
fn button(frame: &Frame, island: bool) -> Rect {
    let y = compact_row_center_y(frame, island, 1.0);
    let x = frame.width - inset(island) - BUTTON;
    [x, y - BUTTON / 2.0, BUTTON, BUTTON]
}

/// The command under the pointer, from the top left corner of the notch.
pub fn hit(frame: &Frame, island: bool, (x, y): (f64, f64)) -> Option<Command> {
    let pose = frame.recording?;
    let [left, top, width, height] = button(frame, island);
    let inside = frame.page == NotchView::Compact
        && pose.alpha > 0.5
        && (left - REACH..left + width + REACH).contains(&x)
        && (top - REACH..top + height + REACH).contains(&y);
    inside.then_some(pose.stop)
}

/// `target` starts at the top left corner of the notch.
pub fn draw(target: Target<'_>, font: &mut Font, (frame, island): (&Frame, bool)) -> Result<()> {
    let Some(pose) = frame.recording else {
        return Ok(());
    };
    let mut canvas = Canvas { target, font };
    let [x, y, width, height] = button(frame, island);
    let (left, middle) = (inset(island), y + height / 2.0);
    let dot = if pose.seconds % 2 == 0 { RED } else { RED_DIM };
    canvas.fill([left + 2.0, middle - 4.5, 9.0, 9.0], 4.5, dot);
    let time = clock(pose.seconds);
    canvas.left(&time, (left + 18.0, middle, 70.0), (13.0, WHITE))?;
    let fill = if pose.hovered { RED_HOVER } else { RED };
    canvas.fill([x, y, width, height], BUTTON / 2.0, fill);
    let square = [x + width / 2.0 - 4.0, middle - 4.0, 8.0, 8.0];
    canvas.fill(square, 2.0, WHITE);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Layout, motion::MainView};

    fn view(island: bool) -> Result<MainView> {
        Ok(MainView::new(Layout {
            island,
            widget: true,
        })?)
    }

    #[test]
    fn the_closed_notch_shows_a_recording_and_its_button_stops_it() -> Result<()> {
        for island in [false, true] {
            let mut view = view(island)?;
            assert!(view.frame(1000.0).recording.is_none());
            view.halo.data.video = Some(16);
            view.halo.data.audio = Some(3);
            let frame = view.frame(1100.0);
            assert!(frame.recording.is_some_and(|pose| pose.seconds == 16));
            assert!(frame.music.is_none() && frame.idle_alpha <= 0.0);
            let [x, y, width, height] = button(&frame, island);
            assert!(x > 100.0 && y >= 0.0 && y + height <= frame.height);
            let center = (x + width / 2.0, y + height / 2.0);
            assert_eq!(hit(&frame, island, center), Some(Command::ToggleVideo));
            assert_eq!(hit(&frame, island, (20.0, center.1)), None);
            assert!(view.blocks_idle_hide(), "it stays on the screen");
            view.halo.data.video = None;
            let frame = view.frame(1200.0);
            assert_eq!(hit(&frame, island, center), Some(Command::ToggleAudio));
        }
        Ok(())
    }

    #[test]
    fn the_open_notch_keeps_its_page() -> Result<()> {
        let mut view = view(false)?;
        view.halo.data.video = Some(4);
        view.toggle(1000.0);
        view.frame(1100.0);
        assert!(view.frame(3000.0).recording.is_none());
        Ok(())
    }
}
