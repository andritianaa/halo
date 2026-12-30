//! A code or text file's card (T68): its first lines, small, in the editor's colours, so a file is told by its
//! shape. Plain text wraps as a page does; code keeps its lines, cut at the card's edge. What has no lines to show
//! (empty, one endless line, not text) has the file's glyph and its kind.

use crate::editor_theme::Theme;
use gpui::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, SystemTime};

/// Read of a file, and drawn of its lines: more than the tallest card has room for.
const HEAD: usize = 8 << 10;
const LINES: usize = 40;
const WIDE: usize = 160;
/// A first line longer than this, with next to none after it, was written by a program for a program.
const ENDLESS: usize = 500;
/// The most a card waits for its colours: the lines after are drawn plain.
const COLOURING: Duration = Duration::from_millis(60);
const KEPT: usize = 256;

/// `runs`: each run's length in `text` and its class. `text` empty: nothing to show.
#[derive(Default, Debug)]
pub(crate) struct Cover { text: String, runs: Vec<(usize, Option<quiet_highlight::Class>)>, prose: bool, label: String }

type Kept = HashMap<PathBuf, (Option<SystemTime>, Rc<Cover>)>;
thread_local! { static COVERS: RefCell<Kept> = Default::default(); }

/// Reads `path`'s first lines; call it off the window's thread.
pub(crate) fn read(path: &Path) -> Cover {
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let mut c = Cover { label: if ext.is_empty() { name.clone() } else { ext.to_uppercase() }, prose: matches!(ext.as_str(), "txt" | "text" | "log"), ..Default::default() };
    // one kept in iCloud stays there: reading it would download it
    if fdl_core::vfs::is_dataless(path) { return c }
    let Ok(head) = fdl_core::text_file::head(path, HEAD) else { return c };
    let lines: Vec<&str> = head.lines().skip_while(|l| l.trim().is_empty()).take(LINES).collect();
    if lines.is_empty() || !c.prose && lines.len() < 3 && lines.iter().any(|l| l.len() > ENDLESS) { return c }
    let grammar = if c.prose { None } else { quiet_highlight::language(&name, head.lines().next().unwrap_or("")).and_then(quiet_highlight::Grammar::load) };
    let mut colours = grammar.map(|g| quiet_highlight::Lines::new(g, lines.len()));
    if let Some(l) = &mut colours { l.run(|i| lines[i].to_string(), COLOURING); }
    for (i, line) in lines.iter().enumerate() {
        let most = if c.prose { usize::MAX } else { WIDE };
        let end = line.char_indices().nth(most).map_or(line.len(), |(at, _)| at);
        let mut from = 0;
        let mut put = |c: &mut Cover, to: usize, class| {
            let to = to.min(end);
            if to <= from || !line.is_char_boundary(to) { return }
            let t = line[from..to].replace('\t', "    ");
            c.runs.push((t.len(), class));
            c.text.push_str(&t);
            from = to;
        };
        if let Some(l) = &colours { for &(to, class) in l.runs(i) { put(&mut c, to as usize, class); } }
        put(&mut c, end, None);
        if i + 1 < lines.len() { c.text.push('\n'); c.runs.push((1, None)); }
    }
    c
}

/// `path`'s cover: the one read (`keep`), or read now.
pub(crate) fn of(path: &Path) -> Rc<Cover> {
    let time = super::modified(path);
    if let Some(c) = COVERS.with_borrow(|m| m.get(path).filter(|(t, _)| *t == time).map(|(_, c)| c.clone())) { return c }
    keep(path, read(path))
}

pub(crate) fn keep(path: &Path, c: Cover) -> Rc<Cover> {
    let c = Rc::new(c);
    COVERS.with_borrow_mut(|m| { if m.len() >= KEPT { m.clear(); } m.insert(path.to_path_buf(), (super::modified(path), c.clone())) });
    c
}

/// What is under the card's title.
pub(crate) fn draw(c: &Cover) -> AnyElement {
    if c.text.is_empty() {
        return div().flex_1().w_full().flex().flex_col().items_center().justify_center().gap(px(8.)).pb(px(18.))
            .child(crate::ui::icon("doc-code", 32., Theme::text_placeholder()))
            .child(div().max_w_full().truncate().text_size(px(12.)).line_height(px(18.)).text_color(Theme::text_placeholder()).child(c.label.clone())).into_any_element()
    }
    let body = div().flex_none().w_full().min_w_0().overflow_hidden();
    if c.prose {
        let s = super::bs::scale();
        return body.text_size(px(crate::editor_theme::body_size() * s)).line_height(px(crate::editor_theme::body_line() * s)).text_color(Theme::text()).child(c.text.clone()).into_any_element()
    }
    let f = font(crate::editor_theme::mono_font());
    let runs = c.runs.iter().map(|(len, class)| TextRun { len: *len, font: f.clone(), color: class.map_or(Theme::text_code(), crate::highlight::class_color), background_color: None, underline: None, strikethrough: None }).collect();
    // about 20 lines on a grid's card
    body.whitespace_nowrap().text_size(px(6.)).line_height(px(8.5)).child(StyledText::new(c.text.clone()).with_runs(runs)).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::read;

    #[test]
    fn a_files_first_lines() {
        let d = std::env::temp_dir().join(format!("quiet-cover-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        let of = |name: &str, b: &[u8]| { let p = d.join(name); std::fs::write(&p, b).unwrap(); let c = read(&p); assert_eq!(c.runs.iter().map(|r| r.0).sum::<usize>(), c.text.len(), "{name}"); c };
        let c = of("a.rs", b"\n\nfn main() {\r\n\tlet a = \"x\";\r\n}\r\n");
        assert_eq!(c.text, "fn main() {\n    let a = \"x\";\n}");
        assert!(c.runs.iter().filter(|r| r.1.is_some()).count() >= 3, "coloured");
        // cut inside a character, and in an old encoding
        let long = of("b.py", "# 中文说明\n".repeat(2000).as_bytes());
        assert_eq!((long.text.lines().count(), long.text.contains('\u{FFFD}')), (super::LINES, false));
        let gbk = encoding_rs::GBK.encode(&"第一行，中文内容的说明文档\n".repeat(900)).0.into_owned();
        let t = of("c.txt", &gbk);
        assert!(t.prose && t.text.starts_with("第一行，中文内容的说明文档\n") && t.runs.iter().all(|r| r.1.is_none()));
        for (name, b) in [("d.json", format!("[{}]", "1,".repeat(9000)).into_bytes()), ("e.js", vec![]), ("f.ts", b"\0\0\x01".to_vec())] {
            let c = of(name, &b);
            assert!(c.text.is_empty(), "{name}");
        }
        assert_eq!(of("Makefile", b"").label, "Makefile");
        // how long a card's worth of a big grammar takes, off the window's thread
        let src = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/src/app.rs")).unwrap();
        for n in ["g.rs", "g.ts", "g.html.erb", "g.css", "g.py"] { let p = d.join(n); std::fs::write(&p, &src).unwrap(); let t = std::time::Instant::now(); read(&p); println!("{n}: {:?}", t.elapsed()); }
        std::fs::remove_dir_all(&d).unwrap();
    }
}
