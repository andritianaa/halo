//! A folder's row menu (its sidebar row's "…" or right click, a card's, its page header's "…"):
//! each row says what it asks (`RowAct`); the window does it.
use crate::design::{MenuItem, MenuSeparator, Popover};
use crate::l10n::tr;
use gpui::{prelude::FluentBuilder, *};
use std::path::PathBuf;
use std::rc::Rc;

/// What a folder's row menu asks.
#[derive(Clone)]
pub(crate) enum RowAct {
    /// Shut (a press outside it, Esc).
    Close,
    /// 批量管理 over the page.
    Batch,
    NewDoc,
    NewFolder,
    Open(crate::shell::OpenIn),
    Rename,
    /// 设置封面 (`folder_cover`).
    Cover,
    Duplicate,
    /// 存为模板.
    Template,
    Move,
    /// Shown in the Finder (its folder).
    Reveal(PathBuf),
    /// Exported as one .zip.
    Zip(PathBuf),
    Pin,
    /// 转为图库 / 转回普通文件夹: the mark alone, no file moved.
    Gallery(bool),
    Delete,
    /// 三栏's column: its notes from the subfolders too, or this folder's own.
    Subfolders,
}

pub(crate) type OnRow = Rc<dyn Fn(RowAct, &mut Window, &mut App)>;

/// What a folder is, for its menu.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum FolderKind {
    /// `turns`: it can become a 图库 (no notes in it, a folder of its own).
    Folder { turns: bool },
    Wall,
    Gallery,
}

/// What the menu shows of folder `id`, the window's answers.
pub(crate) struct FolderMenu {
    pub pos: Point<Pixels>,
    pub corner: Anchor,
    /// Its page header's "…": 批量管理 first, no 排序 (显示 › 仅此文件夹 is the same thing).
    pub page: bool,
    /// Right-clicked: 新建 straight from the menu (a "…" has the "+" beside it).
    pub create: bool,
    pub kind: FolderKind,
    pub pinned: bool,
    /// It can be saved as a template.
    pub template: bool,
    /// Its folder, where it can be shown in the Finder / exported as a .zip.
    pub reveal: Option<PathBuf>,
    pub zip: Option<PathBuf>,
    /// From 三栏's column header: whether it lists the subfolders' notes too (a check row, first).
    pub subfolders: Option<bool>,
}

fn ask(to: &OnRow, a: RowAct) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let to = to.clone();
    move |_, window, cx| to(a.clone(), window, cx)
}

/// Rows few reach for, behind one 更多 row: the row, and its submenu beside it when open (`sub`: whether
/// it is, and what opens and shuts it). On a phone, with no room beside its menu, the rows themselves.
pub(crate) fn more(rows: Vec<MenuItem>, (open, set): (bool, crate::folder_page::menus::SubSet)) -> (Vec<MenuItem>, Option<AnyElement>) {
    if !open || rows.is_empty() { MORE_SUB.with(|s| s.set(None)); }
    if rows.is_empty() || crate::theme::compact(crate::design::menu::width()) { return (rows, None) }
    let (hover, key, click, shut) = (set.clone(), set.clone(), set.clone(), set);
    let row = MenuItem::new(MORE).icon("ellipsis").label(crate::l10n::text("更多")).submenu(true).open(open)
        .child(crate::design::record_row(MORE))
        .on_hover(crate::design::sub_hover(move |on: &bool, window, cx| { if *on { hover(true, window, cx); } }))
        .opens(move |window, cx| { key(true, window, cx); })
        .on_click(move |_, window, cx| { click(true, window, cx); });
    let sub = crate::design::painted_row(MORE).filter(|_| open).map(|at| {
        let menu = Popover::new("folder-more-sub").menu().submenu().w(px(crate::design::menu_w::SM))
            .keyboard(move |window, cx| { shut(false, window, cx); })
            .child(canvas(|b, _, _| MORE_SUB.with(|s| s.set(Some(b))), |_, _, _, _| {}).absolute().inset_0())
            .children(rows);
        deferred(crate::design::beside_row(at, false).child(menu)).with_priority(crate::design::layer::MENU).into_any_element()
    });
    (vec![row], sub)
}

const MORE: &str = "folder-more";
thread_local! {
    /// Where 更多's submenu was last painted: a press in it is not one outside the menu.
    static MORE_SUB: std::cell::Cell<Option<Bounds<Pixels>>> = const { std::cell::Cell::new(None) };
}
/// `p` lands in the menu's open submenu, 排序's or 更多's.
pub(crate) fn in_sub(p: Point<Pixels>) -> bool { crate::folder_page::in_sort_sub(p) || MORE_SUB.with(|s| s.get()).is_some_and(|b| b.contains(&p)) }
/// `p` is on a row that opens a submenu.
pub(crate) fn on_sub_row(p: Point<Pixels>) -> bool { crate::folder_page::SORT_ROW.with(|r| r.get()).into_iter().chain(crate::design::painted_row(MORE)).any(|b| b.contains(&p)) }

