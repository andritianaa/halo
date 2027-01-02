//! 画板 as a block and as a file: an Excalidraw scene (`board::*`) inside a
//! document (`<whiteboard type="excalidraw" height="…">` holding the compact
//! scene JSON) or a standalone `.excalidraw` file (the official JSON). Reading
//! goes through `board::restore`, writing through `board::json`; deleted
//! elements are left out, as upstream's export does. See
//! docs/design/whiteboard-excalidraw.md (存储).

use crate::board::export_svg::{SvgExportOpts, export_to_svg};
use crate::board::json::{serialize_as_json, serialize_scene};
use crate::board_model::ExportedAppState;
use crate::board::restore::{RestoreOpts, load_file, load_scene};
use crate::board::text_measure::{Font, Measure};
use crate::board_model::types::FileData;

pub use crate::board_model::{Board, DEFAULT_HEIGHT, FILE_SOURCE};

impl Board {
    /// The document form (`{"elements":[…],"files":{…}}`); None when it isn't
    /// scene JSON (the element then stays as it came).
    pub fn from_scene(json: &str, height: f32) -> Option<Board> {
        let d = load_scene(json, &RestoreOpts::load()).ok()?;
        Some(Board::new(d.elements, d.files, d.app_state, height))
    }

    pub fn scene_json(&self) -> String { serialize_scene(&self.elements, &self.files, &self.app) }

    /// A `.excalidraw` file.
    pub fn from_file(json: &str) -> anyhow::Result<Board> {
        let d = load_file(json, &RestoreOpts::load()).map_err(anyhow::Error::msg)?;
        Ok(Board::new(d.elements, d.files, d.app_state, DEFAULT_HEIGHT))
    }

    pub fn file_json(&self) -> String { serialize_as_json(&self.elements, &self.app, &self.files, FILE_SOURCE) + "\n" }

    /// A standalone SVG (Markdown / HTML export): `href` turns an image file
    /// into what its `<image href>` says (None: left out).
    pub fn svg(&self, m: &dyn Measure, href: &dyn Fn(&FileData) -> Option<String>) -> String {
        let opts = SvgExportOpts { background: self.app.view_background_color.clone(), image_href: Some(href), ..Default::default() };
        export_to_svg(&self.elements, &self.files, m, &opts)
    }

    /// The image export dialog's SVG (`exportToSvg` with its options): the
    /// pictures as their data URLs (pass a board `with_inline_files`), the
    /// scene in `<metadata>` when `o.embed_scene` (`exportEmbedScene`).
    pub fn export_svg(&self, m: &dyn Measure, o: &ImageExport) -> String {
        let opts = SvgExportOpts { background: self.app.view_background_color.clone(), paint_background: o.background, dark: o.dark, exporting_frame: o.frame.clone(), scale: o.scale, ..Default::default() };
        let svg = export_to_svg(&self.elements, &self.files, m, &opts);
        if !o.embed_scene { return svg; }
        svg.replacen("<metadata></metadata>", &format!("<metadata>{}</metadata>", crate::board::encode::encode_svg_base64_payload(&self.file_json())), 1)
    }

    /// `svg` with images read from the library at `root` (or their data URL).
    pub fn svg_in(&self, root: &std::path::Path) -> String { self.svg(&ApproxMeasure, &|f| data_url_in(root, f)) }

    /// The board as it leaves the library (a copy, an exported
    /// `.excalidraw`): each image file carries its picture as a data URL, as
    /// upstream's `files` do, read from `.assets` under `root`. `keep_path`:
    /// the library path stays beside it (a copy, so a paste into the same
    /// library finds the file it has); otherwise it goes (an export names no
    /// file of ours). A file that can't be read is left as it was.
    pub fn with_inline_files(&self, root: &std::path::Path, keep_path: bool) -> Board {
        let mut out = self.clone();
        for f in out.files.values_mut() {
            if f.path.is_none() { continue }
            if let Some(u) = data_url_in(root, f) {
                f.data_url = Some(u);
                if !keep_path { f.path = None; }
            }
        }
        out
    }

    /// `file_json` with the pictures inside (`with_inline_files`): what an
    /// export writes, so the file opens anywhere.
    pub fn file_json_in(&self, root: &std::path::Path) -> String { self.with_inline_files(root, false).file_json() }

