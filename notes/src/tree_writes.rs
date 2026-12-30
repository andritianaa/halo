//! Writes to the tree the window shows before they are on disk: a drop in
//! the sidebar, 重命名, a file name following its document's title. The rows
//! change at once; the write is queued and made off the window's thread by a
//! copy of the library (`Store::tree_writer`), one at a time. Renaming a
//! folder rewrites every link into and out of it, each file synced to disk:
//! over a second for a few hundred pages, which Enter used to wait for.
//!
//! A write names what it changes by id, never by path, so one queued behind
//! a rename finds the page wherever it is by then. Until a write has landed
//! the window's own library still holds the old paths, so:
//! - a page it moves is opened, deleted or imported into once it has landed
//!   (`after_tree_writes`), and the open document's autosave waits for it;
//! - a save that cannot wait (⌘S, leaving the document, quitting) lands
//!   every queued write first, on the window's thread (`settle_tree_writes`);
//! - anything else that writes takes the library's lock, behind the write
//!   on its way, and reads the index again under it (`Store::begin_write`).

use crate::store::{Entry, FileDelta, Store};

#[derive(Clone)]
pub(crate) struct PendingMove { pub id: String, pub parent: Option<String>, pub before: Option<String>, pub history: u64,
    /// One of several pages moved together (移动到), under one record of the file history.
    pub joined: bool }

#[derive(Clone)]
pub(crate) struct PendingRename {
    /// The document or folder as its library knows it (a folder with a 正文: the 正文).
    pub id: String,
    pub title: String,
    /// 重命名 in the sidebar: what to go back to when it fails. `None`: a
    /// title typed in the editor and saved already, whose file name follows.
    pub gesture: Option<RenameGesture>,
}

#[derive(Clone)]
pub(crate) struct RenameGesture { pub row: String, pub was: String, pub history: u64 }

#[derive(Clone)]
pub(crate) enum TreeWrite { Move(PendingMove), Rename(PendingRename) }

impl TreeWrite {
    pub(crate) fn id(&self) -> &str { match self { TreeWrite::Move(m) => &m.id, TreeWrite::Rename(r) => &r.id } }
    pub(crate) fn history(&self) -> u64 { match self { TreeWrite::Move(m) => m.history, TreeWrite::Rename(r) => r.gesture.as_ref().map_or(0, |g| g.history) } }
}

/// What a writer brings back from the background.
pub(crate) struct Written { pub(crate) result: anyhow::Result<()>, pub(crate) entries: Option<Vec<Entry>>, pub(crate) changes: Vec<FileDelta>, pub(crate) writer: Store, pub(crate) warnings: Vec<String> }

/// What a move into another top-level folder brings back: each library's writer and what it listed.
pub(crate) struct Crossed { pub(crate) result: anyhow::Result<()>, pub(crate) lists: Vec<(String, u64, Store, Vec<Entry>)>, pub(crate) changes: Vec<FileDelta>, pub(crate) warnings: Vec<String> }

pub(crate) fn move_failed(e: &anyhow::Error) -> String { crate::lock_ui::message(e).unwrap_or_else(|| crate::localized_format!("移动失败：{}", "Moving the document failed: {}", crate::l10n::diagnostic(&e.to_string()))) }
pub(crate) fn rename_failed(e: &anyhow::Error) -> String { crate::lock_ui::message(e).unwrap_or_else(|| crate::localized_format!("重命名失败：{}", "Renaming failed: {}", crate::l10n::diagnostic(&e.to_string()))) }
pub(crate) fn name_not_followed(e: &anyhow::Error) -> String { crate::localized_format!("按标题重命名文件失败：{}", "Renaming the file after its title failed: {}", crate::l10n::diagnostic(&e.to_string())) }
