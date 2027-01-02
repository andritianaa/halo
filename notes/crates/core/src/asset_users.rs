//! Which documents use a picture or an attachment (云端空间's 用在《…》, docs/design/cloud-space.md):
//! the folder's documents are read once and each listed file is looked for by name, the way
//! `Store::unused_assets_at` matches one (a name, or an attachment's `files/<id>/` id; the ways a name is
//! written down undone first). Only the documents of the folder itself: not its 回收站 or history, which
//! is what keeps a file "in use" there but not what a person means by "used in". Nothing is written.

use crate::vfs::KindExt as _;
use std::collections::BTreeMap;
use std::path::Path;

// Match the spelling used by sync_base across case-insensitive volumes and
// decomposed macOS file names. Keep the original paths in the scan results.
pub(crate) fn reference_key(s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    if s.is_ascii() { return s.to_ascii_lowercase() }
    s.nfc().flat_map(char::to_lowercase).collect()
}

/// A synced page or its backup may be UTF-16. Treating those bytes as UTF-8
/// inserts NULs between letters and makes even an ASCII reference disappear.
pub(crate) fn reference_text(bytes: &[u8]) -> std::borrow::Cow<'_, str> {
    let le = bytes.starts_with(&[0xff, 0xfe]);
    if !le && !bytes.starts_with(&[0xfe, 0xff]) { return String::from_utf8_lossy(bytes) }
    let units = bytes[2..].as_chunks::<2>().0.iter().map(|&b| {
        if le { u16::from_le_bytes(b) } else { u16::from_be_bytes(b) }
    });
    std::borrow::Cow::Owned(char::decode_utf16(units).map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER)).collect())
}

/// For each of `paths` (relative to `root`, as the cloud lists them), the documents that mention it,
/// relative to `root` and sorted; files no document mentions are left out. A folder that can't be read is skipped.
pub fn asset_users(root: &Path, paths: &[String]) -> BTreeMap<String, Vec<String>> {
    // What a reference holds: an attachment's id, else the file's name.
    let key = |p: &str| -> String {
        let parts: Vec<&str> = p.split('/').collect();
        let n = parts.len();
        if n >= 3 && parts[n - 3] == "files" { parts[n - 2].to_string() } else { parts[n - 1].to_string() }
    };
    let needles: Vec<(String, String)> = paths.iter().map(|p| (p.clone(), reference_key(&key(p)))).filter(|(_, k)| k.len() >= 3).collect();
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    if needles.is_empty() { return out }
    let mut docs = vec![];
    walk(root, root, &mut docs);
    docs.sort();
    for rel in docs {
        let full = root.join(&rel);
        // A document doesn't use itself.
        let text = if full.extension().is_some_and(|e| e.eq_ignore_ascii_case("sqlite")) { table_text(&full) } else { crate::vfs::read(&full).ok().map(|b| reference_text(&b).into_owned()) };
        let Some(text) = text else { continue };
        let text = reference_key(&text);
        let mut loose: Option<String> = None;
        for (path, name) in &needles {
            if *path == rel { continue }
            let hit = text.contains(name.as_str()) || loose.get_or_insert_with(|| reference_key(&reference_spellings(&text))).contains(name.as_str());
            if hit { out.entry(path.clone()).or_default().push(rel.clone()) }
        }
    }
    out
}

/// The documents under `dir` (relative to `root`): what a folder lists, not `.halo/`, asset folders or what a scan skips.
fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) {
    let Ok(rd) = crate::vfs::read_dir(dir) else { return };
    let entries: Vec<_> = rd.flatten().collect();
    let names: Vec<String> = entries.iter().filter_map(|e| e.file_name().to_str().map(str::to_string)).collect();
    let parent = dir.file_name().and_then(|n| n.to_str()).unwrap_or("");
    for e in entries {
        let Some(name) = e.file_name().to_str().map(str::to_string) else { continue };
        let Ok(t) = e.file_type() else { continue };
        if t.fs_is_dir() {
            if name.starts_with('.') || crate::library_paths::is_assets_dir(&name) || crate::shown::skips_folder(&e.path(), &name, parent, &names) { continue }
            walk(root, &e.path(), out);
        } else if t.fs_is_file() && crate::doc_kind::kind_of_name(&name).is_some() && !crate::doc_kind::is_pdf_name(&name) && let Ok(rel) = e.path().strip_prefix(root) {
            out.push(rel.to_string_lossy().replace('\\', "/"))
        }
    }
}

