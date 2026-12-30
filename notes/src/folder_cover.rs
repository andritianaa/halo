//! 文件夹封面 (prototype, exp/folder-covers): the glass folder in a colour, or with a picture on its back,
//! clear, and its front frosted glass over it. Both are cut to the shape once, off the main thread (`bake`).
//! A cover is one small file in the folder it is of (`.cover.json`, a picture of its own beside it), so
//! it moves with the folder; not in the library's metadata yet, so nothing of it syncs by itself.
use crate::design::{Button, ButtonSize, Popover, Swatch, color};
use crate::folder_card::TAB;
use crate::l10n::tr;
use crate::theme::{self, rgbaf};
use gpui::{prelude::FluentBuilder, *};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct FolderCover {
    /// A name of `COLORS`; what shows without a picture.
    pub color: String,
    /// `art:<name>` (`ARTS`), or a file: by its name in the folder, or its whole path.
    pub picture: String,
}

/// Cloth and paper colours, middling so black and white both read on their tints.
const COLORS: [(&str, u32); 10] = [("red", 0xe0665c), ("orange", 0xee9550), ("yellow", 0xecc152), ("green", 0x6fae7a), ("teal", 0x4fa7a3), ("blue", 0x5b8fdc), ("indigo", 0x6f74cf), ("purple", 0xa77bcb), ("pink", 0xe58bab), ("gray", 0x8d8f98)];
const ARTS: [&str; 12] = ["silk", "marble", "chrome", "plume", "dunes", "night", "leaves", "arcs", "haze", "terrazzo", "gingham", "scales"];
const FILE: &str = ".cover.json";
const EXTS: [&str; 6] = ["png", "jpg", "jpeg", "webp", "heic", "gif"];

thread_local! { static COVERS: RefCell<HashMap<PathBuf, Option<Rc<FolderCover>>>> = Default::default(); }

/// Folder `dir`'s cover, read once.
pub(crate) fn of(dir: &Path) -> Option<Rc<FolderCover>> {
    if let Some(c) = COVERS.with_borrow(|m| m.get(dir).cloned()) { return c }
    let c = fdl_core::vfs::read(dir.join(FILE)).ok().and_then(|b| serde_json::from_slice::<FolderCover>(&b).ok()).map(Rc::new);
    COVERS.with_borrow_mut(|m| m.insert(dir.to_path_buf(), c.clone()));
    c
}

fn set(dir: &Path, cover: Option<FolderCover>) {
    let file = dir.join(FILE);
    let done = match &cover {
        Some(c) => serde_json::to_vec_pretty(c).map_err(std::io::Error::other).and_then(|b| fdl_core::vfs::write(&file, b)),
        None => fdl_core::vfs::remove_file(&file),
    };
    if let Err(e) = done { eprintln!("folder cover: {}: {e}", file.display()); }
    COVERS.with_borrow_mut(|m| m.insert(dir.to_path_buf(), cover.map(Rc::new)));
}

fn blend(a: Hsla, b: Hsla, t: f32) -> Hsla {
    let (a, b) = (Rgba::from(a), Rgba::from(b));
    let m = |x: f32, y: f32| x + (y - x) * t;
    Rgba { r: m(a.r, b.r), g: m(a.g, b.g), b: m(a.b, b.b), a: 1. }.into()
}
fn hue(name: &str) -> Option<Hsla> { COLORS.iter().find(|c| c.0 == name).map(|c| rgb(c.1).into()) }
fn black() -> Hsla { rgbaf(0, 0, 0, 1.) }
fn white() -> Hsla { rgbaf(255, 255, 255, 1.) }

impl FolderCover {
    pub(crate) fn hue(&self) -> Option<Hsla> { hue(&self.color) }
}

fn art(picture: &str, dir: &Path, long: f32) -> Option<Img> {
    if picture.is_empty() { return None }
    Some(match picture.strip_prefix("art:") {
        Some(name) => img(SharedString::from(format!("folder-covers/{name}.jpg"))),
        None => crate::pictures::picture(&dir.join(picture), long),
    }.object_fit(ObjectFit::Cover))
}

