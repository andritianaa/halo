//! The window's side of `on_top` (its `impl Workspace`): moved here from src/on_top.rs,
//! which keeps the feature's own types and logic.
use crate::app::Workspace;
use gpui::*;
use crate::on_top::set;

impl Workspace {
    /// The "…" menu's switch.
    pub fn set_on_top(&mut self, on: bool, window: &Window, cx: &mut Context<Self>) {
        self.on_top = on;
        set(window, on);
        cx.notify();
    }
}
