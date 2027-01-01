//! Opens halo-note.exe, the notes app shipped next to the notch, in its own window.
use crate::Result;
use std::{
    path::{Path, PathBuf},
    process::Command,
};

pub const EXECUTABLE: &str = "halo-note.exe";

fn beside(app: &Path) -> Option<PathBuf> {
    let folder = app.parent()?;
    [
        folder.join(EXECUTABLE),
        folder.join("notes").join(EXECUTABLE),
    ]
    .into_iter()
    .find(|path| path.is_file())
}

/// halo-note keeps a single instance: starting it again brings its window forward.
pub fn open() -> Result<()> {
    let app = std::env::current_exe()?;
    let notes = beside(&app).ok_or("Halo notes: halo-note.exe is missing next to Halo")?;
    Command::new(notes)
        // Halo sends nothing anywhere, so halo-note's usage statistics stay off.
        .env("DO_NOT_TRACK", "1")
        .env("HALO_NOTES_NO_TELEMETRY", "1")
        .spawn()?;
    Ok(())
}
