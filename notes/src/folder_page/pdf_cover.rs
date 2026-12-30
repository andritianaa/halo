//! What a PDF's card shows: the top of its first page, drawn once off the main thread and kept as a
//! small picture beside the app's own files (`dir`), so a folder opened again has its covers at once.
//! The file is read in the reader's own process, as in the pane (`editor::pdf`); one that needs a
//! password, can't be read, or isn't on this computer yet has a drawing that says so under its title.
use crate::l10n::tr;
use gpui::{Bounds, Context, Div, ParentElement, Styled, canvas, div, img, point, px, size};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Pixels across a cover, and the most down: a card is about 300 points wide.
#[cfg(any(target_os = "macos", windows, target_os = "linux"))]
const SIZE: (f32, f32) = (900., 1500.);
/// The largest file drawn a cover, how many are drawn at once, and how many are kept.
const MOST: u64 = 256 << 20;
const AT_ONCE: usize = 2;
const KEPT: usize = 2000;

/// A cover: its picture, and how many times as wide as it is tall.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Cover { pub path: PathBuf, pub ratio: f32 }
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Shown { Cover(Cover), Coming, Nothing(Why) }
/// Why there is no cover.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(not(any(target_os = "macos", windows, target_os = "linux")), allow(dead_code))]
pub(crate) enum Why { Locked, Broken, Away }

#[derive(Default)]
struct Covers {
    /// By file: the time it had when read, and what came of it.
    done: HashMap<PathBuf, (Option<SystemTime>, Result<Cover, Why>)>,
    /// Asked for and not begun; the last asked goes first.
    asked: Vec<(PathBuf, Option<SystemTime>)>,
    drawing: Vec<PathBuf>,
    pruned: bool,
}
thread_local! { static COVERS: RefCell<Covers> = Default::default(); }

/// The PDF a page's blocks stand for (`doc_kind::pdf_doc`), if they do.
pub(crate) fn file_of(blocks: &[crate::model::Block]) -> Option<&Path> {
    let [b] = blocks else { return None };
    let crate::model::BlockKind::File(f) = &b.kind else { return None };
    (f.src_kind == "path" && fdl_core::doc_kind::is_pdf_name(&f.src)).then(|| Path::new(&f.src))
}

/// `pdf`'s cover, or asks for it (`fetch`). A file changed since keeps its old one until the new is drawn.
pub(crate) fn cover(pdf: &Path) -> Shown {
    if !cfg!(any(target_os = "macos", windows, target_os = "linux")) { return Shown::Nothing(Why::Away) }
    let time = super::modified(pdf);
    COVERS.with(|c| {
        let mut c = c.borrow_mut();
        let have = c.done.get(pdf).cloned();
        if have.as_ref().is_none_or(|(t, _)| *t != time) && !c.drawing.iter().any(|p| p == pdf) {
            c.asked.retain(|(p, _)| p != pdf);
            c.asked.push((pdf.to_path_buf(), time));
            // scrolled past long ago: asked again when it is back
            if c.asked.len() > 64 { c.asked.remove(0); }
        }
        match have { Some((_, Ok(k))) => Shown::Cover(k), Some((_, Err(why))) => Shown::Nothing(why), None => Shown::Coming }
    })
}

/// The face of a PDF's card: the page from edge to edge, from its top (a wide one from its middle); blank
/// until it is drawn, none where there is no cover. `r`: the card's corners.
pub(super) fn face(blocks: &[crate::model::Block], r: f32) -> Option<Div> {
    let c = match cover(file_of(blocks)?) { Shown::Nothing(_) => return None, Shown::Coming => return Some(div().size_full()), Shown::Cover(c) => c };
    Some(div().size_full().relative().child(canvas(|_, _, _| {}, move |b, _, window, cx| {
        let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
        let (iw, ih) = if w / c.ratio >= h { (w, w / c.ratio) } else { (h * c.ratio, h) };
        let Some(im) = crate::pictures::board_picture(&c.path, iw.max(ih), window, cx) else { return };
        let at = Bounds { origin: point(b.origin.x - px((iw - w) / 2.), b.origin.y), size: size(px(iw), px(ih)) };
        let _ = window.paint_image(b, at, gpui::Corners::all(px(r)), im, 0, false);
    }).absolute().inset_0()))
}

