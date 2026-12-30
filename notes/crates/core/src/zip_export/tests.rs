use super::*;
use std::collections::BTreeMap;

/// The zip's files read back through its central directory: name → bytes (folders end with `/`, empty).
fn unzip(path: &Path) -> BTreeMap<String, Vec<u8>> {
    use std::io::Read;
    let b = std::fs::read(path).unwrap();
    let u16_at = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]) as usize;
    let u32_at = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap()) as usize;
    let eocd = (0..b.len() - 21).rev().find(|&i| u32_at(i) == 0x0605_4b50).expect("no end record");
    let (count, mut at) = (u16_at(eocd + 10), u32_at(eocd + 16));
    let mut out = BTreeMap::new();
    for _ in 0..count {
        assert_eq!(u32_at(at), 0x0201_4b50);
        assert_eq!(u16_at(at + 8) & 0x0800, 0x0800, "UTF-8 flag");
        let (method, crc, packed, size) = (u16_at(at + 10), u32_at(at + 16) as u32, u32_at(at + 20), u32_at(at + 24));
        let (n, x, c, local) = (u16_at(at + 28), u16_at(at + 30), u16_at(at + 32), u32_at(at + 42));
        let name = String::from_utf8(b[at + 46..at + 46 + n].to_vec()).unwrap();
        let data_at = local + 30 + u16_at(local + 26) + u16_at(local + 28);
        let raw = &b[data_at..data_at + packed];
        let data = if method == 8 { let mut v = vec![]; flate2::read::DeflateDecoder::new(raw).read_to_end(&mut v).unwrap(); v } else { raw.to_vec() };
        assert_eq!(data.len(), size, "{name}");
        let mut sum = flate2::Crc::new();
        sum.update(&data);
        assert_eq!(sum.sum(), crc, "{name}");
        out.insert(name, data);
        at += 46 + n + x + c;
    }
    out
}

fn put(root: &Path, rel: &str, bytes: &[u8]) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, bytes).unwrap();
}

fn text(z: &BTreeMap<String, Vec<u8>>, name: &str) -> String { String::from_utf8(z.get(name).unwrap_or_else(|| panic!("{name} not in {:?}", z.keys())).clone()).unwrap() }

