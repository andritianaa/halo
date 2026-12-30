//! 查找和替换 in a code file: the bar a PDF's 查找 has, with a second line to replace.

use super::CodeView;
use crate::design::tooltip::{TipExt, TipSide, doc_tip};
use crate::design::{Button, ButtonSize, Popover};
use crate::editor_theme::Theme;
use crate::input::{TextField, TextFieldEvent};
use crate::l10n::{text, tr};
use gpui::{prelude::FluentBuilder, *};

pub(super) struct Find { pub query: Entity<TextField>, pub with: Entity<TextField>, _subs: [Subscription; 2] }

impl CodeView {
    pub(in crate::editor) fn open_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(f) = self.file() else { return };
        let picked = f.code.read(cx).selected_word(cx);
        if self.find.is_none() {
            let (query, with) = (cx.new(|cx| TextField::new(tr("查找", "Find"), cx)), cx.new(|cx| TextField::new(text("替换为"), cx)));
            let q = cx.subscribe_in(&query, window, |v, _, ev: &TextFieldEvent, window, cx| match ev {
                TextFieldEvent::Changed => v.search(cx),
                TextFieldEvent::Submit => v.step_find(true, cx),
                TextFieldEvent::ShiftSubmit => v.step_find(false, cx),
                TextFieldEvent::Cancel => v.close_find(window, cx),
                _ => cx.notify(),
            });
            let w = cx.subscribe_in(&with, window, |v, _, ev: &TextFieldEvent, window, cx| match ev {
                TextFieldEvent::Submit => v.replace(false, window, cx),
                TextFieldEvent::Cancel => v.close_find(window, cx),
                _ => cx.notify(),
            });
            self.find = Some(Find { query, with, _subs: [q, w] });
        }
        let Some(find) = &self.find else { return };
        let field = find.query.clone();
        if let Some(s) = picked { field.update(cx, |f, cx| f.set_text(&s, cx)); }
        window.focus(&field.focus_handle(cx), cx);
        field.update(cx, |f, cx| f.select_all_text(cx));
        self.search(cx);
    }

    pub(super) fn close_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.find = None;
        if let Some(f) = self.file() { let c = f.code.clone(); c.update(cx, |c, cx| { c.end_find(cx); c.focus(window, cx) }); }
        cx.notify();
    }

    fn search(&mut self, cx: &mut Context<Self>) {
        let (Some(find), Some(f)) = (&self.find, self.file()) else { return };
        let (q, c) = (find.query.read(cx).text.clone(), f.code.clone());
        c.update(cx, |c, cx| c.find(&q, cx));
        cx.notify();
    }

    pub(super) fn step_find(&mut self, on: bool, cx: &mut Context<Self>) { if let Some(f) = self.file() { let c = f.code.clone(); c.update(cx, |c, cx| c.find_step(on, cx)); } cx.notify() }

    pub(super) fn replace(&mut self, all: bool, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(find), Some(f)) = (&self.find, self.file()) else { return };
        let (with, c) = (find.with.read(cx).text.clone(), f.code.clone());
        c.update(cx, |c, cx| c.replace(&with, all, window, cx));
        cx.notify();
    }

    pub(super) fn find_bar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (find, f) = (self.find.as_ref()?, self.file()?);
        let (at, all) = f.code.read(cx).found(cx);
        let edits = !self.read_only && !f.lossy;
        let said = if find.query.read(cx).text.is_empty() { String::new() } else if all == 0 { text("无结果").to_string() } else { format!("{at}/{all}") };
        let step = |id: &'static str, icon: &'static str, tip: &'static str, keys: &'static str, on: bool| Button::ghost(id).sized(ButtonSize::Xs).icon(icon).disabled(all == 0)
            .tip_label(doc_tip(text(tip), Some(keys), None), TipSide::Below).on_click(cx.listener(move |v, _, _, cx| v.step_find(on, cx)));
        let line = || div().h(px(40.)).flex().items_center().gap(px(6.));
        let swap = |id: &'static str, label: &'static str, every: bool| Button::ghost(id).sized(ButtonSize::Xs).label(label).disabled(all == 0).on_click(cx.listener(move |v, _, window, cx| v.replace(every, window, cx)));
        Some(div().absolute().top(px(8.)).left(px(8.)).right(px(16.)).flex().justify_end().child(Popover::new("code-find").still().occlude().w(px(360.)).max_w_full().px(px(10.)).flex().flex_col()
            .cursor(CursorStyle::Arrow).on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(line().child(crate::editor_ui::icon("search", 14., Theme::text_placeholder())).child(div().flex_1().min_w_0().child(find.query.clone()))
                .child(div().flex_none().text_size(px(12.)).text_color(Theme::text_caption()).child(said))
                .child(step("code-find-prev", "chevron-left", "上一处", "Shift + Enter", false)).child(step("code-find-next", "chevron-right", "下一处", "Enter", true))
                .child(Button::ghost("code-find-close").sized(ButtonSize::Xs).icon("x").on_click(cx.listener(|v, _, window, cx| v.close_find(window, cx)))))
            .when(edits, |p| p.child(line().pl(px(20.)).child(div().flex_1().min_w_0().child(find.with.clone())).child(swap("code-replace", text("替换"), false)).child(swap("code-replace-all", text("全部替换"), true))))).into_any_element())
    }
}
