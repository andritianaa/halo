//! Where each card of a 瀑布流 goes: every card at its column's width and its own shape, put
//! under the column that ends highest so far, in order; so the columns end about level and the
//! order still reads left to right, top to bottom.

/// A card no flatter than 3:1 nor taller than 1:3: a panorama or a long screenshot keeps a
/// card a glance can take in, cropped to it (the viewer shows it whole).
pub(crate) const MIN_RATIO: f32 = 1. / 3.;
pub(crate) const MAX_RATIO: f32 = 3.;

pub(crate) struct Layout {
    pub col_w: f32,
    /// How wide the columns run, gaps between: at most the width given.
    pub width: f32,
    /// Each card's x, y, width and height from the area's top left.
    pub rects: Vec<[f32; 4]>,
    pub height: f32,
}

/// As many columns as fit at least `target` wide in `width`, `gap` between columns and between
/// cards: as the 宫格 counts them, so a column only widens from `target` until one more fits,
/// never shrinks below it.
pub(crate) fn columns(width: f32, target: f32, gap: f32) -> (usize, f32) {
    let cols = (((width + gap) / (target + gap)).floor() as usize).max(1);
    (cols, ((width - gap * (cols - 1) as f32) / cols as f32).max(1.))
}

/// `ratios`: each card's width / height.
/// As many columns as fit at least `target` wide, stretched to fill the width, as 宫格's cards do.
pub(crate) fn layout(ratios: &[f32], width: f32, target: f32, gap: f32) -> Layout {
    let (cols, col_w) = columns(width, target, gap);
    let col_w = col_w.floor();
    let mut ends = vec![0f32; cols];
    let rects = ratios.iter().map(|r| {
        let (c, y) = ends.iter().copied().enumerate().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((0, 0.));
        let h = card_h(col_w, *r);
        ends[c] = y + h + gap;
        [c as f32 * (col_w + gap), y, col_w, h]
    }).collect();
    Layout { col_w, width: cols as f32 * col_w + (cols - 1) as f32 * gap, rects, height: (ends.iter().copied().fold(0., f32::max) - gap).max(0.) }
}

/// A card's height at `w` wide for a picture of width / height `ratio`, whole points.
pub(crate) fn card_h(w: f32, ratio: f32) -> f32 {
    let r = if ratio.is_finite() && ratio > 0. { ratio.clamp(MIN_RATIO, MAX_RATIO) } else { 1. };
    (w / r).round().max(1.)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_at_least_the_size_asked() {
        assert_eq!(columns(1000., 240., 8.).0, 4);
        assert_eq!(columns(1000., 260., 8.).0, 3);
        assert!(columns(1000., 260., 8.).1 >= 260.);
        assert_eq!(columns(100., 240., 8.).0, 1);
        let (n, w) = columns(1000., 200., 10.);
        assert!((w * n as f32 + 10. * (n - 1) as f32 - 1000.).abs() < 0.01);
    }

    #[test]
    fn each_card_goes_under_the_shortest_column() {
        // three columns of 100: a tall card, then two squares, then whatever comes next sits under a square
        let l = layout(&[0.5, 1., 1., 1., 1.], 320., 100., 10.);
        assert_eq!(l.col_w, 100.);
        assert_eq!(l.rects[0], [0., 0., 100., 200.]);
        assert_eq!(l.rects[1][0], 110.);
        assert_eq!(l.rects[2][0], 220.);
        // the fourth under the first square (left of equals), the fifth under the second
        assert_eq!((l.rects[3][0], l.rects[3][1]), (110., 110.));
        assert_eq!((l.rects[4][0], l.rects[4][1]), (220., 110.));
        assert_eq!(l.height, 210.);
    }

    #[test]
    fn extreme_shapes_are_cropped_to_a_card() {
        assert_eq!(card_h(100., 0.01), 300.);
        assert_eq!(card_h(90., 100.), 30.);
        assert_eq!(card_h(100., f32::NAN), 100.);
        assert_eq!(layout(&[], 500., 100., 8.).height, 0.);
    }

    #[test]
    fn cards_fill_the_width() {
        for w in [1000., 1100., 1200., 1300.] {
            let l = layout(&[1.], w, 240., 16.);
            assert!(l.col_w >= 240. && l.width <= w && w - l.width < 4.);
        }
        assert_eq!(layout(&[1.], 100., 240., 16.).col_w, 100.);
    }
}
