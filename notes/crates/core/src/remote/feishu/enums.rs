//! Feishu's fixed value sets: colours, code languages, callout emoji. Measured with the test app
//! on 2026-12-06 (feishu-sync.md §8.2): a document written with every value through `docs_ai`,
//! read back as XML (`export_style_attrs`) and as docx v1 block JSON.
//!
//! Colours: DocxXML names them (`light-orange`); Feishu writes them back as `rgb(…)` / `rgba(…)` in
//! XML and as numbers in block JSON, and which names it takes depends on where the colour is: a
//! text highlight takes `red`, a cell or callout fill `medium-red` for the same swatch, a
//! paragraph's own background none at all (dropped on write).

/// Where a colour is used: each place has its own swatches.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Palette {
    /// Text colour (`<span text-color>`, a callout's `text-color`); block JSON `text_color`.
    Text,
    /// Text highlight (`<span background-color>`, a button's colour); block JSON `background_color`.
    Highlight,
    /// A callout's fill.
    Fill,
    /// A table cell's fill: the callout's, but light gray a little see-through.
    Cell,
    /// A callout's border.
    Border,
}

/// (name, red, green, blue, alpha in hundredths, block JSON number), per palette.
type Swatch = (&'static str, u8, u8, u8, u8, u8);

const TEXT: &[Swatch] = &[("red", 216, 57, 49, 100, 1), ("orange", 222, 120, 2, 100, 2), ("yellow", 220, 155, 4, 100, 3), ("green", 46, 161, 33, 100, 4),
    ("blue", 36, 91, 219, 100, 5), ("purple", 100, 37, 208, 100, 6), ("gray", 143, 149, 158, 100, 7)];
const HIGHLIGHT: &[Swatch] = &[("light-red", 251, 191, 188, 100, 1), ("light-orange", 254, 212, 164, 80, 2), ("light-yellow", 255, 246, 122, 80, 3),
    ("light-green", 183, 237, 177, 80, 4), ("light-blue", 186, 206, 253, 70, 5), ("light-purple", 205, 178, 250, 70, 6), ("medium-gray", 222, 224, 227, 80, 7),
    ("red", 247, 105, 100, 100, 8), ("orange", 255, 165, 61, 100, 9), ("yellow", 255, 233, 40, 100, 10), ("green", 98, 210, 86, 100, 11),
    ("blue", 78, 131, 253, 55, 12), ("purple", 147, 90, 246, 55, 13), ("gray", 187, 191, 196, 100, 14), ("light-gray", 242, 243, 245, 100, 15)];
const FILL: &[Swatch] = &[("light-red", 254, 241, 241, 100, 1), ("light-orange", 255, 245, 235, 100, 2), ("light-yellow", 254, 255, 240, 100, 3),
    ("light-green", 240, 251, 239, 100, 4), ("light-blue", 240, 244, 255, 100, 5), ("light-purple", 246, 241, 254, 100, 6), ("medium-gray", 242, 243, 245, 100, 7),
    ("medium-red", 253, 226, 226, 100, 8), ("medium-orange", 254, 234, 210, 100, 9), ("medium-yellow", 255, 255, 204, 100, 10), ("medium-green", 217, 245, 214, 100, 11),
    ("medium-blue", 225, 234, 255, 100, 12), ("medium-purple", 236, 226, 254, 100, 13), ("gray", 239, 240, 241, 100, 14), ("light-gray", 245, 246, 247, 100, 15)];
const CELL: &[Swatch] = &[("light-red", 254, 241, 241, 100, 1), ("light-orange", 255, 245, 235, 100, 2), ("light-yellow", 254, 255, 240, 100, 3),
    ("light-green", 240, 251, 239, 100, 4), ("light-blue", 240, 244, 255, 100, 5), ("light-purple", 246, 241, 254, 100, 6), ("medium-gray", 242, 243, 245, 100, 7),
    ("medium-red", 253, 226, 226, 100, 8), ("medium-orange", 254, 234, 210, 100, 9), ("medium-yellow", 255, 255, 204, 100, 10), ("medium-green", 217, 245, 214, 100, 11),
    ("medium-blue", 225, 234, 255, 100, 12), ("medium-purple", 236, 226, 254, 100, 13), ("gray", 239, 240, 241, 100, 14), ("light-gray", 245, 246, 247, 90, 15)];
const BORDER: &[Swatch] = &[("red", 249, 142, 139, 100, 1), ("orange", 255, 186, 107, 100, 2), ("yellow", 255, 242, 88, 100, 3), ("green", 142, 224, 133, 100, 4),
    ("blue", 130, 167, 252, 100, 5), ("purple", 173, 130, 247, 100, 6), ("gray", 222, 224, 227, 100, 7)];

fn swatches(p: Palette) -> &'static [Swatch] {
    match p { Palette::Text => TEXT, Palette::Highlight => HIGHLIGHT, Palette::Fill => FILL, Palette::Cell => CELL, Palette::Border => BORDER }
}

