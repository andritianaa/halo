//! Where each card of a 卡片笔记夹 goes.

pub(crate) struct Placed {
    /// Each card's x, y, width and height from the area's top left, as they were given.
    pub rects: Vec<[f32; 4]>,
    pub height: f32,
}

/// How much longer than the shortest a column may be and still get its turn: about two short cards.
const LONG: f32 = 240.;

/// 瀑布流: the cards of heights `h` in their order, row by row from the left, the blank one (`first`
/// tall) having the first place (the maintainer, 2026-12-27: the shortest column took the next one
/// before, which read as jumping about). A column already much longer than the shortest is passed
/// over, so they end about level. The blank one counts as empty (`blank` tall): writing on it deals nothing again.
pub(crate) fn rows(h: &[f32], first: f32, blank: f32, cols: usize, col_w: f32, gap: f32) -> Placed {
    let mut run = vec![0f32; cols];
    run[0] = blank + gap;
    let (grown, mut c) = (first - blank, 0);
    let rects = h.iter().map(|h| {
        let short = run.iter().copied().fold(f32::MAX, f32::min);
        c = (1..=cols).map(|k| (c + k) % cols).find(|c| run[*c] <= short + LONG).unwrap_or(0);
        let r = [c as f32 * (col_w + gap), run[c] + if c == 0 { grown } else { 0. }, col_w, *h];
        run[c] += h + gap;
        r
    }).collect();
    run[0] += grown;
    Placed { rects, height: run.into_iter().fold(0., f32::max) - gap }
}

/// 宫格: `n` cards all `h` tall, row by row in their order after the blank one, which has the first cell.
pub(crate) fn grid(n: usize, h: f32, cols: usize, col_w: f32, gap: f32) -> Placed {
    let rects = (1..=n).map(|i| [(i % cols) as f32 * (col_w + gap), (i / cols) as f32 * (h + gap), col_w, h]).collect();
    Placed { rects, height: (n / cols + 1) as f32 * (h + gap) - gap }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;

    #[test]
    fn a_grid_goes_on_from_the_blank_card() {
        let p = grid(3, 50., 3, 100., 10.);
        assert_eq!(p.rects, [[110., 0., 100., 50.], [220., 0., 100., 50.], [0., 60., 100., 50.]]);
        assert_eq!((p.height, grid(2, 50., 3, 100., 10.).height), (110., 50.));
    }

    #[test]
    fn cards_go_row_by_row_from_beside_the_blank_one() {
        let at = |first: f32| rows(&[50.; 5], first, 100., 3, 100., 10.).rects.iter().map(|r| (r[0], r[1])).collect::<Vec<_>>();
        assert_eq!(at(100.), [(110., 0.), (220., 0.), (0., 110.), (110., 60.), (220., 60.)]);
        // writing on the blank one pushes its own column down and moves nothing else
        assert_eq!(at(900.), [(110., 0.), (220., 0.), (0., 910.), (110., 60.), (220., 60.)]);
        assert_eq!(rows(&[], 100., 100., 1, 100., 10.).height, 100.);
    }

    #[test]
    fn a_long_column_is_passed_over_and_all_end_about_level() {
        let p = rows(&[600., 50., 50., 50.], 100., 100., 2, 100., 10.);
        assert_eq!(p.rects.iter().map(|r| r[0]).collect::<Vec<_>>(), [110., 0., 0., 0.]);
        let hs: Vec<f32> = (0..200).map(|i| 104. + (i * 53 % 500) as f32).collect();
        let p = rows(&hs, 160., 160., 5, 240., 14.);
        let mut ends = [174f32, 0., 0., 0., 0.];
        for r in &p.rects { let c = (r[0] / 254.) as usize; assert_eq!(r[1], ends[c]); ends[c] = r[1] + r[3] + 14.; }
        let (lo, hi) = (ends.iter().copied().fold(f32::MAX, f32::min), ends.iter().copied().fold(0., f32::max));
        assert!(hi - lo < LONG + 620., "{ends:?}");
    }
}
