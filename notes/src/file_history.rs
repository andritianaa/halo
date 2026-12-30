use crate::store::{Entry, FileState, FileDelta};
use std::collections::VecDeque;

#[derive(Clone)]
pub(crate) struct Record { pub(crate) token: u64, pub(crate) label: &'static str, pub(crate) changes: Vec<FileDelta>, pub(crate) entries: Vec<(Option<Entry>, Option<Entry>)>,
    /// Pages this step moved into another top-level folder: undone by moving them back (`Store::move_across`).
    pub(crate) across: Vec<Across>,
    /// Top-level folders this step took off the sidebar with their folder (deleted through the one
    /// holding them): back on it when undone, off again when redone.
    pub(crate) tops: Vec<fdl_core::top_folders::TopFolderEntry>,
    /// Places only, no file touched: 置顶's (id, `pin_order` before, after) and the top-level folders'
    /// order (keys before, after), dragged by hand.
    pub(crate) places: Places,
    pub(crate) picture_folder: Option<PictureFolder>,
    /// The files moved by 整理成图库, in the same order across undo and redo.
    pub(crate) gallery_ids: Vec<fdl_core::file_ids::FileId>,
    /// Pictures this step put elsewhere, from where to where (`masonry::files`).
    pub(crate) pics: Vec<(std::path::PathBuf, std::path::PathBuf)> }

// An earlier undo or redo can restore the gallery under a numbered name.
// Only rebase the gallery side of an addition or deletion, never the bin.
#[derive(Clone)]
pub(crate) enum PictureFolder { AddedTo(String), DeletedFrom(String, std::path::PathBuf) }

impl PictureFolder {
    pub(crate) fn resolve(&self, pics: &mut [(std::path::PathBuf, std::path::PathBuf)], folder: impl FnOnce(&str) -> Option<std::path::PathBuf>) -> bool {
        let (id, sub) = match self {
            Self::AddedTo(id) => (id, None),
            Self::DeletedFrom(id, sub) => (id, Some(sub)),
        };
        let Some(mut dir) = folder(id) else { return false };
        let real_folder = |p: &std::path::Path| std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir());
        if !real_folder(&dir) { return false }
        if let Some(path) = sub {
            for part in path.components() {
                let std::path::Component::Normal(name) = part else { return false };
                dir.push(name);
                if !real_folder(&dir) { return false }
            }
        }
        for (from, to) in pics {
            let path = if sub.is_some() { from } else { to };
            let Some(name) = path.file_name() else { return false };
            *path = dir.join(name);
        }
        true
    }
}

#[derive(Clone, Default)]
pub(crate) struct Places { pub pins: Vec<(String, Option<String>, Option<String>)>, pub tops: Option<(Vec<String>, Vec<String>)> }

pub(crate) fn merge_changes(merged: &mut Vec<FileDelta>, changes: Vec<FileDelta>) {
    for delta in changes {
        match merged.iter_mut().find(|c| c.id == delta.id) { Some(c) => c.after = delta.after, None => merged.push(delta) }
    }
}

/// A change as the window's rows have it, at a top-level folder's top level (under its row), not as its library does.
pub(crate) fn rows_only(c: &FileDelta) -> bool {
    [&c.before, &c.after].into_iter().flatten().any(|s| s.parent.as_deref().is_some_and(|p| crate::shared_store::top_of_row(p).is_some()))
}

/// A page (or folder) moved from top-level folder `from` to `to`, with its place in each as that library has it.
#[derive(Clone)]
pub(crate) struct Across { pub(crate) id: String, pub(crate) from: String, pub(crate) to: String, pub(crate) before: FileState, pub(crate) after: FileState }
#[derive(Default)]
pub(crate) struct FileHistory {
    pub(crate) undo: Vec<Record>, pub(crate) redo: Vec<Record>, pub(crate) next: u64,
    pub busy: bool,
    pub(crate) requests: VecDeque<bool>,
}

/// Whose ⌘Z it is: the folders', unless a field of the workspace's own (重命名, 搜索, 移动到) or the open
/// document has the keys.
pub(crate) fn files_take_undo(field: bool, doc_keys: bool) -> bool { !field && !doc_keys }

#[cfg(test)]
mod tests {
    // (`test` here is GPUI's, through the glob)
    use super::*;