/// The name Feishu keeps for `name` in `p`: Halo notes's other spellings of the same swatch mapped
/// (`medium-red` highlight → `red`, `red` fill → `medium-red`, `light-red` border → `red`,
/// `neutral` → `gray`); None when Feishu has no such swatch there (it would drop it).
pub fn canon(p: Palette, name: &str) -> Option<&'static str> {
    let hue = |n: &str| n.strip_prefix("light-").or_else(|| n.strip_prefix("medium-")).unwrap_or(n).to_string();
    let n = match (p, name) {
        (_, "neutral" | "light-neutral") if p == Palette::Border || p == Palette::Text => "gray".to_string(),
        (Palette::Highlight, n) if n.starts_with("medium-") && n != "medium-gray" => hue(n),
        (Palette::Fill | Palette::Cell, n) if ["red", "orange", "yellow", "green", "blue", "purple"].contains(&n) => format!("medium-{n}"),
        (Palette::Border | Palette::Text, n) => hue(n),
        (_, n) => n.to_string(),
    };
    swatches(p).iter().find(|s| s.0 == n).map(|s| s.0)
}

/// The CSS colour Feishu writes for a swatch in its XML (`rgb(255,245,235)`, `rgba(254,212,164,0.8)`).
pub fn css(p: Palette, name: &str) -> Option<String> {
    let s = swatches(p).iter().find(|s| s.0 == name)?;
    Some(if s.4 == 100 { format!("rgb({},{},{})", s.1, s.2, s.3) } else { format!("rgba({},{},{},{})", s.1, s.2, s.3, s.4 as f32 / 100.) })
}

/// A colour as Feishu wrote it back, by name: `rgb(…)` / `rgba(…)` matched to the palette's
/// swatch (alpha to the hundredth), a name kept when the palette has it.
pub fn name_of(p: Palette, value: &str) -> Option<&'static str> {
    let v = value.trim();
    if let Some(n) = swatches(p).iter().find(|s| s.0 == v) { return Some(n.0) }
    let inner = v.strip_prefix("rgba(").or_else(|| v.strip_prefix("rgb("))?.strip_suffix(')')?;
    let n: Vec<f32> = inner.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    let (r, g, b, a) = match n[..] { [r, g, b] => (r, g, b, 1.), [r, g, b, a] => (r, g, b, a), _ => return None };
    swatches(p).iter().find(|s| (s.1 as f32, s.2 as f32, s.3 as f32) == (r, g, b) && ((s.4 as f32 / 100.) - a).abs() < 0.006).map(|s| s.0)
}

/// Block JSON's number for a swatch (`text_color`, `background_color`, `border_color`).
pub fn number(p: Palette, name: &str) -> Option<u8> { swatches(p).iter().find(|s| s.0 == name).map(|s| s.5) }

