//! The home page of the open notch: two elements picked in Settings. When something plays and the
//! player is not one of them, it takes the place of the first one or joins them.
use crate::{
    Result,
    canvas::{Canvas, Color, WHITE, layout_count},
    halo::{
        page::{clock, icons},
        runtime::Snapshot,
    },
    motion::{ValueTween, mix},
};
use halo_core::i18n;
use vnotch_core::settings::NotchSettings;

/// What the first place can hold. The player only fits there.
pub const FIRST: [&str; 9] = [
    PLAYER,
    "calendar",
    "clock",
    "wordclock",
    "digitalclock",
    "weather",
    "sysmon",
    "aiusage",
    "tasks",
];
pub const PLAYER: &str = "player";
/// Takes the second place while Halo records; it cannot be picked.
pub const RECORDING: &str = "recording";
/// What the player does when it is not one of the two elements.
pub const WHEN_PLAYING: [&str; 2] = ["replace", "add"];

const WIDE: f64 = 480.0;
const NARROW: f64 = 328.0;
/// The middle of the widget beside the player, from the left of the page.
const COLUMN: f64 = 392.0;
/// From one widget to the next one when the player joins two of them.
const STEP: f64 = 158.0;
/// A paused player stays this long, so that it can be started again.
const HOLD: f64 = 10_000.0;
const FADE: f64 = 300.0;

/// The first element, unless it is the player. An unknown name, or the name of the second
/// element, means the player.
pub fn first(data: &NotchSettings) -> Option<&'static str> {
    FIRST[1..].iter().copied().find(|id| {
        id.eq_ignore_ascii_case(&data.home_first) && !id.eq_ignore_ascii_case(&data.expanded_widget)
    })
}

fn has_second(data: &NotchSettings) -> bool {
    !data.expanded_widget.eq_ignore_ascii_case("none")
}

fn adds(data: &NotchSettings) -> bool {
    data.home_playing.eq_ignore_ascii_case("add")
}

/// How the page looks in one frame. The default is the player with its widget.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    /// From 0, the player shows, to 1, it does not.
    pub hidden: f64,
    /// The opacity of the first element.
    pub first: f64,
    pub no_second: bool,
    /// How far the first and the second widget are from the place beside the player.
    pub shift: [f64; 2],
    /// Width of the page over the usual one.
    pub extra: f64,
    /// The live width of the page while it changes, or 0.
    pub width: f64,
    /// Which widget is being drawn: 0 is the first.
    pub drawing_first: bool,
}

#[derive(Default)]
pub struct Home {
    /// Halo records the screen or the sound.
    pub recording: bool,
    hidden: ValueTween,
    last_playing: Option<f64>,
}

impl Home {
    pub fn player_shown(&self) -> bool {
        self.hidden.target() < 0.5
    }

    /// Follows the sound. `live` is off when nobody sees the change.
    pub fn sync(
        &mut self,
        data: &NotchSettings,
        (playing, active): (bool, bool),
        (now, live): (f64, bool),
    ) {
        if playing {
            self.last_playing = Some(now);
        } else if !active {
            self.last_playing = None;
        }
        let shown =
            first(data).is_none() || self.last_playing.is_some_and(|last| now - last < HOLD);
        let duration = if live { FADE } else { 0.0 };
        self.hidden.set(f64::from(!shown), now, duration);
    }

    pub fn animating(&self, now: f64) -> bool {
        self.hidden.animating(now)
    }

    /// When a paused player leaves.
    pub fn deadline(&self, data: &NotchSettings, playing: bool) -> Option<f64> {
        (!playing && first(data).is_some() && self.player_shown())
            .then(|| self.last_playing.map(|last| last + HOLD))
            .flatten()
    }

    /// The width the page settles at.
    pub fn width(&self, data: &NotchSettings, (second, lyrics): (bool, bool)) -> f64 {
        let first = first(data).is_some();
        if !self.player_shown() {
            return if second { WIDE } else { NARROW };
        }
        match usize::from(second) + usize::from(first && adds(data)) {
            _ if lyrics => WIDE,
            0 => NARROW,
            1 => WIDE,
            _ => WIDE + STEP,
        }
    }

