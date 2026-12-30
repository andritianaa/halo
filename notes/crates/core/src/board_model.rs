//! 画板's data, below its engine (`board`): the elements and their files
//! (`types`), the geometry they are measured in (`math`), upstream's constants
//! (`consts`), and one scene as a document holds it (`Board`). Reading and
//! writing scenes is `whiteboard`'s, everything done to them `board`'s.

pub mod consts;
pub mod math;
pub mod types;

use consts::*;
use types::{Element, FileData};
use std::collections::BTreeMap;

/// The app state that travels with a file (`cleanAppStateForExport`: the
/// `export: true` fields of `APP_STATE_STORAGE_CONF`).
#[derive(Clone, Debug, PartialEq)]
pub struct ExportedAppState {
    pub view_background_color: String,
    pub grid_size: f64,
    pub grid_step: f64,
    pub grid_mode_enabled: bool,
    /// `lockedMultiSelections`: the groups a lock of several elements made
    /// (`actions::lock`), so they unlock as one.
    pub locked_multi_selections: std::collections::BTreeSet<String>,
}

impl Default for ExportedAppState {
    fn default() -> Self {
        ExportedAppState { view_background_color: COLOR_WHITE.into(), grid_size: DEFAULT_GRID_SIZE, grid_step: DEFAULT_GRID_STEP as f64, grid_mode_enabled: false, locked_multi_selections: Default::default() }
    }
}

/// A new block's height in the page, px.
pub const DEFAULT_HEIGHT: f32 = 360.;
/// What `.excalidraw` files we write say made them (`source`).
pub const FILE_SOURCE: &str = "https://halo.araylab.com";

/// One scene: `elements`, `files` and `app` (canvas color, grid, locked
/// groups), in a document or a `.excalidraw` file. `height` is the block's
/// height in the page (files ignore it).
#[derive(Clone, Debug, PartialEq)]
pub struct Board {
    /// Non-deleted, in z-order (fractional-index order).
    pub elements: Vec<Element>,
    pub files: BTreeMap<String, FileData>,
    pub app: ExportedAppState,
    pub height: f32,
}

impl Default for Board {
    fn default() -> Self { Board { elements: vec![], files: BTreeMap::new(), app: ExportedAppState::default(), height: DEFAULT_HEIGHT } }
}

impl Board {
    pub(crate) fn new(elements: Vec<Element>, files: BTreeMap<String, FileData>, app: ExportedAppState, height: f32) -> Board {
        Board { elements: elements.into_iter().filter(|e| !e.is_deleted).collect(), files, app, height }
    }

    /// `getSceneVersion` plus the count: changes whenever an element does.
    /// Caches (thumbnails, `hash_block`) key on it.
    pub fn version(&self) -> u64 {
        self.elements.iter().fold(self.elements.len() as u64, |n, e| n.wrapping_mul(31).wrapping_add(e.version as u64 ^ e.version_nonce as u64))
    }

    /// What search sees: text elements' original text and frame names.
    pub fn plain_text(&self) -> String {
        let mut out: Vec<&str> = vec![];
        for e in &self.elements {
            if let Some(t) = e.text() && !t.original_text.trim().is_empty() { out.push(&t.original_text); }
            if let Some(n) = e.frame_name().filter(|n| !n.trim().is_empty()) { out.push(n); }
        }
        out.join("\n")
    }

    /// The image files that hold their picture inline (`dataURL`) and have
    /// no library file yet: what a paste or an opened file brings in, to go
    /// into `.assets` (`store_inline_files`).
    pub fn inline_file_ids(&self) -> Vec<String> { self.files.iter().filter(|(_, f)| f.data_url.is_some()).map(|(k, _)| k.clone()).collect() }
}