/// The words' colours on glass tinted `h`.
pub(crate) fn ink(h: Hsla) -> (Hsla, Hsla) { if theme::dark() { (blend(h, white(), 0.88), blend(h, white(), 0.6)) } else { (blend(h, black(), 0.72), blend(h, black(), 0.45)) } }

/// A cover ready to draw: the pictures cut to their shapes, and the words' colours on them.
pub(crate) struct Baked { pub back: Arc<RenderImage>, pub front: Arc<RenderImage>, /** The front's colours down its left and right sides, for what leaning out adds there. */ pub sides: Arc<Vec<[Hsla; 2]>>, pub ink: (Hsla, Hsla) }

/// What a cover is baked from: the art (a path, `art:` name or `#colour`), its size, the appearance.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Key { art: String, w: u32, h: u32, dark: bool, /** Papers stand behind the front. */ paper: bool }
#[derive(Default)]
struct Bakery { done: HashMap<Key, Rc<Baked>>, asked: HashSet<Key>, /** The last one of each art, standing in for another size. */ last: HashMap<(String, bool), Rc<Baked>> }
thread_local! { static BAKERY: RefCell<Bakery> = Default::default(); }

/// Cover `c` of folder `dir` for a card `w` by `h`; `None` while it is first made (the page is drawn again then).
pub(crate) fn baked<T: 'static>(c: &FolderCover, dir: &Path, w: f32, h: f32, paper: bool, cx: &mut Context<T>) -> Option<Rc<Baked>> {
    let art = if c.picture.is_empty() { format!("#{}", c.color) } else if c.picture.starts_with("art:") { c.picture.clone() } else { dir.join(&c.picture).to_string_lossy().into_owned() };
    let step = |v: f32| (v / 8.).round() as u32 * 8;
    let key = Key { art, w: step(w), h: step(h), dark: theme::dark(), paper };
    BAKERY.with_borrow_mut(|b| {
        if let Some(d) = b.done.get(&key) { return Some(d.clone()) }
        if b.asked.insert(key.clone()) {
            let (k, cloth) = (key.clone(), c.hue().unwrap_or_else(|| rgb(0x6b6f7a).into()));
            let made = cx.background_executor().spawn(async move { bake(&k, cloth) });
            let key = key.clone();
            cx.spawn(async move |_, cx| {
                let Some(made) = made.await else {
                    // the web's art comes after its first screen: asked for again when next drawn
                    if key.art.starts_with("art:") { BAKERY.with_borrow_mut(|b| { b.asked.remove(&key); }); }
                    return;
                };
                cx.update(|cx| {
                    BAKERY.with_borrow_mut(|b| {
                        // a window dragged wider leaves its sizes behind
                        if b.done.len() >= 160 { b.asked.clear(); b.last.clear(); for (_, d) in b.done.drain() { cx.drop_image(d.front.clone(), None); cx.drop_image(d.back.clone(), None); } b.asked.insert(key.clone()); }
                        let made = Rc::new(made);
                        b.last.insert((key.art.clone(), key.dark), made.clone());
                        b.done.insert(key, made);
                    });
                    cx.refresh_windows();
                });
            }).detach();
        }
        b.last.get(&(key.art.clone(), key.dark)).cloned()
    })
}

/// Pixels a point: covers are baked at 2x.
const K: f32 = 2.;
type Px = [f32; 3];
fn to_px(h: Hsla) -> Px { let c = Rgba::from(h); [c.r, c.g, c.b] }
fn lerp(a: Px, b: Px, t: f32) -> Px { [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t] }
fn smooth(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0., 1.); t * t * (3. - 2. * t) }
fn px_at(im: &image::RgbImage, x: u32, y: u32) -> Px { im.get_pixel(x, y).0.map(|v| v as f32 / 255.) }
/// What frosted glass makes of `im`: run together softly, no grid of the shrinking left in it.
fn mist(im: &image::RgbImage) -> image::RgbImage {
    use image::imageops::{FilterType::{CatmullRom, Triangle}, blur, resize};
    let small = resize(im, (im.width() / 12).max(4), (im.height() / 12).max(4), Triangle);
    resize(&blur(&small, 2.0), im.width(), im.height(), CatmullRom)
}

