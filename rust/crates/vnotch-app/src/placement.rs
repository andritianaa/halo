//! Place on the screen and pointer capture from `MainWindow.Gestures`.
use super::{Frame, Preview, RELEASE, Result, WM_MOUSELEAVE};
use crate::{
    devices::{Placement, displays},
    halo::dock,
};
use vnotch_core::platform::NotchView;
use vnotch_core::settings::{NotchPosition, NotchSettings};
use windows_sys::Win32::Foundation::POINT;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetCapture, ReleaseCapture, SetCapture};
use windows_sys::Win32::UI::WindowsAndMessaging::{MSG, WM_CANCELMODE, WM_LBUTTONUP, WM_MOUSEMOVE};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_physical_pixels_are_still_a_click_and_crossing_back_keeps_dragging() {
        let mut drag = Drag::start(POINT { x: 360, y: -455 }, None, &NotchSettings::default());
        assert!(!drag.moves(POINT { x: 357, y: -452 }));
        assert!(!drag.moved);
        assert!(drag.moves(POINT { x: 356, y: -452 }));
        assert!(drag.moves(POINT { x: 360, y: -455 }));
        assert!(drag.moved);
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
    moved: bool,
    grip: Option<dock::Grip>,
    /// Where it was: a drag that is interrupted puts it back.
    before: (Option<NotchPosition>, String, i32),
    last: Option<Placement>,
}

impl Drag {
    fn start(start: POINT, grip: Option<dock::Grip>, data: &NotchSettings) -> Self {
        Self {
            start,
            moved: false,
            grip,
            before: (
                data.custom_notch_position.clone(),
                data.monitor_device_id.clone(),
                data.monitor_index,
            ),
            last: None,
        }
    }

    fn moves(&mut self, point: POINT) -> bool {
        self.moved |= point.x.abs_diff(self.start.x) > 3 || point.y.abs_diff(self.start.y) > 3;
        self.moved
    }
}

impl Preview {
    pub(super) fn fit_anchor(&mut self, frame: &Frame) -> Result<()> {
        if let Some(screen) = &self.display_bounds {
            let shape = self.surface.renderer.shape(frame);
            self.monitor_center = screen.dock(&shape, self.surface.scale);
        }
        Ok(())
    }

    pub(super) fn begin_drag(&mut self, point: POINT) {
        self.hover_due = None;
        // SAFETY: A primary button press on this UI thread starts the capture.
        unsafe {
            SetCapture(self.hwnd);
            if GetCapture() == self.hwnd {
                let edge = dock::of(&self.view.settings).edge;
                let grip = self
                    .display_bounds
                    .as_ref()
                    .map(|screen| screen.grip(edge, super::HIT_AREA.get(), point));
                self.notch_drag = Some(Drag::start(point, grip, &self.view.settings));
            }
        }
    }

    pub(super) fn drag_event(&mut self, msg: &MSG, now: f64) -> Result<Option<bool>> {
        if self.notch_drag.is_none() {
            return Ok(None);
        }
        match msg.message {
            WM_MOUSEMOVE => return Ok(Some(self.drag_to(msg.pt, now))),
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
            } else if (self.view.settings.allow_notch_dragging || self.inspector_drag())
                && let Some(place) = &drag.last
            {
                if !self.apply_placement(Some(place))? {
                    self.put_back(&drag, now);
                }
            } else {
                self.put_back(&drag, now);
            }
        } else {
            self.put_back(&drag, now);
        }
        Ok(Some(true))
    }

    /// The notch follows the pointer along the edges of the screens, and never leaves them.
    fn drag_to(&mut self, point: POINT, now: f64) -> bool {
        let scale = self.surface.scale;
        let Some(drag) = &mut self.notch_drag else {
            return false;
        };
        if !drag.moves(point) {
            return false;
        }
        let Some(place) = drag
            .grip
            .as_mut()
            .and_then(|grip| Placement::pull(&displays(), point, grip, scale))
        else {
            return false;
        };
        drag.last = Some(place.clone());
        let mut data = self.view.settings.clone_clean();
        Placement::apply(Some(&place), &mut data);
        self.show_placement(&data, now);
        true
    }

    pub(super) fn put_back(&mut self, drag: &Drag, now: f64) {
        if drag.last.is_some() {
            let mut data = self.view.settings.clone_clean();
            (
                data.custom_notch_position,
                data.monitor_device_id,
                data.monitor_index,
            ) = drag.before.clone();
            self.show_placement(&data, now);
        }
    }

    /// Takes only the place of the notch from `data`.
    fn show_placement(&mut self, data: &NotchSettings, now: f64) {
        let (old, new) = (dock::of(&self.view.settings), dock::of(data));
        if dock::floats(data) != dock::floats(&self.view.settings) {
            // Glass takes another shape away from the top.
            self.apply_settings(data, now);
            return;
        }
        let settings = &mut self.view.settings;
        let moved = settings.monitor_device_id != data.monitor_device_id
            || settings.monitor_index != data.monitor_index;
        settings
            .custom_notch_position
            .clone_from(&data.custom_notch_position);
        settings
            .monitor_device_id
            .clone_from(&data.monitor_device_id);
        settings.monitor_index = data.monitor_index;
        if moved {
            self.select_display(data);
        }
        if old.edge == new.edge {
            self.surface.renderer.docked.dock = new;
        } else {
            self.surface.renderer.configure(&self.view.settings);
        }
    }

    /// `false` when Settings cannot take it now.
    pub(super) fn apply_placement(&mut self, position: Option<&Placement>) -> Result<bool> {
        if let Some(dialog) = &mut self.panels.settings_window {
            if !dialog.preview_placement(position)? {
                return Ok(false);
            }
        } else {
            self.preferences.save_placement(position.cloned())?;
        }
        let mut data = self.view.settings.clone_clean();
        Placement::apply(position, &mut data);
        self.show_placement(&data, self.panels.last_now);
        Ok(true)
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
        let name = screen.nearest_dock(dock::of(&data), (width, height), self.surface.scale);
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
