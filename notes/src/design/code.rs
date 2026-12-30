//! The code editor's text (T68): GPUI Kit's `EditorState` (unstyled: a gutter with line numbers and folding, several
//! carets, undo, indenting, pairs closed) under Halo notes's code colours, its words told apart by `halo_highlight`.
//! What is around it (the file, saving, 查找's bar) is `editor::code`'s.

use super::color;
use gpui::*;
use gpui_base::input::{Copy, Cut, Editor, EditorState, FoldRange, HighlightStyleResolver, InputEdit, InputEditorStyle, InputEvent, InputHighlighter, Indent, Outdent, Paste, Position, Rope, RopeExt as _, SelectAll, TabSize};
use halo_highlight::{Class, Grammar, Lines};
use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;
use std::time::Duration;

/// Colouring an edit, or a file's first lines, at once; the rest goes on between frames.
const AT_ONCE: Duration = Duration::from_millis(6);
/// A longer file doesn't fold: finding what can reads all of it after every edit.
const FOLDS_UP_TO: usize = 20_000;

/// Kit's keys the window has uses for too (后退, 前进, 上层文件夹), which have no context and so win over any bound
/// before them: bound again, after those, for the code editor alone.
pub fn bind_late_keys(cx: &mut App) {
    let on = Some("CodeText > Input");
    cx.bind_keys([KeyBinding::new("cmd-[", Outdent, on), KeyBinding::new("cmd-]", Indent, on)]);
    #[cfg(target_os = "macos")]
    cx.bind_keys([KeyBinding::new("cmd-up", gpui_base::input::MoveToStart, on)]);
}

pub enum CodeEvent { Changed, Moved }

/// How it is drawn: the document's code font and sizes, the colour of each class of word.
pub struct CodeLook { pub font: SharedString, pub size: f32, pub line: f32, pub ink: Hsla, pub faint: Hsla, pub selection: Hsla, pub colors: fn(Class) -> Hsla }

pub struct Code { state: Entity<EditorState>, paint: Rc<RefCell<Paint>>, look: CodeLook, _subs: [Subscription; 2] }

impl EventEmitter<CodeEvent> for Code {}
impl Focusable for Code { fn focus_handle(&self, cx: &App) -> FocusHandle { self.state.read(cx).focus_handle(cx) } }

impl Code {
    pub fn new(text: String, grammar: Option<Grammar>, look: CodeLook, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let tab = indent_of(&text);
        let paint = Rc::new(RefCell::new(Paint { text: Rope::from(""), lines: grammar.map(|g| Lines::new(g, 1)), colors: look.colors, going: None }));
        let of = paint.clone();
        let state = cx.new(|cx| {
            let mut s = EditorState::new(window, cx).language("halo").line_number(true).folding(true).soft_wrap(false).searchable(false).auto_close(true).smart_indent(true).tab_size(tab).context_menu(false);
            s.set_highlighter_factory(Rc::new(move |_| Some(Box::new(Painter(of.clone())) as Box<dyn InputHighlighter>)), cx);
            s.set_value(text, window, cx);
            s
        });
        let changed = cx.subscribe(&state, |_, _, ev: &InputEvent, cx| if matches!(ev, InputEvent::Change) { cx.emit(CodeEvent::Changed) });
        let moved = cx.observe(&state, |_, _, cx| cx.emit(CodeEvent::Moved));
        Self { state, paint, look, _subs: [changed, moved] }
    }

    pub fn text(&self, cx: &App) -> String { self.state.read(cx).text().to_string() }

    /// The file read again: the caret and the scroll stay about where they were, the undo history starts over.
    pub fn set_text(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        self.state.update(cx, |s, cx| {
            let (at, scroll, focused) = (s.cursor_position(), s.scroll_offset(), s.focus_handle(cx).is_focused(window));
            s.set_value(text, window, cx);
            // (putting the caret takes the focus)
            if focused { s.set_cursor_position(at, window, cx); }
            s.set_scroll_offset(scroll, cx);
        });
    }

