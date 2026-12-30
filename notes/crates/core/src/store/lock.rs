//! 锁定: a page or a folder kept as it is until unlocked. Locked, a page is not edited, renamed,
//! moved or deleted; a folder's lock holds for everything in it, also what is put in it later,
//! and nothing is added to it, moved out or reordered. The top-level folder itself can be locked
//! (`_root`'s `locked`). The lock is a field of the metadata (`Meta::locked`), so it syncs with
//! the rest; the check is here, in the library, so the window, the CLI and an agent's MCP calls
//! all meet it ([`Locked`]).
//!
//! Each locked page's file also carries the system's mark (`vfs::lock_flag`: the Finder's
//! 已锁定, Windows' read-only), so other editors and programs can't change it either; a folder is
//! marked through its files (marking the folder would also stop the system from adding a file
//! to it, which a sync's download needs, and Windows doesn't keep it for folders at all). `list`
//! keeps the marks and the locks in step (`mark_locks`): a lock from another device marks the
//! file here, and a mark set or lifted outside (the Finder's 已锁定) locks or unlocks the page.
//! This computer remembers which files it marked (`Local::marked`), which is how it tells the two
//! apart. Halo notes's own changes to a marked file (a sync bringing another device's text, a link
//! followed) lift the mark and put it back (`vfs::rename`).

use super::*;

/// Why a page or folder can't be changed: it is locked, or a folder it is in is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LockedBy {
    /// Locked itself.
    Own,
    /// In this locked folder (by its id).
    Folder(String),
    /// In a locked top-level folder.
    Top,
}

/// The error a change to something locked gives: `err.downcast_ref::<Locked>()` tells it apart.
#[derive(Clone, Debug)]
pub struct Locked {
    /// What was to change, by its title or name.
    pub title: String,
    pub by: LockedBy,
    /// The folder `by` names, by its name.
    pub folder: String,
}

impl std::fmt::Display for Locked {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.by {
            // The top-level folder itself, refusing what would go in it: its own name once.
            LockedBy::Own => write!(f, "「{}」已锁定，解锁后才能修改", self.title),
            LockedBy::Top if self.title == self.folder => write!(f, "「{}」已锁定，解锁后才能修改", self.title),
            LockedBy::Folder(_) | LockedBy::Top => write!(f, "「{}」所在的文件夹「{}」已锁定，解锁后才能修改", self.title, self.folder),
        }
    }
}

impl std::error::Error for Locked {}

impl Store {
    /// The top-level folder is locked (FORMAT 5: `_root`'s `locked` in the devices' files).
    pub fn top_locked(&self) -> bool {
        self.v5 && self.merged.borrow().get(meta::FOLDER_ITEM, "locked").and_then(|v| v.as_bool()).unwrap_or(false)
    }

    /// Whether `id` is locked, and by what: itself first, then the nearest locked folder it is in.
    /// A 本机文件 (opened on its own) never is.
    pub fn lock_of(&self, id: &str) -> Option<LockedBy> {
        let m = self.index.get(id)?;
        if m.local() { return None }
        if m.locked { return Some(LockedBy::Own) }
        self.held_by(id)
    }

    /// The lock on `id` from what it is in: the nearest locked folder, else a locked top-level folder.
    pub fn held_by(&self, id: &str) -> Option<LockedBy> {
        let m = self.index.get(id).filter(|m| !m.local())?;
        let mut seen = HashSet::new();
        let mut p = m.parent.as_deref();
        while let Some(key) = p {
            if !seen.insert(key) { break }
            let Some(f) = self.index.get(key) else { break };
            if f.locked { return Some(LockedBy::Folder(key.to_string())) }
            p = f.parent.as_deref();
        }
        self.top_locked().then_some(LockedBy::Top)
    }

    pub fn is_locked(&self, id: &str) -> bool { self.lock_of(id).is_some() }

    /// The error for changing `id`, when it is locked.
    pub fn ensure_unlocked(&self, id: &str) -> Result<()> {
        match self.lock_of(id) { Some(by) => Err(self.locked_error(id, by).into()), None => Ok(()) }
    }

    /// The error for adding to (or taking from, or reordering) folder `parent` (`None`: the top).
    pub(super) fn ensure_open_folder(&self, parent: Option<&str>) -> Result<()> {
        match parent { Some(p) => self.ensure_unlocked(p), None if self.top_locked() => Err(self.locked_error("", LockedBy::Top).into()), None => Ok(()) }
    }