    pub fn pose(&self, data: &NotchSettings, now: f64) -> Pose {
        let hidden = self.hidden.value(now);
        let (first, second) = (first(data).is_some(), self.recording || has_second(data));
        let adds = adds(data);
        // Without the player, the elements share the page evenly.
        let alone = if second {
            [WIDE * 0.285 - COLUMN, WIDE * 0.715 - COLUMN]
        } else {
            [NARROW * 0.5 - COLUMN, 0.0]
        };
        let joined = match (first, adds, second) {
            (true, true, true) => [0.0, STEP],
            (true, false, _) => [alone[0], 0.0],
            _ => [0.0; 2],
        };
        Pose {
            hidden,
            first: match (first, adds) {
                (false, _) => 0.0,
                (true, true) => 1.0,
                (true, false) => hidden,
            },
            no_second: !second,
            shift: std::array::from_fn(|slot| mix(joined[slot], alone[slot], hidden)),
            ..Pose::default()
        }
    }
}

const ROWS: usize = 3;
const MUTED: Color = [179; 3];
/// Cells of `halo/icons.png`, in the order of `icons.txt`.
const CIRCLE: u32 = 38;

/// The next tasks of the day, in the place of a widget.
pub fn tasks(canvas: &mut Canvas<'_>, data: &Snapshot) -> Result<()> {
    let text = |key| i18n::t(data.lang, key);
    let title = text("module.tasks");
    canvas.left(title, (0.0, -35.0, 104.0), (11.5, WHITE))?;
    if data.pending > ROWS {
        let more = format!("+{}", data.pending - ROWS);
        let width = canvas.font.label(&more, 11.0)?.advance / canvas.target.scale;
        canvas.left(&more, (134.0 - width, -35.0, 40.0), (11.0, MUTED))?;
    }
    if data.tasks.is_empty() {
        return canvas.left(text("page.no_tasks"), (0.0, -10.0, 134.0), (11.0, MUTED));
    }
    let icons = icons()?;
    for (row, task) in data.tasks.iter().take(ROWS).enumerate() {
        let y = 21.0f64.mul_add(layout_count(row), -11.0);
        canvas.icon((icons, CIRCLE), (6.0, y), (0.6, 0.0, MUTED));
        canvas.left(&task.text, (17.0, y, 117.0), (11.5, WHITE))?;
    }
    Ok(())
}

const RED: Color = [255, 69, 58];

/// What is being recorded and for how long, in the place of a widget.
pub fn recording(canvas: &mut Canvas<'_>, data: &Snapshot) -> Result<()> {
    let text = |key| i18n::t(data.lang, key);
    let video = data.video.map(|seconds| (seconds, "recording.video"));
    let audio = data.audio.map(|seconds| (seconds, "recording.audio"));
    let Some((seconds, name)) = video.or(audio) else {
        return Ok(());
    };
    // The dot is dimmer every other second, as on the closed notch.
    let dot = if seconds % 2 == 0 { RED } else { [118, 34, 30] };
    canvas.fill([0.0, -39.0, 8.0, 8.0], 4.0, dot);
    canvas.left(text(name), (14.0, -35.0, 122.0), (11.5, WHITE))?;
    canvas.left(&clock(seconds), (0.0, -8.0, 136.0), (27.0, WHITE))?;
    if let (Some(_), Some((seconds, _))) = (video, audio) {
        let line = format!("{}  {}", text("page.audio"), clock(seconds));
        return canvas.left(&line, (0.0, 18.0, 136.0), (11.0, MUTED));
    }
    let scale = canvas.target.scale;
    let lines = canvas
        .font
        .wrap_lines(text("recording.hint"), 136.0 * scale, 10.5)?;
    for (row, line) in lines.iter().take(2).enumerate() {
        let y = 14.0f64.mul_add(layout_count(row), 16.0);
        canvas.left(line, (0.0, y, 138.0), (10.5, MUTED))?;
    }
    Ok(())
}