    pub fn set_grammar(&mut self, grammar: Option<Grammar>, cx: &mut Context<Self>) {
        let mut p = self.paint.borrow_mut();
        let n = p.text.lines_len();
        p.lines = grammar.map(|g| Lines::new(g, n));
        drop(p);
        self.state.update(cx, |s, cx| { go_on(&self.paint, cx); s.refresh(cx) });
    }

    pub fn set_look(&mut self, look: CodeLook) { self.paint.borrow_mut().colors = look.colors; self.look = look; }
    pub fn set_read_only(&self, on: bool, cx: &mut App) { if self.state.read(cx).is_editable() == on { self.state.update(cx, |s, cx| s.set_readonly(on, cx)) } }
    /// An input method is halfway through a word.
    pub fn composing(&self, cx: &App) -> bool { self.state.read(cx).is_composing() }
    /// The caret's line and column, from 0.
    pub fn caret(&self, cx: &App) -> (u32, u32) { let p = self.state.read(cx).cursor_position(); (p.line, p.character) }
    pub fn go_to(&self, (line, character): (u32, u32), window: &mut Window, cx: &mut App) { self.state.update(cx, |s, cx| s.set_cursor_position(Position { line, character }, window, cx)) }
    pub fn focus(&self, window: &mut Window, cx: &mut App) { let f = self.state.read(cx).focus_handle(cx); window.focus(&f, cx) }
    pub fn scroll(&self, cx: &App) -> f32 { -f32::from(self.state.read(cx).scroll_offset().y) }
    pub fn scroll_to(&self, y: f32, cx: &mut App) { self.state.update(cx, |s, cx| s.set_scroll_offset(point(px(0.), px(-y)), cx)) }
    /// The words selected, when within one line: what 查找 starts with.
    pub fn selected_word(&self, cx: &App) -> Option<String> {
        let s = self.state.read(cx).selected_text();
        (s.len() > 0 && s.len() < 200).then(|| s.to_string()).filter(|s| !s.contains('\n'))
    }
    pub fn has_selection(&self, cx: &App) -> bool { !self.state.read(cx).selected_range().is_empty() }

    // the menu's rows, as their keys do them
    pub fn cut(&self, window: &mut Window, cx: &mut App) { self.focus(window, cx); window.dispatch_action(Box::new(Cut), cx) }
    pub fn copy(&self, window: &mut Window, cx: &mut App) { self.focus(window, cx); window.dispatch_action(Box::new(Copy), cx) }
    pub fn paste(&self, window: &mut Window, cx: &mut App) { self.focus(window, cx); window.dispatch_action(Box::new(Paste), cx) }
    pub fn select_all(&self, window: &mut Window, cx: &mut App) { self.focus(window, cx); window.dispatch_action(Box::new(SelectAll), cx) }

    /// Marks what matches `q` (any case) and shows the first from what is on screen on.
    pub fn find(&self, q: &str, cx: &mut App) {
        self.state.update(cx, |s, cx| {
            s.set_search_query(q, true, cx);
            // on to the next and back: the one it is at, brought into view
            if s.search_session().matcher.len() > 1 { s.next_search_match(cx); s.previous_search_match(cx); }
            else if !q.is_empty() { s.next_search_match(cx); }
        })
    }
    pub fn find_step(&self, on: bool, cx: &mut App) { self.state.update(cx, |s, cx| { if on { s.next_search_match(cx) } else { s.previous_search_match(cx) }; }) }
    /// Which match it is at, from 1, and how many there are.
    pub fn found(&self, cx: &App) -> (usize, usize) { let m = &self.state.read(cx).search_session().matcher; (if m.is_empty() { 0 } else { m.current_match_index() + 1 }, m.len()) }
    pub fn end_find(&self, cx: &mut App) { self.state.update(cx, |s, cx| s.close_search(cx)) }
    pub fn replace(&self, with: &str, all: bool, window: &mut Window, cx: &mut App) {
        self.state.update(cx, |s, cx| if all { s.replace_all_search_matches(with, window, cx); } else { s.replace_current_search_match(with, window, cx); })
    }
    #[cfg(test)]
    pub(crate) fn insert(&self, t: &str, window: &mut Window, cx: &mut App) { self.state.update(cx, |s, cx| s.insert(t.to_string(), window, cx)) }
    #[cfg(test)]
    pub(crate) fn colored(&self, row: usize) -> usize { self.paint.borrow().lines.as_ref().map_or(0, |l| l.runs(row).iter().filter(|r| r.1.is_some()).count()) }
}