    /// Something in folder `id` is locked itself (deleting the folder would delete it).
    pub fn ensure_none_locked_in(&self, id: &str) -> Result<()> {
        let Some(m) = self.index.get(id).filter(|m| m.folder.is_some()) else { return Ok(()) };
        let prefix = format!("{}/", m.rel);
        if let Some((k, _)) = self.index.iter().find(|(_, x)| x.locked && !x.local() && x.rel.starts_with(&prefix)) { return Err(self.locked_error(k, LockedBy::Own).into()) }
        Ok(())
    }

    fn locked_error(&self, id: &str, by: LockedBy) -> Locked {
        let name = |id: &str| self.index.get(id).map(|m| match &m.folder { Some(f) if !f.is_empty() => f.clone(), _ => stem_of(base_name(&m.rel)).to_string() }).unwrap_or_default();
        let top = || self.top_dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let folder = match &by { LockedBy::Folder(f) => name(f), LockedBy::Top => top(), LockedBy::Own => String::new() };
        let title = if id.is_empty() { top() } else { self.index.get(id).filter(|m| m.folder.is_none() && !m.named_by_file()).and_then(|_| self.parsed.get(id)).map(|p| p.2.title.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| name(id)) };
        Locked { title, by, folder }
    }

    /// 锁定 / 解锁 page or folder `id`. Unlocking one that a folder it is in still locks is refused.
    pub fn set_locked(&mut self, id: &str, on: bool) -> Result<()> {
        let _lock = self.begin_write()?;
        let m = self.index.get(id).ok_or_else(|| anyhow::anyhow!("文档或文件夹不存在"))?;
        anyhow::ensure!(!m.local(), "单独打开的文件不能锁定");
        anyhow::ensure!(!self.flat, "旧格式的文档库不能锁定");
        // What it is in locks it still: nothing changes, and it says so.
        if !on && let Some(by) = self.held_by(id) { return Err(self.locked_error(id, by).into()) }
        if self.index[id].locked == on { return Ok(()) }
        self.index.get_mut(id).unwrap().locked = on;
        self.save_index()?;
        let ids = self.ids_under(id);
        self.mark_files(&ids);
        Ok(())
    }

    /// 锁定 / 解锁 the top-level folder itself.
    pub fn set_top_locked(&mut self, on: bool) -> Result<()> {
        anyhow::ensure!(self.v5, "这个文件夹的格式太旧，不能整体锁定");
        let _lock = self.begin_write()?;
        if self.top_locked() == on { return Ok(()) }
        meta::commit_over(&self.top_dir, &self.me, &self.clock, &mut self.merged.borrow_mut(), vec![(meta::FOLDER_ITEM.to_string(), "locked".to_string(), if on { serde_json::Value::Bool(true) } else { serde_json::Value::Null })], &mut self.warnings)?;
        let ids: Vec<String> = self.index.iter().filter(|(_, m)| m.folder.is_none() && !m.local()).map(|(k, _)| k.clone()).collect();
        self.mark_files(&ids);
        Ok(())
    }

    /// The pages `id` is or holds (a folder: every page under it).
    fn ids_under(&self, id: &str) -> Vec<String> {
        let Some(m) = self.index.get(id) else { return vec![] };
        if m.folder.is_none() { return vec![id.to_string()] }
        let prefix = format!("{}/", m.rel);
        self.index.iter().filter(|(_, x)| x.folder.is_none() && !x.local() && x.rel.starts_with(&prefix)).map(|(k, _)| k.clone()).collect()
    }

    /// Each of `ids`' files marked as its lock says, and remembered as marked or not.
    fn mark_files(&mut self, ids: &[String]) {
        let was = self.marked();
        let mut local = Local { marked: was.clone(), ..Default::default() };
        for id in ids {
            let want = self.lock_of(id).is_some();
            let p = self.path(id);
            if crate::vfs::is_dataless(&p) { continue }
            match crate::vfs::set_lock_flag(&p, want) {
                Ok(()) => { if want { local.marked.insert(id.clone()); } else { local.marked.remove(id); } }
                Err(e) if p.fs_exists() => self.warnings.push(format!("未能{}文件的系统锁定标记：{e}", if want { "设置" } else { "取消" })),
                Err(_) => {}
            }
        }
        if local.marked != was { self.save_marked(local.marked); }
    }

    /// `Local::marked`, from memory once read.
    fn marked(&self) -> std::collections::BTreeSet<String> {
        if let Some(m) = &*self.marks.borrow() { return m.clone() }
        let m = self.read_local().marked;
        *self.marks.borrow_mut() = Some(m.clone());
        m
    }

