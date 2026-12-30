//! The notes of the Halo before halo-note (`halo.db`, a table in Halo's own data folder), copied once
//! into the library as Markdown files in a folder `Halo`, each in the folder it was in there. The old
//! store is only read: Halo may be running, and it keeps its notes whatever happens here.

use anyhow::{Context, Result};
use rusqlite::{Connection, OpenFlags};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

/// The folder in the library the notes go into.
const FOLDER: &str = "Halo";
/// Written in the settings folder once they are copied: never again after that, even if they are deleted.
const DONE: &str = "halo-notes-copied";

struct Note { folder: String, body: String, updated: u64 }

/// Halo's store: `%HALO_HOME%`, else `%APPDATA%\Halo`.
pub fn store() -> Option<PathBuf> {
    let dir = std::env::var_os("HALO_HOME").map(PathBuf::from).or_else(|| std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("Halo")))?;
    Some(dir.join("halo.db")).filter(|p| p.is_file())
}

/// Copies the notes of `db` into `library` unless `settings` says it was done; how many were copied.
/// After a failure nothing is noted down and the next launch goes on: a note already there is not written twice.
pub fn copy_once(db: &Path, library: &Path, settings: &Path) -> Result<usize> {
    let done = settings.join(DONE);
    if done.exists() { return Ok(0) }
    let mut copied = 0;
    for n in read(db).context("reading Halo's notes")? {
        if n.body.trim().is_empty() { continue }
        let folder = n.folder.trim();
        let dir = library.join(FOLDER);
        let dir = if folder.is_empty() { dir } else { dir.join(crate::library_paths::file_name_for(folder)) };
        std::fs::create_dir_all(&dir)?;
        if write(&dir, &n)? { copied += 1 }
    }
    std::fs::create_dir_all(settings)?;
    std::fs::write(&done, "")?;
    Ok(copied)
}