/// The pages' own folders of pictures and attachments under `root` (`周报.assets/`, store/doc_assets.rs),
/// relative to it with `/`: where a folder lists its documents, not `.halo/` or what a scan skips.
pub fn own_asset_dirs(root: &Path) -> Vec<String> {
    fn go(root: &Path, dir: &Path, out: &mut Vec<String>) {
        let Ok(rd) = crate::vfs::read_dir(dir) else { return };
        let entries: Vec<_> = rd.flatten().collect();
        let names: Vec<String> = entries.iter().filter_map(|e| e.file_name().to_str().map(str::to_string)).collect();
        let parent = dir.file_name().and_then(|n| n.to_str()).unwrap_or("");
        for e in entries {
            let Some(name) = e.file_name().to_str().map(str::to_string) else { continue };
            if name.starts_with('.') || !e.file_type().is_ok_and(|t| t.fs_is_dir()) { continue }
            if crate::library_paths::is_assets_dir(&name) {
                if let Ok(rel) = e.path().strip_prefix(root) { out.push(rel.to_string_lossy().replace('\\', "/")) }
            } else if !crate::shown::skips_folder(&e.path(), &name, parent, &names) { go(root, &e.path(), out) }
        }
    }
    let mut out = vec![];
    if !crate::library_paths::flat_at(root) { go(root, root, &mut out); }
    out.sort();
    out
}

fn table_text(path: &Path) -> Option<String> {
    #[cfg(not(target_family = "wasm"))]
    return crate::table::sqlite::all_text(path).ok();
    #[cfg(target_family = "wasm")]
    { let _ = path; None }
}

/// A literal percent escape may coexist with XML or Markdown quoting. Keep
/// the intermediate spelling too: R&amp;D%20.png can refer to R&D%20.png.
/// Separate alternatives so a match cannot straddle the end of a document.
pub(crate) fn reference_spellings(text: &str) -> String {
    let mut out = decoded(text);
    // A Markdown destination or a database cell may contain a literal "&amp;"
    // alongside URL escapes. Keep that name as well as the HTML reading.
    if text.contains('&') && text.contains(';') && text.contains(['%', '\\']) {
        out.push('\0');
        out.push_str(&decode_path(text, false));
    }
    // A Windows separator before %E5... can also be read as a Markdown
    // escape for the percent sign. Keep both readings when looking for uses.
    if text.contains(r"\%") {
        out.push('\0');
        out.push_str(&decoded(&text.replace(r"\%", "/%")));
    }
    let numeric = text.contains("&#");
    if (text.contains('%') && text.contains(['&', '\\'])) || text.contains("&amp;#") || numeric {
        out.push('\0');
        let start = out.len();
        let mut rest = text;
        while let Some(i) = rest.find(['&', '\\']) {
            out.push_str(&rest[..i]);
            rest = &rest[i..];
            if let Some((ch, n)) = crate::paste::char_ref(rest) {
                out.push(ch);
                rest = &rest[n..];
            } else if let Some(next) = rest.strip_prefix('\\').filter(|s| s.as_bytes().first().is_some_and(u8::is_ascii_punctuation)) {
                out.push(next.as_bytes()[0] as char);
                rest = &next[1..];
            } else if let Some((entity, ch)) = [("&amp;", '&'), ("&apos;", '\''), ("&lt;", '<'), ("&gt;", '>'), ("&quot;", '"')]
                .into_iter().find(|(entity, _)| rest.starts_with(entity)) {
                out.push(ch);
                rest = &rest[entity.len()..];
            } else {
                out.push(rest.as_bytes()[0] as char);
                rest = &rest[1..];
            }
        }
        out.push_str(rest);
        // HTML in Markdown tables can quote the percent sign itself (&#37;20).
        // Keep both the literal name and the URL read after entity expansion.
        if numeric && out[start..].contains('%') {
            let url = decoded(&out[start..]);
            out.push('\0');
            out.push_str(&url);
        }
    }
    // Excalidraw writers can escape non-ASCII names, including surrogate
    // pairs. Scan fragments too (comments, backups and embedded boards).
    if text.contains(r"\u") || (text.contains('\\') && text.contains('"')) {
        let expanded = expand_json_escapes(text);
        out.push('\0');
        out.push_str(&expanded);
        if expanded.contains(['%', '&', '\\']) {
            out.push('\0');
            out.push_str(&decoded(&expanded));
        }
    }
    out
}

