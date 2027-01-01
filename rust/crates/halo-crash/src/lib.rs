//! Crash reports of Halo and Halo notes.
//!
//! When an app crashes, it writes a small record in its own folder. At the next start the record
//! goes to [`ADDRESS`], unless the user turned that off. A record says which version crashed,
//! where in the code and on which version of Windows. It holds no name, no path of this PC, no
//! text the user wrote and nothing that tells one PC from another.
#[cfg(windows)]
mod native;
mod record;
mod windows_reports;

#[cfg(windows)]
pub use native::install;
pub use record::{Record, SEND_AT_ONCE, pending, scrub, sent};
pub use windows_reports::import;

use std::{io, path::PathBuf};

/// Where reports go: Halo's own server.
pub const ADDRESS: &str = "https://halo.araylab.com/crash";

/// Where a new copy says once that it was installed, with no more than that word.
pub const INSTALLED: &str = "https://halo.araylab.com/installed";

/// Present once the server counted this copy.
const COUNTED: &str = "counted";
/// Present when the user turned the reports off, in either app.
const REFUSED: &str = "no-crash-reports";
/// Present while Halo is in Strict Local-Only Mode.
const LOCAL_ONLY: &str = "local-only";

/// `%APPDATA%\Halo`, or `%HALO_HOME%` when set, like Halo's other settings.
#[must_use]
pub fn folder() -> PathBuf {
    if let Some(home) = std::env::var_os("HALO_HOME").filter(|home| !home.is_empty()) {
        return PathBuf::from(home);
    }
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Halo")
}

fn mark(name: &str, present: bool) -> io::Result<()> {
    let path = folder().join(name);
    if present {
        std::fs::create_dir_all(folder())?;
        return std::fs::write(path, "");
    }
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// The user's choice, on at first. Both apps show it and can change it.
#[must_use]
pub fn wanted() -> bool {
    !folder().join(REFUSED).exists()
}

/// # Errors
/// When the choice could not be saved.
pub fn want(reports: bool) -> io::Result<()> {
    mark(REFUSED, !reports)
}

/// Halo's Strict Local-Only Mode also stops the reports of Halo notes.
///
/// # Errors
/// When it could not be saved.
pub fn local_only(on: bool) -> io::Result<()> {
    mark(LOCAL_ONLY, on)
}

/// Whether the server already counted this copy.
#[must_use]
pub fn counted() -> bool {
    folder().join(COUNTED).exists()
}

/// # Errors
/// When it could not be saved.
pub fn set_counted() -> io::Result<()> {
    mark(COUNTED, true)
}

/// Whether a report may leave this PC now.
#[must_use]
pub fn allowed() -> bool {
    wanted() && !folder().join(LOCAL_ONLY).exists()
}