    /// Board JSON copied from a board (ours or excalidraw.com's
    /// `excalidraw/clipboard`), or a whole `.excalidraw` file, pasted into a
    /// document's body: a board block holding those elements (and the file's
    /// canvas). None for any other text, or JSON without elements.
    pub fn from_clipboard(text: &str) -> Option<Board> {
        use crate::board_model::consts::{EXPORT_DATA_TYPE_CLIPBOARD, EXPORT_DATA_TYPE_EXCALIDRAW};
        let t = text.trim().trim_start_matches('\u{feff}').trim_start();
        if !t.starts_with('{') { return None; }
        let v: serde_json::Value = serde_json::from_str(t).ok()?;
        let ty = v.get("type").and_then(serde_json::Value::as_str)?;
        if v.get("elements").is_none_or(|e| !e.is_array()) { return None; }
        let opts = RestoreOpts::load();
        let (elements, app) = match ty {
            EXPORT_DATA_TYPE_EXCALIDRAW => (crate::board::restore::restore_elements(v.get("elements"), None, &opts), crate::board::restore::restore_app_state(v.get("appState"), None)),
            EXPORT_DATA_TYPE_CLIPBOARD => (crate::board::restore::restore_elements(v.get("elements"), None, &opts), ExportedAppState::default()),
            // (skeletons, `excalidraw-api/clipboard`, need a text measurer: only a board takes them)
            _ => return None,
        };
        let b = Board::new(elements, crate::board::restore::restore_files(v.get("files")), app, DEFAULT_HEIGHT);
        (!b.elements.is_empty()).then_some(b)
    }

}

/// The image export dialog's choices (`appState.export*`, `exportingFrame`).
#[derive(Clone, Debug, PartialEq)]
pub struct ImageExport {
    /// `exportBackground`: the canvas color behind (else transparent).
    pub background: bool,
    /// `exportWithDarkMode`.
    pub dark: bool,
    /// `exportEmbedScene`: the scene inside the picture, so it opens again as elements.
    pub embed_scene: bool,
    /// `exportScale`: 1, 2 or 3.
    pub scale: f64,
    /// The single frame selected, exported on its own (`exportingFrame`).
    pub frame: Option<String>,
}

impl Default for ImageExport {
    fn default() -> Self { ImageExport { background: true, dark: false, embed_scene: false, scale: 1., frame: None } }
}

/// A file's picture as a data URL: its own, else read from `.assets` under `root`.
pub fn data_url_in(root: &std::path::Path, f: &FileData) -> Option<String> {
    use base64::Engine;
    if let Some(u) = &f.data_url && (f.path.is_none() || inline_picture_bytes(u).is_some()) { return Some(u.clone()); }
    let p = crate::library_paths::export_path_in(root, f.path.as_deref()?)?;
    let bytes = crate::vfs::read_bounded(&p, crate::vfs::EXPORT_FILE_LIMIT).ok()?;
    Some(format!("data:{};base64,{}", f.mime_type, base64::engine::general_purpose::STANDARD.encode(bytes)))
}

/// A data URL's bytes and the file extension its type takes in `.assets`
/// (`png`, `jpg`, `gif`, `webp`, `bmp`, `svg`); None for anything else.
pub fn data_url_bytes(url: &str) -> Option<(Vec<u8>, &'static str)> {
    let (head, b64) = inline_parts(url)?;
    let ext = match head.split(';').next()?.trim().to_ascii_lowercase().as_str() {
        "image/png" => "png", "image/jpeg" | "image/jpg" => "jpg", "image/gif" => "gif", "image/webp" => "webp", "image/bmp" | "image/x-ms-bmp" => "bmp",
        "image/svg+xml" => "svg", _ => return None,
    };
    Some((inline_bytes(b64)?, ext))
}

/// Renderers sniff the bytes even for images without a known attachment extension.
pub fn inline_picture_bytes(url: &str) -> Option<Vec<u8>> {
    inline_bytes(inline_parts(url)?.1)
}

fn inline_parts(url: &str) -> Option<(&str, &str)> {
    let (header, data) = url.trim().split_once(',')?;
    let (scheme, meta) = header.split_once(':')?;
    let (mime, encoding) = meta.rsplit_once(';')?;
    (scheme.eq_ignore_ascii_case("data") && encoding.eq_ignore_ascii_case("base64")).then_some((mime, data))
}

fn inline_bytes(data: &str) -> Option<Vec<u8>> {
    use base64::{Engine, engine::general_purpose::{STANDARD, STANDARD_NO_PAD}};
    use std::borrow::Cow;
    // Wrapping can even split a percent escape. Decode the URL once, preserving literal '+'.
    let mut payload = Cow::Borrowed(data);
    if data.bytes().any(|b| b.is_ascii_whitespace()) {
        payload.to_mut().retain(|c| !c.is_ascii_whitespace());
    }
    if payload.contains('%') {
        let mut decoded = crate::paste::percent_decode_str(&payload);
        decoded.retain(|c| !c.is_ascii_whitespace());
        payload = Cow::Owned(decoded);
    }
    if payload.is_empty() { return None }
    let engine = if payload.ends_with('=') { &STANDARD } else { &STANDARD_NO_PAD };
    engine.decode(payload.as_bytes()).ok()
}

/// A `.excalidraw` file as a document: titled by its file name, holding
/// the one board.
pub fn parse_file(text: &str, title: &str) -> anyhow::Result<crate::model::Document> {
    let bd = if text.trim().is_empty() { Board::default() } else { Board::from_file(text)? };
    Ok(file_doc(bd, title))
}

