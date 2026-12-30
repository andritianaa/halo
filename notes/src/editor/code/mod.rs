//! A code or text file from a folder, or opened from outside (`Editor::code_file`, T68): its text over the whole pane,
//! edited and saved in place. The store lists it and never looks inside; reading and writing are
//! `fdl_core::text_file`'s, which keeps the file's encoding and line ends and won't write over a change made
//! elsewhere. A `CodeView` is the editor's: it saves by itself a moment after the typing stops, and the window's
//! `flush` (leaving the page, closing, quitting) has it save at once.

mod find;
#[cfg(test)]
mod tests;

use super::keymap as k;
use super::view::{Editor, EditorEvent};
use crate::design::code::{Code, CodeEvent, CodeLook};
use crate::design::{Button, ButtonSize, MenuItem, MenuSeparator, Popover, color, menu};
use crate::editor_theme::Theme;
use crate::l10n::{text, tr};
use fdl_core::text_file::{self, Base, Format, ReadError, SaveError};
use gpui::{prelude::FluentBuilder, *};
use quiet_highlight::Grammar;
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;
use web_time::Instant;

/// Saved this long after the last key, and no later than `LATEST` after the first.
const IDLE: Duration = Duration::from_millis(800);
const LATEST: Duration = Duration::from_secs(5);

/// The top line and how far into it, as a page's (`Editor::scroll_top`).
type Place = Rc<Cell<Option<(usize, f32)>>>;

thread_local! {
    /// Every one open, so the same file in another tab or window follows a save here.
    static OPEN: RefCell<Vec<WeakEntity<CodeView>>> = const { RefCell::new(vec![]) };
}

enum State { Opening, Failed(ReadError), Open(File) }

struct File {
    code: Entity<Code>,
    format: Format,
    base: Base,
    /// Its bytes would not come back from the text: shown, not edited.
    lossy: bool,
    _sub: Subscription,
}

/// Why what was typed is not on disk yet, said over the text with what can be done.
#[derive(Clone, PartialEq)]
enum Held { Changed, Unmappable(char), Other(String) }

pub(crate) struct CodeView {
    path: PathBuf,
    owner: WeakEntity<Editor>,
    window: AnyWindowHandle,
    /// The editor's: focus given to the page goes on to the text.
    focus: FocusHandle,
    state: State,
    read_only: bool,
    dirty: Option<Instant>,
    held: Option<Held>,
    place: Place,
    start: Option<(usize, f32)>,
    find: Option<find::Find>,
    menu: Option<Point<Pixels>>,
    _open: Option<Task<()>>,
    _save: Option<Task<()>>,
}

pub(crate) fn look() -> CodeLook {
    let st = crate::editor_theme::style();
    CodeLook { font: crate::editor_theme::mono_font().into(), size: crate::themes::doc_len(st.num("pre.size")), line: crate::themes::doc_len(st.num("pre.line")), ink: Theme::text_code(), faint: Theme::text_placeholder(), selection: crate::theme::Theme::selection(), colors: crate::highlight::class_color }
}

fn grammar_of(path: &Path, text: &str) -> Option<&'static str> { quiet_highlight::language(&path.file_name()?.to_string_lossy(), text.lines().next().unwrap_or("")) }

impl Editor {
    /// A code file: its editor over the whole pane, in place of the document that stands for it.
    pub(super) fn code_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let path = self.code_file.clone().filter(|_| !self.preview)?;
        let view = match &self.code {
            Some(v) => v.clone(),
            None => {
                let (owner, focus, start) = (cx.entity().downgrade(), self.focus.clone(), self.restore_top.take());
                self.code_place.set(start);
                let place = self.code_place.clone();
                let v = cx.new(|cx| CodeView::new(path, owner, focus, place, window, cx));
                self.code = Some(v.clone());
                v
            }
        };
        let locked = self.read_only || self.locked;
        view.update(cx, |v, cx| v.set_read_only(locked, cx));
        Some(div().size_full().child(view).into_any_element())
    }

    /// Writes what was typed in a code file, at `path` where the store has it now; true when nothing is left to write.
    pub fn save_code(&mut self, path: Option<PathBuf>, cx: &mut Context<Self>) -> bool {
        let Some(v) = self.code.clone() else { return true };
        if let Some(p) = path && self.code_file.as_ref() != Some(&p) { self.code_file = Some(p.clone()); v.update(cx, |v, cx| v.moved(p, cx)); }
        v.update(cx, |v, cx| v.save(false, cx))
    }

    /// 放弃更改 after a save that failed: the file as it is on disk.
    pub fn drop_code(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(v) = self.code.clone() else { return false };
        v.update(cx, |v, cx| { v.dirty = None; v.held = None; v.read(cx) });
        true
    }

    /// What was typed, as a file of its own beside the one that could not be saved.
    pub fn code_copy(&mut self, cx: &mut Context<Self>) -> Option<Result<PathBuf, String>> { Some(self.code.clone()?.read(cx).copy_beside(cx)) }
}

