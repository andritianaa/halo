//! What is sent, and what the answer does to the note, in a window of GPUI's test platform.

use super::send::{Run, State};
use super::*;
use gpui::{TestAppContext, VisualTestContext, size};

fn doc(markdown: &str) -> Document { Document { blocks: fdl_core::paste::markdown_to_blocks(markdown, Default::default()), ..Default::default() } }

fn open(cx: &mut TestAppContext, markdown: &str) -> (Entity<Editor>, VisualTestContext) {
    let doc = doc(markdown);
    cx.update(|cx| { crate::editor::keymap::bind_keys(cx); crate::input::bind_keys(cx); crate::app::bind_keys(cx); });
    let (editor, cx) = crate::design::kit::test_window(cx, move |window, cx| cx.new(|cx| Editor::new(doc, 0, None, window, cx)));
    cx.simulate_resize(size(px(900.), px(600.)));
    (editor, cx)
}

/// The panel with an answer to what is selected now.
fn answered(e: &mut Editor, answer: &str, state: State, window: &mut Window, cx: &mut Context<Editor>) {
    e.open_ai(window, cx);
    let (doc, source) = (e.doc_id.clone(), e.ai_source());
    e.ai.as_mut().unwrap().asked = Some(Asked { run: Run::ended(answer, state), doc, source });
}

fn words(e: &Editor) -> Vec<String> { e.core.doc.blocks.iter().map(|b| b.text.plain_text()).collect() }

#[test]
fn only_words_are_sent() {
    let blocks = doc("One **two**\n\n- three\n").blocks;
    assert!(outgoing(&blocks).1);
    let mut picture = doc("![a cat](C:\\Users\\me\\cat.png)\n\nAfter").blocks;
    picture.extend(blocks);
    let (left, plain) = outgoing(&picture);
    assert!(!plain);
    let text = fdl_core::markdown::export(&Document { blocks: left, ..Default::default() }, &Default::default()).text;
    assert!(!text.contains("cat.png") && text.contains("After") && text.contains("**two**"), "{text}");
}

#[gpui::test]
fn a_part_of_a_line_is_replaced_in_one_undo_step(cx: &mut TestAppContext) {
    let (editor, mut cx) = open(cx, "I has a cat.\n\nSecond.");
    editor.update_in(&mut cx, |e, window, cx| {
        let id = e.core.doc.blocks[0].id;
        e.core.sel = Selection { anchor: Pos::new(id, 2), head: Pos::new(id, 5) };
        answered(e, "have", State::Done { cut: false }, window, cx);
        assert_eq!(e.ai.as_ref().unwrap().asked.as_ref().unwrap().source.text, "has");
        assert_eq!(words(e), ["I has a cat.", "Second."]);
        e.take_ai(true, window, cx);
        assert_eq!(words(e), ["I have a cat.", "Second."]);
        assert!(e.ai.is_none());
        e.core.undo();
        assert_eq!(words(e), ["I has a cat.", "Second."]);
    });
}

#[gpui::test]
fn the_whole_note_is_replaced_in_one_undo_step(cx: &mut TestAppContext) {
    let (editor, mut cx) = open(cx, "One.\n\nTwo.\n\nThree.");
    editor.update_in(&mut cx, |e, window, cx| {
        answered(e, "First.\n\nSecond.", State::Done { cut: false }, window, cx);
        e.take_ai(true, window, cx);
        assert_eq!(words(e), ["First.", "Second."]);
        e.core.undo();
        assert_eq!(words(e), ["One.", "Two.", "Three."]);
    });
}

#[gpui::test]
fn an_answer_goes_under_what_was_selected(cx: &mut TestAppContext) {
    let (editor, mut cx) = open(cx, "One.\n\nTwo.");
    editor.update_in(&mut cx, |e, window, cx| {
        let id = e.core.doc.blocks[0].id;
        e.core.sel = Selection { anchor: Pos::new(id, 0), head: Pos::new(id, 3) };
        answered(e, "A.\n\nB.", State::Done { cut: false }, window, cx);
        e.take_ai(false, window, cx);
        assert_eq!(words(e), ["One.", "A.", "B.", "Two."]);
        e.core.undo();
        assert_eq!(words(e), ["One.", "Two."]);
    });
}

#[gpui::test]
fn a_text_changed_since_is_not_replaced(cx: &mut TestAppContext) {
    let (editor, mut cx) = open(cx, "One.\n\nTwo.");
    editor.update_in(&mut cx, |e, window, cx| {
        let id = e.core.doc.blocks[0].id;
        e.core.sel = Selection { anchor: Pos::new(id, 0), head: Pos::new(id, 4) };
        answered(e, "New", State::Done { cut: false }, window, cx);
        e.core.sel = Selection::caret(Pos::new(id, 0));
        e.core.insert_text("Now ");
        e.take_ai(true, window, cx);
        assert_eq!(words(e), ["Now One.", "Two."]);
        assert!(e.ai.is_some());
        e.read_only = true;
        e.take_ai(false, window, cx);
        assert_eq!(words(e), ["Now One.", "Two."]);
    });
}