/// In a cover's place where there is none: a small drawing, and a word on why.
pub(super) fn missing(blocks: &[crate::model::Block]) -> Option<Div> {
    let Shown::Nothing(why) = cover(file_of(blocks)?) else { return None };
    let (art, word) = match why {
        Why::Locked => ("illus/locked-pdf.svg", tr("有密码", "Password protected")),
        Why::Broken => ("illus/broken-pdf.svg", tr("打不开", "Can’t be opened")),
        Why::Away => ("illus/blank-doc.svg", "PDF"),
    };
    Some(div().flex_1().min_h_0().flex().flex_col().items_center().justify_center().pb(px(28.))
        .child(img(crate::trash::illus_for(art)).size(px(64.)))
        .child(div().mt(px(4.)).text_size(px(14.)).line_height(px(22.)).text_color(crate::theme::Theme::text_placeholder()).child(word)))
}

/// Draws the covers asked for, a few at a time, and `T` again as each comes.
pub(crate) fn fetch<T: 'static>(cx: &mut Context<T>) {
    while let Some((pdf, time, first)) = COVERS.with(|c| {
        let mut c = c.borrow_mut();
        if c.drawing.len() >= AT_ONCE { return None }
        let (pdf, time) = c.asked.pop()?;
        c.drawing.push(pdf.clone());
        Some((pdf, time, !std::mem::replace(&mut c.pruned, true)))
    }) {
        let made = cx.background_executor().spawn({ let pdf = pdf.clone(); async move {
            let _s = crate::devtools::span("pdf-cover");
            if first { prune(&dir(), KEPT) }
            made(&pdf, &dir())
        } });
        cx.spawn(async move |this, cx| {
            let cover = made.await;
            COVERS.with(|c| {
                let mut c = c.borrow_mut();
                c.drawing.retain(|p| *p != pdf);
                c.done.insert(pdf, (time, cover));
            });
            let _ = this.update(cx, |_, cx| { fetch(cx); cx.notify() });
        }).detach();
    }
}

fn dir() -> PathBuf {
    if cfg!(test) { return fdl_core::vfs::temp_dir().join("quiet-pdf-covers-test") }
    fdl_core::app_dirs::data_local().unwrap_or_else(fdl_core::vfs::temp_dir).join("halo-note").join("pdf-covers")
}

/// The cover of `pdf` as it is now: the one kept in `dir`, else drawn and put there.
fn made(pdf: &Path, dir: &Path) -> Result<Cover, Why> {
    use std::hash::{Hash, Hasher};
    if crate::transfer::cloud_only(pdf) { return Err(Why::Away) }
    let m = std::fs::metadata(pdf).map_err(|_| Why::Broken)?;
    if m.len() > MOST { return Err(Why::Away) }
    let mut h = rustc_hash::FxHasher::default();
    (pdf, m.len(), m.modified().ok()).hash(&mut h);
    let path = dir.join(format!("{:016x}.png", h.finish()));
    let of = |(w, h): (u32, u32)| Cover { path: path.clone(), ratio: w as f32 / h.max(1) as f32 };
    if let Ok(d) = image::image_dimensions(&path) { return Ok(of(d)) }
    let im = draw(pdf)?;
    std::fs::create_dir_all(dir).map_err(|_| Why::Away)?;
    // seen under its name only once whole
    let part = dir.join(format!(".{}.part", uuid::Uuid::new_v4()));
    let kept = im.save_with_format(&part, image::ImageFormat::Png).is_ok() && std::fs::rename(&part, &path).is_ok();
    if !kept { let _ = std::fs::remove_file(&part); return Err(Why::Away) }
    Ok(of(im.dimensions()))
}

