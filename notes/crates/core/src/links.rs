//! 文件的软链接 as documents: a symbolic link the user put in the library, to a
//! file of a kind the library lists (`DocKind::of_name`), is a document like that
//! file — gathering notes kept elsewhere (each project's CLAUDE.md, say) in one
//! folder. Its contents are read and written in the file it points to, wherever
//! that is; a save replaces that file in its own folder and leaves the link a
//! link. Deleting it, the 回收站, renaming and moving take the link alone and
//! never touch the file. A link to a folder is not followed (a link to a parent
//! would never end, one to a code checkout would bring in all of it), and a
//! link in `.quiet`, `.assets` or the 回收站 that the library did not put there
//! is refused as before. A link whose file is gone is still listed, and opening
//! it says so (`GONE`).

use crate::vfs::PathExt as _;
use std::path::{Path, PathBuf};

/// Opening or saving a link whose file is gone.
pub const GONE: &str = "链接的文件不存在";

/// Whether `p` is itself a symbolic link (not followed).
pub fn is_link(p: &Path) -> bool { p.fs_symlink_metadata().is_ok_and(|m| m.file_type().is_symlink()) }

/// Where link `p` points, as an absolute path: its target as written, taken from
/// the link's folder when relative, `..` worked out on the path alone (so a link
/// whose file is gone has one too). None when `p` is not a link.
pub fn target(p: &Path) -> Option<PathBuf> {
    let t = crate::vfs::read_link(p).ok()?;
    Some(if t.fs_is_absolute() { t } else { crate::paths::lexical(&p.parent()?.join(t)) })
}

/// The file whose contents a document kept at `p` has: `p` itself, or for a
/// link the file at the end of it (links to links followed). An error for a
/// link whose file is gone or is not a file, so a save never puts a file of
/// its own in the link's place.
pub fn contents(p: &Path) -> anyhow::Result<PathBuf> {
    if !is_link(p) { return Ok(p.to_path_buf()) }
    let real = p.fs_canonicalize().map_err(|_| anyhow::anyhow!(GONE))?;
    anyhow::ensure!(real.fs_is_file(), GONE);
    Ok(real)
}

/// Whether the document kept at `p` is a link whose file is gone.
pub fn broken(p: &Path) -> bool { is_link(p) && !p.fs_is_file() }

/// Before link `p`, or folder `p` as a whole, moves (a rename, the 回收站): a link
/// written relative to its folder is made again in its place with its target as
/// an absolute path, so it still finds its file from where it lands. Under a
/// folder, only links pointing out of it: one pointing inside moves with it and
/// stays as it is. Links to folders are not gone into.
pub fn pin(p: &Path) {
    fn pin_one(p: &Path, keep_inside: Option<&Path>) {
        if !crate::vfs::read_link(p).is_ok_and(|t| !t.fs_is_absolute()) { return }
        let Some(t) = target(p) else { return };
        if keep_inside.is_some_and(|d| t.starts_with(d)) { return }
        let Some(name) = p.file_name() else { return };
        let aside = p.with_file_name(format!(".{}.link-{}", name.to_string_lossy(), uuid::Uuid::new_v4()));
        if crate::vfs::symlink(&t, &aside).is_ok() && crate::vfs::rename(&aside, p).is_err() { let _ = crate::vfs::remove_file(&aside); }
    }
    fn walk(dir: &Path, top: &Path) {
        let Ok(rd) = crate::vfs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let Ok(kind) = e.file_type() else { continue };
            if kind.is_symlink() { pin_one(&e.path(), Some(top)) } else if kind.is_dir() { walk(&e.path(), top) }
        }
    }
    if is_link(p) { pin_one(p, None) } else if p.fs_is_dir() { walk(p, p) }
}

/// `p`, a link, made again at `to` (a copy to another disk): pointing where it
/// points, by an absolute path.
pub fn copy(p: &Path, to: &Path) -> std::io::Result<()> {
    let t = target(p).ok_or_else(|| std::io::Error::from(std::io::ErrorKind::InvalidInput))?;
    crate::vfs::symlink(&t, to)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    /// A fresh folder, gone when dropped.
    struct Tmp(PathBuf);
    impl Tmp { fn new() -> Tmp { let p = std::env::temp_dir().join(format!("quiet-links-{}", uuid::Uuid::new_v4())); std::fs::create_dir_all(&p).unwrap(); Tmp(p.canonicalize().unwrap()) } }
    impl Drop for Tmp { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }

    #[test]
    fn a_relative_link_moved_still_finds_its_file() {
        let d = Tmp::new();
        let root = d.0.clone();
        std::fs::create_dir_all(root.join("lib/a")).unwrap();
        std::fs::create_dir_all(root.join("lib/b/c")).unwrap();
        std::fs::write(root.join("note.md"), "hi").unwrap();
        std::os::unix::fs::symlink("../../note.md", root.join("lib/a/n.md")).unwrap();
        assert_eq!(target(&root.join("lib/a/n.md")).unwrap(), root.join("note.md"));
        pin(&root.join("lib/a/n.md"));
        std::fs::rename(root.join("lib/a/n.md"), root.join("lib/b/c/n.md")).unwrap();
        assert!(is_link(&root.join("lib/b/c/n.md")) && !root.join("lib/a/n.md").exists());
        assert_eq!(std::fs::read_to_string(root.join("lib/b/c/n.md")).unwrap(), "hi");
        // a folder about to move: a relative link out of it pinned, one inside left
        std::os::unix::fs::symlink("../../note.md", root.join("lib/a/out.md")).unwrap();
        std::fs::write(root.join("lib/a/real.md"), "in").unwrap();
        std::os::unix::fs::symlink("real.md", root.join("lib/a/in.md")).unwrap();
        pin(&root.join("lib/a"));
        std::fs::rename(root.join("lib/a"), root.join("lib/b/a")).unwrap();
        assert_eq!(std::fs::read_to_string(root.join("lib/b/a/out.md")).unwrap(), "hi");
        assert_eq!(std::fs::read_to_string(root.join("lib/b/a/in.md")).unwrap(), "in");
        assert!(std::fs::read_dir(root.join("lib/b/a")).unwrap().flatten().all(|e| !e.file_name().to_string_lossy().starts_with('.')));
    }

    #[test]
    fn contents_follow_the_link_and_a_gone_file_is_an_error() {
        let d = Tmp::new();
        let root = d.0.clone();
        std::fs::write(root.join("t.md"), "x").unwrap();
        std::os::unix::fs::symlink(root.join("t.md"), root.join("l.md")).unwrap();
        std::os::unix::fs::symlink(root.join("l.md"), root.join("ll.md")).unwrap();
        assert_eq!(contents(&root.join("ll.md")).unwrap(), root.join("t.md"));
        assert_eq!(contents(&root.join("t.md")).unwrap(), root.join("t.md"));
        std::fs::remove_file(root.join("t.md")).unwrap();
        assert!(broken(&root.join("l.md")));
        assert_eq!(contents(&root.join("l.md")).unwrap_err().to_string(), GONE);
    }
}
