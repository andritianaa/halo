//! A 视频或文件 card's kind and its type icon, painted inline by `RichTextElement` (the card
//! itself, its preview and toolbar: `editor::file`).

use crate::editor_theme::{self as theme, craft};
use gpui::*;
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Pdf,
    Word,
    Excel,
    Ppt,
    Video,
    Audio,
    Image,
    Zip,
    Text,
    Code,
    Other,
}

pub fn ext_of(name: &str) -> String {
    Path::new(name).extension().and_then(|s| s.to_str()).unwrap_or_default().to_ascii_lowercase()
}

pub fn kind_of(name: &str) -> Kind {
    match ext_of(name).as_str() {
        "pdf" => Kind::Pdf,
        "doc" | "docx" | "rtf" | "pages" | "odt" | "wps" => Kind::Word,
        "xls" | "xlsx" | "csv" | "numbers" | "ods" | "et" => Kind::Excel,
        "ppt" | "pptx" | "key" | "odp" | "dps" => Kind::Ppt,
        "mp4" | "mov" | "m4v" | "avi" | "mkv" | "webm" | "wmv" | "flv" | "3gp" | "mpg" | "mpeg" => Kind::Video,
        "mp3" | "m4a" | "wav" | "aac" | "flac" | "aiff" | "aif" | "caf" | "ogg" | "opus" | "wma" | "amr" => Kind::Audio,
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "heic" | "tif" | "tiff" | "svg" => Kind::Image,
        "zip" | "rar" | "7z" | "tar" | "gz" | "tgz" | "bz2" | "xz" => Kind::Zip,
        "txt" | "md" | "markdown" | "log" => Kind::Text,
        "rs" | "js" | "ts" | "tsx" | "jsx" | "py" | "go" | "java" | "c" | "cc" | "cpp" | "h" | "hpp" | "json" | "html" | "css" | "sh" | "swift"
        | "kt" | "rb" | "php" | "xml" | "yaml" | "yml" | "toml" | "sql" => Kind::Code,
        _ => Kind::Other,
    }
}

/// The type's colour: the content palette (Tailwind v4 500 shades),
/// grey for plain text and unknown files.
pub fn kind_color(k: Kind) -> u32 {
    match k {
        Kind::Pdf => craft::R400,
        Kind::Word | Kind::Code => 0x2b7fff,
        Kind::Excel => 0x00bc7d,
        Kind::Ppt => craft::O400,
        Kind::Video => 0x8e51ff,
        Kind::Audio => 0x00b8db,
        Kind::Image => 0x00bba7,
        Kind::Zip => 0xfe9a00,
        Kind::Text | Kind::Other => 0x9ea4aa,
    }
}

pub fn glyph(k: Kind) -> &'static str {
    match k {
        Kind::Pdf => "editor-icons/file-g-pdf.svg",
        Kind::Word => "editor-icons/file-g-word.svg",
        Kind::Excel => "editor-icons/file-g-excel.svg",
        Kind::Ppt => "editor-icons/file-g-ppt.svg",
        Kind::Video => "editor-icons/file-g-video.svg",
        Kind::Audio => "editor-icons/file-g-audio.svg",
        Kind::Image => "editor-icons/file-g-image.svg",
        Kind::Zip => "editor-icons/file-g-zip.svg",
        Kind::Code => "editor-icons/file-g-code.svg",
        Kind::Text | Kind::Other => "editor-icons/file-g-text.svg",
    }
}

/// The same icon painted into `b` (the inline chip).
pub fn paint_type_icon(k: Kind, b: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
    for (path, color) in [("editor-icons/file-page.svg", theme::c(kind_color(k))), ("editor-icons/file-fold.svg", theme::rgbaf(255, 255, 255, 0.45)), (glyph(k), gpui::white())] {
        let _ = window.paint_svg(b, path.into(), None, TransformationMatrix::unit(), color, cx);
    }
}