/// How far down a corner of radius `r` (GPUI's `curve_to`, a quadratic through the corner) is at `x` from the side.
fn corner(x: f32, r: f32) -> f32 { if x >= r || r <= 0. { 0. } else { let t = 1. - (x.max(0.) / r).sqrt(); r * t * t } }
/// How far the folder's step has come down (0 to 1) at `x`, between `a` and `b`, by the same cubic the outline is drawn with.
fn stair(x: f32, a: f32, b: f32, c1: f32, c2: f32) -> f32 {
    if x <= a { return 0. } else if x >= b { return 1. }
    let (mut lo, mut hi) = (0f32, 1f32);
    for _ in 0..18 {
        let t = (lo + hi) / 2.;
        let u = 1. - t;
        if u * u * u * a + 3. * u * u * t * c1 + 3. * u * t * t * c2 + t * t * t * b < x { lo = t } else { hi = t }
    }
    lo * lo * (3. - 2. * lo)
}

/// An image `w` by `h` points, `color` (its colour and how opaque, by its pixel) kept inside the
/// outline `top` and `bottom` give at each x (points), its edge smooth.
fn cut(w: f32, h: f32, top: impl Fn(f32) -> f32, bottom: impl Fn(f32) -> f32, color: impl Fn(u32, u32) -> (Px, f32)) -> Arc<RenderImage> {
    const SUB: u32 = 4;
    let (pw, ph) = ((w * K) as u32, (h * K) as u32);
    let spans: Vec<(f32, f32)> = (0..pw * SUB).map(|i| { let x = (i as f32 + 0.5) / (SUB as f32 * K); (top(x) * K, bottom(x) * K) }).collect();
    let mut out = image::RgbaImage::new(pw, ph);
    for (x, y, p) in out.enumerate_pixels_mut() {
        let cover = spans[(x * SUB) as usize..((x + 1) * SUB) as usize].iter().map(|(a, b)| (b.min(y as f32 + 1.) - a.max(y as f32)).clamp(0., 1.)).sum::<f32>() / SUB as f32;
        let (c, a) = color(x, y);
        let v = |c: f32| (c.clamp(0., 1.) * 255.).round() as u8;
        *p = image::Rgba([v(c[2]), v(c[1]), v(c[0]), v(a * cover)]);
    }
    Arc::new(RenderImage::new(vec![image::Frame::new(out)]))
}

/// The art `key` names, filling its card: the middle of it, never stretched.
fn source(key: &Key, cloth: Hsla) -> Option<image::RgbImage> {
    let (pw, ph) = ((key.w as f32 * K) as u32, (key.h as f32 * K) as u32);
    if key.art.starts_with('#') {
        // a colour: plain, the light from above
        let c = to_px(cloth);
        return Some(image::RgbImage::from_fn(pw, ph, |_, y| image::Rgb(lerp(lerp(c, [1.; 3], 0.10), lerp(c, [0.; 3], 0.10), y as f32 / ph as f32).map(|v| (v * 255.) as u8))));
    }
    let im = match key.art.strip_prefix("art:") {
        Some(name) => crate::pictures::decode_jpeg(crate::assets::get(&format!("folder-covers/{name}.jpg"))?, 4096)?.0,
        None => crate::pictures::shrunk(Path::new(&key.art), 1600).ok()?.0,
    };
    Some(im.resize_to_fill(pw, ph, image::imageops::FilterType::Triangle).into_rgb8())
}