pub fn file_doc(bd: Board, title: &str) -> crate::model::Document {
    use crate::model::*;
    Document { title: RichText::plain(title), blocks: vec![Block::new(BlockKind::Board(std::sync::Arc::new(bd)), RichText::default())], ..Default::default() }
}

/// The board of a document opened from a `.excalidraw` file (its first
/// top-level one).
pub fn board_of(doc: &crate::model::Document) -> Option<&Board> {
    doc.blocks.iter().find_map(|b| if let crate::model::BlockKind::Board(bd) = &b.kind { Some(&**bd) } else { None })
}

/// `parse_file` reversed: the official JSON.
pub fn write_file(doc: &crate::model::Document) -> String { board_of(doc).cloned().unwrap_or_default().file_json() }

/// Text widths without a font system (export): wide characters one em,
/// others 0.55 em. The app measures with GPUI instead.
pub struct ApproxMeasure;
impl Measure for ApproxMeasure {
    fn line_width(&self, text: &str, font: Font) -> f64 {
        text.chars().map(|c| if unicode_width::UnicodeWidthChar::width(c).unwrap_or(1) >= 2 { 1. } else { 0.55 }).sum::<f64>() * font.size
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const FIXTURE: &str = include_str!("../tests/fixtures/board/all-elements.excalidraw");

    #[test]
    fn board_pictures_decode_the_same_for_display_and_storage() {
        for url in ["data:image/png;base64,+/8=", "DATA:IMAGE/PNG;BASE64,+/8",
                    "data:image/png;charset=utf-8;base64,%2\r\nB%0A%2F8%3D"] {
            assert_eq!(data_url_bytes(url), Some((vec![251, 255], "png")));
            assert_eq!(inline_picture_bytes(url), Some(vec![251, 255]));
        }
        for url in ["data:image/png;base64,", "data:image/png;base64,A", "data:image/png;base64,%252B/8=",
                    "https://host/x;base64,+/8=", "data:image/svg+xml,%3Csvg%3E"] {
            assert!(inline_picture_bytes(url).is_none());
        }
        assert!(data_url_bytes("data:text/plain;base64,YQ==").is_none());
    }

    #[test]
    fn board_json_with_bom_pastes_into_a_note_or_a_board() {
        let file = format!("\u{feff}\n{FIXTURE}");
        let board = Board::from_clipboard(&file).unwrap();
        assert_eq!(board, Board::from_clipboard(FIXTURE).unwrap());
        let data = crate::board::clipboard::parse_clipboard(Some(&file), None, false);
        assert!(data.elements.is_some());
        let text = "\u{feff}plain text";
        let plain = crate::board::clipboard::parse_clipboard(Some(text), None, false);
        assert_eq!(plain.text.as_deref(), Some(text));
    }

    #[test]
    fn exported_inline_picture_drops_the_library_path_but_a_copy_keeps_it() {
        let root = crate::vfs::TestDir::new("board-inline-export");
        let mut b = Board::from_file(FIXTURE).unwrap();
        b.files.get_mut("file1").unwrap().path = Some(".assets/plot.png".into());
        let copy = b.with_inline_files(&root, true);
        let exported = Board::from_file(&b.file_json_in(&root)).unwrap();
        assert!(exported.files["file1"].path.is_none());
        assert_eq!(exported.files["file1"].data_url, b.files["file1"].data_url);
        assert_eq!(copy.files["file1"].path.as_deref(), Some(".assets/plot.png"));
        b.files.get_mut("file1").unwrap().data_url = Some("data:image/png;base64,".into());
        assert_eq!(b.with_inline_files(&root, false).files, b.files);
        crate::vfs::create_dir_all(root.join(".assets")).unwrap();
        crate::vfs::write(root.join(".assets/plot.png"), b"plot").unwrap();
        let fallback = b.with_inline_files(&root, false);
        assert_eq!(data_url_bytes(fallback.files["file1"].data_url.as_deref().unwrap()).unwrap().0, b"plot");
    }

    #[test]
    fn file_and_scene_forms_round_trip() {
        let b = Board::from_file(FIXTURE).unwrap();
        assert!(!b.elements.is_empty());
        assert_eq!(Board::from_file(&b.file_json()).unwrap(), b);
        let s = Board::from_scene(&b.scene_json(), 300.).unwrap();
        assert_eq!((&s.elements, &s.files, s.height), (&b.elements, &b.files, 300.));
        assert_eq!(s.scene_json(), b.scene_json());
        let text = b.plain_text();
        assert!(text.contains("Hello world") && text.contains("Group A"), "{text}");
        assert!(Board::from_scene("[1]", 1.).is_none() && Board::from_scene("nope", 1.).is_none());
        assert!(b.svg_in(std::path::Path::new("/nonexistent")).starts_with("<svg"));
    }
}