impl CodeView {
    fn new(path: PathBuf, owner: WeakEntity<Editor>, focus: FocusHandle, place: Place, window: &mut Window, cx: &mut Context<Self>) -> Self {
        OPEN.with_borrow_mut(|o| { o.retain(|v| v.upgrade().is_some()); o.push(cx.entity().downgrade()) });
        // (`flush` came first wherever a page is left; this is for one dropped without it)
        cx.on_release(|v: &mut Self, cx| if v.dirty.is_some() && let State::Open(f) = &v.state {
            let t = f.code.read(cx).text(cx);
            if let Err(e) = text_file::save(&v.path, &t, f.format, Some(&f.base)) { log::warn!("code file not saved as it closed: {e:?}"); }
        }).detach();
        let mut v = CodeView { path, owner, window: window.window_handle(), focus, state: State::Opening, read_only: false, dirty: None, held: None, start: place.get(), place, find: None, menu: None, _open: None, _save: None };
        v.read(cx);
        v
    }

    /// Reads the file and its grammar off the window's thread, then shows it, in the text already there when there is one.
    fn read(&mut self, cx: &mut Context<Self>) {
        let path = self.path.clone();
        let work = cx.background_executor().spawn(async move {
            let l = text_file::load(&path)?;
            let g = grammar_of(&path, &l.text).and_then(Grammar::load);
            Ok((l, g))
        });
        self._open = Some(cx.spawn(async move |this, cx| {
            let r = work.await;
            let Ok(window) = this.update(cx, |v, _| v.window) else { return };
            let _ = window.update(cx, |_, window, cx| this.update(cx, |v, cx| v.came(r, window, cx)));
        }));
    }

    fn came(&mut self, r: Result<(text_file::Loaded, Option<Grammar>), ReadError>, window: &mut Window, cx: &mut Context<Self>) {
        // typed in meanwhile: a save will find the change on disk
        if self.dirty.is_some() { return }
        cx.notify();
        let (l, g) = match r { Ok(x) => x, Err(e) => { if !matches!(self.state, State::Open(_)) || e != ReadError::Gone { self.state = State::Failed(e); } return } };
        self.held = None;
        if let State::Open(f) = &mut self.state {
            (f.format, f.base, f.lossy) = (l.format, l.base, l.lossy);
            f.code.update(cx, |c, cx| { c.set_text(l.text, window, cx); });
            return
        }
        let code = cx.new(|cx| Code::new(l.text, g, look(), window, cx));
        let sub = cx.subscribe(&code, |v: &mut Self, _, ev: &CodeEvent, cx| match ev { CodeEvent::Changed => v.typed(cx), CodeEvent::Moved => cx.notify() });
        self.state = State::Open(File { code, format: l.format, base: l.base, lossy: l.lossy, _sub: sub });
    }

    fn file(&self) -> Option<&File> { match &self.state { State::Open(f) => Some(f), _ => None } }

    fn set_read_only(&mut self, on: bool, cx: &mut Context<Self>) {
        self.read_only = on;
        if let Some(f) = self.file() { let on = on || f.lossy; f.code.update(cx, |c, cx| c.set_read_only(on, cx)); }
    }