    #[core::prelude::v1::test]
    fn gallery_creation_includes_the_order_assigned_on_open() {
        use crate::masonry::files::{move_into, shift, undo_gallery};
        let root = fdl_core::vfs::TestDir::new("gallery-order");
        std::fs::create_dir_all(&root).unwrap();
        let mut store = fdl_core::store::Store::open_top_folder(&root).unwrap();
        let parent = store.create_folder("Trip", None).unwrap();
        let path = store.folder_dir(Some(&parent)).unwrap().join("lake.png");
        std::fs::write(&path, b"lake").unwrap();
        let create = store.track_file_changes();
        let id = store.create_folder("Pictures", Some(&parent)).unwrap();
        store.update_meta(&id, |m| m.gallery = Some(true)).unwrap();
        let mut changes = create.take();
        let dir = store.folder_dir(Some(&id)).unwrap();
        let (pics, failed) = move_into(std::slice::from_ref(&path), &dir);
        assert_eq!(failed, 0);
        let opened = store.track_file_changes();
        assert!(store.initialize_manual_order().unwrap());
        merge_changes(&mut changes, opened.take());
        let ids = crate::masonry::files::gallery_ids(&pics);
        let pics = undo_gallery(&pics, &ids, &dir).unwrap();
        store.apply_file_history(&changes, false).unwrap();
        assert!(!dir.exists());
        assert_eq!(std::fs::read(&path).unwrap(), b"lake");
        store.apply_file_history(&changes, true).unwrap();
        assert_eq!(shift(&pics, true).1, 0);
        assert_eq!(std::fs::read(dir.join("lake.png")).unwrap(), b"lake");
        store.move_in_tree(&id, None, None).unwrap();
        assert!(store.apply_file_history(&changes, false).is_err());
        assert_eq!(std::fs::read(store.folder_dir(Some(&id)).unwrap().join("lake.png")).unwrap(), b"lake");
    }

    #[core::prelude::v1::test]
    fn gallery_later_picture_steps_follow_numbered_restore_and_keep_the_bin() {
        use crate::masonry::files::{move_into, shift_checked, gallery_ids, write_in};
        let root = fdl_core::vfs::TestDir::new("gallery-later");
        let old = root.join("Pictures");
        let restored = root.join("Pictures (2)");
        let bin = root.join("bin");
        std::fs::create_dir(&old).unwrap();
        let (added, failed) = write_in(&[("lake.png".into(), b"added".to_vec())], &old, &bin);
        assert_eq!(failed, 0);
        let add = PictureFolder::AddedTo("gallery".into());
        let ids = gallery_ids(&added);
        let (mut undone, failed) = shift_checked(&added, &ids, false);
        assert_eq!(failed, 0);
        let sub = old.join("Trip");
        std::fs::create_dir(&sub).unwrap();
        std::fs::write(sub.join("lake.png"), b"deleted").unwrap();
        let (mut deleted, failed) = move_into(&[sub.join("lake.png")], &bin);
        assert_eq!(failed, 0);
        let deleted_ids = gallery_ids(&deleted);
        let delete = PictureFolder::DeletedFrom("gallery".into(), "Trip".into());
        std::fs::rename(&old, &restored).unwrap();
        std::fs::create_dir(&old).unwrap();
        std::fs::write(old.join("lake.png"), b"unrelated").unwrap();
        std::fs::write(restored.join("lake.png"), b"taken").unwrap();
        let folder = |id: &str| (id == "gallery").then(|| restored.clone());
        assert!(!add.resolve(&mut undone, |_| None));
        assert!(add.resolve(&mut undone, folder));
        let (mut redone, failed) = shift_checked(&undone, &ids, true);
        assert_eq!(failed, 0);
        assert_eq!(std::fs::read(restored.join("lake 2.png")).unwrap(), b"added");
        assert!(delete.resolve(&mut deleted, folder));
        assert_eq!(shift_checked(&deleted, &deleted_ids, false).1, 0);
        assert_eq!(std::fs::read(restored.join("Trip/lake.png")).unwrap(), b"deleted");
        assert!(add.resolve(&mut redone, folder));
        assert_eq!(shift_checked(&redone, &ids, false).1, 0);
        assert_eq!(std::fs::read(bin.join("lake.png")).unwrap(), b"added");
        assert_eq!(std::fs::read(restored.join("lake.png")).unwrap(), b"taken");
        assert_eq!(std::fs::read_dir(&old).unwrap().count(), 1);
        assert_eq!(std::fs::read(old.join("lake.png")).unwrap(), b"unrelated");
    }

