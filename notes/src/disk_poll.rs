//! A file written into the library from outside (a model writing a note, say) joins it without
//! going away and back. One look for the whole app, whatever the number of windows (#497):
//! one watch over what all the windows show (`disk_watch`), each top-level folder's shape compared
//! once, and those that changed listed again once, off the main thread (`Workspace::relist`), for
//! every window to take. Each window's open document or 画板 is looked at for that window: a
//! clean editor takes in what another program (the `halo-note --cli` CLI, an agent drawing) wrote to it; a
//! file caught half written is read again next time. What changed goes to `on_external_change`.
use gpui::App;
use std::{cell::Cell, path::PathBuf};

/// A top-level folder whose files changed since the last look.
#[derive(Clone, Debug)]
#[allow(dead_code, reason = "read by what follows a change (`on_external_change`)")]
pub struct ChangedFolder {
    pub key: String,
    pub path: PathBuf,
    /// This app wrote into it since the last look (a save, a sync, an import, a move): the change
    /// may be its own. Only a hint: another program writing in the same couple of seconds looks
    /// the same, so compare `Changes::paths` with what the app wrote where that matters.
    pub wrote_here: bool,
}

/// What a look at the disk found changed.
#[derive(Clone, Debug, Default)]
pub struct Changes {
    /// The top-level folders listed again for it (every window's rows follow once that listing,
    /// off the main thread, is done).
    pub folders: Vec<ChangedFolder>,
    /// The files and folders the system reported under what the windows show, since the last
    /// change was passed on (resolved as the system writes them: /private/var for /var), by
    /// anyone, this app too. None when the system doesn't say which (`Watch::take_paths`).
    pub paths: Option<Vec<PathBuf>>,
    /// Documents open in a window that changed on disk and were read again there.
    pub open_files: Vec<PathBuf>,
}

/// Every external change, once for the app, after the windows took it in. The hook for what
/// follows a change made outside.
pub fn on_external_change(_cx: &mut App, changes: &Changes) {
    #[cfg(feature = "devtools")]
    eprintln!("disk-poll: folders {:?}, open files {:?}, paths {:?}", changes.folders.iter().map(|f| (&f.key, f.wrote_here)).collect::<Vec<_>>(), changes.open_files, changes.paths.as_ref().map(Vec::len));
    #[cfg(not(feature = "devtools"))]
    let _ = changes;
}

thread_local! { pub(crate) static RUNNING: Cell<bool> = const { Cell::new(false) }; }

/// A window shown again: look now.
pub fn poke() { crate::disk_watch::look_again(); }