/// A folder's page whose picture is in the top-level folder's hidden `.assets/`: the zip holds a copy
/// in a visible `assets/` and the page points at it, from the zip's folder (DocxXML) or the file (Markdown).
#[test]
fn a_folder_takes_the_pictures_its_pages_use() {
    let d = crate::vfs::TestDir::new("quiet-zip-export");
    let top = d.path().join("库");
    put(&top, ".quiet/format.json", b"{}");
    put(&top, ".assets/p 1.png", b"PNGDATA1");
    put(&top, ".assets/cover.jpg", b"JPEG");
    put(&top, ".assets/q.png", b"PNGQ");
    put(&top, ".assets/unused.png", b"nobody");
    put(&top, ".assets/files/abc123/报告.pdf", b"%PDF");
    put(&top, "方案/own.png", b"OWN");
    put(&top, "方案/页.xml", "<title cover=\".assets/cover.jpg\">页</title>\n<img src=\".assets/p 1.png\"/>\n<img src=\"方案/own.png\"/>\n<figure view-type=\"Card\"><source path=\".assets/files/abc123/报告.pdf\" name=\"报告.pdf\"/></figure>\n".as_bytes());
    put(&top, "方案/笔记.md", "# 笔记\n\n![](../.assets/p%201.png)\n\nText that stays, [the report](../.assets/files/abc123/报告.pdf) and [a page](../其他.md).\n\n![](own.png)\n\n```\n![](../.assets/q.png)\n```\n".as_bytes());
    put(&top, "方案/深/m.md", b"![x](../../.assets/q.png)\n");
    put(&top, "方案/板.excalidraw", br#"{"type":"excalidraw","version":2,"elements":[],"files":{"f1":{"id":"f1","mimeType":"image/png","path":".assets/q.png","created":1}}}"#);
    put(&top, "方案/.DS_Store", b"x");
    put(&top, "方案/.quiet/meta.json", b"{}");
    put(&top, "其他.md", b"![](.assets/unused.png)");
    let out = d.path().join("方案.zip");
    let done = export(&top, &top.join("方案"), &out).unwrap();
    assert!(done.missing.is_empty(), "{:?}", done.missing);
    let z = unzip(&out);
    let names: Vec<&str> = z.keys().map(String::as_str).collect();
    assert!(names.contains(&"方案/") && names.contains(&"方案/assets/") && names.contains(&"方案/深/"), "{names:?}");
    // the copies, and nothing unused, ours or the system's
    for (n, b) in [("方案/assets/p 1.png", &b"PNGDATA1"[..]), ("方案/assets/cover.jpg", b"JPEG"), ("方案/assets/q.png", b"PNGQ"), ("方案/assets/files/abc123/报告.pdf", b"%PDF"), ("方案/own.png", b"OWN")] {
        assert_eq!(z.get(n).map(Vec::as_slice), Some(b), "{n}");
    }
    assert!(!names.iter().any(|n| n.contains("unused") || n.contains(".DS_Store") || n.contains(".quiet") || n.contains("其他")), "{names:?}");
    assert_eq!(done.copied, 4);
    // DocxXML: from the zip's folder
    let page = text(&z, "方案/页.xml");
    let doc = crate::docxml::parse(&page).unwrap();
    assert_eq!(doc.cover.as_ref().unwrap().src, "assets/cover.jpg");
    let mut srcs = doc.asset_sources();
    srcs.sort();
    assert_eq!(srcs, ["assets/files/abc123/报告.pdf", "assets/p 1.png", "own.png"]);
    // Markdown: from the file, the lines it doesn't change as written
    let md = text(&z, "方案/笔记.md");
    assert!(md.contains("Text that stays, [the report](assets/files/abc123/报告.pdf) and [a page](../其他.md).") && md.contains("![](own.png)"), "{md}");
    assert!(md.contains("```\n![](../.assets/q.png)\n```"), "code is left: {md}");
    assert!(md.starts_with("# 笔记\n\n![](assets/p%201.png)\n"), "{md}");
    assert_eq!(text(&z, "方案/深/m.md"), "![x](../assets/q.png)\n");
    // a board's picture
    let board = text(&z, "方案/板.excalidraw");
    assert!(board.contains(r#""path":"assets/q.png""#) && board.contains(r#""mimeType":"image/png""#), "{board}");
    // nothing in the library changed
    assert!(std::fs::read_to_string(top.join("方案/页.xml")).unwrap().contains(".assets/p 1.png"));
}

/// The top-level folder itself: its hidden `.assets/` doesn't go in as it is; what is used is in `assets/`.
/// A folder of its own named `assets` keeps its files, and a copy of the same name takes another.
#[test]
fn a_top_level_folder_shows_its_pictures() {
    let d = crate::vfs::TestDir::new("quiet-zip-top");
    let top = d.path().join("Notes");
    put(&top, ".assets/a.png", b"HIDDEN");
    put(&top, "assets/a.png", b"VISIBLE");
    put(&top, "x.md", b"![](.assets/a.png) and ![](assets/a.png)\n");
    put(&top, "y.xml", b"<title>y</title>\n<img src=\".assets/a.png\"/>\n");
    let out = d.path().join("Notes.zip");
    export(&top, &top, &out).unwrap();
    let z = unzip(&out);
    assert_eq!(z.get("Notes/assets/a.png").map(Vec::as_slice), Some(&b"VISIBLE"[..]));
    assert_eq!(z.get("Notes/assets/a (2).png").map(Vec::as_slice), Some(&b"HIDDEN"[..]));
    assert!(!z.keys().any(|n| n.contains(".assets")), "{:?}", z.keys());
    let x = text(&z, "Notes/x.md");
    assert_eq!(x, "![](assets/a%20%282%29.png) and ![](assets/a.png)\n");
    assert_eq!(crate::docxml::parse(&text(&z, "Notes/y.xml")).unwrap().asset_sources(), ["assets/a (2).png"]);
}

/// A 数据表's attachments, and a page's 数据表 kept in `.assets/`: both come along, pointing at the copies.
#[test]
fn tables_bring_their_attachments() {
    if !crate::table::sqlite::available() { return }
    let d = crate::vfs::TestDir::new("quiet-zip-table");
    let top = d.path().join("T");
    put(&top, ".assets/files/u1/合同.pdf", b"%PDF-1");
    std::fs::create_dir_all(top.join("F")).unwrap();
    for at in [top.join("F/书单.sqlite"), top.join(".assets/t1.sqlite")] {
        let c = rusqlite::Connection::open(&at).unwrap();
        c.execute_batch("CREATE TABLE books (name TEXT, files TEXT); INSERT INTO books VALUES ('a', '[{\"path\":\".assets/files/u1/合同.pdf\",\"name\":\"合同.pdf\"}]');").unwrap();
    }
    put(&top, "F/p.xml", b"<title>p</title>\n<datatable src=\".assets/t1.sqlite\"/>\n");
    let out = d.path().join("F.zip");
    export(&top, &top.join("F"), &out).unwrap();
    let z = unzip(&out);
    assert_eq!(z.get("F/assets/files/u1/合同.pdf").map(Vec::as_slice), Some(&b"%PDF-1"[..]));
    assert!(text(&z, "F/p.xml").contains("src=\"assets/t1.sqlite\""));
    for n in ["F/书单.sqlite", "F/assets/t1.sqlite"] {
        let tmp = d.path().join("check.sqlite");
        std::fs::write(&tmp, &z[n]).unwrap();
        let all = crate::table::sqlite::all_text(&tmp).unwrap();
        assert!(all.contains("\"path\":\"assets/files/u1/合同.pdf\"") && !all.contains(".assets"), "{n}: {all}");
    }
    // the library's own file unchanged
    assert!(crate::table::sqlite::all_text(&top.join("F/书单.sqlite")).unwrap().contains(".assets/files/u1"));
}

/// A picture named but not there stays as written and is reported; a link is not a file.
#[test]
fn missing_sources_are_left_and_named() {
    let d = crate::vfs::TestDir::new("quiet-zip-missing");
    let top = d.path().join("T");
    put(&top, "F/a.md", b"![](../.assets/gone.png) [site](https://example.com) ![](https://example.com/x.png)\n");
    let plan = plan(&top, &top.join("F")).unwrap();
    assert_eq!(plan.missing, ["../.assets/gone.png"]);
    assert_eq!(plan.entries, [Entry { name: "a.md".into(), data: Data::File(top.join("F/a.md").fs_canonicalize().unwrap()) }]);
}

/// Deflated and stored entries both read back, and the zip replaces nothing until whole.
#[test]
fn the_zip_reads_back() {
    let d = crate::vfs::TestDir::new("quiet-zip-write");
    let src = d.path().join("big.txt");
    std::fs::write(&src, "重复的内容 ".repeat(10_000)).unwrap();
    let plan = Plan { root: "根".into(), entries: vec![
        Entry { name: "big.txt".into(), data: Data::File(src.clone()) },
        Entry { name: "子/pic.png".into(), data: Data::Bytes(vec![1, 2, 3]) },
        Entry { name: "子/空.md".into(), data: Data::Bytes(vec![]) },
    ], ..Default::default() };
    let out = d.path().join("out.zip");
    write_zip(&plan, &out).unwrap();
    let z = unzip(&out);
    assert_eq!(z.keys().collect::<Vec<_>>(), ["根/", "根/big.txt", "根/子/", "根/子/pic.png", "根/子/空.md"]);
    assert_eq!(z["根/big.txt"], std::fs::read(&src).unwrap());
    assert!(std::fs::metadata(&out).unwrap().len() < 10_000, "deflated");
    assert!(!std::fs::read_dir(d.path()).unwrap().flatten().any(|e| e.file_name().to_string_lossy().ends_with(".part")));
}