    fn save_marked(&self, marked: std::collections::BTreeSet<String>) {
        let mut local = self.read_local();
        local.marked = marked.clone();
        if self.save_local(&local).is_ok() { self.local_written(); }
        *self.marks.borrow_mut() = Some(marked);
    }

    /// `list`'s part: the marks of the pages it looked at (`(id, marked)`, files read now, not
    /// still only in iCloud) and their locks kept in step. A mark that changed since this
    /// computer last left it was changed outside: the page is locked or unlocked to match (unless
    /// a locked folder holds it, which marks it again). Otherwise the lock decides: another
    /// device's lock marks the file, its unlock lifts the mark. The locks changed, for `list`'s
    /// entries.
    pub(super) fn mark_locks(&mut self, seen: &[(String, bool)], can_write: bool) -> Vec<(String, bool)> {
        if !seen.iter().any(|(_, m)| *m) && !self.top_locked() && !self.index.values().any(|m| m.locked) && self.marked().is_empty() { return vec![] }
        let was = self.marked();
        let mut local = Local { marked: was.clone(), ..Default::default() };
        let mut relock = vec![];
        for (id, has) in seen {
            let (has, base) = (*has, local.marked.contains(id));
            let Some(own) = self.index.get(id).map(|m| m.locked) else { continue };
            let held = self.held_by(id).is_some();
            let want = if has == base { own || held }
                else if has { if !own && !held { relock.push((id.clone(), true)); } true }
                else if held { true }
                else { if own { relock.push((id.clone(), false)); } false };
            // Still only in iCloud: marked once it is here (marking it could keep it from coming).
            if want && !has && crate::vfs::is_dataless(&self.path(id)) { continue }
            if want != has && let Err(e) = crate::vfs::set_lock_flag(&self.path(id), want) { self.warnings.push(format!("未能{}文件的系统锁定标记：{e}", if want { "设置" } else { "取消" })); continue }
            if want { local.marked.insert(id.clone()); } else { local.marked.remove(id); }
        }
        // Gone from the library: nothing left to remember.
        local.marked.retain(|id| self.index.contains_key(id));
        // Locked or unlocked outside: written when the library can be (it is remembered either way,
        // so without the write lock, as with another window's, the next `list` does it).
        if !relock.is_empty() && !(can_write && {
            for (id, on) in &relock { if let Some(m) = self.index.get_mut(id) { m.locked = *on; } }
            self.save_index().is_ok()
        }) {
            // Not written: remembered as before, so the next `list` sees the change again.
            for (id, on) in &relock { if let Some(m) = self.index.get_mut(id) { m.locked = !*on; }
                if was.contains(id) { local.marked.insert(id.clone()); } else { local.marked.remove(id); } }
            relock.clear();
        }
        if local.marked != was { self.save_marked(local.marked); }
        relock
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lib(name: &str) -> (crate::vfs::TestDir, Store) {
        let d = crate::vfs::TestDir::new(&format!("fdl-test-lock-{name}"));
        let s = Store::open_at(d.to_path_buf()).unwrap();
        (d, s)
    }
    fn doc(title: &str) -> Document { Document { title: crate::model::RichText::plain(title), ..Default::default() } }
    /// The error is 锁定's, by what.
    #[track_caller]
    fn by<T: std::fmt::Debug>(r: Result<T>) -> LockedBy { r.unwrap_err().downcast::<Locked>().expect("a Locked error").by }
    fn other() -> Device { Device { id: "other-device".into(), ..Default::default() } }

    #[test]
    fn a_locked_page_refuses_every_change_until_unlocked() {
        let (d, mut s) = lib("page");
        let id = s.create_from(&doc("Plan")).unwrap();
        let other = s.create_from(&doc("Other")).unwrap();
        let folder = s.create_folder("Box", None).unwrap();
        s.list();
        s.set_locked(&id, true).unwrap();
        assert_eq!(s.lock_of(&id), Some(LockedBy::Own));
        let path = s.path(&id);
        assert!(crate::vfs::lock_flag(&path), "the file carries the system's mark");
        let before = crate::vfs::read(&path).unwrap();
        assert_eq!(by(s.save(&id, &doc("Changed"))), LockedBy::Own);
        assert_eq!(by(s.save_editor(&id, &doc("Changed"))), LockedBy::Own);
        assert_eq!(by(s.rename(&id, "Renamed")), LockedBy::Own);
        assert_eq!(by(s.delete(&id, None)), LockedBy::Own);
        assert_eq!(by(s.set_parent(&id, Some(&folder))), LockedBy::Own);
        assert_eq!(by(s.move_in_tree(&id, None, Some(&other))), LockedBy::Own);
        assert_eq!(by(s.convert(&id, true)), LockedBy::Own);
        assert_eq!(by(s.rewrite_text(&id, |t| Some(format!("{t} "))).map(|_| ())), LockedBy::Own);
        assert_eq!(by(s.create_child(&id, &doc("Child"))), LockedBy::Own);
        let (gone, _) = s.delete_many(&[(id.clone(), None)]);
        assert!(gone.is_empty() && s.has(&id));
        assert_eq!(crate::vfs::read(&path).unwrap(), before, "nothing reached the file");
        // other programs meet the mark: the system refuses to write over it
        assert!(std::fs::write(&path, b"x").is_err());
        // what is only about how it is shown still changes, and a copy is a page of its own
        s.set_pinned(&id, true).unwrap();
        let copy = s.duplicate(&id, "Copy").unwrap();
        assert!(!s.is_locked(&copy) && !crate::vfs::lock_flag(&s.path(&copy)));
        // unlocked: as before
        s.set_locked(&id, false).unwrap();
        assert!(!crate::vfs::lock_flag(&path));
        s.save(&id, &doc("Changed")).unwrap();
        s.rename(&id, "Renamed").unwrap();
        s.delete(&id, None).unwrap();
        drop(d);
    }

    #[test]
    fn a_locked_folder_holds_what_is_in_it_and_what_comes_later() {
        let (d, mut s) = lib("folder");
        let folder = s.create_folder("Box", None).unwrap();
        let inner = s.create_folder("Inner", Some(&folder)).unwrap();
        let id = s.create_from_in(&doc("In"), Some(&inner)).unwrap();
        let out = s.create_from(&doc("Out")).unwrap();
        s.list();
        s.set_locked(&folder, true).unwrap();
        assert_eq!(s.lock_of(&id), Some(LockedBy::Folder(folder.clone())));
        assert!(crate::vfs::lock_flag(&s.path(&id)));
        assert_eq!(by(s.save(&id, &doc("x"))), LockedBy::Folder(folder.clone()));
        assert_eq!(by(s.create_from_in(&doc("New"), Some(&inner))), LockedBy::Folder(folder.clone()));
        assert_eq!(by(s.create_folder("New", Some(&folder))), LockedBy::Own);
        assert_eq!(by(s.set_parent(&out, Some(&inner))), LockedBy::Folder(folder.clone()));
        assert_eq!(by(s.set_parent(&id, None)), LockedBy::Folder(folder.clone()));
        assert_eq!(by(s.delete(&folder, None)), LockedBy::Own);
        assert_eq!(by(s.rename(&inner, "Renamed")), LockedBy::Folder(folder.clone()));
        // its own lock can't be taken off while the folder's holds
        s.set_locked(&id, true).unwrap();
        assert_eq!(by(s.set_locked(&id, false)), LockedBy::Folder(folder.clone()));
        // a file put in from outside is locked too, and marked once listed
        crate::vfs::write(d.join("Box/Inner/Dropped.md"), "# Dropped\n").unwrap();
        let listed = s.list();
        let dropped = listed.iter().find(|e| e.title == "Dropped").unwrap().id.clone();
        assert!(s.is_locked(&dropped) && crate::vfs::lock_flag(&s.path(&dropped)));
        // a locked page in an unlocked folder keeps that folder from being deleted
        s.set_locked(&folder, false).unwrap();
        assert!(crate::vfs::lock_flag(&s.path(&id)) && !crate::vfs::lock_flag(&s.path(&dropped)));
        assert_eq!(by(s.delete(&folder, None)), LockedBy::Own);
        s.set_locked(&id, false).unwrap();
        s.delete(&folder, None).unwrap();
        drop(d);
    }

    #[test]
    fn the_top_level_folder_locks_as_a_whole() {
        let (d, mut s) = lib("top");
        let id = s.create_from(&doc("Plan")).unwrap();
        s.list();
        s.set_top_locked(true).unwrap();
        assert!(s.top_locked() && crate::vfs::lock_flag(&s.path(&id)));
        assert_eq!(by(s.save(&id, &doc("x"))), LockedBy::Top);
        assert_eq!(by(s.create_from(&doc("New"))), LockedBy::Top);
        assert_eq!(by(s.create_folder("New", None)), LockedBy::Top);
        // read again (another window, the CLI): still locked
        let mut again = Store::open_at(d.to_path_buf()).unwrap();
        again.list();
        assert_eq!(by(again.save(&id, &doc("x"))), LockedBy::Top);
        s.set_top_locked(false).unwrap();
        assert!(!crate::vfs::lock_flag(&s.path(&id)));
        s.save(&id, &doc("x")).unwrap();
        drop(d);
    }

    #[test]
    fn a_lock_from_another_device_marks_the_file_here() {
        let (d, mut s) = lib("sync");
        let id = s.create_from(&doc("Plan")).unwrap();
        s.list();
        // another device locks it: its metadata arrives
        meta::commit(&d, &other(), &Default::default(), vec![(id.clone(), "locked".into(), true.into())], &mut vec![]).unwrap();
        let mut s = Store::open_at(d.to_path_buf()).unwrap();
        let e = s.list().into_iter().find(|e| e.id == id).unwrap();
        assert!(e.meta.locked && crate::vfs::lock_flag(&s.path(&id)), "locked here too, and marked");
        assert_eq!(by(s.save(&id, &doc("x"))), LockedBy::Own);
        // and unlocks it
        meta::commit(&d, &other(), &Default::default(), vec![(id.clone(), "locked".into(), serde_json::Value::Null)], &mut vec![]).unwrap();
        let mut s = Store::open_at(d.to_path_buf()).unwrap();
        let e = s.list().into_iter().find(|e| e.id == id).unwrap();
        assert!(!e.meta.locked && !crate::vfs::lock_flag(&s.path(&id)));
        s.save(&id, &doc("x")).unwrap();
        drop(d);
    }

    #[test]
    fn a_mark_set_or_lifted_outside_locks_or_unlocks_the_page() {
        let (d, mut s) = lib("outside");
        let id = s.create_from(&doc("Plan")).unwrap();
        s.list();
        // the Finder's 已锁定 (`chflags uchg`), Windows' read-only
        crate::vfs::set_lock_flag(&s.path(&id), true).unwrap();
        assert!(s.list().iter().find(|e| e.id == id).unwrap().meta.locked);
        assert_eq!(by(s.save(&id, &doc("x"))), LockedBy::Own);
        // the other devices see the lock: it is in this device's metadata
        let mut fresh = Store::open_at(d.to_path_buf()).unwrap();
        fresh.list();
        assert!(fresh.is_locked(&id));
        // lifted outside: unlocked
        crate::vfs::set_lock_flag(&s.path(&id), false).unwrap();
        assert!(!s.list().iter().find(|e| e.id == id).unwrap().meta.locked);
        s.save(&id, &doc("x")).unwrap();
        // in a locked folder a lifted mark comes back: the folder's lock holds
        let folder = s.create_folder("Box", None).unwrap();
        let inner = s.create_from_in(&doc("In"), Some(&folder)).unwrap();
        s.set_locked(&folder, true).unwrap();
        crate::vfs::set_lock_flag(&s.path(&inner), false).unwrap();
        s.list();
        assert!(crate::vfs::lock_flag(&s.path(&inner)) && s.is_locked(&inner));
        drop(d);
    }

    #[test]
    fn halo_writing_a_marked_file_keeps_the_mark() {
        // a sync bringing another device's text, a link followed: Halo notes's own changes lift the mark and put it back
        let d = crate::vfs::TestDir::new("fdl-test-lock-mark");
        crate::vfs::create_dir_all(&d).unwrap();
        let p = d.join("a.md");
        crate::vfs::write(&p, "one").unwrap();
        crate::vfs::set_lock_flag(&p, true).unwrap();
        super::write_atomic(&p, b"two").unwrap();
        assert_eq!(crate::vfs::read_to_string(&p).unwrap(), "two");
        assert!(crate::vfs::lock_flag(&p));
        crate::vfs::write(&p, "three").unwrap();
        assert!(crate::vfs::lock_flag(&p));
        let q = d.join("b.md");
        crate::vfs::rename(&p, &q).unwrap();
        assert!(crate::vfs::lock_flag(&q));
        crate::vfs::copy(&q, &p).unwrap();
        assert!(!crate::vfs::lock_flag(&p), "a copy is not marked");
        crate::vfs::remove_file(&q).unwrap();
        crate::vfs::set_lock_flag(&p, true).unwrap();
        // the test folder goes, marked file and all
        drop(d);
    }
}
