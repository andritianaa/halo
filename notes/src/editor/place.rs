//! 阅读位置标记 (#710): 视图 › 标记阅读位置 notes where the page stands, and once it is scrolled away a button at
//! the page's lower right goes back. One mark a document, kept until Halo notes quits, nothing written to the file.

use super::render::Item;
use super::view::Editor;
use crate::design::{Button, ButtonSize, color, shadow};
use crate::editor_ui::TipExt;
use crate::model::BlockId;
use gpui::*;
use std::cell::RefCell;
use std::collections::HashMap;

/// The line at the top of the page when it was marked: its row (the block in it, and the block's text for a
/// document opened again, whose ids are new) and how far into the row.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Place { block: Option<BlockId>, text: String, ix: usize, y: f32 }

thread_local! { static PLACES: RefCell<HashMap<String, Place>> = Default::default(); }

/// The row of `p` among `rows` (each its block's id and text): the same block, else the nearest of the same text, else where it was.
fn find(p: &Place, rows: &[(Option<BlockId>, &str)]) -> usize {
    if p.block.is_none() { return 0 }
    rows.iter().position(|r| r.0 == p.block)
        .or_else(|| rows.iter().enumerate().filter(|(_, r)| r.0.is_some() && r.1 == p.text).map(|(i, _)| i).min_by_key(|i| i.abs_diff(p.ix)))
        .unwrap_or(p.ix.min(rows.len().saturating_sub(1)))
}

/// How far out of view the mark may be before the button shows.
const SLACK: f32 = 40.;

impl Editor {
    fn place_rows(&self) -> Vec<(Option<BlockId>, &str)> {
        self.items.iter().map(|it| {
            let Item::Block { path, .. } = it else { return (None, "") };
            let (mut list, mut b) = (self.core.doc.blocks.as_slice(), None);
            for &i in path { b = list.get(i); list = b.map_or(&[][..], |b| b.children.as_slice()); }
            b.map_or((None, ""), |b| (Some(b.id), b.text.text.as_str()))
        }).collect()
    }

    pub(crate) fn mark_place(&mut self, cx: &mut Context<Self>) {
        let top = self.list.logical_scroll_top();
        let (block, text) = self.place_rows().get(top.item_ix).map_or((None, String::new()), |r| (r.0, r.1.to_string()));
        PLACES.with(|p| p.borrow_mut().insert(self.doc_id.clone(), Place { block, text, ix: top.item_ix, y: f32::from(top.offset_in_item) }));
        self.toast_kind(crate::editor_ui::ToastKind::Success, crate::l10n::tr("已标记阅读位置", "Place marked"), cx);
        cx.notify();
    }

    fn clear_place(&mut self, cx: &mut Context<Self>) {
        PLACES.with(|p| p.borrow_mut().remove(&self.doc_id));
        cx.notify();
    }

    pub(super) fn return_to_place(&mut self, cx: &mut Context<Self>) {
        let Some(p) = PLACES.with(|p| p.borrow().get(&self.doc_id).cloned()) else { return };
        let ix = find(&p, &self.place_rows());
        self.list.scroll_to(ListOffset { item_ix: ix, offset_in_item: px(p.y) });
        cx.notify();
    }

    /// 回到标记, while the marked line is out of view.
    pub(super) fn place_el(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let p = PLACES.with(|p| p.borrow().get(&self.doc_id).cloned())?;
        let ix = find(&p, &self.place_rows());
        let view = self.list.viewport_bounds();
        if self.list.bounds_for_item(ix).is_some_and(|b| { let y = b.top() + px(p.y); y >= view.top() - px(SLACK) && y < view.bottom() }) { return None }
        Some(div().absolute().bottom(px(40.)).right(px(34.)).occlude().flex().items_center().p(px(3.)).gap(px(2.))
            .rounded(px(crate::design::R)).bg(color::popover()).shadow(shadow::popover())
            .child(Button::ghost("place-back").sized(ButtonSize::Sm).icon("undo").label(crate::l10n::tr("回到标记", "Back to mark"))
                .on_click(cx.listener(|e, _, _, cx| e.return_to_place(cx))))
            .child(Button::ghost("place-clear").icon("x").sized(ButtonSize::Xs).tip_above(crate::l10n::tr("清除标记", "Clear mark"), None).on_click(cx.listener(|e, _, _, cx| e.clear_place(cx))))
            .into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use super::{Place, find};
    use crate::model::Block;

    #[test]
    fn a_marked_place_is_found_again() {
        let b: Vec<Block> = ["a", "b", "c", "b"].iter().map(|t| Block::text(t)).collect();
        let rows = |v: &[Block]| v.iter().map(|b| (Some(b.id), b.text.text.clone())).collect::<Vec<_>>();
        let at = |p: &Place, r: &[(Option<crate::model::BlockId>, String)]| { let mut v = vec![(None, "")]; v.extend(r.iter().map(|r| (r.0, r.1.as_str()))); find(p, &v) };
        let p = Place { block: Some(b[3].id), text: "b".into(), ix: 4, y: 3. };
        assert_eq!(at(&p, &rows(&b)), 4);
        // text added before it
        let mut more = vec![Block::text("new")]; more.extend(b.iter().cloned());
        assert_eq!(at(&p, &rows(&more)), 5);
        // opened again: other ids, the nearest of the same text
        let again: Vec<Block> = ["a", "b", "c", "b"].iter().map(|t| Block::text(t)).collect();
        assert_eq!(at(&p, &rows(&again)), 4);
        // the line gone: where it was, as far as the page goes
        assert_eq!(at(&p, &rows(&again[..1])), 1);
        assert_eq!(at(&Place { block: None, text: String::new(), ix: 0, y: 0. }, &rows(&b)), 0);
    }

    /// A page emptied since, a line changed where it stands, two as near as each other, and a line with no words.
    #[test]
    fn a_marked_place_in_a_page_much_changed() {
        let b: Vec<Block> = ["a", "", "x", "x", ""].iter().map(|t| Block::text(t)).collect();
        let rows: Vec<_> = b.iter().map(|b| (Some(b.id), b.text.text.as_str())).collect();
        let gone = |text: &str, ix: usize| Place { block: Some(Block::text("").id), text: text.into(), ix, y: 0. };
        assert_eq!(find(&gone("a", 3), &[]), 0);
        assert_eq!(find(&gone("a", 3), &[(None, "")]), 0, "only the title left");
        // the block itself, whatever it says now
        assert_eq!(find(&Place { block: Some(b[2].id), text: "before".into(), ix: 0, y: 0. }, &rows), 2);
        // the nearest of the same words, the first of two as near
        assert_eq!((find(&gone("x", 0), &rows), find(&gone("x", 4), &rows)), (2, 3));
        assert_eq!(find(&gone("", 3), &rows), 4);
        assert_eq!(find(&gone("", 99), &rows), 4);
        assert_eq!(find(&gone("nowhere", 99), &rows), 4, "as far as the page goes");
    }
}