    fn typed(&mut self, cx: &mut Context<Self>) {
        let since = *self.dirty.get_or_insert_with(Instant::now);
        let wait = IDLE.min(LATEST.saturating_sub(since.elapsed()));
        self._save = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            loop {
                match this.update(cx, |v, cx| if v.file().is_some_and(|f| f.code.read(cx).composing(cx)) { false } else { v.save_now(cx); true }) {
                    Ok(false) => cx.background_executor().timer(Duration::from_millis(300)).await,
                    _ => return,
                }
            }
        }));
        cx.notify();
    }

    /// ⌘S and the timer: through the window, which knows where the file is now (one renamed or moved while open).
    /// One changed elsewhere is said here, over the text, not in the window's dialog.
    fn save_now(&mut self, cx: &mut Context<Self>) {
        if self.dirty.is_none() || self.held.is_some() { return }
        let owner = self.owner.clone();
        // from inside this view's own update: the window comes back to it
        cx.defer(move |cx| { let _ = owner.update(cx, |_, cx| cx.emit(EditorEvent::SaveCode)); });
    }

    /// `over`: whatever is on disk now.
    fn save(&mut self, over: bool, cx: &mut Context<Self>) -> bool {
        if self.dirty.is_none() { return true }
        let State::Open(f) = &mut self.state else { return true };
        let words = f.code.read(cx).text(cx);
        cx.notify();
        match text_file::save(&self.path, &words, f.format, (!over).then_some(&f.base)) {
            Ok(b) => {
                f.base = b;
                (self.dirty, self.held, self._save) = (None, None, None);
                let (path, me) = (self.path.clone(), cx.entity().entity_id());
                cx.defer(move |cx| for v in OPEN.with_borrow(|o| o.iter().filter_map(|v| v.upgrade()).collect::<Vec<_>>()) {
                    if v.entity_id() != me && v.read(cx).path == path { v.update(cx, |v, cx| v.file_changed(cx)) }
                });
                true
            }
            Err(e) => {
                self.held = Some(match e { SaveError::Changed => Held::Changed, SaveError::Unmappable(c) => Held::Unmappable(c), SaveError::Other(e) => Held::Other(e) });
                false
            }
        }
    }

    /// It has another name or place: its colours may be another language's.
    fn moved(&mut self, to: PathBuf, cx: &mut Context<Self>) {
        let was = std::mem::replace(&mut self.path, to);
        let Some(f) = self.file() else { return self.read(cx) };
        let first = f.code.read(cx).text(cx).lines().next().unwrap_or("").to_string();
        let now = grammar_of(&self.path, &first);
        if now != grammar_of(&was, &first) { f.code.update(cx, |c, cx| c.set_grammar(now.and_then(Grammar::load), cx)); }
    }

    /// The file may have changed on disk: read again, unless something typed here is not saved, which is then asked about.
    pub(super) fn file_changed(&mut self, cx: &mut Context<Self>) {
        let Some(f) = self.file() else { return if matches!(self.state, State::Failed(_)) { self.read(cx) } };
        let (path, base) = (self.path.clone(), f.base.clone());
        let look = cx.background_executor().spawn(async move { path.is_file() && text_file::changed(&path, &base) });
        cx.spawn(async move |this, cx| {
            if !look.await { return }
            let _ = this.update(cx, |v, cx| if v.dirty.is_some() { v.held = Some(Held::Changed); cx.notify() } else { v.read(cx) });
        }).detach();
    }

    fn copy_beside(&self, cx: &App) -> Result<PathBuf, String> {
        let f = self.file().ok_or("not open")?;
        let (stem, ext) = (self.path.file_stem().unwrap_or_default().to_string_lossy().into_owned(), self.path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default());
        let dir = self.path.parent().ok_or("no folder")?;
        let to = (1..).map(|n| dir.join(format!("{stem}{}{}{ext}", tr("（恢复副本）", " (recovered copy)"), if n > 1 { format!(" {n}") } else { String::new() }))).find(|p| !p.exists()).ok_or("no name")?;
        // whatever the file's encoding could not hold is in this one
        text_file::save(&to, &f.code.read(cx).text(cx), Format::utf8(f.format.crlf), None).map(|_| to).map_err(|e| format!("{e:?}"))
    }

    fn as_utf8(&mut self, cx: &mut Context<Self>) { if let State::Open(f) = &mut self.state { f.format = Format::utf8(f.format.crlf); } self.held = None; self.save_now(cx); }
    fn overwrite(&mut self, cx: &mut Context<Self>) { self.save(true, cx); }
    fn reload(&mut self, cx: &mut Context<Self>) { self.dirty = None; self.held = None; self._save = None; self.read(cx); cx.notify() }
}