impl Render for Code {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let l = &self.look;
        let style = InputEditorStyle {
            foreground: l.ink, muted_foreground: l.faint, background: color::background(), border: color::border(), selection: l.selection, caret: l.ink,
            editor_active_line: Some(super::alpha(color::foreground(), 0.03)), highlight_styles: std::sync::Arc::new(Plain),
            fold_icon_renderer: Some(Rc::new(|_, folded| super::base::icon(if folded { "chevron-right" } else { "chevron-down" }, 12., color::muted_foreground()).into_any_element())),
            ..Default::default()
        };
        let bar: gpui_base::input::EditorScrollbarRenderer = Rc::new(|ctx, _, _| {
            let thumb = |tone: f32| move |t: gpui_base::ScrollbarThumbStyle| t.bg(super::scroll::thumb_tone(tone, 1.)).width(px(super::scroll::THUMB)).inset(px(super::scroll::PAD)).radius(px(super::scroll::THUMB / 2.));
            gpui_base::Scrollbar::new(&ctx).id("code-scroll").mode(gpui_base::ScrollbarMode::Hover)
                .styles(move |s| s.thumb(thumb(0.)).thumb_hover(thumb(super::scroll::HOVER)).thumb_active(thumb(1.))).into_any_element()
        });
        self.state.update(cx, |s, _| {
            s.set_editor_style(style);
            s.set_scrollbar_renderer(Some(bar));
            s.set_editor_paddings(Edges { top: px(8.), bottom: px(8.), left: px(8.), right: px(8.) });
        });
        div().size_full().key_context("CodeText").font_family(l.font.clone()).text_size(px(l.size)).line_height(px(l.line)).text_color(l.ink).child(Editor::new(&self.state))
    }
}

/// Nothing is asked by name: the painter hands out colours itself.
struct Plain;
impl HighlightStyleResolver for Plain { fn style(&self, _: &str) -> Option<HighlightStyle> { None } }

struct Paint { text: Rope, lines: Option<Lines>, colors: fn(Class) -> Hsla, going: Option<Task<()>> }

impl Paint {
    fn run(&mut self, most: Duration) -> bool {
        let text = &self.text;
        self.lines.as_mut().is_none_or(|l| l.run(|i| text.slice_line(i).to_string(), most))
    }
}

/// Colours what is to be done: some now, the rest a little at a time between frames.
fn go_on(paint: &Rc<RefCell<Paint>>, cx: &mut Context<EditorState>) {
    let mut p = paint.borrow_mut();
    p.going = None;
    if p.run(AT_ONCE) { return }
    let of = Rc::downgrade(paint);
    p.going = Some(cx.spawn(async move |state, cx| {
        for n in 1u32.. {
            cx.background_executor().timer(Duration::from_millis(2)).await;
            let Some(p) = of.upgrade() else { return };
            let done = p.borrow_mut().run(AT_ONCE);
            // drawn again now and then, not after every little
            if (done || n % 12 == 0) && state.update(cx, |_, cx| cx.notify()).is_err() || done { return }
        }
    }));
}

struct Painter(Rc<RefCell<Paint>>);

impl InputHighlighter for Painter {
    fn language(&self) -> SharedString { "halo".into() }

