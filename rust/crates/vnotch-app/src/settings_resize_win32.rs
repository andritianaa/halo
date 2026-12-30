//! The settings window changes size: dragging its edges, full size, and what is remembered.
use super::*;
use crate::settings_view::layout::{Layout, Remembered};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetCursorPos, WM_LBUTTONDBLCLK};

/// In the `wParam` of mouse messages.
const LEFT_BUTTON: usize = 1;

/// The edges held by the pointer, and the window when it took them.
#[derive(Clone, Copy)]
struct Drag {
    edges: (i8, i8),
    from: POINT,
    rect: RECT,
    layout: Layout,
    work: RECT,
    moved: bool,
}

#[derive(Default)]
pub(super) struct Sizing {
    /// What the user chose, which a small screen may not have room for.
    pub wanted: Remembered,
    /// The edges under the pointer.
    over: Option<(i8, i8)>,
    drag: Option<Drag>,
    /// Where the pointer took the window to move it.
    held: Option<POINT>,
    /// Where the next picture goes, when the window moves with it.
    pub place: Option<POINT>,
}

impl Sizing {
    /// Hidden test windows neither read nor write what the user chose.
    pub fn load(probe: bool) -> Self {
        let folder = (!probe).then(crate::settings::profile_path);
        Self {
            wanted: match folder {
                Some(Ok(folder)) => Remembered::load(&folder),
                _ => Remembered::default(),
            },
            ..Self::default()
        }
    }

    pub fn cursor(&self) -> Option<CursorKind> {
        let edges = self.drag.map(|drag| drag.edges).or(self.over)?;
        Some(match edges {
            (0, _) => CursorKind::SizeNs,
            (_, 0) => CursorKind::SizeWe,
            (x, y) if x == y => CursorKind::SizeNwse,
            _ => CursorKind::SizeNesw,
        })
    }
}

/// The size of a screen's free area in units of a window drawn at `dpi`.
fn room(work: RECT, dpi: u32) -> (f64, f64) {
    let scale = f64::from(dpi) / 96.0;
    (
        f64::from(work.right - work.left) / scale,
        f64::from(work.bottom - work.top) / scale,
    )
}

/// The scale and the size of the window on this screen.
pub(super) fn fit(dpi: u32, work: RECT, wanted: Remembered) -> Result<(u32, Layout)> {
    let dpi = fit_dpi(dpi, work)?;
    Ok((dpi, wanted.layout(room(work, dpi))))
}

/// The window after the pointer moved by `by`. The edges across from those held do not move.
fn dragged(drag: &Drag, by: (i32, i32), dpi: u32) -> Layout {
    let scale = f64::from(dpi) / 96.0;
    let Drag {
        edges,
        rect,
        work,
        layout,
        ..
    } = *drag;
    let axis = |edge: i8, size: f64, by: i32, before: i32, after: i32| match edge {
        0 => size,
        1.. => (size + f64::from(by) / scale).min(f64::from(after) / scale),
        _ => (size - f64::from(by) / scale).min(f64::from(before) / scale),
    };
    Layout::new(
        axis(
            edges.0,
            layout.width,
            by.0,
            rect.right - work.left,
            work.right - rect.left,
        ),
        axis(
            edges.1,
            layout.height,
            by.1,
            rect.bottom - work.top,
            work.bottom - rect.top,
        ),
    )
}