impl Render for CodeView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.window = window.window_handle();
        let root = div().relative().size_full().overflow_hidden().flex().flex_col().bg(color::background()).font_family(crate::editor_theme::ui_family()).track_focus(&self.focus).key_context("EditorRO");
        let State::Open(f) = &self.state else { return root.children(self.instead(cx)).into_any_element() };
        let (code, format, lossy) = (f.code.clone(), f.format, f.lossy);
        let line = look().line;
        code.update(cx, |c, _| c.set_look(look()));
        if self.focus.is_focused(window) { code.update(cx, |c, cx| c.focus(window, cx)) }
        if let Some((row, off)) = self.start.take() {
            // once its lines are laid out: before that it has nowhere to scroll
            let code = code.clone();
            window.on_next_frame(move |_, cx| code.update(cx, |c, cx| c.scroll_to(row as f32 * line + off, cx)));
        } else {
            let y = code.read(cx).scroll(cx).max(0.);
            self.place.set((y > 0.).then(|| ((y / line) as usize, y % line)));
        }
        let (row, col) = code.read(cx).caret(cx);
        let (row, col) = (row + 1, col + 1);
        let note = if lossy { Some(tr("编码无法识别，只能阅读", "Unknown encoding, read-only")) } else if self.read_only { Some(tr("只读", "Read-only")) } else { None };
        let foot = div().flex_none().h(px(26.)).px(px(16.)).flex().items_center().justify_end().gap(px(16.)).text_size(px(12.)).text_color(color::muted_foreground()).cursor(CursorStyle::Arrow)
            .children(note)
            .child(crate::localized_format!("第 {} 行，第 {} 列", "Line {}, column {}", row, col))
            .child(format.encoding()).child(if format.crlf { "CRLF" } else { "LF" });
        root
            .on_action(cx.listener(|v, _: &k::Save, _, cx| v.save_now(cx)))
            .on_action(cx.listener(|v, _: &k::Escape, window, cx| if v.find.is_some() { v.close_find(window, cx) } else { cx.propagate() }))
            .children(self.notice(cx))
            .child(div().id("code-text").relative().flex_1().min_h_0().child(code)
                .on_mouse_down(MouseButton::Right, cx.listener(|v, ev: &MouseDownEvent, _, cx| { v.menu = Some(ev.position); cx.notify() }))
                .children(self.find_bar(cx)))
            .child(foot).children(self.right_click_menu(cx)).into_any_element()
    }
}

impl CodeView {
    /// What keeps the words from the disk, and the ways out of it.
    fn notice(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let act = |id: &'static str, label: &'static str, f: fn(&mut Self, &mut Context<Self>)| Button::outline(id).sized(ButtonSize::Xs).label(label).on_click(cx.listener(move |v, _, _, cx| f(v, cx)));
        let (say, ways) = match self.held.as_ref()? {
            Held::Changed => (tr("文件被其他程序修改或移走了，你的更改还没有保存", "This file was changed or moved by another program. Your edits aren’t saved.").to_string(),
                vec![act("code-reload", tr("放弃我的更改", "Discard my edits"), Self::reload), act("code-over", tr("用我的覆盖", "Overwrite with mine"), Self::overwrite)]),
            Held::Unmappable(c) => { let (c, e) = (*c, self.file().map_or("", |f| f.format.encoding())); (crate::localized_format!("{} 编码里没有“{}”，还没有保存", "{} can’t hold “{}”. Your edits aren’t saved.", e, c),
                vec![act("code-utf8", tr("改存为 UTF-8", "Save as UTF-8"), Self::as_utf8)]) }
            Held::Other(e) => (crate::localized_format!("保存失败：{}", "Couldn’t save: {}", e), vec![act("code-again", text("重试"), |v, cx| { v.held = None; v.save_now(cx) })]),
        };
        Some(div().flex_none().w_full().px(px(16.)).py(px(8.)).flex().flex_wrap().items_center().gap(px(8.)).bg(color::muted()).text_size(px(13.)).line_height(px(20.)).text_color(color::foreground())
            .child(div().flex_1().min_w(px(200.)).child(say)).children(ways).into_any_element())
    }

