//! The picture files of a 图库 put in, taken out and moved, each move kept so the folders' 撤销 can
//! put it back (`file_history::Record::pics`). Nothing is overwritten: a name taken gets a number.
use std::path::{Path, PathBuf};
use fdl_core::file_ids::FileId;

/// Pictures put elsewhere: from where, to where.
pub(crate) type Moves = Vec<(PathBuf, PathBuf)>;

/// `dir`/`name`, numbered when there is one already (`海边 2.jpg`).
fn free(dir: &Path, name: &str) -> PathBuf {
    let (stem, ext) = name.rsplit_once('.').map_or((name, String::new()), |(s, e)| (s, format!(".{e}")));
    let mut at = dir.join(name);
    let mut n = 1;
    while std::fs::symlink_metadata(&at).is_ok() {
        n += 1;
        let numbered = format!("{stem} {n}{ext}");
        // An occupied full-length name still needs room for the undo suffix.
        let units = if cfg!(any(windows, target_os = "macos")) { numbered.encode_utf16().count() } else { numbered.len() };
        at = dir.join(if units > 255 { fdl_core::paths::asset_file_name(stem, &format!(" {n}"), &ext) } else { numbered });
    }
    at
}

// A sync client can claim the chosen name between free() and the move.
// Ask the OS to reject a collision as part of the move itself.
#[cfg(windows)]
fn move_picture(from: &Path, to: &Path) -> std::io::Result<()> {
    use windows::{core::HSTRING, Win32::Storage::FileSystem::{MoveFileExW, MOVE_FILE_FLAGS}};
    if [from, to].iter().any(|p| p.as_os_str().as_encoded_bytes().contains(&0)) {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    // Libraries use ordinary paths. MoveFileExW needs the extended form
    // beyond MAX_PATH on installations without long paths enabled. Resolve
    // only the existing parent: the destination must not exist yet.
    let wide = |p: &Path| -> std::io::Result<HSTRING> {
        use std::os::windows::ffi::OsStrExt;
        if p.as_os_str().encode_wide().count() >= 260
            && let (Some(dir), Some(name)) = (p.parent(), p.file_name()) {
            return Ok(HSTRING::from(std::fs::canonicalize(dir)?.join(name).as_os_str()))
        }
        Ok(HSTRING::from(p.as_os_str()))
    };
    let (from, to) = (wide(from)?, wide(to)?);
    // SAFETY: both strings are NUL-terminated and live throughout the call.
    unsafe { MoveFileExW(&from, &to, MOVE_FILE_FLAGS(0)) }.map_err(Into::into)
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn move_picture(from: &Path, to: &Path) -> std::io::Result<()> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    let from = CString::new(from.as_os_str().as_bytes())?;
    let to = CString::new(to.as_os_str().as_bytes())?;
    // SAFETY: both C strings live throughout the call. Never retry with an overwriting rename.
    let result = unsafe {
        #[cfg(target_os = "macos")]
        { libc::renamex_np(from.as_ptr(), to.as_ptr(), libc::RENAME_EXCL) }
        #[cfg(target_os = "linux")]
        { libc::renameat2(libc::AT_FDCWD, from.as_ptr(), libc::AT_FDCWD, to.as_ptr(), libc::RENAME_NOREPLACE) }
    };
    if result == 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) }
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
fn move_picture(from: &Path, to: &Path) -> std::io::Result<()> { std::fs::rename(from, to) }

fn name_of(p: &Path) -> Option<String> { p.file_name().and_then(|n| n.to_str()).map(str::to_string) }

/// The pictures among `paths`.
pub(crate) fn only_pictures(paths: &[PathBuf]) -> Vec<PathBuf> {
    paths.iter().filter(|p| name_of(p).is_some_and(|n| super::scan::is_picture(&n)) && p.is_file()).cloned().collect()
}

/// Copies `paths` into `dir`: what came in, each from where undoing takes it (`bin`), and how many
/// did not. A copy shows under its name only once whole.
pub(crate) fn copy_in(paths: &[PathBuf], dir: &Path, bin: &Path) -> (Moves, usize) {
    put_in(paths.iter().filter_map(|p| Some((name_of(p)?, p))), dir, bin, |p, part| std::fs::copy(p, part).map(|_| ()))
}

/// Pictures by name and bytes (pasted) written into `dir`, as `copy_in` does.
pub(crate) fn write_in(pics: &[(String, Vec<u8>)], dir: &Path, bin: &Path) -> (Moves, usize) {
    put_in(pics.iter().map(|(n, b)| (n.clone(), b)), dir, bin, |b, part| std::fs::write(part, b))
}

fn put_in<T>(items: impl Iterator<Item = (String, T)>, dir: &Path, bin: &Path, write: impl Fn(T, &Path) -> std::io::Result<()>) -> (Moves, usize) {
    let (mut moves, mut failed) = (vec![], 0);
    for (name, item) in items {
        let part = dir.join(format!(".{}.part", uuid::Uuid::new_v4()));
        let to = free(dir, &name);
        match write(item, &part).and_then(|_| move_picture(&part, &to)) {
            Ok(()) => moves.push((bin.join(&name), to)),
            Err(e) => { eprintln!("无法放入图片 {name}：{e}"); let _ = std::fs::remove_file(&part); failed += 1; }
        }
    }
    (moves, failed)
}

