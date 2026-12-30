//! The code page in a window of GPUI's test platform: a file opened, typed in, saved, changed under it, searched.

use super::{CodeView, Held, State};
use crate::editor::view::{Editor, EditorEvent};
use gpui::{AppContext as _, Entity, Modifiers, TestAppContext, VisualTestContext, px, size};
use std::path::{Path, PathBuf};
use std::time::Duration;

struct Dir(PathBuf);
impl Dir {
    fn with(name: &str, data: &[u8]) -> (Dir, PathBuf) {
        let d = std::env::temp_dir().join(format!("quiet-code-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join(name);
        std::fs::write(&p, data).unwrap();
        (Dir(d), p)
    }
}
impl Drop for Dir { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }

fn draw(cx: &mut VisualTestContext) {
    for _ in 0..4 {
        cx.run_until_parked();
        cx.update(|window, cx| { window.refresh(); let a = window.draw(cx); a.clear(cx); });
        cx.executor().advance_clock(Duration::from_millis(50));
    }
    cx.run_until_parked();
}

/// The page, focused, with a window's part played for it: `SaveCode` saves.
fn open(cx: &mut TestAppContext, p: &Path) -> (Entity<Editor>, Entity<CodeView>, VisualTestContext) {
    let p = p.to_path_buf();
    // before Kit's, as in main.rs: the deeper context wins either way
    cx.update(|cx| { crate::editor::keymap::bind_keys(cx); crate::input::bind_keys(cx); crate::app::bind_keys(cx); crate::regions::bind_keys(cx); crate::design::code::bind_late_keys(cx); });
    let (editor, mut cx) = crate::design::kit::test_window(cx, move |window, cx| {
        let e = cx.new(|cx| { let mut e = Editor::new(crate::model::Document::default(), 0, None, window, cx); e.code_file = Some(p); e });
        cx.subscribe(&e, |e, ev: &EditorEvent, cx| if matches!(ev, EditorEvent::SaveCode) { e.update(cx, |e, cx| { e.save_code(None, cx); }) }).detach();
        e
    });
    cx.simulate_resize(size(px(900.), px(600.)));
    cx.update(|window, cx| { let f = editor.read(cx).focus.clone(); window.focus(&f, cx); window.activate_window(); });
    draw(&mut cx);
    let v = cx.update(|_, cx| editor.read(cx).code.clone()).expect("the page");
    (editor, v, cx)
}

fn text(v: &Entity<CodeView>, cx: &mut VisualTestContext) -> String { cx.update(|_, cx| v.read(cx).file().expect("open").code.read(cx).text(cx)) }
fn go(v: &Entity<CodeView>, cx: &mut VisualTestContext, at: (u32, u32)) { cx.update(|window, cx| { let c = v.read(cx).file().unwrap().code.clone(); c.update(cx, |c, cx| c.go_to(at, window, cx)) }); draw(cx); }
fn later(cx: &mut VisualTestContext) { cx.executor().advance_clock(Duration::from_secs(2)); draw(cx); }

#[gpui::test]
fn typed_and_saved_by_itself(cx: &mut TestAppContext) {
    let gbk = encoding_rs::GBK.encode("// 第一行，中文内容的说明文档\r\nfn main() {}\r\n").0.into_owned();
    let (_d, p) = Dir::with("a.rs", &gbk);
    let (_, v, mut cx) = open(cx, &p);
    assert_eq!(text(&v, &mut cx), "// 第一行，中文内容的说明文档\nfn main() {}\n");
    cx.update(|_, cx| assert!(v.read(cx).file().unwrap().code.read(cx).colored(1) >= 2, "coloured"));
    // the page's focus is the text's: keys go in
    go(&v, &mut cx, (1, 0));
    cx.simulate_input("x");
    assert_eq!(std::fs::read(&p).unwrap(), gbk, "not at once");
    later(&mut cx);
    let want = encoding_rs::GBK.encode("// 第一行，中文内容的说明文档\r\nxfn main() {}\r\n").0.into_owned();
    assert_eq!(std::fs::read(&p).unwrap(), want);
    cx.update(|_, cx| assert!(v.read(cx).dirty.is_none() && v.read(cx).held.is_none()));
    #[cfg(target_os = "macos")]
    keys(&v, &mut cx, &p, &gbk);
}

/// The window's own keys don't take these from the text; ⌘S saves now, and an undo as any edit.
#[cfg(target_os = "macos")]
fn keys(v: &Entity<CodeView>, cx: &mut VisualTestContext, p: &Path, was: &[u8]) {
    go(v, cx, (1, 3));
    cx.simulate_keystrokes("cmd-]");
    assert_eq!(text(v, cx).lines().nth(1), Some("    xfn main() {}"));
    cx.simulate_keystrokes("cmd-[ cmd-up");
    cx.update(|_, cx| assert_eq!(v.read(cx).file().unwrap().code.read(cx).caret(cx), (0, 0)));
    later(cx);
    cx.simulate_keystrokes("cmd-z cmd-z cmd-z cmd-s");
    cx.run_until_parked();
    assert_eq!(std::fs::read(p).unwrap(), was);
}

#[gpui::test]
fn a_change_made_elsewhere(cx: &mut TestAppContext) {
    let (_d, p) = Dir::with("a.json", b"{}\n");
    let (editor, v, mut cx) = open(cx, &p);
    // nothing typed: read again
    std::fs::write(&p, "{\"a\": 1}\n").unwrap();
    editor.update(&mut cx, |e, cx| e.files_changed(cx));
    draw(&mut cx);
    assert_eq!(text(&v, &mut cx), "{\"a\": 1}\n");
    // typed: neither is lost, and leaving the page is held back
    go(&v, &mut cx, (0, 0));
    cx.simulate_input("m");
    std::fs::write(&p, "[theirs]\n").unwrap();
    later(&mut cx);
    assert_eq!(std::fs::read_to_string(&p).unwrap(), "[theirs]\n");
    cx.update(|_, cx| assert!(v.read(cx).held == Some(Held::Changed)));
    assert!(!editor.update(&mut cx, |e, cx| e.save_code(None, cx)));
    assert_eq!(text(&v, &mut cx), "m{\"a\": 1}\n");
    v.update(&mut cx, |v, cx| v.overwrite(cx));
    assert_eq!(std::fs::read_to_string(&p).unwrap(), "m{\"a\": 1}\n");
    // the other way out
    cx.simulate_input("n");
    std::fs::write(&p, "[again]\n").unwrap();
    later(&mut cx);
    v.update(&mut cx, |v, cx| v.reload(cx));
    draw(&mut cx);
    assert_eq!(text(&v, &mut cx), "[again]\n");
    assert_eq!(std::fs::read_to_string(&p).unwrap(), "[again]\n");
}

/// A word the file's encoding can't hold, a page moved while open, one closed before its timer.
#[gpui::test]
fn nothing_typed_is_lost(cx: &mut TestAppContext) {
    let gbk = encoding_rs::GBK.encode("第一行，中文内容的说明文档\n").0.into_owned();
    let (d, p) = Dir::with("a.txt", &gbk);
    let (editor, v, mut cx) = open(cx, &p);
    go(&v, &mut cx, (0, 0));
    cx.simulate_input("😀");
    later(&mut cx);
    cx.update(|_, cx| assert!(v.read(cx).held == Some(Held::Unmappable('😀'))));
    assert_eq!(std::fs::read(&p).unwrap(), gbk);
    v.update(&mut cx, |v, cx| v.as_utf8(cx));
    cx.run_until_parked();
    assert_eq!(std::fs::read_to_string(&p).unwrap(), "😀第一行，中文内容的说明文档\n");
    let to = d.0.join("b.md.py");
    std::fs::rename(&p, &to).unwrap();
    cx.simulate_input("a");
    assert!(editor.update(&mut cx, |e, cx| e.save_code(Some(to.clone()), cx)));
    assert_eq!(std::fs::read_to_string(&to).unwrap(), "😀a第一行，中文内容的说明文档\n");
    assert!(!p.exists());
    cx.simulate_input("b");
    let c = editor.update(&mut cx, |e, cx| e.code_copy(cx)).unwrap().unwrap();
    assert_eq!(std::fs::read_to_string(c).unwrap(), "😀ab第一行，中文内容的说明文档\n");
    editor.update(&mut cx, |e, _| e.code = None);
    drop(v);
    cx.update(|_, _| {});
    cx.run_until_parked();
    assert_eq!(std::fs::read_to_string(&to).unwrap(), "😀ab第一行，中文内容的说明文档\n");
}

#[gpui::test]
fn found_and_replaced(cx: &mut TestAppContext) {
    let (_d, p) = Dir::with("a.ts", b"let foo = 1;\nfoo();\nFoo;\n");
    let (editor, v, mut cx) = open(cx, &p);
    editor.update_in(&mut cx, |e, window, cx| e.open_find(false, window, cx));
    cx.simulate_input("foo");
    draw(&mut cx);
    let found = |cx: &mut VisualTestContext| cx.update(|_, cx| v.read(cx).file().unwrap().code.read(cx).found(cx));
    assert_eq!(found(&mut cx), (1, 3));
    v.update(&mut cx, |v, cx| v.step_find(true, cx));
    assert_eq!(found(&mut cx), (2, 3));
    v.update_in(&mut cx, |v, window, cx| { let w = v.find.as_ref().unwrap().with.clone(); w.update(cx, |f, cx| f.set_text("bar", cx)); v.replace(false, window, cx) });
    assert_eq!(text(&v, &mut cx), "let foo = 1;\nbar();\nFoo;\n");
    v.update_in(&mut cx, |v, window, cx| v.replace(true, window, cx));
    assert_eq!(text(&v, &mut cx), "let bar = 1;\nbar();\nbar;\n");
    later(&mut cx);
    assert_eq!(std::fs::read_to_string(&p).unwrap(), "let bar = 1;\nbar();\nbar;\n");
    // Esc puts the bar away, and the text has the keys again
    cx.simulate_keystrokes("escape");
    draw(&mut cx);
    cx.update(|window, cx| { let v = v.read(cx); assert!(v.find.is_none()); assert!(gpui::Focusable::focus_handle(v.file().unwrap().code.read(cx), cx).is_focused(window)); });
}

#[gpui::test]
fn read_only_and_not_text(cx: &mut TestAppContext) {
    let (_d, p) = Dir::with("a.py", b"x = 1\n");
    let (editor, v, mut cx) = open(cx, &p);
    editor.update(&mut cx, |e, cx| { e.locked = true; cx.notify() });
    draw(&mut cx);
    cx.simulate_input("y");
    cx.simulate_click(gpui::point(px(200.), px(20.)), Modifiers::default());
    cx.simulate_input("y");
    assert_eq!(text(&v, &mut cx), "x = 1\n");
    let (_d, p) = Dir::with("b.txt", b"\x7fELF\0\0");
    let (_, v, mut cx) = open(&mut cx, &p);
    cx.update(|_, cx| assert!(matches!(v.read(cx).state, State::Failed(super::ReadError::Binary))));
}

/// A long file: shown at once, coloured to its end soon after, a key taken in good time.
#[gpui::test]
fn a_long_file(cx: &mut TestAppContext) {
    let t: String = (0..60_000).map(|i| format!("let a{i} = \"x\"; // {i}\n")).collect();
    let (_d, p) = Dir::with("a.rs", t.as_bytes());
    let (_, v, mut cx) = open(cx, &p);
    for _ in 0..400 { cx.executor().advance_clock(Duration::from_millis(3)); cx.run_until_parked(); }
    cx.update(|_, cx| assert!(v.read(cx).file().unwrap().code.read(cx).colored(59_999) >= 3));
    go(&v, &mut cx, (30_000, 0));
    let began = std::time::Instant::now();
    for _ in 0..10 { cx.simulate_input("a"); cx.update(|window, cx| { window.refresh(); let a = window.draw(cx); a.clear(cx); }); }
    let each = began.elapsed() / 10;
    println!("a key in 60,000 lines: {each:?}");
    assert!(each < Duration::from_millis(100), "{each:?}");
}