/// The swatch block JSON's number stands for.
pub fn name_of_number(p: Palette, n: u64) -> Option<&'static str> { swatches(p).iter().find(|s| s.5 as u64 == n).map(|s| s.0) }

/// A callout written without a fill gets light orange; without a border, the fill's hue.
pub const CALLOUT_FILL: &str = "light-orange";

pub fn callout_border_for(fill: &str) -> &'static str {
    match fill.strip_prefix("light-").or_else(|| fill.strip_prefix("medium-")).unwrap_or(fill) {
        "red" => "red", "orange" => "orange", "yellow" => "yellow", "green" => "green", "blue" => "blue", "purple" => "purple",
        _ => "gray",
    }
}

// ------------------------------------------------------------------ code languages

/// DocxXML `lang` token ⇄ block JSON `language`. Every token of [`crate::lang::LANGS`] goes through
/// `docs_ai` as it is; block JSON numbers them (the published enum: Feishu's own reads leave out
/// `language` for some, the ones marked †). Mermaid, VHDL and Verilog have no number: block JSON
/// reads them as plain text.
const LANGUAGES: &[(&str, u8)] = &[("plaintext", 1), ("abap", 2), ("ada", 3), ("apache", 4), ("apex", 5), ("assembly", 6 /* † */), ("bash", 7), ("csharp", 8 /* † */),
    ("cpp", 9 /* † */), ("c", 10), ("cobol", 11), ("css", 12), ("coffeescript", 13), ("d", 14), ("dart", 15), ("delphi", 16), ("django", 17), ("dockerfile", 18),
    ("erlang", 19), ("fortran", 20), ("foxpro", 21), ("go", 22), ("groovy", 23), ("html", 24), ("htmlbars", 25), ("http", 26), ("haskell", 27), ("json", 28),
    ("java", 29), ("javascript", 30), ("julia", 31), ("kotlin", 32), ("latex", 33), ("lisp", 34), ("logo", 35), ("lua", 36), ("matlab", 37), ("makefile", 38),
    ("markdown", 39), ("nginx", 40), ("objectivec", 41 /* † */), ("openedgeabl", 42), ("php", 43), ("perl", 44), ("postscript", 45), ("powershell", 46),
    ("prolog", 47), ("protobuf", 48), ("python", 49), ("r", 50), ("rpg", 51), ("ruby", 52), ("rust", 53), ("sas", 54), ("scss", 55), ("sql", 56), ("scala", 57),
    ("scheme", 58), ("scratch", 59), ("shell", 60), ("swift", 61), ("thrift", 62), ("typescript", 63), ("vbscript", 64), ("vb", 65 /* † */), ("xml", 66),
    ("yaml", 67), ("cmake", 68), ("diff", 69), ("gherkin", 70), ("graphql", 71), ("glsl", 72 /* † */), ("properties", 73), ("solidity", 74), ("toml", 75)];

/// Whether `docs_ai` keeps this DocxXML `lang` token (all of Halo notes's menu does).
pub fn language_ok(token: &str) -> bool { crate::lang::LANGS.iter().any(|l| l.1 == token) }

pub fn language_number(token: &str) -> Option<u8> { LANGUAGES.iter().find(|l| l.0 == token).map(|l| l.1) }

/// The token for block JSON's `language` (absent or unknown: plain text).
pub fn language_of_number(n: Option<u64>) -> &'static str {
    n.and_then(|n| LANGUAGES.iter().find(|l| l.1 as u64 == n)).map_or("plaintext", |l| l.0)
}

// ------------------------------------------------------------------ callout emoji

/// The ids (emoji-mart's, as `crate::emoji` has them) of the emoji a callout keeps: of Halo notes's
/// table, the 927 that Feishu stored and wrote back as the same character with the same id.
/// The rest (newer emoji, ZWJ sequences, most with U+FE0F) it replaces with 💡, and four it
/// changes (👍 and 👫 come back with no emoji in XML, 🐞 as 🪲, 🤵 as 🤵‍♂️).
const EMOJI_IDS: &str = include_str!("emoji.txt");

