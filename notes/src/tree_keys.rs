//! The sidebar's tree from the keyboard (WAI-ARIA's tree view, VS Code's Explorer): with the keys
//! on the sidebar (`Workspace::sidebar_keys`) a cursor row takes ↑ ↓ Home End Page Up / Down, → opens
//! a folder or goes to its first row, ← shuts it or goes to its parent, ↩ opens the row (the page
//! then has the keys), Space opens it and keeps them here, F2 renames, ⇧F10 or the menu key opens
//! its menu. F6 brings the keys here with the cursor on the open page's row. The cursor row shows
//! the focus ring while the keyboard moved last. See docs/design/FOCUS.md.
 
use gpui::*;

/// Where `key` takes the cursor at `at` among rows of `depths`; `opens(i)` / `open(i)`: row `i` has
/// rows inside, and they show. `Err(true)`: open row `at`; `Err(false)`: shut it.
pub fn tree_step(depths: &[usize], at: Option<usize>, key: &str, opens: impl Fn(usize) -> bool, open: impl Fn(usize) -> bool) -> Option<Result<usize, bool>> {
    let n = depths.len();
    if n == 0 { return None }
    let Some(i) = at.filter(|&i| i < n) else { return Some(Ok(if key == "end" || key == "up" { n - 1 } else { 0 })) };
    const PAGE: usize = 10;
    Some(match key {
        "down" => Ok((i + 1).min(n - 1)),
        "up" => Ok(i.saturating_sub(1)),
        "home" => Ok(0),
        "end" => Ok(n - 1),
        "pagedown" => Ok((i + PAGE).min(n - 1)),
        "pageup" => Ok(i.saturating_sub(PAGE)),
        "right" if opens(i) && !open(i) => Err(true),
        "right" if opens(i) => Ok(if i + 1 < n && depths[i + 1] > depths[i] { i + 1 } else { i }),
        "right" => Ok(i),
        "left" if opens(i) && open(i) => Err(false),
        "left" => Ok((0..i).rev().find(|&j| depths[j] < depths[i]).unwrap_or(i)),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::tree_step;

    #[test]
    fn arrows_walk_the_tree() {
        // a/ (open) ▸ a1, a2/ (shut) ; b
        let d = [0, 1, 1, 0];
        let opens = |i: usize| i == 0 || i == 2;
        let open = |i: usize| i == 0;
        assert_eq!(tree_step(&d, Some(0), "down", opens, open), Some(Ok(1)));
        assert_eq!(tree_step(&d, Some(3), "down", opens, open), Some(Ok(3)), "stays at the end");
        assert_eq!(tree_step(&d, Some(0), "right", opens, open), Some(Ok(1)), "an open folder: its first row");
        assert_eq!(tree_step(&d, Some(2), "right", opens, open), Some(Err(true)), "a shut one opens");
        assert_eq!(tree_step(&d, Some(0), "left", opens, open), Some(Err(false)), "an open one shuts");
        assert_eq!(tree_step(&d, Some(1), "left", opens, open), Some(Ok(0)), "inside: to the parent");
        assert_eq!(tree_step(&d, Some(3), "left", opens, open), Some(Ok(3)));
        assert_eq!(tree_step(&d, None, "down", opens, open), Some(Ok(0)));
        assert_eq!(tree_step(&d, None, "up", opens, open), Some(Ok(3)));
        assert_eq!(tree_step(&d, Some(1), "x", opens, open), None);
    }
}