/// How many colours `Baked::sides` has, top to bottom.
const SIDES: usize = 48;
fn bake(key: &Key, cloth: Hsla) -> Option<Baked> {
    let (w, h, dark) = (key.w as f32, key.h as f32, key.dark);
    let im = source(key, cloth)?;
    let hsla = |c: Px, a: f32| Hsla::from(Rgba { r: c[0], g: c[1], b: c[2], a });
    let r = 18.;
    // the back: the picture itself, a breath of the page over it
    let (page, much): (Px, f32) = if dark { ([0.11, 0.11, 0.12], 0.20) } else { ([1.; 3], 0.12) };
    let (tab, body) = (0.40 * w, TAB * h);
    let back = cut(w, h, |x| (stair(x, tab - 22., tab + 14., tab - 6., tab - 2.) * body + corner(x, r) + corner(w - x, r)).min(h / 2.), |x| h - corner(x, r) - corner(w - x, r),
        |x, y| (lerp(px_at(&im, x, y), page, much), 1.));
    // the front: frosted glass over all that, so the same picture run together, the front paper a pale
    // haze in it, clearing downwards to the plain ground the name is on
    let sheet: Px = if dark { [0.17, 0.17, 0.18] } else { [1.; 3] };
    let mut behind = im.clone();
    if key.paper {
        let (l, rt, t) = ((0.10 * w * K) as u32, (0.90 * w * K) as u32, (0.16 * h * K) as u32);
        for (x, y, p) in behind.enumerate_pixels_mut() { if x >= l && x < rt && y >= t { *p = image::Rgb(lerp(p.0.map(|v| v as f32 / 255.), sheet, 0.42).map(|v| (v * 255.) as u8)); } }
    }
    let behind = mist(&behind);
    let ground: Px = if dark { [0.055, 0.057, 0.066] } else { [0.985, 0.985, 0.99] };
    let (y0, step) = (YL * h, 0.44 * w);
    let fh = h - y0;
    let clear = |x: u32, y: u32| {
        let t = y as f32 / (fh * K);
        lerp(px_at(&behind, x, (y + (y0 * K) as u32).min(im.height() - 1)), ground, if dark { 0.30 + 0.62 * smooth(0.0, 0.72, t) } else { 0.20 + 0.72 * smooth(0.0, 0.70, t) })
    };
    let front = cut(w, fh, |x| stair(x, step - 16., step + 26., step + 6., step + 6.) * (YR - YL) * h + corner(x, r) + corner(w - x, r), |x| fh - corner(x, r) - corner(w - x, r), |x, y| (clear(x, y), 1.));
    let sides = (0..SIDES).map(|k| { let y = ((k as f32 + 0.5) / SIDES as f32 * fh * K) as u32; [clear(4, y), clear(im.width().saturating_sub(5), y)].map(|c| hsla(c, 1.)) }).collect();
    let ink = if dark { (hsla([1.; 3], 0.96), hsla([1.; 3], 0.62)) } else { (hsla([0.09, 0.09, 0.10], 1.), hsla([0.09, 0.09, 0.10], 0.62)) };
    Some(Baked { back, front, sides: Arc::new(sides), ink })
}

/// The front's top edge, left and right of its step, of the card's height (`Pose::yl`, `yr` at rest).
pub(crate) const YL: f32 = 0.49;
pub(crate) const YR: f32 = 0.54;

/// The panel asks to be shut.
pub(crate) struct Shut;

/// 设置封面, hung beside the folder's card, which is its preview: every choice is there at once.
pub(crate) struct CoverPanel {
    dir: PathBuf,
    /// The card it hangs beside.
    at: Bounds<Pixels>,
    focus: FocusHandle,
    /// The folder's own first pictures, by name.
    own: Vec<String>,
}
impl EventEmitter<Shut> for CoverPanel {}

impl CoverPanel {
    pub(crate) fn new(dir: PathBuf, at: Bounds<Pixels>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let mut own: Vec<String> = std::fs::read_dir(&dir).into_iter().flatten().flatten().filter(|e| e.path().extension().and_then(|x| x.to_str()).is_some_and(|x| EXTS.contains(&x.to_lowercase().as_str())))
            .filter_map(|e| e.file_name().into_string().ok()).filter(|n| !n.starts_with('.')).collect();
        own.sort();
        own.truncate(4);
        CoverPanel { dir, at, focus, own }
    }