/// Puts `id` in the first place. The second place never shows the same element.
pub fn choose_first(data: &mut NotchSettings, id: &str) {
    if id != PLAYER && data.expanded_widget.eq_ignore_ascii_case(id) {
        let old = first(data).unwrap_or(if id == "clock" { "calendar" } else { "clock" });
        old.clone_into(&mut data.expanded_widget);
    }
    id.clone_into(&mut data.home_first);
}

/// Puts `id` in the second place. The first place takes what was there if it had `id`.
pub fn choose_second(data: &mut NotchSettings, id: &str) {
    if first(data) == Some(id) {
        let old = if has_second(data) {
            data.expanded_widget.clone()
        } else {
            PLAYER.to_owned()
        };
        data.home_first = old;
    }
    id.clone_into(&mut data.expanded_widget);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picked(first: &str, second: &str, playing: &str) -> NotchSettings {
        NotchSettings {
            home_first: first.into(),
            expanded_widget: second.into(),
            home_playing: playing.into(),
            ..Default::default()
        }
    }

    fn settled(data: &NotchSettings, playing: bool) -> (Home, Pose) {
        let mut home = Home::default();
        home.sync(data, (playing, playing), (0.0, false));
        let pose = home.pose(data, 0.0);
        (home, pose)
    }

    #[test]
    fn a_new_or_older_settings_file_keeps_the_player_and_its_widget() {
        let data = NotchSettings::default();
        for playing in [false, true] {
            let (home, pose) = settled(&data, playing);
            assert!(home.player_shown());
            assert_eq!(pose, Pose::default());
            assert!((home.width(&data, (true, false)) - WIDE).abs() < f64::EPSILON);
        }
        for name in ["", "nothing", "none", "clock"] {
            assert_eq!(first(&picked(name, "clock", "replace")), None, "{name}");
        }
    }

    #[test]
    fn the_player_comes_with_the_sound_and_leaves_after_it() {
        let data = picked("weather", "calendar", "replace");
        let (mut home, pose) = settled(&data, false);
        assert!(!home.player_shown() && (pose.first - 1.0).abs() < f64::EPSILON);
        home.sync(&data, (true, true), (100.0, true));
        assert!(home.player_shown() && home.animating(200.0));
        assert!(home.pose(&data, 500.0).first.abs() < f64::EPSILON);
        assert_eq!(home.deadline(&data, true), None);
        home.sync(&data, (false, true), (5000.0, true));
        assert!(home.player_shown());
        assert_eq!(home.deadline(&data, false), Some(100.0 + HOLD));
        home.sync(&data, (false, true), (100.0 + HOLD, true));
        assert!(!home.player_shown());
        home.sync(&data, (true, true), (20_000.0, false));
        home.sync(&data, (false, false), (20_010.0, false));
        assert!(!home.player_shown(), "nothing is left to start again");
    }

    #[test]
    fn replacing_keeps_the_width_and_adding_makes_room() {
        let width = |first, second, playing, sound| {
            let data = picked(first, second, playing);
            settled(&data, sound)
                .0
                .width(&data, (has_second(&data), false))
        };
        for second in ["calendar", "none"] {
            assert_eq!(
                width("clock", second, "replace", false).to_bits(),
                width("clock", second, "replace", true).to_bits()
            );
        }
        assert!(width("clock", "calendar", "add", true) > width("clock", "calendar", "add", false));
        let data = picked("clock", "calendar", "add");
        let (home, pose) = settled(&data, true);
        assert!(pose.shift[1] - pose.shift[0] >= 152.0);
        assert!((home.width(&data, (true, true)) - WIDE).abs() < f64::EPSILON);
    }

    #[test]
    fn the_two_elements_are_never_the_same() {
        let mut data = picked("player", "clock", "replace");
        choose_first(&mut data, "clock");
        assert_eq!(
            (first(&data), data.expanded_widget.as_str()),
            (Some("clock"), "calendar")
        );
        choose_second(&mut data, "clock");
        assert_eq!(
            (first(&data), data.expanded_widget.as_str()),
            (Some("calendar"), "clock")
        );
        choose_second(&mut data, "none");
        choose_second(&mut data, "calendar");
        assert_eq!(
            (first(&data), data.expanded_widget.as_str()),
            (None, "calendar")
        );
    }
}
