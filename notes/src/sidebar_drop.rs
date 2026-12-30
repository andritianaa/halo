//! Dropping onto the sidebar's 我的文档: files from the Finder are imported
//! into the folder under the pointer, or between the rows there (a document
//! row only opens a slot beside it, #418).
use fdl_core::vfs::PathExt as _;

/// Where a drop on the sidebar lands: in `parent` (None: the top of 我的文档),
/// before `before` when it opens a slot between rows (index, depth), or last
/// in a folder row it is over.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SidebarDropAt { pub parent: Option<String>, pub slot: Option<(usize, usize)>, pub before: Option<String> }

impl SidebarDropAt {
    /// The top of 我的文档 with no tree shown to open a slot in.
    pub(crate) fn top() -> Self { Self { parent: None, slot: None, before: None } }
}

pub(crate) fn importable(p: &std::path::Path) -> bool {
    p.fs_is_dir() || crate::local_files::is_markdown_path(p) || p.extension().is_some_and(|x| x.eq_ignore_ascii_case("xml")) || crate::transfer::is_csv_path(p) || crate::transfer::is_siyuan_zip(p)
}
