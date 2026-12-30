//! The size of the settings window, and what follows from it. Pages are written for the smallest
//! window; `wide` turns their widths and right-hand positions into those of the current one.
use std::path::Path;

/// The smallest window, for which every page was laid out.
pub const MIN: (f64, f64) = (880.0, 710.4);
/// How much wider than in the smallest window the cards get before they stay centred instead.
const MOST: f64 = 240.0;
/// Between the edge of the window and its visible frame, where the shadow is.
const INSET: f64 = 18.0;
/// How far around the visible edge the pointer takes hold of it: outside, inside, near corners.
const GRIP: (f64, f64, f64) = (8.0, 4.0, 14.0);
const FILE: &str = "settings-window.json";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub width: f64,
    pub height: f64,
}

impl Default for Layout {
    fn default() -> Self {
        Self::new(MIN.0, MIN.1)
    }
}

impl Layout {
    /// Grows by whole units, so that edges stay on the same part of a pixel as in the smallest one.
    pub fn new(width: f64, height: f64) -> Self {
        let grow = |value: f64, least: f64| {
            let more = (value - least + 1e-6).floor();
            least + if more > 0.0 { more } else { 0.0 }
        };
        Self {
            width: grow(width, MIN.0),
            height: grow(height, MIN.1),
        }
    }

    /// The largest window of at most `size` that fits in `room`, both in units of the window.
    pub fn fitting(size: (f64, f64), room: (f64, f64)) -> Self {
        Self::new(size.0.min(room.0), size.1.min(room.1))
    }

    /// Added to the width and to the height of the smallest window.
    pub fn more(self) -> (f64, f64) {
        (self.width - MIN.0, self.height - MIN.1)
    }

    /// A width or a right-hand position on a card of the smallest window, on a card of this one.
    pub fn wide(self, value: f64) -> f64 {
        value + self.more().0.min(MOST)
    }

    /// How far the cards move to stay in the middle of a very wide window.
    pub fn shift(self) -> f64 {
        ((self.more().0 - MOST).max(0.0) / 2.0).floor()
    }

    /// A position measured from the right edge of the window.
    pub fn right(self, x: f64) -> f64 {
        x + self.more().0
    }

    /// A position measured from the bottom edge of the window.
    pub fn bottom(self, y: f64) -> f64 {
        y + self.more().1
    }

    /// Where the cards stop, above the footer.
    pub fn content_end(self) -> f64 {
        self.bottom(super::CONTENT_END)
    }

    /// The edges under a point of the window: -1 for left or top, 1 for right or bottom.
    pub fn edges(self, (x, y): (f64, f64)) -> Option<(i8, i8)> {
        let (outside, inside, corner) = GRIP;
        let near = |value: f64, end: f64, inside: f64| {
            if (INSET - outside..INSET + inside).contains(&value) {
                -1
            } else if (end - INSET - inside..end - INSET + outside).contains(&value) {
                1
            } else {
                0
            }
        };
        let within =
            |value: f64, end: f64| (INSET - outside..end - INSET + outside).contains(&value);
        if !within(x, self.width) || !within(y, self.height) {
            return None;
        }
        let corners = (near(x, self.width, corner), near(y, self.height, corner));
        if corners.0 != 0 && corners.1 != 0 {
            return Some(corners);
        }
        let sides = (near(x, self.width, inside), near(y, self.height, inside));
        (sides != (0, 0)).then_some(sides)
    }
}

/// What is remembered between two openings: the size out of full size, and whether it was full.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Remembered {
    pub width: f64,
    pub height: f64,
    pub maximized: bool,
}

impl Default for Remembered {
    fn default() -> Self {
        Self {
            width: MIN.0,
            height: MIN.1,
            maximized: false,
        }
    }
}

impl Remembered {
    /// Anything missing or broken gives the smallest window.
    pub fn load(folder: &Path) -> Self {
        std::fs::read(folder.join(FILE))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    pub fn save(self, folder: &Path) -> std::io::Result<()> {
        std::fs::write(folder.join(FILE), serde_json::to_vec(&self)?)
    }

    /// The window to show where there is this much room, in units of the window.
    pub fn layout(self, room: (f64, f64)) -> Layout {
        let size = if self.maximized {
            room
        } else {
            (self.width, self.height)
        };
        Layout::fitting(size, room)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_size_never_passes_the_screen_nor_the_smallest_window() {
        let room = (1920.0, 1040.0);
        let layout = |width, height, maximized| {
            Remembered {
                width,
                height,
                maximized,
            }
            .layout(room)
        };
        assert_eq!(layout(100.0, 100.0, false), Layout::default());
        assert_eq!(layout(9000.0, 9000.0, false).width, 1920.0);
        assert!(layout(9000.0, 9000.0, false).height <= 1040.0);
        assert_eq!(layout(f64::NAN, -1.0, false).height, MIN.1);
        assert_eq!(layout(1200.0, 900.0, false).width, 1200.0);
        assert_eq!(layout(1200.0, 900.0, true).width, 1920.0);
    }

    #[test]
    fn a_broken_file_gives_the_smallest_window() -> std::io::Result<()> {
        let folder = std::env::temp_dir().join(format!("Halo-Size-{}", std::process::id()));
        std::fs::create_dir_all(&folder)?;
        assert_eq!(Remembered::load(&folder), Remembered::default());
        let chosen = Remembered {
            width: 1234.0,
            height: 800.4,
            maximized: true,
        };
        chosen.save(&folder)?;
        assert_eq!(Remembered::load(&folder), chosen);
        for text in ["", "{\"width\":\"a\"}", "[]"] {
            std::fs::write(folder.join(FILE), text)?;
            assert_eq!(Remembered::load(&folder), Remembered::default());
        }
        std::fs::write(folder.join(FILE), "{\"width\":1000}")?;
        assert_eq!(Remembered::load(&folder).height, MIN.1);
        std::fs::remove_dir_all(&folder)
    }

    #[test]
    fn edges_are_found_around_the_visible_frame() {
        let layout = Layout::new(1200.0, 900.4);
        let (right, bottom) = (1200.0 - INSET, 900.4 - INSET);
        for (point, edges) in [
            ((INSET, 400.0), Some((-1, 0))),
            ((right, 400.0), Some((1, 0))),
            ((600.0, INSET), Some((0, -1))),
            ((600.0, bottom), Some((0, 1))),
            ((INSET + 6.0, INSET + 6.0), Some((-1, -1))),
            ((right - 6.0, bottom - 6.0), Some((1, 1))),
            ((right - 6.0, INSET + 6.0), Some((1, -1))),
            ((600.0, 400.0), None),
            ((INSET + 6.0, 400.0), None),
            ((2.0, 400.0), None),
            ((right, 2.0), None),
        ] {
            assert_eq!(layout.edges(point), edges, "{point:?}");
        }
    }

    #[test]
    fn cards_grow_then_stay_in_the_middle() {
        assert_eq!(Layout::default().wide(601.2), 601.2);
        assert_eq!(Layout::new(1000.0, 800.0).wide(601.2), 721.2);
        assert_eq!(Layout::new(1000.0, 800.0).shift(), 0.0);
        let full = Layout::new(1920.0, 1040.0);
        assert_eq!(full.wide(601.2), 601.2 + MOST);
        assert_eq!(full.shift(), 400.0);
    }
}