#[cfg(any(target_os = "macos", windows, target_os = "linux"))]
fn draw(pdf: &Path) -> Result<image::RgbaImage, Why> {
    let b = crate::editor::pdf_first_page(pdf, SIZE).map_err(|locked| if locked { Why::Locked } else { Why::Broken })?;
    image::RgbaImage::from_raw(b.width, b.height, b.rgba).ok_or(Why::Broken)
}
#[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
fn draw(_: &Path) -> Result<image::RgbaImage, Why> { Err(Why::Away) }

/// Leaves the newest `keep` covers in `dir`.
fn prune(dir: &Path, keep: usize) {
    let mut all: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect();
    if all.len() <= keep { return }
    all.sort_by_key(|a| std::cmp::Reverse(a.0));
    for (_, p) in all.drain(keep..) { let _ = std::fs::remove_file(p); }
}

#[cfg(all(test, any(target_os = "macos", windows, target_os = "linux")))]
mod tests {
    use super::*;

    /// One page `w` by `h` points, the left half of its top 100 red.
    fn page(w: u32, h: u32) -> Vec<u8> {
        let draw = format!("1 0 0 rg 0 {} {} 100 re f", h - 100, w / 2);
        let mut out = b"%PDF-1.7\n".to_vec();
        let mut at = vec![];
        for (i, o) in ["<</Type/Catalog/Pages 2 0 R>>".to_string(), "<</Type/Pages/Kids[3 0 R]/Count 1>>".into(),
            format!("<</Type/Page/Parent 2 0 R/MediaBox[0 0 {w} {h}]/Contents 4 0 R>>"), format!("<</Length {}>>stream\n{draw}\nendstream", draw.len())].iter().enumerate() {
            at.push(out.len());
            out.extend(format!("{} 0 obj\n{o}\nendobj\n", i + 1).bytes());
        }
        let x = out.len();
        out.extend(b"xref\n0 5\n0000000000 65535 f \n");
        for a in at { out.extend(format!("{a:010} 00000 n \n").bytes()) }
        out.extend(format!("trailer<</Size 5/Root 1 0 R>>\nstartxref\n{x}\n%%EOF").bytes());
        out
    }

    #[test]
    fn the_first_pages_top_is_kept_and_drawn_again_when_the_file_changes() {
        let d = std::env::temp_dir().join(format!("quiet-cover-{}", uuid::Uuid::new_v4()));
        let (kept, pdf) = (d.join("covers"), d.join("a.pdf"));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(&pdf, page(600, 800)).unwrap();
        let a = made(&pdf, &kept).unwrap();
        assert!((a.ratio - 0.75).abs() < 0.01, "{a:?}");
        let im = image::open(&a.path).unwrap().into_rgba8();
        assert_eq!((im.width(), im.get_pixel(100, 20).0, im.get_pixel(800, 20).0), (900, [255, 0, 0, 255], [255; 4]));
        assert_eq!(made(&pdf, &kept), Ok(a.clone()));
        assert_eq!(std::fs::read_dir(&kept).unwrap().count(), 1);
        // a page far taller than wide: its top alone
        std::fs::write(&pdf, page(600, 6000)).unwrap();
        let b = made(&pdf, &kept).unwrap();
        assert!(b.path != a.path && (b.ratio - 0.6).abs() < 0.01, "{b:?}");
        // no PDF: no cover, and nothing left behind
        std::fs::write(&pdf, b"%PDF-1.7 not one").unwrap();
        assert_eq!(made(&pdf, &kept), Err(Why::Broken));
        assert_eq!(std::fs::read_dir(&kept).unwrap().count(), 2);
        prune(&kept, 1);
        assert_eq!(std::fs::read_dir(&kept).unwrap().count(), 1);
        std::fs::remove_dir_all(d).unwrap();
    }
}