/// Pictures on their way into a 图库: files, or pasted ones by name and bytes.
pub(crate) enum Pics { Files(Vec<std::path::PathBuf>), Pasted(Vec<(String, Vec<u8>)>) }

// A previous destination may have been moved and replaced with a link.
fn ensure_directory(dir: &Path) -> bool {
    match std::fs::symlink_metadata(dir) {
        Ok(m) => m.is_dir(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound =>
            std::fs::create_dir_all(dir).is_ok() && std::fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir()),
        Err(_) => false,
    }
}

/// Moves `paths` into `dir` (made when it isn't there): the moves, and how many did not.
pub(crate) fn move_into(paths: &[PathBuf], dir: &Path) -> (Moves, usize) {
    let (mut moves, mut failed) = (vec![], 0);
    for p in paths {
        // A stale picture list can now name a directory or a link. Moving
        // either would also invalidate gallery_ids for every successful move.
        if !regular_picture(p) { failed += 1; continue }
        let to = name_of(p).map(|n| free(dir, &n));
        match to { Some(to) if ensure_directory(dir) && move_picture(p, &to).is_ok() => moves.push((p.clone(), to)), _ => failed += 1 }
    }
    (moves, failed)
}

/// Undoing 整理成图库 also trashes the directory. Leave it alone if its contents
/// changed, and never roll back a failed move using an unrelated file at its old path.
pub(crate) fn undo_gallery(moves: &Moves, ids: &[FileId], dir: &Path) -> Option<Moves> {
    if !std::fs::symlink_metadata(dir).ok()?.is_dir() { return None; }
    let mut expected = std::collections::HashSet::new();
    for (_, path) in moves {
        let parent = path.parent()?;
        if parent != dir && !same_directory(parent, dir) { return None; }
        if !expected.insert(path.file_name()?.to_owned()) { return None; }
    }
    for item in std::fs::read_dir(dir).ok()? {
        let item = item.ok()?;
        if !item.file_type().ok()?.is_file() { return None; }
        if item.file_name() != ".DS_Store" && !expected.remove(&item.file_name()) { return None; }
    }
    if !expected.is_empty() { return None; }
    shift_gallery(moves.clone(), ids, false)
}

// The original name can now belong to a folder. Never move its contents as a picture.
fn regular_picture(path: &Path) -> bool { std::fs::symlink_metadata(path).is_ok_and(|m| m.is_file()) }

fn identity(path: &Path, directory: bool) -> Option<FileId> {
    let m = fdl_core::vfs::symlink_metadata(path).ok()?;
    if (directory && !m.is_dir()) || (!directory && !m.is_file()) { return None }
    fdl_core::file_ids::of(path, &m)
}

// A Windows directory can have different spellings. Never fold names on a
// case-sensitive volume or follow a link to a different folder.
fn same_directory(a: &Path, b: &Path) -> bool {
    identity(a, true).zip(identity(b, true)).is_some_and(|(x, y)| x.same_file(&y))
}

pub(crate) fn gallery_ids(moves: &Moves) -> Vec<FileId> {
    moves.iter().map(|(_, to)| identity(to, false)).collect::<Option<_>>().unwrap_or_default()
}

// Rename keeps file identity, size and modification time, even if a collision
// changes the name. A replacement at the same path must stay where it is.
pub(crate) fn gallery_ready(moves: &Moves, ids: &[FileId], redo: bool) -> bool {
    moves.len() == ids.len() && moves.iter().zip(ids).all(|((from, to), id)| {
        identity(if redo { from } else { to }, false).as_ref() == Some(id)
    })
}

// Undo moved the pictures out, but the background folder operation failed.
// Check each source again: something else may now occupy its path.
pub(crate) fn rollback_gallery(moves: &Moves, ids: &[FileId]) -> (Moves, usize) {
    let mut failed = 0;
    let out = moves.iter().enumerate().map(|(i, pair)| {
        if let Some(id) = ids.get(i)
            && pair.1.parent().is_some_and(|dir| std::fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir()))
            && let Some(moved) = shift_one(pair, id, true) { return moved }
        failed += 1;
        pair.clone()
    }).collect();
    (out, failed)
}

/// The restored gallery may have been numbered because its old name was taken.
/// Only the name of each picture survives from the old destination.
pub(crate) fn redo_gallery(moves: &Moves, ids: &[FileId], dir: &Path) -> Option<Moves> {
    if !std::fs::symlink_metadata(dir).ok()?.is_dir() { return None; }
    let rebased = moves.iter().map(|(from, old)| Some((from.clone(), dir.join(old.file_name()?)))).collect::<Option<Moves>>()?;
    shift_gallery(rebased, ids, true)
}