fn expand_json_escapes(mut rest: &str) -> String {
    fn unit(s: &str) -> Option<u16> {
        let hex = s.strip_prefix(r"\u")?.get(..4)?;
        if !hex.as_bytes().iter().all(u8::is_ascii_hexdigit) { return None }
        u16::from_str_radix(hex, 16).ok()
    }
    let mut out = String::with_capacity(rest.len());
    // Consume the JSON escapes together. A literal backslash in front
    // of u1234 must not turn the rest of a file name into a code point.
    while let Some(i) = rest.find('\\') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        if unit(rest).is_none() {
            let next = match rest.as_bytes().get(1).copied() {
                Some(b @ (b'"' | b'\\' | b'/')) => b as char,
                Some(b'b') => '\u{8}', Some(b'f') => '\u{c}',
                Some(b'n') => '\n', Some(b'r') => '\r', Some(b't') => '\t',
                _ => { out.push('\\'); rest = &rest[1..]; continue }
            };
            out.push(next);
            rest = &rest[2..];
            continue
        }
        let units = std::iter::from_fn(|| {
            let value = unit(rest)?;
            rest = &rest[6..];
            Some(value)
        });
        out.extend(char::decode_utf16(units).map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER)));
    }
    out.push_str(rest);
    out
}

/// A page's text with the ways a file name is written undone: Markdown
/// percent-encodes (`%20` for a space) and may backslash-escape punctuation
/// (`a\_b.png`), DocxXML escapes (`&amp;` for `&`), and none of it is the name
/// on disk. Deliberately loose — a name that only appears in prose keeps its
/// file, which costs nothing and loses nothing. Lossy where
/// `crate::paths::percent_decode` gives up: one `%C4%E3` that is not UTF-8 (a
/// GBK link) must not leave the rest of the page undecoded.
pub(crate) fn decoded(text: &str) -> String {
    let unescaped = text.replace("&#96;", "`").replace("&apos;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&");
    decode_path(&unescaped, true)
}

