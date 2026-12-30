//! 放大 / 缩小 / 实际大小 (⌘+ ⌘− ⌘0, Ctrl off the Mac): the note's text size, as Typora
//! zooms only the document, never the sidebar or the bar above it. A step is
//! 外观 › 正文字号 moved (`themes::doc_zoom_step`), so the setting follows and is
//! kept as it is (with the top-level folder in front, W21). The 画板 and the image
//! viewer bind the same keys in their own contexts and keep them.
use gpui::*;

use crate::shell::{ResetTextZoom, ZoomInText, ZoomOutText};

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("cmd-=", ZoomInText, None),
        KeyBinding::new("cmd-+", ZoomInText, None),
        KeyBinding::new("cmd--", ZoomOutText, None),
        KeyBinding::new("cmd-0", ResetTextZoom, None),
    ]);
}
