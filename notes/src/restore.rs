//! 原位恢复: Halo notes opened again, after 退出 or after it was ended any other way, looks as it was
//! left. The tabs and panes are tabs.rs's (`save_tabs` / `restore_tabs`); this keeps the rest:
//! the sidebar's folders as they were left open or folded (`Settings::sidebar_tree`), the caret
//! in each page (`Settings::carets`), and the 阅读位置 written as the page scrolls rather than only
//! as it is left (a Halo notes that was killed came back at the place it had been opened at).
//!
//! Each frame `note_place` takes a cheap fingerprint of all that; a change is written once it has
//! stood still for `DELAY` (one write after a scroll or a burst of typing, never one a frame), and
//! at once as the app quits or the window closes (`save_place`).
//!
//! Left alone on purpose: a folder page's scroll (it starts at the top whenever it is opened, as
//! within a session), the comments pane folded by hand in one page (a page opens with it as
//! 编辑 › 评论栏 says, as within a session). The sidebar's width and its being hidden, the outline
//! pinned open and the window's size and place were already kept.
use serde::{Deserialize, Serialize};
use std::hash::{Hash, Hasher};

/// How long the place stands still before it is written.
pub(crate) const DELAY: std::time::Duration = std::time::Duration::from_millis(1000);
/// The pages whose caret is kept, the most recent first.
const CARETS_MAX: usize = 200;

/// The sidebar as written down (`Settings::sidebar_tree`).
#[derive(Default, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Tree {
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub(crate) expanded: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub(crate) folded_tops: Vec<String>,
    #[serde(default)] pub(crate) folded: [bool; 3],
}

/// A caret written down in `carets`, the most recent first and at most `CARETS_MAX` of them.
pub(crate) fn remember_caret(carets: &mut Vec<(String, [u32; 4])>, id: &str, at: Option<[u32; 4]>) {
    carets.retain(|(d, _)| d != id);
    if let Some(at) = at { carets.insert(0, (id.to_string(), at)); }
    carets.truncate(CARETS_MAX);
}

/// One number for a set, whatever its order (a `HashSet`'s changes from run to run).
pub(crate) fn set_hash<'a>(items: impl Iterator<Item = &'a String>) -> u64 {
    items.map(|s| { let mut h = std::hash::DefaultHasher::new(); s.hash(&mut h); h.finish() }).fold(0u64, |a, b| a.wrapping_add(b))
}

#[cfg(test)]
mod tests {
    use super::{CARETS_MAX, Tree, remember_caret, set_hash};

    #[test]
    fn carets_most_recent_first_and_capped() {
        let mut c = vec![];
        for i in 0..(CARETS_MAX + 5) { remember_caret(&mut c, &format!("d{i}"), Some([0, i as u32, 0, i as u32])); }
        assert_eq!(c.len(), CARETS_MAX);
        assert_eq!(c[0].0, format!("d{}", CARETS_MAX + 4));
        // seen again: to the front, not twice
        remember_caret(&mut c, "d100", Some([1, 2, 3, 4]));
        assert_eq!(c[0], ("d100".to_string(), [1, 2, 3, 4]));
        assert_eq!(c.iter().filter(|(d, _)| d == "d100").count(), 1);
        // a page with no caret of its own (a board) is forgotten
        remember_caret(&mut c, "d100", None);
        assert!(c.iter().all(|(d, _)| d != "d100"));
    }

    #[test]
    fn set_hash_ignores_order() {
        let a = ["x".to_string(), "y".to_string(), "z".to_string()];
        let b = ["z".to_string(), "x".to_string(), "y".to_string()];
        assert_eq!(set_hash(a.iter()), set_hash(b.iter()));
        assert_ne!(set_hash(a.iter()), set_hash(a[..2].iter()));
    }

    #[test]
    fn tree_round_trips_and_reads_old_settings() {
        let t = Tree { expanded: vec!["a".into()], folded_tops: vec!["k".into()], folded: [true, false, false] };
        let v = serde_json::to_value(&t).unwrap();
        assert_eq!(serde_json::from_value::<Tree>(v).unwrap(), t);
        // settings written before this was: no field, a first launch's sidebar
        let s: crate::store::Settings = serde_json::from_str(r#"{"sidebar_width": 260}"#).unwrap();
        assert!(s.sidebar_tree.is_none() && s.carets.is_empty());
        let s: crate::store::Settings = serde_json::from_str(r#"{"carets": [["doc", [1, 2, 1, 5]]]}"#).unwrap();
        assert_eq!(s.carets, vec![("doc".to_string(), [1, 2, 1, 5])]);
    }
}