    #[core::prelude::v1::test]
    fn gallery_undo_rechecks_late_files_before_trashing_and_can_retry() {
        use crate::masonry::files::{gallery_ids, move_into, rollback_gallery, undo_gallery};
        let root = fdl_core::vfs::TestDir::new("gallery-late-file");
        let mut store = fdl_core::store::Store::open_top_folder(&root).unwrap();
        let parent = store.create_folder("Trip", None).unwrap();
        let lake = store.folder_dir(Some(&parent)).unwrap().join("lake.png");
        std::fs::write(&lake, b"original").unwrap();
        let create = store.track_file_changes();
        let id = store.create_folder("Pictures", Some(&parent)).unwrap();
        store.update_meta(&id, |m| m.gallery = Some(true)).unwrap();
        let changes = create.take();
        let dir = store.folder_dir(Some(&id)).unwrap();
        let (pics, failed) = move_into(std::slice::from_ref(&lake), &dir);
        assert_eq!(failed, 0);
        let ids = gallery_ids(&pics);
        let undone = undo_gallery(&pics, &ids, &dir).unwrap();
        // A sync writes an unindexed file after the foreground check.
        let late = dir.join("lake.png");
        std::fs::write(&late, b"new").unwrap();
        assert!(store.undo_empty_gallery(&changes, &id).is_err());
        let (back, failed) = rollback_gallery(&undone, &ids);
        assert_eq!(failed, 0);
        assert_eq!(std::fs::read(&late).unwrap(), b"new");
        assert_eq!(std::fs::read(dir.join("lake 2.png")).unwrap(), b"original");
        assert!(undo_gallery(&back, &ids, &dir).is_none());
        let saved = root.join("saved.png");
        std::fs::rename(late, &saved).unwrap();
        undo_gallery(&back, &ids, &dir).unwrap();
        store.undo_empty_gallery(&changes, &id).unwrap();
        assert!(!dir.exists());
        assert_eq!(std::fs::read(&lake).unwrap(), b"original");
        assert_eq!(std::fs::read(saved).unwrap(), b"new");
    }

    #[core::prelude::v1::test]
    fn gallery_redo_uses_the_restored_folder_when_its_name_was_taken() {
        use crate::masonry::files::{move_into, redo_gallery, undo_gallery};
        let root = fdl_core::vfs::TestDir::new("gallery-numbered");
        let mut store = fdl_core::store::Store::open_top_folder(&root).unwrap();
        let parent = store.create_folder("Trip", None).unwrap();
        let path = store.folder_dir(Some(&parent)).unwrap().join("lake.png");
        std::fs::write(&path, b"lake").unwrap();
        let create = store.track_file_changes();
        let id = store.create_folder("Pictures", Some(&parent)).unwrap();
        store.update_meta(&id, |m| m.gallery = Some(true)).unwrap();
        let changes = create.take();
        let old = store.folder_dir(Some(&id)).unwrap();
        let (pics, failed) = move_into(std::slice::from_ref(&path), &old);
        assert_eq!(failed, 0);
        let ids = crate::masonry::files::gallery_ids(&pics);
        let pics = undo_gallery(&pics, &ids, &old).unwrap();
        store.apply_file_history(&changes, false).unwrap();
        std::fs::create_dir(&old).unwrap();
        std::fs::write(old.join("lake.png"), b"unrelated").unwrap();
        store.apply_file_history(&changes, true).unwrap();
        let restored = store.folder_dir(Some(&id)).unwrap();
        assert_ne!(restored, old);
        let pics = redo_gallery(&pics, &ids, &restored).unwrap();
        assert_eq!(std::fs::read(restored.join("lake.png")).unwrap(), b"lake");
        assert_eq!(std::fs::read_dir(&old).unwrap().count(), 1);
        undo_gallery(&pics, &ids, &restored).unwrap();
        store.apply_file_history(&changes, false).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"lake");
        assert_eq!(std::fs::read(old.join("lake.png")).unwrap(), b"unrelated");
    }

    /// The report (2026-11-27): 创建副本 of a 数据库 on a folder's page, the copy opened and a cell edited,
    /// ⌘Z undid the 创建副本. Whatever the folders did last, the document's keys keep its ⌘Z, its own
    /// history spent or not; back in the sidebar or a folder's page, ⌘Z is the folders' again.
    #[core::prelude::v1::test]
    fn the_folders_undo_only_without_the_document() {
        let mut h = FileHistory::default();
        h.undo.push(Record { token: 1, label: "创建副本", changes: vec![], entries: vec![], across: vec![], tops: vec![], places: Places::default(), picture_folder: None, gallery_ids: vec![], pics: vec![] });
        let mut table = fdl_core::table::Doc::new(fdl_core::table::Base::blank_seeded(0, 2));
        let (t, f) = (table.base.tables[0].id, table.base.tables[0].fields[0].id);
        let r = table.base.tables[0].records[0].id;
        assert!(table.set_cells(t, vec![(r, f, fdl_core::table::Value::Text("改过".into()))]));
        // in the table: its ⌘Z, the cell back, the folders' step still there
        assert!(!files_take_undo(false, true));
        assert!(table.undo());
        assert_eq!(h.undo.len(), 1);
        // its history spent: still not the folders'
        assert!(!files_take_undo(false, true) && !table.undo());
        // the sidebar or the folder's page: the folders'; a field of the workspace's own keeps its keys
        assert!(files_take_undo(false, false));
        assert!(!files_take_undo(true, false));
    }
}