fn cursor() -> io::Result<POINT> {
    let mut point = POINT::default();
    // SAFETY: The point is stack allocated.
    if unsafe { GetCursorPos(&raw mut point) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(point)
}

impl Dialog {
    /// The window moves once the pointer does, so that a second click can still be seen.
    pub(super) fn hold_to_move(&mut self) -> Result<()> {
        self.sizing.held = Some(cursor()?);
        // SAFETY: This HWND owns the gesture through release or lost capture.
        unsafe { SetCapture(self.hwnd) };
        Ok(())
    }

    /// Whether the gesture went to Windows, which moves the window until the button is released.
    fn moved_by_hold(&mut self, msg: &MSG) -> Result<bool> {
        let Some(from) = self.sizing.held else {
            return Ok(false);
        };
        let now = cursor()?;
        let far = (now.x - from.x).abs().max((now.y - from.y).abs()) > 3;
        let held = msg.message == WM_MOUSEMOVE && msg.wParam & LEFT_BUTTON != 0;
        if held && !far {
            return Ok(true);
        }
        if held
            || matches!(
                msg.message,
                WM_MOUSEMOVE | WM_LBUTTONUP | RELEASE | IME_RESET
            )
        {
            self.sizing.held = None;
            // SAFETY: Gives back the capture this window took for the gesture.
            unsafe {
                if GetCapture() == self.hwnd {
                    ReleaseCapture();
                }
            }
        }
        if held {
            // SAFETY: Delegate this gesture to the window manager for the move loop.
            unsafe { SendMessageW(self.hwnd, WM_NCLBUTTONDOWN, HTCAPTION as usize, 0) };
        }
        Ok(held)
    }

    /// Draws the window at another size, with its top left corner at `place`.
    fn resize(&mut self, layout: Layout, place: POINT) -> Result<()> {
        // These follow controls that are about to move.
        self.editor.input.dropdown = None;
        self.editor.input.keyboard_focus = None;
        self.pointer.priority_focus = None;
        self.surface.renderer.resize(layout)?;
        let image = &self.surface.renderer.image;
        let size = SIZE {
            cx: i32::try_from(image.width())?,
            cy: i32::try_from(image.height())?,
        };
        self.surface.set_size(size)?;
        self.sizing.place = Some(place);
        let painted = self.paint(false);
        self.sizing.place = None;
        painted
    }

    fn end_resize(&mut self) {
        let Some(drag) = self.sizing.drag.take() else {
            return;
        };
        // SAFETY: Gives back the capture this window took for the gesture.
        unsafe {
            if GetCapture() == self.hwnd {
                ReleaseCapture();
            }
        }
        if drag.moved {
            let Layout { width, height } = self.surface.renderer.layout;
            self.sizing.wanted = Remembered {
                width,
                height,
                maximized: false,
            };
            self.remember_size();
        }
    }

    fn remember_size(&self) {
        if self.probe {
            return;
        }
        let saved = crate::settings::profile_path()
            .and_then(|folder| Ok(self.sizing.wanted.save(&folder)?));
        if let Err(error) = saved {
            crate::media::report(format_args!("Saving the size of the settings: {error}"));
        }
    }

    fn drag_edge(&mut self, by: (i32, i32)) -> Result<()> {
        let Some(drag) = self.sizing.drag else {
            return Ok(());
        };
        let scale = self.surface.scale;
        let dpi = vnotch_core::platform::round_to_i32_ties_even(scale * 96.0).unsigned_abs();
        let layout = dragged(&drag, by, dpi);
        if layout == self.surface.renderer.layout {
            return Ok(());
        }
        if let Some(drag) = &mut self.sizing.drag {
            drag.moved = true;
        }
        let pixels = |value: f64| vnotch_core::platform::round_to_i32_ties_even(value * scale);
        let place = POINT {
            x: if drag.edges.0 < 0 {
                drag.rect.right - pixels(layout.width)
            } else {
                drag.rect.left
            },
            y: if drag.edges.1 < 0 {
                drag.rect.bottom - pixels(layout.height)
            } else {
                drag.rect.top
            },
        };
        self.resize(layout, place)
    }

    /// Fills the screen, or goes back to the size before that, around the same middle.
    fn toggle_full_size(&mut self) -> Result<()> {
        self.sizing.wanted.maximized ^= true;
        self.remember_size();
        let rect = bounds(self.hwnd)?;
        self.fit_to(monitor_work(rect)?, rect)
    }

    fn fit_to(&mut self, work: RECT, rect: RECT) -> Result<()> {
        let dpi = vnotch_core::platform::round_to_i32_ties_even(self.surface.scale * 96.0);
        let layout = self.sizing.wanted.layout(room(work, dpi.unsigned_abs()));
        if layout == self.surface.renderer.layout {
            return Ok(());
        }
        let pixels =
            |value: f64| vnotch_core::platform::round_to_i32_ties_even(value * self.surface.scale);
        let size = SIZE {
            cx: pixels(layout.width),
            cy: pixels(layout.height),
        };
        let middle = POINT {
            x: rect.left.midpoint(rect.right) - size.cx / 2,
            y: rect.top.midpoint(rect.bottom) - size.cy / 2,
        };
        self.resize(layout, placement(work, size, Some(middle)))
    }

    /// Takes what is about the size of the window. `raw` is not mirrored.
    pub(super) fn resize_event(&mut self, msg: &MSG, raw: (f64, f64)) -> Result<Option<Effect>> {
        if self.moved_by_hold(msg)? {
            return Ok(Some(Effect::None));
        }
        if let Some(drag) = self.sizing.drag {
            match msg.message {
                WM_MOUSEMOVE if msg.wParam & LEFT_BUTTON != 0 => {
                    let now = cursor()?;
                    self.drag_edge((now.x - drag.from.x, now.y - drag.from.y))?;
                    return Ok(Some(Effect::None));
                }
                WM_MOUSEMOVE | WM_LBUTTONUP | RELEASE | REPOSITION | IME_RESET | CANCEL
                | WM_CLOSE => self.end_resize(),
                _ => {}
            }
        }
        let still = !self.surface.renderer.entering();
        match msg.message {
            WM_MOUSEMOVE => {
                self.sizing.over = self.surface.renderer.layout.edges(raw).filter(|_| still);
            }
            super::super::WM_MOUSELEAVE => self.sizing.over = None,
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK if still => {
                let layout = self.surface.renderer.layout;
                if let Some(edges) = layout.edges(raw) {
                    let rect = bounds(self.hwnd)?;
                    self.sizing.drag = Some(Drag {
                        edges,
                        from: cursor()?,
                        rect,
                        layout,
                        work: monitor_work(rect)?,
                        moved: false,
                    });
                    self.cancel_ime_composition();
                    // SAFETY: This HWND owns the gesture through release or lost capture.
                    unsafe { SetCapture(self.hwnd) };
                    let open = self.editor.input.dropdown.take().is_some();
                    return Ok(Some(if open { Effect::Paint } else { Effect::None }));
                }
            }
            // The window may now be on a screen with another size and the same scale.
            WM_EXITSIZEMOVE | SIZE_MOVE_END => {
                let rect = bounds(self.hwnd)?;
                self.fit_to(monitor_work(rect)?, rect)?;
            }
            _ => {}
        }
        Ok(None)
    }

    /// A double click on the top of the window, where nothing else is.
    pub(super) fn full_size_click(&mut self, msg: &MSG, point: (f64, f64)) -> Result<bool> {
        let top = msg.message == WM_LBUTTONDBLCLK
            && (18.0..89.0).contains(&point.1)
            && (18.0..=self.surface.renderer.layout.right(862.0)).contains(&point.0)
            && !self.surface.renderer.entering()
            && self.editor.input.dropdown.is_none()
            && self.surface.renderer.hit(point).is_none();
        if top {
            self.toggle_full_size()?;
        }
        Ok(top)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK: RECT = RECT {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1040,
    };

    #[test]
    fn dragging_an_edge_keeps_the_other_one_and_the_screen() {
        let layout = Layout::new(1000.0, 800.4);
        let drag = |edges| Drag {
            edges,
            from: POINT::default(),
            rect: RECT {
                left: 300,
                top: 100,
                right: 1300,
                bottom: 900,
            },
            layout,
            work: WORK,
            moved: false,
        };
        let size = |edges, by| {
            let Layout { width, height } = dragged(&drag(edges), by, 96);
            (width, height)
        };
        assert_eq!(size((1, 0), (50, 70)), (1050.0, 800.4));
        assert_eq!(size((-1, 0), (50, 70)), (950.0, 800.4));
        assert_eq!(size((-1, -1), (-50, -70)), (1050.0, 870.4));
        assert_eq!(size((1, 1), (-900, -900)), (880.0, 710.4));
        assert_eq!(size((1, 0), (5000, 0)).0, 1620.0);
        assert_eq!(size((-1, 0), (-5000, 0)).0, 1300.0);
        assert!(size((0, 1), (0, 5000)).1 <= 940.0);
        assert!(size((0, -1), (0, -5000)).1 <= 900.0);
        // Twice the scale: the pointer goes half as far in units of the window.
        assert_eq!(
            dragged(&drag((1, 0)), (50, 0), 192).width,
            1000.0_f64.min(810.0).max(880.0)
        );
    }

    #[test]
    fn a_window_fits_its_screen_at_every_scale() -> Result<()> {
        for (width, height, dpi) in [
            (1920, 1040, 96),
            (1920, 1032, 144),
            (1366, 728, 120),
            (3840, 2080, 192),
            (2561, 1391, 120),
            (1024, 720, 192),
        ] {
            let work = RECT {
                left: 0,
                top: 0,
                right: width,
                bottom: height,
            };
            for maximized in [false, true] {
                let wanted = Remembered {
                    width: 5000.0,
                    height: 5000.0,
                    maximized,
                };
                let (dpi, layout) = fit(dpi, work, wanted)?;
                let view = SettingsView::sized(dpi, layout)?;
                let (w, h) = view.image.dimensions();
                assert!(i32::try_from(w)? <= width && i32::try_from(h)? <= height);
                let slack = width - i32::try_from(w)?;
                assert!(slack <= 2 || height - i32::try_from(h)? <= 2, "{slack}");
            }
        }
        Ok(())
    }
}