/// The emoji Feishu writes when a callout's is not in its set.
pub const DEFAULT_EMOJI: &str = "💡";

fn emoji_table() -> &'static std::collections::HashMap<&'static str, &'static str> {
    static T: std::sync::LazyLock<std::collections::HashMap<&'static str, &'static str>> = std::sync::LazyLock::new(|| {
        let ok: std::collections::HashSet<&str> = EMOJI_IDS.lines().collect();
        crate::emoji::TSV.lines().filter_map(|l| { let mut f = l.split('\t').skip(1); Some((f.next()?, f.next()?)) }).filter(|(id, _)| ok.contains(id)).map(|(id, c)| (c, id)).collect()
    });
    &T
}

/// Feishu's id for a callout emoji it keeps (`💡` → `bulb`); None: one it would replace.
pub fn emoji_id(e: &str) -> Option<&'static str> { emoji_table().get(e).copied() }

/// The character for block JSON's `emoji_id`.
pub fn emoji_of_id(id: &str) -> Option<&'static str> { emoji_table().iter().find(|(_, i)| **i == id).map(|(c, _)| *c) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_go_both_ways() {
        for p in [Palette::Text, Palette::Highlight, Palette::Fill, Palette::Cell, Palette::Border] {
            for s in swatches(p) {
                assert_eq!(name_of(p, &css(p, s.0).unwrap()), Some(s.0));
                assert_eq!(name_of_number(p, number(p, s.0).unwrap() as u64), Some(s.0));
                assert_eq!(canon(p, s.0), Some(s.0));
            }
        }
        assert_eq!(name_of(Palette::Fill, "rgb(255,245,235)"), Some("light-orange"));
        assert_eq!(name_of(Palette::Highlight, "rgba(255, 246, 122, 0.8)"), Some("light-yellow"));
        assert_eq!(name_of(Palette::Cell, "rgba(245,246,247,0.9)"), Some("light-gray"));
        assert_eq!(name_of(Palette::Fill, "rgba(245,246,247,0.9)"), None);
        assert_eq!((canon(Palette::Highlight, "medium-red"), canon(Palette::Fill, "red"), canon(Palette::Border, "light-blue")), (Some("red"), Some("medium-red"), Some("blue")));
        assert_eq!((canon(Palette::Highlight, "neutral"), canon(Palette::Text, "light-red"), canon(Palette::Cell, "medium-gray")), (None, Some("red"), Some("medium-gray")));
        assert_eq!(callout_border_for("medium-gray"), "gray");
        // Halo notes's own palettes name only swatches Feishu has, once canonical.
        for n in crate::palette::BG_COLORS.iter().flatten() { assert!(canon(Palette::Highlight, n).is_some(), "{n}") }
        for n in crate::palette::CELL_BG_COLORS.iter().flatten() { assert!(canon(Palette::Cell, n).is_some(), "{n}") }
        for n in crate::palette::CALLOUT_BG_COLORS.iter().flatten() { assert!(canon(Palette::Fill, n).is_some(), "{n}") }
        for (n, _) in crate::palette::FONT_COLORS.iter().skip(1) { assert!(canon(Palette::Text, n.unwrap()).is_some()) }
    }

    #[test]
    fn languages_and_emoji() {
        for (_, t, _) in crate::lang::LANGS {
            assert!(language_ok(t));
            if !["mermaid", "vhdl", "verilog"].contains(t) { assert_eq!(language_of_number(language_number(t).map(u64::from)), *t) }
        }
        assert_eq!(language_of_number(None), "plaintext");
        assert_eq!((emoji_id("💡"), emoji_of_id("bulb")), (Some("bulb"), Some("💡")));
        assert_eq!((emoji_id("😀"), emoji_id("🫨"), emoji_id("⚠️"), emoji_id("👍")), (Some("grinning"), None, None, None));
        assert_eq!(emoji_table().len(), 927);
    }
}