// Restore available names first. Otherwise a collision on lake.png could
// take lake 2.png from a later picture. Keep the record in gallery_ids order.
fn shift_gallery(mut moves: Moves, ids: &[FileId], redo: bool) -> Option<Moves> {
    if moves.len() != ids.len() { return None }
    let (mut order, occupied): (Vec<_>, Vec<_>) = (0..moves.len()).partition(|&i| {
        std::fs::symlink_metadata(if redo { &moves[i].1 } else { &moves[i].0 }).is_err()
    });
    order.extend(occupied);
    for (at, &i) in order.iter().enumerate() {
        let Some(moved) = shift_one(&moves[i], &ids[i], redo) else {
            for &j in order[..at].iter().rev() { let _ = shift_one(&moves[j], &ids[j], !redo); }
            return None
        };
        moves[i] = moved;
    }
    Some(moves)
}

fn shift_one((a, b): &(PathBuf, PathBuf), id: &FileId, redo: bool) -> Option<(PathBuf, PathBuf)> {
    let (src, dst) = if redo { (a, b) } else { (b, a) };
    if !std::fs::symlink_metadata(src.parent()?).ok()?.is_dir() || !regular_picture(src) { return None }
    let dir = dst.parent()?;
    let name = name_of(dst)?;
    if !ensure_directory(dir) { return None }
    let to = free(dir, &name);
    // A sync client may have replaced a later picture after the batch
    // check, or an earlier one before rollback. Check the actual source.
    if identity(src, false).as_ref() != Some(id) { return None }
    move_picture(src, &to).ok()?;
    Some(if redo { (src.clone(), to) } else { (to, src.clone()) })
}

// Standalone add/delete: an unsuccessful pair must never become a source
// in the opposite direction (the destination can belong to somebody else).
pub(crate) fn shift_checked(moves: &Moves, ids: &[FileId], redo: bool) -> (Moves, usize) {
    if !gallery_ready(moves, ids, redo) { return (moves.clone(), moves.len()) }
    let mut out = moves.clone();
    for (i, pair) in moves.iter().enumerate() {
        if let Some(moved) = shift_one(pair, &ids[i], redo) { out[i] = moved; continue }
        let mut failed = 1;
        for j in (0..i).rev() {
            if let Some(back) = shift_one(&out[j], &ids[j], !redo) {
                out[j] = back;
            } else { failed += 1; }
        }
        return (out, failed)
    }
    (out, 0)
}

