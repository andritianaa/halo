//! Where the notch sits: along any edge of the screen, at one of three places on it or wherever
//! it was dragged. It never leaves the edges.
//!
//! The renderer always draws the notch hanging from the top. On another edge its outline is
//! drawn again for that edge (`render/docked.rs`) around the same content, and on the sides the
//! closed notch stands upright until something needs its full width.
use crate::motion::Frame;
use vnotch_core::platform::{NotchView, round_to_i32_ties_even};
use vnotch_core::settings::NotchSettings;
use windows_sys::Win32::Foundation::{POINT, RECT};

/// Room above the notch in the docked picture, for the shadow it casts upwards.
pub const PAD: f64 = 32.0;
/// Space kept to the corner of the screen, so that the ears and the shadow show.
const MARGIN: f64 = 24.0;
/// The gap of the floating pill to its edge (`Renderer::shell_top`).
const GAP: f64 = 8.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Edge {
    #[default]
    Top,
    Bottom,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Along {
    Start,
    #[default]
    Middle,
    End,
    /// Dragged there: the middle of the notch, in millionths of the edge.
    At(u32),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Dock {
    pub edge: Edge,
    pub along: Along,
}

const fn dock(edge: Edge, along: Along) -> Dock {
    Dock { edge, along }
}

/// The twelve places, with the name each has in the settings file.
pub const SPOTS: [(&str, Dock); 12] = [
    ("top-left", dock(Edge::Top, Along::Start)),
    ("top", dock(Edge::Top, Along::Middle)),
    ("top-right", dock(Edge::Top, Along::End)),
    ("bottom-left", dock(Edge::Bottom, Along::Start)),
    ("bottom", dock(Edge::Bottom, Along::Middle)),
    ("bottom-right", dock(Edge::Bottom, Along::End)),
    ("left-top", dock(Edge::Left, Along::Start)),
    ("left", dock(Edge::Left, Along::Middle)),
    ("left-bottom", dock(Edge::Left, Along::End)),
    ("right-top", dock(Edge::Right, Along::Start)),
    ("right", dock(Edge::Right, Along::Middle)),
    ("right-bottom", dock(Edge::Right, Along::End)),
];

/// The chosen place, or the closest point of an edge to where the notch was dragged.
pub fn of(settings: &NotchSettings) -> Dock {
    if let Some(at) = &settings.custom_notch_position {
        let (x, y) = (part(at.x_fraction), part(at.y_fraction));
        let edges = [
            (y, Edge::Top, x),
            (1.0 - y, Edge::Bottom, x),
            (x, Edge::Left, y),
            (1.0 - x, Edge::Right, y),
        ];
        return edges
            .into_iter()
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map_or_else(Dock::default, |(_, edge, along)| {
                dock(edge, Along::At(millionths(along)))
            });
    }
    SPOTS
        .iter()
        .find(|(name, _)| settings.notch_dock.eq_ignore_ascii_case(name))
        .map_or_else(Dock::default, |&(_, dock)| dock)
}

fn part(fraction: f64) -> f64 {
    if fraction.is_finite() {
        fraction.clamp(0.0, 1.0)
    } else {
        0.5
    }
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "Between 0 and a million"
)]
fn millionths(part: f64) -> u32 {
    (part * 1_000_000.0).round() as u32
}

/// Another edge takes the notch when the pointer is closer to it by this much.
const SWITCH: f64 = 24.0;

/// How a dragged notch is held: its edge, its middle from the pointer along that edge, and how
/// deep in the screen it was taken.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grip {
    pub edge: Edge,
    pub offset: f64,
    pub depth: f64,
}

/// How far a point is from an edge.
fn depth((bounds, work): (RECT, RECT), edge: Edge, point: POINT) -> f64 {
    f64::from(match edge {
        Edge::Top => point.y - bounds.top,
        Edge::Bottom => work.bottom - point.y,
        Edge::Left => point.x - work.left,
        Edge::Right => work.right - point.x,
    })
    .max(0.0)
}