    fn change(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut FolderCover)) {
        let mut c = of(&self.dir).map_or_else(FolderCover::default, |c| (*c).clone());
        f(&mut c);
        set(&self.dir, Some(c));
        cx.refresh_windows();
    }

    /// 选择图片…: the file is copied into the folder, hidden, so the cover goes where the folder goes.
    fn pick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picked = crate::devtools::take_pick();
        let prompt = picked.is_none().then(|| cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some(tr("选择", "Choose").into()), extensions: Some(EXTS.map(SharedString::from).to_vec()) }));
        cx.spawn_in(window, async move |this, cx| {
            let paths = match prompt { Some(p) => p.await.ok().and_then(Result::ok).flatten(), None => picked };
            let Some(path) = paths.and_then(|p| p.into_iter().next()) else { return };
            let _ = this.update(cx, |p, cx| {
                let stamp = web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
                let name = format!(".cover-{stamp}.{}", path.extension().and_then(|x| x.to_str()).unwrap_or("jpg").to_lowercase());
                match fdl_core::vfs::read(&path).and_then(|b| fdl_core::vfs::write(p.dir.join(&name), b)) {
                    Ok(()) => p.change(cx, |c| { c.picture = name }),
                    Err(e) => eprintln!("folder cover: {}: {e}", path.display()),
                }
            });
        }).detach();
    }
}

fn section(name: &'static str) -> Div { div().text_size(px(12.)).line_height(px(16.)).text_color(color::muted_foreground()).child(name) }

impl Render for CoverPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = of(&self.dir);
        let c = now.as_deref().cloned().unwrap_or_default();
        let tile = |on: bool| if on { color::ring() } else { color::border() };
        let colors = div().flex().justify_between().children(COLORS.iter().map(|&(name, v)| Swatch::new(SharedString::from(format!("cover-c-{name}")), rgb(v).into()).selected(c.picture.is_empty() && c.color == name)
            .on_click(cx.listener(move |p, _, _, cx| p.change(cx, |c| { c.color = name.into(); c.picture.clear(); })))));
        let pictures: Vec<String> = self.own.iter().cloned().chain(ARTS.iter().map(|a| format!("art:{a}"))).collect();
        let pictures = div().grid().grid_cols(6).gap(px(8.)).children(pictures.into_iter().map(|pic| {
            let on = c.picture == pic;
            div().id(SharedString::from(format!("cover-p-{pic}"))).relative().h(px(58.)).rounded(px(8.)).cursor(crate::design::CONTROL_CURSOR)
                .children(art(&pic, &self.dir, 58.).map(|a| a.size_full().rounded(px(8.))))
                .child(div().absolute().inset_0().rounded(px(8.)).when(on, |d| d.border_2()).when(!on, |d| d.border_1()).border_color(tile(on)))
                .on_click(cx.listener(move |p, _, _, cx| { let pic = pic.clone(); p.change(cx, |c| c.picture = pic) })).into_any_element()
        }));
        let group = |name, el: Div| div().flex().flex_col().gap(px(8.)).child(section(name)).child(el);
        let card = Popover::new("folder-cover").padded().w(px(356.))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|_, ev: &KeyDownEvent, _, cx| if ev.keystroke.key == "escape" { cx.stop_propagation(); cx.emit(Shut) }))
            .on_mouse_down_out(cx.listener(|_, _, _, cx| cx.emit(Shut)))
            .child(div().flex().items_center().justify_between().h(px(24.)).child(div().font_weight(FontWeight::MEDIUM).child(tr("文件夹封面", "Folder Cover")))
                .when(now.is_some(), |d| d.child(Button::ghost("cover-remove").sized(ButtonSize::Sm).label(tr("移除", "Remove")).on_click(cx.listener(|p, _, _, cx| { set(&p.dir, None); cx.refresh_windows(); })))))
            .child(group(tr("颜色", "Color"), colors))
            .child(group(tr("图片", "Picture"), pictures).child(Button::outline("cover-pick").sized(ButtonSize::Sm).label(tr("选择图片…", "Choose Picture…")).on_click(cx.listener(|p, _, window, cx| p.pick(window, cx)))));

        deferred(crate::design::beside(self.at, 12., false).child(card)).with_priority(crate::design::layer::MENU)
    }
}