/// `moves` undone, or done again: the moves as they now stand (a name taken meanwhile gets a number)
/// and how many could not be.
#[cfg(test)]
pub(crate) fn shift(moves: &Moves, redo: bool) -> (Moves, usize) {
    let (mut out, mut failed) = (vec![], 0);
    for pair in moves {
        match identity(if redo { &pair.0 } else { &pair.1 }, false).and_then(|id| shift_one(pair, &id, redo)) {
            Some(moved) => out.push(moved),
            None => { failed += 1; out.push(pair.clone()); }
        }
    }
    (out, failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir() -> PathBuf { let d = std::env::temp_dir().join(format!("quiet-pics-{}", uuid::Uuid::new_v4())); std::fs::create_dir_all(d.join("in")).unwrap(); d }

    #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
    #[test]
    fn gallery_move_never_replaces_a_late_collision() {
        let root = fdl_core::vfs::TestDir::new("gallery-late");
        let source = root.join("source.png");
        std::fs::write(&source, b"original").unwrap();
        let dest = free(&root, "照片 1.png");
        std::fs::write(&dest, b"new").unwrap();
        assert!(move_picture(&source, &dest).is_err());
        assert_eq!(std::fs::read(&dest).unwrap(), b"new");
        assert_eq!(std::fs::read(&source).unwrap(), b"original");
    }

    #[test]
    fn gallery_creation_keeps_replaced_sources_and_valid_moves_undoable() {
        let root = fdl_core::vfs::TestDir::new("gallery-stale-list");
        let gallery = root.join("Pictures");
        let real = root.join("lake.png");
        let replaced = root.join("sun.png");
        std::fs::write(&real, b"lake").unwrap();
        std::fs::create_dir(&replaced).unwrap();
        std::fs::write(replaced.join("keep.md"), b"stay").unwrap();
        let paths = [real.clone(), replaced.clone(), root.join("missing.png")];
        #[cfg(unix)]
        std::os::unix::fs::symlink(&real, &paths[2]).unwrap();
        let (moves, failed) = move_into(&paths, &gallery);
        assert_eq!((moves.len(), failed), (1, 2));
        assert_eq!(std::fs::read(replaced.join("keep.md")).unwrap(), b"stay");
        #[cfg(unix)]
        assert!(paths[2].is_symlink());
        let ids = gallery_ids(&moves);
        assert!(gallery_ready(&moves, &ids, false));
        let undone = undo_gallery(&moves, &ids, &gallery).unwrap();
        assert_eq!(std::fs::read(&real).unwrap(), b"lake");
        assert!(gallery_ready(&undone, &ids, true));
        let again = redo_gallery(&undone, &ids, &gallery).unwrap();
        assert!(gallery_ready(&again, &ids, false));
        assert_eq!(std::fs::read(replaced.join("keep.md")).unwrap(), b"stay");
    }

    #[cfg(windows)]
    #[test]
    fn gallery_plain_long_windows_paths_survive_collision_and_second_undo() {
        let temp = fdl_core::vfs::TestDir::new("gallery-long-plain");
        let mut root = fdl_core::vfs::plain(temp.canonicalize().unwrap());
        for _ in 0..5 { root.push("photo".repeat(11)); }
        std::fs::create_dir_all(&root).unwrap();
        let gallery = root.join("Pictures");
        let original = root.join("湖泊.png");
        std::fs::write(&original, b"photo").unwrap();
        let (moves, failed) = move_into(std::slice::from_ref(&original), &gallery);
        assert_eq!(failed, 0);
        let ids = gallery_ids(&moves);
        std::fs::write(&original, b"new").unwrap();
        let undone = undo_gallery(&moves, &ids, &gallery).unwrap();
        assert_eq!(undone[0].0, root.join("湖泊 2.png"));
        assert!(gallery_ready(&undone, &ids, true));
        let redone = redo_gallery(&undone, &ids, &gallery).unwrap();
        assert!(gallery_ready(&redone, &ids, false));
        undo_gallery(&redone, &ids, &gallery).unwrap();
        assert_eq!(std::fs::read(original).unwrap(), b"new");
        assert_eq!(std::fs::read(root.join("湖泊 2.png")).unwrap(), b"photo");
    }

    #[test]
    fn gallery_undo_numbers_full_length_names_without_replacing_collisions() {
        let temp = fdl_core::vfs::TestDir::new("gallery-long");
        let root = temp.canonicalize().unwrap();
        let gallery = root.join("Pictures");
        let original = root.join(format!("{}.png", "a".repeat(251)));
        let second = root.join(format!("{} 2.png", "a".repeat(249)));
        let third = root.join(format!("{} 3.png", "a".repeat(249)));
        std::fs::write(&original, b"photo").unwrap();
        let (moves, failed) = move_into(std::slice::from_ref(&original), &gallery);
        assert_eq!(failed, 0);
        let ids = gallery_ids(&moves);
        std::fs::write(&original, b"new").unwrap();
        std::fs::write(&second, b"other").unwrap();
        let undone = undo_gallery(&moves, &ids, &gallery).unwrap();
        assert_eq!(undone[0].0, third);
        assert!(gallery_ready(&undone, &ids, true));
        let redone = redo_gallery(&undone, &ids, &gallery).unwrap();
        assert!(gallery_ready(&redone, &ids, false));
        assert_eq!(std::fs::read(&moves[0].1).unwrap(), b"photo");
        assert_eq!(std::fs::read(original).unwrap(), b"new");
        assert_eq!(std::fs::read(second).unwrap(), b"other");
    }

    #[cfg(unix)]
    #[test]
    fn gallery_redo_refuses_redirected_source_and_can_retry() {
        let root = fdl_core::vfs::TestDir::new("gallery-redirect-source");
        let gallery = root.join("Pictures");
        let loose = root.join("loose");
        let moved = root.join("moved");
        std::fs::create_dir(&loose).unwrap();
        let lake = loose.join("lake.png");
        std::fs::write(&lake, b"original").unwrap();
        let (moves, failed) = move_into(std::slice::from_ref(&lake), &gallery);
        assert_eq!(failed, 0);
        let ids = gallery_ids(&moves);
        let undone = undo_gallery(&moves, &ids, &gallery).unwrap();
        std::fs::rename(&loose, &moved).unwrap();
        std::os::unix::fs::symlink(&moved, &loose).unwrap();
        assert!(redo_gallery(&undone, &ids, &gallery).is_none());
        assert_eq!(shift_checked(&undone, &ids, true).1, 1);
        assert_eq!(std::fs::read(moved.join("lake.png")).unwrap(), b"original");
        assert!(!gallery.join("lake.png").exists());
        std::fs::remove_file(&loose).unwrap();
        std::fs::rename(&moved, &loose).unwrap();
        assert!(redo_gallery(&undone, &ids, &gallery).is_some());
        assert_eq!(std::fs::read(gallery.join("lake.png")).unwrap(), b"original");
    }

    #[test]
    fn gallery_picture_retry_after_partial_undo_keeps_both_collisions() {
        let root = fdl_core::vfs::TestDir::new("gallery-retry");
        let gallery = root.join("Pictures");
        let a = root.join("a.png");
        let b = root.join("more/b.png");
        std::fs::create_dir(root.join("more")).unwrap();
        std::fs::write(&a, b"first").unwrap();
        std::fs::write(&b, b"second").unwrap();
        let (moves, failed) = move_into(&[a.clone(), b.clone()], &gallery);
        assert_eq!(failed, 0);
        let ids = gallery_ids(&moves);
        std::fs::write(&a, b"taken").unwrap();
        std::fs::remove_dir(root.join("more")).unwrap();
        std::fs::write(root.join("more"), b"blocked").unwrap();
        let (retry, failed) = shift_checked(&moves, &ids, false);
        assert_eq!(failed, 1);
        assert!(gallery_ready(&retry, &ids, false));
        assert_eq!(std::fs::read(root.join("more")).unwrap(), b"blocked");
        assert_eq!(std::fs::read(gallery.join("a.png")).unwrap(), b"first");
        assert_eq!(std::fs::read(gallery.join("b.png")).unwrap(), b"second");
        std::fs::remove_file(root.join("more")).unwrap();
        let (undone, failed) = shift_checked(&retry, &ids, false);
        assert_eq!(failed, 0);
        std::fs::write(gallery.join("a.png"), b"also taken").unwrap();
        let (redone, failed) = shift_checked(&undone, &ids, true);
        assert_eq!(failed, 0);
        assert_eq!(std::fs::read(gallery.join("a 2.png")).unwrap(), b"first");
        let (again, failed) = shift_checked(&redone, &ids, false);
        assert_eq!(failed, 0);
        assert!(gallery_ready(&again, &ids, true));
        assert_eq!(std::fs::read(&a).unwrap(), b"taken");
        assert_eq!(std::fs::read(root.join("a 2.png")).unwrap(), b"first");
        assert_eq!(std::fs::read(gallery.join("a.png")).unwrap(), b"also taken");
        assert_eq!(std::fs::read(&b).unwrap(), b"second");
    }

    #[test]
    fn gallery_picture_second_undo_rejects_a_replacement() {
        let root = fdl_core::vfs::TestDir::new("gallery-replaced");
        let (moves, _) = write_in(&[("a.png".into(), b"original".to_vec())], &root, &root.join("bin"));
        let ids = gallery_ids(&moves);
        let (undone, failed) = shift_checked(&moves, &ids, false);
        assert_eq!(failed, 0);
        let (redone, failed) = shift_checked(&undone, &ids, true);
        assert_eq!(failed, 0);
        std::fs::rename(root.join("a.png"), root.join("original.png")).unwrap();
        std::fs::write(root.join("a.png"), b"external").unwrap();
        assert_eq!(shift_checked(&redone, &ids, false).1, 1);
        assert_eq!(std::fs::read(root.join("a.png")).unwrap(), b"external");
        assert_eq!(std::fs::read(root.join("original.png")).unwrap(), b"original");
        assert!(!root.join("bin/a.png").exists());
    }

    #[cfg(unix)]
    #[test]
    fn gallery_undo_refuses_redirected_destination_and_can_retry() {
        let root = fdl_core::vfs::TestDir::new("gallery-redirect-destination");
        let loose = root.join("loose");
        let outside = root.join("moved");
        let gallery = loose.join("Pictures");
        std::fs::create_dir(&loose).unwrap();
        let lake = loose.join("lake.png");
        std::fs::write(&lake, b"original").unwrap();
        let (moves, failed) = move_into(std::slice::from_ref(&lake), &gallery);
        assert_eq!(failed, 0);
        let ids = gallery_ids(&moves);
        std::fs::rename(&loose, &outside).unwrap();
        std::os::unix::fs::symlink(&outside, &loose).unwrap();
        std::fs::write(outside.join("lake.png"), b"taken").unwrap();
        assert!(gallery_ready(&moves, &ids, false));
        assert!(undo_gallery(&moves, &ids, &gallery).is_none());
        assert_eq!(shift_checked(&moves, &ids, false).1, 1);
        assert_eq!(std::fs::read(outside.join("lake.png")).unwrap(), b"taken");
        assert!(!outside.join("lake 2.png").exists());
        assert_eq!(std::fs::read(gallery.join("lake.png")).unwrap(), b"original");
        std::fs::remove_file(&loose).unwrap();
        std::fs::rename(&outside, &loose).unwrap();
        assert!(undo_gallery(&moves, &ids, &gallery).is_some());
        assert_eq!(std::fs::read(lake).unwrap(), b"taken");
        assert_eq!(std::fs::read(loose.join("lake 2.png")).unwrap(), b"original");
    }

    #[cfg(unix)]
    #[test]
    fn gallery_history_refuses_a_redirected_folder() {
        let root = fdl_core::vfs::TestDir::new("gallery-redirect");
        let real = root.join("outside");
        let gallery = root.join("Pictures");
        std::fs::create_dir(&real).unwrap();
        std::os::unix::fs::symlink(&real, &gallery).unwrap();
        let moves = vec![(root.join("lake.png"), gallery.join("lake.png"))];
        std::fs::write(real.join("lake.png"), b"outside").unwrap();
        let ids = gallery_ids(&moves);
        assert!(undo_gallery(&moves, &ids, &gallery).is_none());
        std::fs::write(root.join("lake.png"), b"original").unwrap();
        assert!(redo_gallery(&moves, &ids, &gallery).is_none());
        assert_eq!(std::fs::read(real.join("lake.png")).unwrap(), b"outside");
        assert_eq!(std::fs::read(root.join("lake.png")).unwrap(), b"original");
    }

    #[test]
    fn gallery_history_rejects_replaced_and_edited_pictures_at_the_same_path() {
        let root = fdl_core::vfs::TestDir::new("gallery-replaced");
        let gallery = root.join("Pictures");
        let lake = root.join("lake.png");
        std::fs::write(&lake, b"lake").unwrap();
        let (moves, failed) = move_into(std::slice::from_ref(&lake), &gallery);
        assert_eq!(failed, 0);
        let ids = gallery_ids(&moves);
        assert!(gallery_ready(&moves, &ids, false));
        let path = gallery.join("lake.png");
        let old = root.join("old.png");
        std::fs::rename(&path, &old).unwrap();
        std::fs::write(&path, b"fake").unwrap();
        // Even identical size and modification time do not make this the original.
        let time = std::fs::metadata(&old).unwrap().modified().unwrap();
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(time).unwrap();
        assert!(!gallery_ready(&moves, &ids, false));
        std::fs::rename(&path, root.join("other.png")).unwrap();
        std::fs::rename(&old, &path).unwrap();
        assert!(gallery_ready(&moves, &ids, false));
        std::fs::write(&path, b"externally edited").unwrap();
        assert!(!gallery_ready(&moves, &ids, false));
    }

    #[test]
    fn gallery_failed_undo_skips_replacement_but_restores_numbered_original() {
        let root = fdl_core::vfs::TestDir::new("gallery-rollback");
        let gallery = root.join("Pictures");
        let lake = root.join("lake.png");
        let sun = root.join("sun.png");
        std::fs::write(&lake, b"lake").unwrap();
        std::fs::write(&sun, b"sun").unwrap();
        let (moves, failed) = move_into(&[lake.clone(), sun.clone()], &gallery);
        assert_eq!(failed, 0);
        let ids = gallery_ids(&moves);
        std::fs::write(&lake, b"taken").unwrap();
        let undone = undo_gallery(&moves, &ids, &gallery).unwrap();
        assert!(gallery_ready(&undone, &ids, true));
        std::fs::rename(&sun, root.join("original.png")).unwrap();
        std::fs::write(&sun, b"new").unwrap();
        assert!(!gallery_ready(&undone, &ids, true));
        assert_eq!(rollback_gallery(&undone, &ids).1, 1);
        assert_eq!(std::fs::read(&lake).unwrap(), b"taken");
        assert_eq!(std::fs::read(gallery.join("lake.png")).unwrap(), b"lake");
        assert_eq!(std::fs::read(&sun).unwrap(), b"new");
        assert!(!gallery.join("sun.png").exists());
        assert_eq!(std::fs::read(root.join("original.png")).unwrap(), b"sun");
    }

    #[test]
    fn gallery_undo_reserves_numbered_siblings_and_keeps_identity_order() {
        let root = fdl_core::vfs::TestDir::new("gallery-reserve");
        let parent = root.join("Trip");
        std::fs::create_dir(&parent).unwrap();
        let gallery = parent.join("Pictures");
        let lake = parent.join("lake.png");
        let second = parent.join("lake 2.png");
        let third = parent.join("lake 3.png");
        std::fs::write(&lake, b"first").unwrap();
        std::fs::write(&second, b"second").unwrap();
        let (moves, failed) = move_into(&[lake.clone(), second.clone()], &gallery);
        assert_eq!(failed, 0);
        let ids = gallery_ids(&moves);
        let occupied = if gallery.join("LAKE 2.PNG").exists() {
            parent.join("LAKE.PNG")
        } else { lake.clone() };
        std::fs::write(&occupied, b"new").unwrap();
        let undone = undo_gallery(&moves, &ids, &gallery).unwrap();
        assert!(gallery_ready(&undone, &ids, true));
        assert_eq!(undone[0].0, third);
        assert_eq!(undone[1].0, second);
        assert_eq!(std::fs::read(&second).unwrap(), b"second");
        assert_eq!(std::fs::read(&third).unwrap(), b"first");
        assert_eq!(std::fs::read(&occupied).unwrap(), b"new");
        let redone = redo_gallery(&undone, &ids, &gallery).unwrap();
        assert!(gallery_ready(&redone, &ids, false));
        assert_eq!(redone, undone);
        assert_eq!(std::fs::read(occupied).unwrap(), b"new");
        let again = undo_gallery(&redone, &ids, &gallery).unwrap();
        std::fs::write(gallery.join("lake.png"), b"other").unwrap();
        let collided = redo_gallery(&again, &ids, &gallery).unwrap();
        assert!(gallery_ready(&collided, &ids, false));
        assert_eq!(std::fs::read(gallery.join("lake.png")).unwrap(), b"other");
        assert_eq!(std::fs::read(gallery.join("lake 2.png")).unwrap(), b"second");
        assert_eq!(std::fs::read(gallery.join("lake 3.png")).unwrap(), b"first");
    }

    #[test]
    fn gallery_undo_accepts_case_alias_only_for_the_same_directory() {
        let root = fdl_core::vfs::TestDir::new("gallery-case");
        let gallery = root.join("Pictures");
        let alias = root.join("pictures");
        let lake = root.join("Lake.png");
        std::fs::write(&lake, b"lake").unwrap();
        let (moves, failed) = move_into(std::slice::from_ref(&lake), &gallery);
        assert_eq!(failed, 0);
        let ids = gallery_ids(&moves);
        if !alias.exists() {
            std::fs::create_dir(&alias).unwrap();
            std::fs::write(alias.join("Lake.png"), b"other").unwrap();
            assert!(undo_gallery(&moves, &ids, &alias).is_none());
            assert_eq!(std::fs::read(alias.join("Lake.png")).unwrap(), b"other");
            assert!(!lake.exists());
            undo_gallery(&moves, &ids, &gallery).unwrap();
        } else {
            undo_gallery(&moves, &ids, &alias).unwrap();
        }
        assert_eq!(std::fs::read(&lake).unwrap(), b"lake");
    }

    #[test]
    fn gallery_undo_rechecks_late_replacement_and_rolls_back_first_move() {
        let root = fdl_core::vfs::TestDir::new("gallery-late-undo");
        let gallery = root.join("Pictures");
        let first = root.join("a.png");
        let second = root.join("b.png");
        std::fs::write(&first, b"one").unwrap();
        std::fs::write(&second, b"two").unwrap();
        let (moves, failed) = move_into(&[first.clone(), second.clone()], &gallery);
        assert_eq!(failed, 0);
        let ids = gallery_ids(&moves);
        assert!(gallery_ready(&moves, &ids, false));
        let saved = root.join("saved.png");
        let target = gallery.join("b.png");
        std::fs::rename(&target, &saved).unwrap();
        std::fs::write(&target, b"new").unwrap();
        assert!(undo_gallery(&moves, &ids, &gallery).is_none());
        assert!(!first.exists() && !second.exists());
        assert_eq!(std::fs::read(gallery.join("a.png")).unwrap(), b"one");
        assert_eq!(std::fs::read(&target).unwrap(), b"new");
        std::fs::rename(&target, root.join("new.png")).unwrap();
        std::fs::rename(saved, target).unwrap();
        undo_gallery(&moves, &ids, &gallery).unwrap();
        assert_eq!(std::fs::read(first).unwrap(), b"one");
        assert_eq!(std::fs::read(second).unwrap(), b"two");
    }

    #[test]
    fn gallery_redo_rechecks_late_edit_after_collision_and_keeps_unrelated_files() {
        let root = fdl_core::vfs::TestDir::new("gallery-late-redo");
        let gallery = root.join("Pictures");
        let first = root.join("a.png");
        let second = root.join("b.png");
        std::fs::write(&first, b"one").unwrap();
        std::fs::write(&second, b"two").unwrap();
        let (moves, failed) = move_into(&[first.clone(), second.clone()], &gallery);
        assert_eq!(failed, 0);
        let ids = gallery_ids(&moves);
        std::fs::write(&second, b"unrelated").unwrap();
        let undone = undo_gallery(&moves, &ids, &gallery).unwrap();
        assert!(gallery_ready(&undone, &ids, true));
        let numbered = root.join("b 2.png");
        assert_eq!(undone[1].0, numbered);
        std::fs::write(&numbered, b"external edit").unwrap();
        assert!(redo_gallery(&undone, &ids, &gallery).is_none());
        assert_eq!(std::fs::read(first).unwrap(), b"one");
        assert_eq!(std::fs::read(second).unwrap(), b"unrelated");
        assert_eq!(std::fs::read(numbered).unwrap(), b"external edit");
        assert!(std::fs::read_dir(gallery).unwrap().next().is_none());
    }

    #[test]
    fn gallery_redo_failure_reverses_only_completed_moves() {
        let d = fdl_core::vfs::TestDir::new("gallery-redo-failure");
        let gallery = d.join("Pictures (2)");
        std::fs::create_dir(&gallery).unwrap();
        let lake = d.join("lake.png");
        std::fs::write(&lake, b"original").unwrap();
        let moves = vec![(lake.clone(), d.join("Pictures/lake.png")), (d.join("missing.png"), d.join("Pictures/missing.png"))];
        let missing = d.join("missing.png");
        std::fs::write(&missing, b"second").unwrap();
        let ids = vec![identity(&lake, false).unwrap(), identity(&missing, false).unwrap()];
        std::fs::remove_file(missing).unwrap();
        assert!(redo_gallery(&moves, &ids, &gallery).is_none());
        assert_eq!(std::fs::read(&lake).unwrap(), b"original");
        assert!(!d.join("Pictures").exists());
        assert!(std::fs::read_dir(gallery).unwrap().next().is_none());
    }

    #[test]
    fn gallery_redo_checks_all_sources_before_moving_the_first_picture() {
        let d = dir();
        let gallery = d.join("in");
        let lake = d.join("lake.png");
        let sun = d.join("sun.png");
        std::fs::write(&lake, b"first").unwrap();
        std::fs::write(&sun, b"second").unwrap();
        let (moves, failed) = move_into(&[lake.clone(), sun.clone()], &gallery);
        assert_eq!(failed, 0);
        let ids = gallery_ids(&moves);
        let undone = undo_gallery(&moves, &ids, &gallery).unwrap();
        std::fs::remove_dir(&gallery).unwrap();
        let outside = d.join("elsewhere.png");
        std::fs::rename(&sun, &outside).unwrap();
        assert!(!gallery_ready(&undone, &ids, true));
        std::fs::create_dir(&sun).unwrap();
        std::fs::write(sun.join("notes.md"), b"other").unwrap();
        assert!(!gallery_ready(&undone, &ids, true));
        assert!(shift_one(&undone[1], &ids[1], true).is_none());
        assert_eq!(std::fs::read(sun.join("notes.md")).unwrap(), b"other");
        assert!(!gallery.exists());
        assert_eq!(std::fs::read(&lake).unwrap(), b"first");
        std::fs::remove_dir_all(&sun).unwrap();
        std::fs::rename(&outside, &sun).unwrap();
        assert!(gallery_ready(&undone, &ids, true));
        assert_eq!(shift(&undone, true).1, 0);
        assert_eq!(std::fs::read(gallery.join("sun.png")).unwrap(), b"second");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn gallery_undo_leaves_new_files_and_renamed_pictures_alone() {
        let d = dir();
        let gallery = d.join("in");
        let lake = d.join("lake.png");
        let sun = d.join("sun.png");
        std::fs::write(&lake, b"original").unwrap();
        std::fs::write(&sun, b"second").unwrap();
        let (moves, failed) = move_into(&[lake.clone(), sun.clone()], &gallery);
        assert_eq!(failed, 0);
        std::fs::write(&lake, b"new").unwrap();
        let ids = gallery_ids(&moves);
        std::fs::write(gallery.join("extra.png"), b"extra").unwrap();
        assert!(undo_gallery(&moves, &ids, &gallery).is_none());
        std::fs::remove_file(gallery.join("extra.png")).unwrap();
        std::fs::create_dir(gallery.join(".DS_Store")).unwrap();
        assert!(undo_gallery(&moves, &ids, &gallery).is_none());
        std::fs::remove_dir(gallery.join(".DS_Store")).unwrap();
        std::fs::rename(gallery.join("lake.png"), gallery.join("renamed.png")).unwrap();
        assert!(undo_gallery(&moves, &ids, &gallery).is_none());
        assert_eq!(std::fs::read(&lake).unwrap(), b"new");
        assert_eq!(std::fs::read(gallery.join("sun.png")).unwrap(), b"second");
        std::fs::rename(gallery.join("renamed.png"), gallery.join("lake.png")).unwrap();
        // A file where the second destination directory should be. Only the
        // first move succeeded, and it must be reversed using its numbered name.
        let mut blocked = moves.clone();
        blocked[1].0 = lake.join("sun.png");
        assert!(undo_gallery(&blocked, &ids, &gallery).is_none());
        assert_eq!(std::fs::read(gallery.join("lake.png")).unwrap(), b"original");
        assert_eq!(std::fs::read(gallery.join("sun.png")).unwrap(), b"second");
        let undone = undo_gallery(&moves, &ids, &gallery).unwrap();
        assert_eq!(std::fs::read(&lake).unwrap(), b"new");
        assert_eq!(std::fs::read(d.join("lake 2.png")).unwrap(), b"original");
        assert_eq!(shift(&undone, true).1, 0);
        assert_eq!(std::fs::read(gallery.join("lake.png")).unwrap(), b"original");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn pictures_put_in_go_out_and_come_back_and_nothing_is_overwritten() {
        let d = dir();
        std::fs::write(d.join("a.png"), b"new").unwrap();
        std::fs::write(d.join("in/a.png"), b"old").unwrap();
        let (moves, failed) = copy_in(&[d.join("a.png"), d.join("gone.png")], &d.join("in"), &d.join("bin"));
        assert_eq!((moves.len(), failed), (1, 1));
        assert_eq!(std::fs::read(d.join("in/a 2.png")).unwrap(), b"new");
        assert_eq!(std::fs::read(d.join("in/a.png")).unwrap(), b"old");
        assert!(d.join("a.png").exists(), "copied, not moved");
        assert_eq!(std::fs::read_dir(d.join("in")).unwrap().count(), 2, "no half copy left");
        let (moves, _) = shift(&moves, false);
        assert!(!d.join("in/a 2.png").exists() && d.join("bin/a.png").exists());
        let (_, failed) = shift(&moves, true);
        assert!(failed == 0 && d.join("in/a 2.png").exists());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_name_taken_meanwhile_gets_a_number_on_the_way_back() {
        let d = dir();
        std::fs::write(d.join("a.png"), b"1").unwrap();
        let (moves, _) = move_into(&[d.join("a.png")], &d.join("图片"));
        std::fs::write(d.join("a.png"), b"2").unwrap();
        let (moves, failed) = shift(&moves, false);
        assert_eq!((failed, &moves[0].0), (0, &d.join("a 2.png")));
        assert_eq!(std::fs::read(d.join("a.png")).unwrap(), b"2");
        std::fs::remove_dir_all(d).unwrap();
    }
}