fn decode_path(unescaped: &str, entities: bool) -> String {
    let b = unescaped.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if entities && b[i] == b'&' && let Some((ch, n)) = crate::paste::char_ref(&unescaped[i..]) {
            out.extend_from_slice(ch.encode_utf8(&mut [0; 4]).as_bytes());
            i += n;
            continue
        }
        let hex = |at: usize| b.get(at).and_then(|&c| (c as char).to_digit(16)).map(|d| d as u8);
        match (b[i], hex(i + 1), hex(i + 2), b.get(i + 1)) {
            (b'%', Some(h), Some(l), _) => { out.push(h << 4 | l); i += 3 }
            (b'\\', _, _, Some(&c)) if c.is_ascii_punctuation() => { out.push(c); i += 2 }
            (c, ..) => { out.push(c); i += 1 }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// One file of a top-level folder's asset folder (#586, 图片与附件): `name` as `Store::unused_assets_at`
/// lists it (`a.png`, or an attachment's `files/<id>/<name>`), where it is, its size and last change.
#[derive(Clone, Debug, PartialEq)]
pub struct AssetFile { pub name: String, pub path: std::path::PathBuf, pub bytes: u64, pub modified: u64 }

/// What `root`'s asset folder holds, the newest first: its pictures and the attachments in `files/<id>/`;
/// not the 数据表 kept beside them nor SQLite's or the system's own files. Nothing is written.
pub fn asset_files(root: &Path) -> Vec<AssetFile> {
    let dir = crate::library_paths::assets_in(root);
    let mut out = vec![];
    // by path: the web's entries are its own type, not std's
    let mut take = |name: String, path: std::path::PathBuf| {
        let Ok(m) = crate::vfs::metadata(&path) else { return };
        let modified = crate::vfs::file_times(&path).map_or(0, |(_, changed)| changed);
        out.push(AssetFile { name, path, bytes: m.len(), modified });
    };
    // the top-level folder's, then each page's own (`周报.assets/…`, named from the top: store/doc_assets.rs)
    let own = own_asset_dirs(root);
    for (prefix, dir) in std::iter::once((String::new(), dir)).chain(own.iter().map(|d| (format!("{d}/"), root.join(d)))) {
        let Ok(rd) = crate::vfs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let Some(name) = e.file_name().to_str().map(str::to_string) else { continue };
            let Ok(t) = e.file_type() else { continue };
            if name == "files" && t.fs_is_dir() {
                for d in crate::vfs::read_dir(e.path()).into_iter().flatten().flatten() {
                    let Some(id) = d.file_name().to_str().map(str::to_string) else { continue };
                    if id.starts_with('.') || !d.file_type().is_ok_and(|t| t.fs_is_dir()) { continue }
                    for f in crate::vfs::read_dir(d.path()).into_iter().flatten().flatten() {
                        let Some(n) = f.file_name().to_str().map(str::to_string) else { continue };
                        if !n.starts_with('.') && f.file_type().is_ok_and(|t| t.fs_is_file()) { take(format!("{prefix}files/{id}/{n}"), f.path()) }
                    }
                }
            } else if t.fs_is_file() && !name.starts_with('.') && !name.ends_with(".sqlite") && !["-journal", "-wal", "-shm"].iter().any(|s| name.ends_with(s)) {
                take(format!("{prefix}{name}"), e.path())
            }
        }
    }
    out.sort_by(|a, b| b.modified.cmp(&a.modified).then_with(|| a.name.cmp(&b.name)));
    out
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn board_users_include_escaped_names_after_malformed_fragments() {
        let d = crate::vfs::TestDir::new("halo-escaped-board-users");
        crate::vfs::write(d.join("Map.excalidraw"), r#"{"files":{"a":{"path":".assets/\u56FE\ud83c\udf0a.png"}}}"#).unwrap();
        let users = asset_users(&d, &["图🌊.png".into(), "图.png".into()]);
        assert_eq!(users["图🌊.png"], ["Map.excalidraw"]);
        assert!(!users.contains_key("图.png"));
        assert_eq!(expand_json_escapes(r"\u+123\u坏字\ud800\u56fe\u"), "\\u+123\\u坏字�图\\u");
    }

    #[test]
    fn board_users_keep_mixed_json_quoting_and_literal_percent() {
        let d = crate::vfs::TestDir::new("halo-mixed-board-users");
        crate::vfs::write(d.join("Map.excalidraw"), r#"{"files":{
            "a":{"path":".assets/\u56fe\"plan\"%20.png"},
            "b":{"path":".assets/table\t1.png"},
            "c":{"path":".assets/\u56fe\\u1234.png"}}}"#).unwrap();
        let names = ["图\"plan\"%20.png", "图\"plan\" .png", "table\t1.png", r"图\u1234.png", "free.png"].map(String::from);
        let users = asset_users(&d, &names);
        for name in &names[..4] { assert_eq!(users[name], ["Map.excalidraw"], "{name:?}"); }
        assert!(!users.contains_key("free.png"));
    }

    #[test]
    fn references_keep_literal_escapes_after_unquoting() {
        let d = crate::vfs::TestDir::new("halo-literal-asset-users");
        crate::vfs::write(d.join("report.xml"), r#"<img src=".assets/R&amp;D%20.png"/><img src=".assets/map&amp;#32;.png"/>"#).unwrap();
        crate::vfs::write(d.join("note.md"), r"![](.assets/a\_b%41.png)").unwrap();
        crate::vfs::write(d.join("table.md"), r#"<img src=".assets/lake&#37;201.png"/>"#).unwrap();
        for name in ["lake 1.png", "lake%201.png"] {
            assert_eq!(asset_users(&d, &[name.to_string()])[name], ["table.md"]);
        }
        let names = ["R&D%20.png", "R&D .png", "map&#32;.png", "a_b%41.png", "a_bA.png", "spare.png"].map(String::from);
        let users = asset_users(&d, &names);
        for name in &names[..3] { assert_eq!(users[name], ["report.xml"]); }
        for name in &names[3..5] { assert_eq!(users[name], ["note.md"]); }
        assert!(!users.contains_key("spare.png"));
    }

    #[test]
    fn table_image_entity_and_wide_page_references_are_visible() {
        let d = crate::vfs::TestDir::new("halo-wide-asset-users");
        let text = r#"| <img src=".assets/map&#96;1.png"/> |"#;
        let bytes: Vec<_> = std::iter::once(0xfeff).chain(text.encode_utf16()).flat_map(u16::to_be_bytes).collect();
        crate::vfs::write(d.join("wide.md"), bytes).unwrap();
        let name = ".assets/map`1.png".to_string();
        let users = asset_users(&d, std::slice::from_ref(&name));
        assert_eq!(users.get(&name), Some(&vec!["wide.md".to_owned()]));
    }

    #[test]
    fn url_escapes_keep_literal_entities_even_after_invalid_bytes() {
        let d = crate::vfs::TestDir::new("asset-literal-entities");
        crate::vfs::write(d.join("copy.md"), r"%C4%E3 ![](.assets/A&amp;B%20C.png) ![](.assets/Map&#32;D%20E.png)").unwrap();
        let names = ["A&amp;B C.png", "A&B C.png", "Map&#32;D E.png", "Map D E.png", "gone.png"].map(String::from);
        let users = asset_users(&d, &names);
        for name in &names[..4] { assert_eq!(users[name], ["copy.md"]); }
        assert!(!users.contains_key("gone.png"));
    }

    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn uppercase_table_users_read_committed_wal_attachments() {
        let d = crate::vfs::TestDir::new("asset-table-wal");
        let path = d.join("资料.SQLITE");
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0; CREATE TABLE docs (attachment TEXT);").unwrap();
        let cell = r#"[{"path":".assets/files/abc123/report.pdf"},{"path":".assets/A&amp;B%20C.png"}]"#;
        conn.execute("INSERT INTO docs VALUES (?)", [cell]).unwrap();
        assert!(!std::fs::read(&path).unwrap().windows(6).any(|w| w == b"abc123"));
        let names = [".assets/files/abc123/report.pdf", ".assets/A&amp;B C.png", ".assets/files/def456/report.pdf"].map(String::from);
        let users = asset_users(&d, &names);
        for name in &names[..2] { assert_eq!(users[name], ["资料.SQLITE"]); }
        assert!(!users.contains_key(&names[2]));
    }

    #[test]
    fn finds_the_documents_that_name_a_file() {
        let d = crate::vfs::TestDir::new("fdl-test-asset-users");
        let r = d.path();
        std::fs::create_dir_all(r.join(".assets/files/abc123")).unwrap();
        std::fs::create_dir_all(r.join("方案")).unwrap();
        std::fs::create_dir_all(r.join(".halo/trash")).unwrap();
        std::fs::write(r.join("a.md"), "![](.assets/6191bdf9-Atlas%20Map.PNG)").unwrap();
        std::fs::write(r.join("方案/b.xml"), "<img src=\"../.assets/files/abc123/r&amp;d.pdf\"/>").unwrap();
        std::fs::write(r.join(".halo/trash/c.md"), "6191bdf9-atlas map.png").unwrap();
        std::fs::write(r.join("notes.txt"), "6191bdf9-atlas map.png").unwrap();
        let got = asset_users(r, &[".assets/6191bdf9-atlas map.png".into(), ".assets/files/abc123/r&d.pdf".into(), ".assets/none.png".into()]);
        assert_eq!(got.get(".assets/6191bdf9-atlas map.png"), Some(&vec!["a.md".to_string()]));
        assert_eq!(got.get(".assets/files/abc123/r&d.pdf"), Some(&vec!["方案/b.xml".to_string()]));
        assert!(!got.contains_key(".assets/none.png"));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// #586: the pictures and attachments, newest first, as the sweep names them; not a 数据表 or what SQLite or the system keeps.
    #[test]
    fn a_folder_lists_its_pictures_and_attachments() {
        let root = crate::vfs::TestDir::new("halo-assets");
        let assets = crate::library_paths::assets_in(&root);
        std::fs::create_dir_all(assets.join("files/abc123")).unwrap();
        for (n, b) in [("a.png", 3), ("t.sqlite", 1), ("t.sqlite-wal", 1), (".DS_Store", 1), ("files/abc123/report.pdf", 5), ("files/abc123/.hidden", 1)] {
            std::fs::write(assets.join(n), vec![0u8; b]).unwrap();
        }
        let names: Vec<(String, u64)> = super::asset_files(&root).into_iter().map(|f| (f.name, f.bytes)).collect();
        let mut sorted = names.clone();
        sorted.sort();
        assert_eq!(sorted, vec![("a.png".to_string(), 3), ("files/abc123/report.pdf".to_string(), 5)]);
        let _ = std::fs::remove_dir_all(&root);
    }
}