impl Grip {
    /// `notch` is where the notch is on the screen.
    pub fn new(edge: Edge, screen: (RECT, RECT), notch: RECT, point: POINT) -> Self {
        let inside = (notch.left..notch.right).contains(&point.x)
            && (notch.top..notch.bottom).contains(&point.y);
        let offset = match edge {
            _ if !inside => 0.0,
            Edge::Top | Edge::Bottom => {
                f64::midpoint(f64::from(notch.left), f64::from(notch.right)) - f64::from(point.x)
            }
            Edge::Left | Edge::Right => {
                f64::midpoint(f64::from(notch.top), f64::from(notch.bottom)) - f64::from(point.y)
            }
        };
        Self {
            edge,
            offset,
            depth: depth(screen, edge, point),
        }
    }

    /// Where the pointer takes the notch: always a point of an edge, as parts of the screen.
    pub fn pull(&mut self, screen: (RECT, RECT), point: POINT, scale: f64) -> (f64, f64) {
        let held = (depth(screen, self.edge, point) - self.depth).max(0.0);
        let closest = [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right]
            .map(|edge| (depth(screen, edge, point), edge))
            .into_iter()
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((distance, edge)) = closest
            && edge != self.edge
            && distance + SWITCH * scale < held
        {
            *self = Self {
                edge,
                offset: 0.0,
                depth: 0.0,
            };
        }
        let (bounds, work) = screen;
        let along = |at: i32, from: i32, to: i32| {
            let length = f64::from((to - from).max(1));
            // Never a corner, which would be two edges at once.
            ((f64::from(at - from) + self.offset) / length).clamp(0.001, 0.999)
        };
        match self.edge {
            Edge::Top => (along(point.x, bounds.left, bounds.right), 0.0),
            Edge::Bottom => (along(point.x, work.left, work.right), 1.0),
            Edge::Left => (0.0, along(point.y, work.top, work.bottom)),
            Edge::Right => (1.0, along(point.y, work.top, work.bottom)),
        }
    }
}

/// Puts the notch at one of the places, instead of wherever it was dragged.
pub fn settle(settings: &mut NotchSettings, name: &str) {
    name.clone_into(&mut settings.notch_dock);
    settings.custom_notch_position = None;
}

/// The place closest to a closed notch of this size that was dragged to `from`.
pub fn nearest(
    (bounds, work): (RECT, RECT),
    from: Dock,
    (width, height): (f64, f64),
    scale: f64,
) -> &'static str {
    let middle = |dock: Dock| {
        let (width, height) = if dock.side() {
            (height, width)
        } else {
            (width, height)
        };
        let shape = Shape {
            dock,
            turn: f64::from(u8::from(dock.side())),
            width,
            height,
            top: 0.0,
            flat: (width, height),
        };
        let at = shape.place(bounds, work, scale);
        (
            f64::from(at.x),
            height.mul_add(0.5 * scale, f64::from(at.y)),
        )
    };
    let from = middle(from);
    let distance = |dock: Dock| {
        let to = middle(dock);
        (to.0 - from.0).hypot(to.1 - from.1)
    };
    SPOTS
        .iter()
        .min_by(|a, b| distance(a.1).total_cmp(&distance(b.1)))
        .map_or("top", |(name, _)| name)
}

/// Glass bends what is behind it at its own outline, so away from the top it floats as a pill.
pub fn floats(settings: &NotchSettings) -> bool {
    settings.enable_dynamic_island_mode
        || (settings.notch_style.eq_ignore_ascii_case("liquidglass")
            && of(settings).edge != Edge::Top)
}

impl Dock {
    pub fn side(self) -> bool {
        matches!(self.edge, Edge::Left | Edge::Right)
    }
}

/// The notch as it stands on its edge, for one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub dock: Dock,
    /// 1 when the notch stands upright on a side, 0 when it lies flat.
    pub turn: f64,
    /// Its size on the screen.
    pub width: f64,
    pub height: f64,
    /// From the window's anchor down to the notch.
    pub top: f64,
    flat: (f64, f64),
}

