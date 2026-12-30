//! A 按钮's looks, painted inline by `RichTextElement` (its popover and panel: `editor::button`).

use crate::editor_theme::{c, craft};
use gpui::*;

/// A button colour's text and fill at rest, hovered, pressed and disabled
/// (`light-x` / `deep-x` names, painted from the palette).
pub struct Palette {
    pub text: Hsla,
    pub bg: Hsla,
    pub hover_text: Hsla,
    pub hover_bg: Hsla,
    pub active_text: Hsla,
    pub active_bg: Hsla,
    pub disabled_bg: Hsla,
}

/// The color picker's two rows, in order.
pub const COLORS: [[&str; 8]; 2] = [
    ["light-red", "light-orange", "light-green", "light-wathet", "light-blue", "light-carmine", "light-purple", "light-neutral"],
    ["deep-red", "deep-orange", "deep-green", "deep-wathet", "deep-blue", "deep-carmine", "deep-purple", "deep-neutral"],
];

/// Existing documents write orange as `origin`; read both.
pub fn normalize_color(name: &str) -> &str {
    match name {
        "light-origin" => "light-orange",
        "deep-origin" => "deep-orange",
        n if COLORS.iter().flatten().any(|c| *c == n) => n,
        _ => crate::model::BUTTON_DEFAULT_COLOR,
    }
}

pub fn palette(name: &str) -> Palette {
    // (100, 200, 300, 400, 500, 600, 700) of each hue: the content palette
    // (Tailwind v4 ramps, the `contentPalette` tokens; wathet is cyan,
    // carmine pink, green emerald) and, for blue, the ramp around the accent.
    let hue = |h: &str| -> [u32; 7] {
        match h {
            "red" => [craft::R100, craft::R200, craft::R300, craft::R350, craft::R400, craft::R500, craft::R600],
            "orange" => [craft::O100, craft::O200, craft::O300, craft::O350, craft::O400, craft::O500, craft::O600],
            "green" => [0xd0fae5, 0xa4f4cf, 0x5ee9b5, 0x00d492, 0x00bc7d, 0x009966, 0x007a55],
            "wathet" => [0xcefafe, 0xa2f4fd, 0x53eafd, 0x00d3f3, 0x00b8db, 0x0092b8, 0x007595],
            "carmine" => [0xfce7f3, 0xfccee8, 0xfda5d5, 0xfb64b6, 0xf6339a, 0xe60076, 0xc6005c],
            "purple" => [0xede9fe, 0xddd6ff, 0xc4b4ff, 0xa684ff, 0x8e51ff, 0x7f22fe, 0x7008e7],
            _ => [craft::B100, craft::B200, craft::B300, craft::B400, craft::B500, craft::B600, craft::B700],
        }
    };
    let name = normalize_color(name);
    let (deep, h) = name.split_once('-').map(|(a, b)| (a == "deep", b)).unwrap_or((false, "blue"));
    let v = hue(h);
    if h == "neutral" {
        return if deep {
            Palette { text: c(craft::N00), bg: c(craft::N800), hover_text: c(craft::N00), hover_bg: c(craft::N650), active_text: c(craft::N00), active_bg: c(craft::N950), disabled_bg: c(craft::N200) }
        } else {
            Palette { text: c(craft::N900), bg: c(craft::N200), hover_text: c(craft::N900), hover_bg: c(craft::N300), active_text: c(craft::N900), active_bg: c(craft::N400), disabled_bg: c(craft::N200) }
        };
    }
    if deep {
        // The 500 fill, 400 under the pointer, 600 pressed; white label.
        let w = c(craft::N00);
        return Palette { text: w, bg: c(v[4]), hover_text: w, hover_bg: c(v[3]), active_text: w, active_bg: c(v[5]), disabled_bg: c(v[0]) };
    }
    // A 100 tint with the 600 label, a shade deeper per state; the light
    // hues (orange, wathet) darken their label on hover and press.
    // In the dark the 600 label keeps its lightness while the tint mirrors a step above the page
    // (3.9:1 on its own chip): each label is raised until it reads 4.5:1 on the fill under it.
    let on = |fg: Hsla, bg: Hsla| if crate::theme::dark() { crate::theme::lift_on(fg, bg, 4.5) } else { fg };
    let text = c(v[5]);
    let deeper = if matches!(h, "orange" | "wathet") { c(v[6]) } else { text };
    Palette { text: on(text, c(v[0])), bg: c(v[0]), hover_text: on(deeper, c(v[1])), hover_bg: c(v[1]), active_text: on(deeper, c(v[2])), active_bg: c(v[2]), disabled_bg: c(v[0]) }
}

/// The button at rest: level 1 (`shadow::rest`).
pub fn shadow_s1() -> Vec<BoxShadow> {
    crate::design::shadow::rest()
}

/// The button lifted (hovered, pressed, being edited): level 2 (`shadow::toast`).
pub fn shadow_s4() -> Vec<BoxShadow> {
    crate::design::shadow::toast()
}

/// Font size, line height and weight of the button inside a paragraph
/// laid out with `size` / `weight`: in body text and table cells a 13pt
/// label as tall as the line; in a heading (bold or semibold)
/// a semibold label scaled with the heading, as tall as its line.
pub fn metrics(size: f32, weight: FontWeight) -> (f32, f32, FontWeight, bool) {
    let heading = weight != FontWeight::NORMAL;
    if !heading {
        return (13., if size < 15. { 20. } else { 22. }, FontWeight::NORMAL, false);
    }
    let (fs, lh) = match size as i32 {
        21 => (16., 27.),
        19 => (15., 25.),
        18 => (14., 24.),
        16 => (13., 24.),
        _ => (13., 22.),
    };
    (fs, lh, FontWeight::SEMIBOLD, true)
}