    /// The pane while it opens, or when it can't.
    fn instead(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let State::Failed(e) = &self.state else { return None };
        let (t, s) = match e {
            ReadError::Gone => (tr("找不到这个文件", "File not found"), tr("它可能已被移走或删除", "It may have been moved or deleted")),
            ReadError::TooBig => (tr("文件太大", "This file is too big"), tr("超过 64 MB 的文件请用其他应用打开", "Files over 64 MB open in another app")),
            ReadError::Binary => (tr("这不是文本文件", "This isn’t a text file"), tr("里面是二进制内容，不能作为文字显示", "It holds binary data, which can’t be shown as text")),
            ReadError::Other(_) => (tr("打不开这个文件", "Couldn’t open this file"), tr("可能没有读取它的权限", "You may not have permission to read it")),
        };
        Some(div().size_full().flex().flex_col().items_center().justify_center().p(px(24.)).gap(px(16.)).child(crate::ui::icon("doc-code", 28., color::muted_foreground()))
            .child(div().flex().flex_col().items_center().gap(px(4.))
                .child(div().text_size(px(16.)).line_height(px(24.)).font_weight(FontWeight::MEDIUM).text_color(color::foreground()).child(t))
                .child(div().max_w(px(360.)).text_center().text_size(px(13.)).line_height(px(20.)).text_color(color::muted_foreground()).child(s)))
            .when(*e != ReadError::Gone, |d| d.child(Button::outline("code-app").label(tr("用其他应用打开", "Open in another app")).on_click(cx.listener(|v, _, _, cx| v.elsewhere(cx)))))
            .into_any_element())
    }

    /// In the system's own app for it; one that runs programs is shown in its folder instead.
    fn elsewhere(&self, cx: &mut Context<Self>) { if crate::local_files::runs_program(&self.path) { cx.reveal_path(&self.path) } else { cx.open_with_system(&self.path) } }

    fn right_click_menu(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let at = self.menu?;
        let code = self.file()?.code.clone();
        let edits = !self.read_only && !self.file()?.lossy;
        let some = code.read(cx).has_selection(cx);
        let me = cx.entity().downgrade();
        let row = |id: &'static str, icon: &'static str, label: &'static str, keys: &'static str, f: fn(&Code, &mut Window, &mut App)| {
            let code = code.clone();
            MenuItem::new(id).icon(icon).label(label).shortcut(keys).on_click(cx.listener(move |v, _, window, cx| { v.menu = None; cx.notify(); let c = code.clone(); window.defer(cx, move |window, cx| { let focus = c.focus_handle(cx); window.focus(&focus, cx); c.update(cx, |c, cx| f(c, window, cx)) }); }))
        };
        let list = Popover::new("code-menu").menu().w(px(crate::design::menu_w::SM)).fit(menu::room(at, Anchor::TopLeft))
            .modal(move |_, cx| { let _ = me.update(cx, |v, cx| { v.menu = None; cx.notify() }); })
            .when(some && edits, |p| p.child(row("code-m-cut", "scissors", text("剪切"), "⌘X", Code::cut)))
            .when(some, |p| p.child(row("code-m-copy", "copy", text("复制"), "⌘C", Code::copy)))
            .when(edits, |p| p.child(row("code-m-paste", "import", text("粘贴"), "⌘V", Code::paste)))
            .child(row("code-m-all", "batch", text("全选"), "⌘A", Code::select_all))
            .child(MenuSeparator::new())
            .child(MenuItem::new("code-m-find").icon("search").label(text("查找和替换")).shortcut("⌘F").on_click(cx.listener(|v, _, window, cx| { v.menu = None; v.open_find(window, cx) })))
            .child(MenuItem::new("code-m-app").icon("export").label(tr("用其他应用打开", "Open in another app")).on_click(cx.listener(|v, _, _, cx| { v.menu = None; cx.notify(); v.elsewhere(cx) })));
        Some(deferred(anchored().position(menu::at_pointer(at)).anchor(Anchor::TopLeft).snap_to_window_with_margin(menu::margin())
            .child(div().on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).child(list))).with_priority(crate::design::layer::DIALOG).into_any_element())
    }
}