fn read(db: &Path) -> Result<Vec<Note>> {
    let c = Connection::open_with_flags(db, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
    c.busy_timeout(Duration::from_secs(2))?;
    // A Halo that never had notes has the file (its clipboard history) without the table.
    if c.query_row("SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = 'notes'", [], |r| r.get::<_, i64>(0))? == 0 { return Ok(vec![]) }
    let mut s = c.prepare("SELECT folder, body, updated FROM notes ORDER BY id")?;
    let rows = s.query_map([], |r| Ok(Note { folder: r.get(0)?, body: r.get(1)?, updated: r.get::<_, i64>(2)?.max(0) as u64 }))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Its first line with words in it, as Halo named it.
fn title(body: &str) -> String {
    let t: String = body.lines().map(|l| l.trim().trim_start_matches('#').trim()).find(|l| !l.is_empty()).unwrap_or("").chars().take(80).collect();
    if t.is_empty() { FOLDER.into() } else { t }
}

/// Writes `n` under its title, numbered when another file has the name; false when it is there already.
fn write(dir: &Path, n: &Note) -> Result<bool> {
    let base = crate::library_paths::file_name_for(&title(&n.body));
    for i in 1.. {
        let path = dir.join(if i == 1 { format!("{base}.md") } else { format!("{base} ({i}).md") });
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut f) => {
                if let Err(e) = f.write_all(n.body.as_bytes()).and_then(|()| f.sync_all()) { drop(f); let _ = std::fs::remove_file(&path); return Err(e.into()) }
                // when it was last written, so the notes keep their order
                let _ = f.set_modified(UNIX_EPOCH + Duration::from_secs(n.updated));
                return Ok(true);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => if std::fs::read(&path).is_ok_and(|b| b == n.body.as_bytes()) { return Ok(false) },
            Err(e) => return Err(e.into()),
        }
    }
    unreachable!()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn halo(dir: &Path, notes: &[(&str, &str, i64)]) -> Connection {
        std::fs::create_dir_all(dir).unwrap();
        let c = Connection::open(dir.join("halo.db")).unwrap();
        c.execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE notes (id INTEGER PRIMARY KEY, folder TEXT NOT NULL DEFAULT '', body TEXT NOT NULL DEFAULT '', pinned INTEGER NOT NULL DEFAULT 0, updated INTEGER NOT NULL);").unwrap();
        for (f, b, u) in notes { c.execute("INSERT INTO notes (folder, body, updated) VALUES (?1, ?2, ?3)", rusqlite::params![f, b, u]).unwrap(); }
        c
    }

    fn files(dir: &Path) -> Vec<String> {
        fn walk(root: &Path, d: &Path, out: &mut Vec<String>) {
            for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
                if e.path().is_dir() { walk(root, &e.path(), out) } else { out.push(e.path().strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/")) }
            }
        }
        let mut out = vec![];
        walk(dir, dir, &mut out);
        out.sort();
        out
    }

    #[test]
    fn halos_notes_are_copied_once_and_left_where_they_were() {
        let t = crate::vfs::TestDir::new("halo-notes");
        let (home, lib, settings) = (t.join("Halo"), t.join("Library"), t.join("settings"));
        // Halo is open meanwhile, its latest notes still in the write-ahead log.
        let c = halo(&home, &[("", "# Groceries\n\n**Bread**", 1_700_000_000), ("Work", "# Plan: a/b", 5), ("", "# Groceries\nmilk", 6), ("", " \n", 7), ("", "# ", 8)]);
        std::fs::create_dir_all(lib.join("Halo")).unwrap();
        std::fs::write(lib.join("Halo/Mine.md"), "mine").unwrap();
        let db = home.join("halo.db");
        assert_eq!(copy_once(&db, &lib, &settings).unwrap(), 4);
        let all = files(&lib);
        assert_eq!(all.len(), 5, "{all:?}");
        for f in ["Halo/Groceries.md", "Halo/Groceries (2).md", "Halo/Halo.md", "Halo/Mine.md"] { assert!(all.iter().any(|a| a == f), "{f} in {all:?}"); }
        assert!(all.iter().any(|a| a.starts_with("Halo/Work/Plan") && a.ends_with(".md")), "{all:?}");
        assert_eq!(std::fs::read_to_string(lib.join("Halo/Groceries.md")).unwrap(), "# Groceries\n\n**Bread**");
        assert_eq!(std::fs::metadata(lib.join("Halo/Groceries.md")).unwrap().modified().unwrap(), UNIX_EPOCH + Duration::from_secs(1_700_000_000));
        assert_eq!(c.query_row("SELECT count(*) FROM notes", [], |r| r.get::<_, i64>(0)).unwrap(), 5, "Halo keeps its own");
        // Once: a deleted copy stays deleted.
        std::fs::remove_file(lib.join("Halo/Halo.md")).unwrap();
        assert_eq!(copy_once(&db, &lib, &settings).unwrap(), 0);
        assert!(!lib.join("Halo/Halo.md").exists());
        // Interrupted before it was noted down: what is there isn't doubled.
        std::fs::remove_file(settings.join(DONE)).unwrap();
        assert_eq!(copy_once(&db, &lib, &settings).unwrap(), 1);
        assert_eq!(files(&lib), all);
    }

    #[test]
    fn a_halo_without_notes_or_an_unreadable_store_leaves_the_library_alone() {
        let t = crate::vfs::TestDir::new("halo-notes-none");
        let (lib, settings) = (t.join("Library"), t.join("settings"));
        std::fs::create_dir_all(&t).unwrap();
        std::fs::write(t.join("bad.db"), "not a database, only some text that is long enough").unwrap();
        assert!(copy_once(&t.join("bad.db"), &lib, &settings).is_err());
        assert!(!settings.join(DONE).exists() && !lib.exists());
        Connection::open(t.join("other.db")).unwrap().execute_batch("CREATE TABLE clips (id INTEGER)").unwrap();
        assert_eq!(copy_once(&t.join("other.db"), &lib, &settings).unwrap(), 0);
        assert!(settings.join(DONE).exists() && !lib.exists());
    }
}