/// How much of the notch's full width the frame needs, from 0 (closed and quiet) to 1.
fn needs_width(frame: &Frame, closed: f64) -> f64 {
    let opened = (frame.height - closed - 4.0) / 48.0;
    let shown = [
        frame.volume.map(|pose| pose.alpha),
        frame.device.map(|pose| pose.alpha),
        frame.peek.map(|pose| pose.text_alpha),
        frame.notification.map(|_| 1.0),
        (frame.page != NotchView::Compact).then_some(opened),
        Some(opened),
    ];
    let need = shown
        .into_iter()
        .flatten()
        .fold(0.0_f64, f64::max)
        .clamp(0.0, 1.0);
    need * need * 2.0f64.mul_add(-need, 3.0)
}

impl Shape {
    /// `closed` is the height of the closed notch; `turns` is off where it may not stand upright.
    pub fn new(dock: Dock, frame: &Frame, (closed, top): (f64, f64), turns: bool) -> Self {
        let turn = if dock.side() && turns {
            1.0 - needs_width(frame, closed)
        } else {
            0.0
        };
        let between = |from: f64, to: f64| (to - from).mul_add(turn, from);
        Self {
            dock,
            turn,
            width: between(frame.width, frame.height),
            height: between(frame.height, frame.width),
            top,
            flat: (frame.width, frame.height),
        }
    }

    /// Where the window's anchor goes: the middle of the notch, `top` above it.
    pub fn place(&self, bounds: RECT, work: RECT, scale: f64) -> POINT {
        let side = self.dock.side();
        // The bars of Windows and of other apps stay reachable, except along the top.
        let area = if self.dock.edge == Edge::Top {
            bounds
        } else {
            work
        };
        let (left, right) = (f64::from(area.left), f64::from(area.right));
        let (top, bottom) = (f64::from(area.top), f64::from(area.bottom));
        let (half, height) = (self.width * 0.5 * scale, self.height * scale);
        let (gap, margin) = (self.top * scale, MARGIN * scale);
        let along = |from: f64, to: f64, length: f64| match self.dock.along {
            Along::Start => from + margin,
            Along::Middle => (from + to - length) * 0.5,
            Along::End => to - margin - length,
            // A notch that grows near a corner stays on the screen.
            Along::At(part) => (to - from)
                .mul_add(f64::from(part) / 1_000_000.0, from - length * 0.5)
                .min(to - margin - length)
                .max(from + margin),
        };
        let x = match self.dock.edge {
            Edge::Left => left + gap + half,
            Edge::Right => right - gap - half,
            Edge::Top | Edge::Bottom => along(left, right, half * 2.0) + half,
        };
        let y = match self.dock.edge {
            Edge::Top => top,
            Edge::Bottom => gap.mul_add(-2.0, bottom - height),
            Edge::Left | Edge::Right => along(top, bottom, height) - gap,
        };
        // The middle of the top keeps the pixel it always had.
        let x = if side || self.dock.along != Along::Middle {
            round_to_i32_ties_even(x)
        } else {
            area.left + (area.right - area.left) / 2
        };
        POINT {
            x,
            y: round_to_i32_ties_even(y),
        }
    }

    /// How far the notch travels out of the screen when it hides, for a slide from 0 to 1.
    pub fn slide(&self, extra: f64, scale: f64, amount: f64) -> (i32, i32) {
        let far = |length: f64| round_to_i32_ties_even((length + extra) * scale * amount);
        match self.dock.edge {
            Edge::Top => (0, -far(self.height)),
            Edge::Bottom => (0, far(self.height)),
            Edge::Left => (-far(self.width), 0),
            Edge::Right => (far(self.width), 0),
        }
    }

    /// A point of the picture on the screen, as the notch lying flat sees it: from the anchor's
    /// middle and top to the notch's own left and top edges.
    pub fn flat_point(&self, (x, y): (f64, f64)) -> (f64, f64) {
        let y = y - self.top;
        if self.turn > 0.5 {
            // Reading it means turning the head right: left of the notch is up.
            (y, self.width.mul_add(0.5, -x))
        } else {
            (self.flat.0.mul_add(0.5, x), y)
        }
    }

