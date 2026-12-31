//! Top-center screen anchor and pointer capture from `MainWindow.Gestures`.
use super::{Frame, Preview, RELEASE, Result, WM_MOUSELEAVE};
use crate::{
    devices::{Placement, displays},
    halo::dock,
};
use vnotch_core::platform::NotchView;
use windows_sys::Win32::Foundation::POINT;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetCapture, ReleaseCapture, SetCapture};
use windows_sys::Win32::UI::WindowsAndMessaging::{MSG, WM_CANCELMODE, WM_LBUTTONUP, WM_MOUSEMOVE};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_physical_pixels_are_still_a_click_and_crossing_back_keeps_dragging() {
        let origin = POINT { x: 350, y: -480 };
        let mut drag = Drag::start(POINT { x: 360, y: -455 }, origin);
        assert!(!drag.update(POINT { x: 357, y: -452 }));
        assert!(!drag.moved);
        assert!(drag.update(POINT { x: 356, y: -452 }));
        assert_eq!((drag.anchor.x, drag.anchor.y), (346, -477));
        assert!(drag.update(POINT { x: -800, y: 100 }));
        assert_eq!((drag.anchor.x, drag.anchor.y), (-810, 75));
        assert!(drag.update(POINT { x: 360, y: -455 }));
        assert!(drag.moved);
        assert_eq!((drag.anchor.x, drag.anchor.y), (350, -480));
    }

    #[test]
    fn dragging_intercepts_background_clicks_but_leaves_the_clock_interactive() -> Result<()> {
        let mut view = crate::motion::MainView::new(crate::Layout {
            island: true,
            widget: true,
        })?;
        view.settings.allow_notch_dragging = true;
        assert!(view.press((80.0, 12.0), 0.0, 0)?);
        assert_eq!(view.target(), NotchView::Compact);
        view.toggle(10.0);
        view.frame(1200.0);
        assert!(!view.press((380.0, 100.0), 1250.0, 0)?);
        assert_eq!(view.target(), NotchView::Timer);
        Ok(())
    }
}

pub(super) struct Drag {
    start: POINT,
    origin: POINT,
    anchor: POINT,
    moved: bool,
}

impl Drag {
    fn start(start: POINT, origin: POINT) -> Self {
        Self {
            start,
            origin,
            anchor: origin,
            moved: false,
        }
    }

    fn update(&mut self, point: POINT) -> bool {
        let dx = point.x.saturating_sub(self.start.x);
        let dy = point.y.saturating_sub(self.start.y);
        if !self.moved && dx.unsigned_abs() <= 3 && dy.unsigned_abs() <= 3 {
            return false;
        }
        self.moved = true;
        self.anchor = POINT {
            x: self.origin.x.saturating_add(dx),
            y: self.origin.y.saturating_add(dy),
        };
        true
    }
}

impl Preview {
    pub(super) fn fit_anchor(&mut self, frame: &Frame) -> Result<()> {
        if let Some(drag) = &self.notch_drag {
            self.monitor_center = drag.anchor;
        } else if let Some(screen) = self
            .display_bounds
            .as_ref()
            .filter(|_| self.view.settings.custom_notch_position.is_none())
        {
            let shape = self.surface.renderer.shape(frame);
            self.monitor_center = screen.dock(&shape, self.surface.scale);
        } else if let Some(screen) = &self.display_bounds {
            let top = if self.view.island { 8.0 } else { 0.0 };
            self.monitor_center = screen.place(
                &self.view.settings,
                (frame.width, frame.height + top),
                self.surface.scale,
            )?;
        }
        Ok(())
    }

    pub(super) fn begin_drag(&mut self, point: POINT) {
        self.hover_due = None;
        // SAFETY: A primary button press on this UI thread starts the capture.
        unsafe {
            SetCapture(self.hwnd);
            if GetCapture() == self.hwnd {
                self.notch_drag = Some(Drag::start(point, self.monitor_center));
            }
        }
    }

    pub(super) fn drag_event(&mut self, msg: &MSG, now: f64) -> Result<Option<bool>> {
        let Some(drag) = &mut self.notch_drag else {
            return Ok(None);
        };
        match msg.message {
            WM_MOUSEMOVE => return Ok(Some(drag.update(msg.pt))),
            WM_MOUSELEAVE => return Ok(Some(false)),
            WM_LBUTTONUP | RELEASE | WM_CANCELMODE => {}
            _ => return Ok(None),
        }
        // SAFETY: Never revoke a newer capture on a delayed WM_CAPTURECHANGED.
        unsafe {
            if GetCapture() == self.hwnd {
                if msg.message == RELEASE {
                    return Ok(Some(false));
                }
                ReleaseCapture();
            }
        }
        let Some(drag) = self.notch_drag.take() else {
            return Ok(None);
        };
        if drag.moved || msg.message != WM_LBUTTONUP {
            self.panels.plain_press = false;
        }
        if msg.message == WM_LBUTTONUP {
            if !drag.moved {
                self.view
                    .background_click(now, (self.inspector_locked(), self.panels.double_click));
            } else if self.view.settings.allow_notch_dragging || self.inspector_drag() {
                self.store_position(drag.anchor)?;
            }
        }
        Ok(Some(true))
    }

    fn store_position(&mut self, anchor: POINT) -> Result<()> {
        let screens = displays();
        let Some(position) = Placement::capture(&screens, anchor) else {
            crate::media::report(format_args!("Missing monitor for dropped notch"));
            return Ok(());
        };
        self.apply_placement(Some(&position))
    }

    pub(super) fn apply_placement(&mut self, position: Option<&Placement>) -> Result<()> {
        if let Some(dialog) = &mut self.panels.settings_window {
            if !dialog.preview_placement(position)? {
                return Ok(());
            }
        } else {
            self.preferences.save_placement(position.cloned())?;
        }
        let mut data = self.view.settings.clone_clean();
        Placement::apply(position, &mut data);
        if dock::of(&data) == dock::of(&self.view.settings) {
            Placement::apply(position, &mut self.view.settings);
            self.select_display(&data);
        } else {
            // Away from its edge the notch takes another shape.
            self.apply_settings(&data, self.panels.last_now);
        }
        Ok(())
    }

    /// A double click brings a dragged notch to the closest of its twelve places, closed.
    /// `false` when it was not dragged anywhere.
    pub(super) fn snap_to_edge(&mut self, now: f64) -> Result<bool> {
        let mut data = self.view.settings.clone_clean();
        if data.custom_notch_position.is_none() || !data.allow_notch_dragging {
            return Ok(false);
        }
        let Some(screen) = &self.display_bounds else {
            return Ok(false);
        };
        let (width, height, _) = Frame::initial_bounds(self.view.island, &data);
        let name = screen.nearest_dock(self.monitor_center, (width, height), self.surface.scale);
        if let Some(dialog) = &mut self.panels.settings_window {
            if !dialog.preview_dock(name)? {
                return Ok(true);
            }
        } else {
            self.preferences.save_dock(name)?;
        }
        dock::settle(&mut data, name);
        self.view.timer.cancel();
        if self.view.target() != NotchView::Compact {
            self.view.navigate(NotchView::Compact, now);
        }
        self.apply_settings(&data, now);
        Ok(true)
    }
}