/// The menu: `sort` its 排序 row (文件夹级排序), `copy` the 复制路径 rows, `lock` 锁定 / 解锁, and
/// `shut` what the pointer moving over it does to an open submenu; with it 更多's submenu when open
/// (`sub`, as `more` takes it).
pub(crate) fn folder_menu(m: FolderMenu, sort: Option<MenuItem>, copy: Vec<MenuItem>, lock: MenuItem, sub: (bool, crate::folder_page::menus::SubSet), shut: impl Fn(&MouseMoveEvent, &mut Window, &mut App) + 'static, to: &OnRow) -> (Popover, Option<AnyElement>) {
    let row = |id: &'static str, glyph: &'static str, label: &'static str| MenuItem::new(id).icon(glyph).label(label);
    let (out, keys) = (to.clone(), to.clone());
    let mut rest = vec![];
    if let Some(dir) = m.reveal { rest.push(row("fr-reveal", "folder", crate::local_files::show_in_files()).on_click(ask(to, RowAct::Reveal(dir)))) }
    rest.extend(copy);
    // the folder as one .zip, its pictures inside wherever the library keeps them (folder_zip)
    if let Some(dir) = m.zip { rest.push(row("fr-zip", "export", crate::folder_zip::label()).on_click(ask(to, RowAct::Zip(dir)))) }
    // a folder as a template: a project's pages made at once (从模板新建)
    if m.template { rest.push(row("fr-template", "template", tr("存为模板", "Save as Template")).on_click(ask(to, RowAct::Template))) }
    match m.kind {
        FolderKind::Folder { turns: true } => rest.push(row("fr-gallery", "folder-image", tr("转为图库", "Turn into Gallery")).on_click(ask(to, RowAct::Gallery(true)))),
        FolderKind::Gallery => rest.push(row("fr-ungallery", "folder", tr("转回普通文件夹", "Turn into Folder")).on_click(ask(to, RowAct::Gallery(false)))),
        _ => {}
    }
    // 锁定 / 解锁 (lock_ui.rs): everything in it, also what is put in later
    rest.push(lock);
    let (rows, open) = more(rest, sub);
    let menu = Popover::new("folder-row-menu").menu().fit(crate::design::room(m.pos, m.corner)).w(px(crate::design::menu_w::SM))
        .on_mouse_down_out(move |ev: &MouseDownEvent, window, cx| { if in_sub(ev.position) { return } out(RowAct::Close, window, cx); })
        .on_mouse_move(shut)
        .keyboard(move |window, cx| keys(RowAct::Close, window, cx))
        // the page header's "…" leads with 批量管理 over the page (the header has no button of its own), as a
        // top-level folder's "…" does
        .when(m.page, |d| d.child(row("fr-batch", "batch", crate::l10n::text("批量管理")).on_click(ask(to, RowAct::Batch))))
        .when_some(m.subfolders, |d, on| d.child(MenuItem::new("fr-subfolders").icon("folder-open").label(tr("包含子文件夹", "Include Subfolders")).checked(on).on_click(ask(to, RowAct::Subfolders))).child(MenuSeparator::new()))
        .when(m.create && m.kind == FolderKind::Gallery, |d| d.child(row("fr-add-pictures", "image-broken", crate::folder_page::add_label()).on_click(ask(to, RowAct::NewDoc))))
        .when(m.create && matches!(m.kind, FolderKind::Folder { .. }), |d| d
            .child(row("fr-new-doc", "doc", tr("新建文档", "New document")).on_click(ask(to, RowAct::NewDoc)))
            .child(row("fr-new-folder", "folder", tr("新建文件夹", "New folder")).on_click(ask(to, RowAct::NewFolder))))
        // as a page's row menu has it (after 新建, before the rest): its page in a window of its own
        .child(row("fr-tab", "plus", tr("在新标签页中打开", "Open in New Tab")).on_click(ask(to, RowAct::Open(crate::shell::OpenIn::Tab))))
        .child(row("fr-side", "page-width", tr("在右侧打开", "Open to the Side")).on_click(ask(to, RowAct::Open(crate::shell::OpenIn::Side))))
        .when(!cfg!(any(target_family = "wasm", mobile)), |d| d.child(row("fr-window", "copy", crate::l10n::text("在新窗口中打开")).on_click(ask(to, RowAct::Open(crate::shell::OpenIn::Window)))))
        .child(row("fr-rename", "pen-line", tr("重命名", "Rename")).on_click(ask(to, RowAct::Rename)))
        .child(row("fr-cover", "palette", tr("设置封面", "Set Cover")).on_click(ask(to, RowAct::Cover)))
        // the folder with everything in it, in the background, as a document's 创建副本 is
        .child(row("fr-copy", "copy", tr("创建副本", "Duplicate")).on_click(ask(to, RowAct::Duplicate)))
        .child(row("fr-move", "folder-input", tr("移动到", "Move to")).on_click(ask(to, RowAct::Move)))
        // 文件夹级排序: how this folder sorts what is in it; not in its page's "…", where 显示 › 仅此文件夹
        // is the same thing
        .children(sort.filter(|_| !m.page))
        // 置顶 takes a folder as it takes a page: its row there opens the folder's page
        .child(row("fr-pin", if m.pinned { "pin-off" } else { "pin" }, if m.pinned { crate::l10n::text("从“置顶”移除") } else { crate::l10n::text("添加到“置顶”") })
            .on_click(ask(to, RowAct::Pin)))
        .children(rows)
        .child(row("fr-delete", "bin", tr("删除", "Delete")).destructive(true).on_click(ask(to, RowAct::Delete)));
    (menu, open)
}
