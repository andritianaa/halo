//! What the web client keeps of the person's own state across a reload, which the desktop keeps
//! on disk: the settings folder (`Store::settings_dir`: 偏好设置, shortcuts, emoji, the window's
//! settings, themes), which in the browser lives in memory outside the folders the sync worker
//! keeps, and the window as it was left (the folders open in the sidebar, the page, folder,
//! settings page or trash in front). Both go to localStorage a moment after they change, and as the page goes; the
//! settings come back before the app reads them, the window once its folders are listed.
use fdl_core::vfs::{self, PathExt};
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};

pub(crate) const SETTINGS: &str = "quiet.settings";
pub(crate) const WINDOW: &str = "quiet.window";
/// The settings folder's files kept (text, all of them), and its themes.
const NAMES: [&str; 4] = ["preferences.json", "shortcuts.json", "emoji.json", "settings.json"];
const THEMES: &str = "themes";
/// localStorage holds a few MB per site: a settings folder past this isn't kept.
pub(crate) const MOST: usize = 1 << 20;

thread_local! {
    pub(crate) static SAVED: Cell<(u64, u64)> = const { Cell::new((0, 0)) };
    pub(crate) static LAST_LOOK: Cell<f64> = const { Cell::new(0.) };
    /// The window as it was left, until it is put back (then the window is saved as it goes).
    pub(crate) static PENDING: RefCell<Option<Window>> = const { RefCell::new(None) };
    pub(crate) static RESTORED: Cell<bool> = const { Cell::new(false) };
}

pub(crate) fn storage() -> Option<web_sys::Storage> { web_sys::window()?.local_storage().ok()? }
pub(crate) fn hash(s: &str) -> u64 { let mut h = std::hash::DefaultHasher::new(); s.hash(&mut h); h.finish() }

/// The settings folder as text files, by path under it.
pub(crate) fn settings_files() -> BTreeMap<String, String> {
    let dir = fdl_core::store::Store::settings_dir();
    let mut out = BTreeMap::new();
    for n in NAMES { if let Ok(s) = vfs::read_to_string(dir.join(n)) { out.insert(n.to_string(), s); } }
    for e in vfs::read_dir(dir.join(THEMES)).into_iter().flatten().flatten() {
        let p = e.path();
        if p.fs_is_file() && let (Some(name), Ok(s)) = (p.file_name(), vfs::read_to_string(&p)) { out.insert(format!("{THEMES}/{}", name.to_string_lossy()), s); }
    }
    out
}

/// The window as kept: folders open in the sidebar, what is in front.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Window {
    #[serde(default)] pub(crate) expanded: Vec<String>,
    #[serde(default)] pub(crate) folded_tops: Vec<String>,
    #[serde(default)] pub(crate) folded: [bool; 3],
    #[serde(default = "yes")] pub(crate) sidebar_open: bool,
    /// "doc" with `current`, "folder" with `folder`, "settings" (on `page`) or "trash" over `from`
    /// (what 返回 goes back to, "doc" or "folder"); anything else opens as a first visit does.
    #[serde(default)] pub(crate) view: String,
    #[serde(default)] pub(crate) page: String,
    #[serde(default)] pub(crate) from: String,
    #[serde(default)] pub(crate) current: Option<String>,
    #[serde(default)] pub(crate) folder: Option<String>,
}
fn yes() -> bool { true }

/// Before the app starts (src/web.rs): the settings folder as this browser last had it, and the
/// window to put back.
pub fn restore() {
    let Some(s) = storage() else { return };
    if let Some(files) = s.get_item(SETTINGS).ok().flatten().and_then(|j| serde_json::from_str::<BTreeMap<String, String>>(&j).ok()) {
        let dir = fdl_core::store::Store::settings_dir();
        for (rel, text) in &files {
            // Only the names written here: nothing that climbs out of the folder.
            if !(NAMES.contains(&rel.as_str()) || rel.strip_prefix("themes/").is_some_and(|n| !n.is_empty() && !n.contains(['/', '\\']) && n != "..")) { continue }
            let p = dir.join(rel);
            if let Some(d) = p.parent() { let _ = vfs::create_dir_all(d); }
            let _ = vfs::write(&p, text);
        }
        SAVED.with(|c| c.set((hash(&serde_json::to_string(&files).unwrap_or_default()), c.get().1)));
    }
    let mut w = s.get_item(WINDOW).ok().flatten().and_then(|j| serde_json::from_str::<Window>(&j).ok());
    // Opened to Settings › Sync (`/?settings=sync`, where the account page's old addresses go): that
    // goes in front, over the page as it was left, rather than the page itself.
    let sync = web_sys::window().and_then(|w| w.location().search().ok()).and_then(|q| web_sys::UrlSearchParams::new_with_str(&q).ok()).and_then(|p| p.get("settings")).is_some_and(|v| v == "sync");
    if sync && let Some(w) = &mut w {
        if !matches!(w.view.as_str(), "settings" | "trash") { w.from = std::mem::take(&mut w.view) }
        w.view = "settings".into();
        w.page = "Sync".into(); // `settings::Page::Sync`, by name as `Window::page` keeps it
    }
    PENDING.with(|p| *p.borrow_mut() = w);
}