    pub fn attached(&self) -> bool {
        self.top < GAP
    }
}

/// Whether the pointer comes close enough to a notch away from the top to bring it back.
pub fn reveals(rect: RECT, margin: i32, point: POINT) -> bool {
    let margin = margin.max(0);
    point.x >= rect.left - margin
        && point.x < rect.right + margin
        && point.y >= rect.top - margin
        && point.y < rect.bottom + margin
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: RECT = RECT {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    };
    const WORK: RECT = RECT {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1032,
    };

    fn frames() -> crate::Result<(Frame, Frame)> {
        let mut view = crate::motion::MainView::new(crate::Layout {
            island: false,
            widget: true,
        })?;
        let closed = view.frame(0.0);
        view.toggle(10.0);
        view.frame(20.0);
        Ok((closed, view.frame(3000.0)))
    }

    #[test]
    fn every_place_keeps_the_whole_notch_on_the_screen() -> crate::Result<()> {
        let (closed, open) = frames()?;
        for (name, dock) in SPOTS {
            for frame in [&closed, &open] {
                for (top, scale) in [(0.0, 1.0), (8.0, 1.5)] {
                    let shape = Shape::new(dock, frame, (closed.height, top), true);
                    let at = shape.place(SCREEN, WORK, scale);
                    let half = shape.width * scale / 2.0;
                    let body = f64::from(at.y) + top * scale;
                    assert!(f64::from(at.x) - half >= -1.0, "{name}");
                    assert!(f64::from(at.x) + half <= 1921.0, "{name}");
                    assert!(body >= -1.0, "{name}");
                    let limit = if dock.edge == Edge::Top {
                        1080.0
                    } else {
                        1032.0
                    };
                    assert!(body + shape.height * scale <= limit + 1.0, "{name}");
                }
            }
        }
        Ok(())
    }

    fn dragged(x: f64, y: f64) -> Dock {
        of(&NotchSettings {
            custom_notch_position: Some(vnotch_core::settings::NotchPosition {
                x_fraction: x,
                y_fraction: y,
            }),
            ..Default::default()
        })
    }

    #[test]
    fn a_dragged_notch_goes_to_the_closest_place() {
        let near = |x, y| nearest((SCREEN, WORK), dragged(x, y), (200.0, 32.0), 1.0);
        assert_eq!(near(0.51, 0.0), "top");
        assert_eq!(near(0.08, 0.0), "top-left");
        assert_eq!(near(0.94, 0.0), "top-right");
        assert_eq!(near(0.5, 1.0), "bottom");
        assert_eq!(near(0.1, 1.0), "bottom-left");
        assert_eq!(near(0.0, 0.5), "left");
        assert_eq!(near(1.0, 0.5), "right");
        assert_eq!(near(1.0, 0.2), "right-top");
        assert_eq!(near(0.0, 0.8), "left-bottom");
        // Each place is the closest to itself, on a second screen and at another scale too.
        let screen = RECT {
            left: -2560,
            top: 200,
            right: 0,
            bottom: 1640,
        };
        for (name, dock) in SPOTS {
            assert_eq!(nearest((screen, screen), dock, (200.0, 32.0), 1.5), name);
        }
    }

    #[test]
    fn a_dragged_notch_never_leaves_the_edges() -> crate::Result<()> {
        let (closed, open) = frames()?;
        let notch = RECT {
            left: 860,
            top: 0,
            right: 1060,
            bottom: 32,
        };
        let taken = POINT { x: 900, y: 20 };
        let mut seen = Vec::new();
        for y in (-40..1130).step_by(37) {
            for x in (-60..1990).step_by(41) {
                for scale in [1.0, 1.5] {
                    let mut grip = Grip::new(Edge::Top, (SCREEN, WORK), notch, taken);
                    let (left, top) = grip.pull((SCREEN, WORK), POINT { x, y }, scale);
                    let dock = dragged(left, top);
                    assert_eq!(dock.edge, grip.edge, "{x} {y}");
                    seen.push(dock.edge);
                    for frame in [&closed, &open] {
                        let shape = Shape::new(dock, frame, (closed.height, 0.0), true);
                        let at = shape.place(SCREEN, WORK, scale);
                        let half = shape.width * scale * 0.5;
                        let (x, y) = (f64::from(at.x), f64::from(at.y));
                        let gap = match dock.edge {
                            Edge::Top => y,
                            Edge::Bottom => shape.height.mul_add(-scale, 1032.0 - y),
                            Edge::Left => x - half,
                            Edge::Right => 1920.0 - x - half,
                        };
                        assert!(gap.abs() <= 0.5, "{dock:?} is {gap} away");
                        assert!(x - half >= -0.5 && x + half <= 1920.5);
                        assert!(y >= 0.0 && shape.height.mul_add(scale, y) <= 1080.5);
                    }
                }
            }
        }
        for edge in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
            assert!(seen.contains(&edge));
        }
        Ok(())
    }

    #[test]
    fn the_notch_slides_under_the_pointer_and_changes_edge_near_another_one() {
        let screen = (SCREEN, WORK);
        let notch = RECT {
            left: 860,
            top: 0,
            right: 1060,
            bottom: 32,
        };
        let mut grip = Grip::new(Edge::Top, screen, notch, POINT { x: 900, y: 20 });
        // It keeps the point it was taken by, however far down the pointer goes.
        for y in [20, 200, 480] {
            let (x, top) = grip.pull(screen, POINT { x: 800, y }, 1.0);
            assert!((x - 860.0 / 1920.0).abs() < 1e-9 && top == 0.0);
        }
        // In a corner the edge does not change back and forth.
        grip.pull(screen, POINT { x: 15, y: 30 }, 1.0);
        assert_eq!(grip.edge, Edge::Top);
        grip.pull(screen, POINT { x: 15, y: 90 }, 1.0);
        assert_eq!(grip.edge, Edge::Left);
        grip.pull(screen, POINT { x: 30, y: 15 }, 1.0);
        assert_eq!(grip.edge, Edge::Left);
        assert_eq!(grip.pull(screen, POINT { x: 15, y: 516 }, 1.0), (0.0, 0.5));
    }

    #[test]
    fn the_middle_of_the_top_stays_where_it_always_was() -> crate::Result<()> {
        let (closed, open) = frames()?;
        for frame in [&closed, &open] {
            let shape = Shape::new(Dock::default(), frame, (closed.height, 0.0), true);
            let at = shape.place(SCREEN, WORK, 1.25);
            assert_eq!((at.x, at.y), (960, 0));
            assert!(shape.turn.abs() < f64::EPSILON);
        }
        Ok(())
    }

    #[test]
    fn a_closed_notch_stands_on_the_sides_and_lies_down_to_open() -> crate::Result<()> {
        let (closed, open) = frames()?;
        let side = dock(Edge::Left, Along::Middle);
        let shape = Shape::new(side, &closed, (closed.height, 0.0), true);
        assert!((shape.turn - 1.0).abs() < 1e-9);
        assert!((shape.width - closed.height).abs() < 1e-9);
        assert!((shape.height - closed.width).abs() < 1e-9);
        // The top of the standing notch is the left of the flat one.
        let (x, y) = shape.flat_point((shape.width / 2.0, 0.0));
        assert!(x.abs() < 1e-9 && y.abs() < 1e-9);
        let shape = Shape::new(side, &open, (closed.height, 0.0), true);
        assert!(shape.turn.abs() < 1e-9);
        assert!((shape.width - open.width).abs() < 1e-9);
        assert_eq!(shape.flat_point((-open.width / 2.0, 5.0)), (0.0, 5.0));
        Ok(())
    }

    #[test]
    fn an_unknown_name_falls_back_to_the_top() {
        let mut settings = NotchSettings {
            notch_dock: "Left-Bottom".into(),
            ..Default::default()
        };
        assert_eq!(of(&settings), dock(Edge::Left, Along::End));
        assert!(!floats(&settings));
        settings.notch_style = "liquidglass".into();
        assert!(floats(&settings));
        settings.notch_dock = "somewhere".into();
        assert_eq!(of(&settings), Dock::default());
    }
}