    fn update(&mut self, edit: Option<InputEdit>, text: &Rope, _: bool, _: &mut Window, cx: &mut Context<EditorState>) {
        {
            let mut p = self.0.borrow_mut();
            let now = text.lines_len();
            p.text = text.clone();
            if let Some(l) = &mut p.lines {
                let (was, e) = (l.count(), edit.map(|e| (e.start_position.row, e.old_end_position.row, e.new_end_position.row)));
                match e {
                    Some((a, old, new)) if a <= old && a <= new && old < was && was + new == now + old => l.edit(a..old + 1, new + 1 - a),
                    _ => l.edit(0..was, now),
                }
            }
        }
        go_on(&self.0, cx);
    }

    /// Several edits as one change: colours once, for the text they leave.
    fn update_batch(&mut self, edits: &[(InputEdit, Rope)], folding: bool, window: &mut Window, cx: &mut Context<EditorState>) {
        match edits { [(e, t)] => self.update(Some(*e), t, folding, window, cx), [.., (_, t)] => self.update(None, t, folding, window, cx), [] => {} }
    }

    fn styles(&self, range: &Range<usize>, _: &dyn HighlightStyleResolver) -> Vec<(Range<usize>, HighlightStyle)> {
        let p = self.0.borrow();
        let end = range.end.min(p.text.len());
        let (mut out, mut at) = (vec![], range.start);
        if let Some(l) = &p.lines && range.start < end {
            for row in p.text.offset_to_point(range.start).row..p.text.lines_len() {
                let from = p.text.line_start_offset(row);
                if from >= end { break }
                let stop = p.text.line_end_offset(row).min(end);
                let mut start = from;
                for &(e, class) in l.runs(row) {
                    let (a, b) = (start.max(at), (from + e as usize).min(stop));
                    start = from + e as usize;
                    let Some(class) = class else { continue };
                    // (an edited line not yet done again: what it had may end inside a character)
                    if a >= b || !p.text.is_char_boundary(a) || !p.text.is_char_boundary(b) { continue }
                    if a > at { out.push((at..a, HighlightStyle::default())); }
                    out.push((a..b, HighlightStyle { color: Some((p.colors)(class)), ..Default::default() }));
                    at = b;
                }
            }
        }
        if at < range.end { out.push((at..range.end, HighlightStyle::default())); }
        out
    }

    fn fold_ranges(&self, text: &Rope) -> Vec<FoldRange> {
        if text.lines_len() > FOLDS_UP_TO { return vec![] }
        let indent = |row| { let mut n = 0; for c in text.slice_line(row).chars() { match c { ' ' => n += 1, '\t' => n += 4, '\r' => {} _ => return Some(n) } } None };
        halo_highlight::folds((0..text.lines_len()).map(indent)).into_iter().map(|(a, b)| FoldRange::new(a, b)).collect()
    }
}

/// How the text indents: tabs, or the smallest step in from the margin among its first lines; 4 where it has none.
fn indent_of(text: &str) -> TabSize {
    let mut least = 0;
    for l in text.lines().take(2000) {
        if l.starts_with('\t') { return TabSize { tab_size: 4, hard_tabs: true } }
        let n = l.len() - l.trim_start_matches(' ').len();
        if n >= 2 && n < l.len() && (least == 0 || n < least) { least = n; }
    }
    TabSize { tab_size: match least { 2 | 3 => 2, 8 => 8, _ => 4 }, hard_tabs: false }
}

#[cfg(test)]
mod tests {
    #[test]
    fn indents_as_the_file_does() {
        let t = |s| { let t = super::indent_of(s); (t.tab_size, t.hard_tabs) };
        assert_eq!([t("a\n\tb"), t("a\n  b\n    c"), t("a\n    b"), t("a\nb"), t("")], [(4, true), (2, false), (4, false), (4, false), (4, false)]);
    }
}
