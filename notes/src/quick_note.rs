use gpui::*;

/// What a global shortcut does, by its id (1 a new note, 2 the last one, 3 the app shown or hidden),
/// as the window's side says when it installs them (`app::quick_note::install`).
#[cfg(target_os = "macos")]
pub(crate) static PRESSED: std::sync::OnceLock<fn(u32, &mut App)> = std::sync::OnceLock::new();

actions!(quick_note, [QuickNew]);

#[cfg(target_os = "macos")]
#[derive(Default)]
pub(crate) struct LastDocument(pub(crate) Option<String>);
#[cfg(target_os = "macos")]
impl Global for LastDocument {}
#[cfg(target_os = "macos")]
pub fn used(id: &str, cx: &mut App) { cx.set_global(LastDocument(Some(id.into()))); }
#[cfg(not(target_os = "macos"))]
pub fn used(_: &str, _: &mut App) {}

/// What a window opened from a main window (在新窗口中打开) takes from it: its size, and its
/// sidebar, open (how wide) or not. The new window's own sidebar is its own afterwards.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Opener { pub size: [f32; 2], pub sidebar: Option<f32> }

/// Whose size a window's frame is written down as when it changes (`remember`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Frame {
    /// The main window: its size and its spot (`window_size`, `window_origin`).
    Main,
    /// 快速笔记 / 快捷新建: `quick_note_size`.
    Quick,
    /// A document in a window of its own: sized after the main window it was opened from; its own
    /// size is written down too (#572).
    Document,
}

/// A new window's sidebar, open or not and how wide: the opener's; nothing to go by, closed at
/// `width` (the last one dragged to).
pub(crate) fn new_window_sidebar(opener: Option<Opener>, width: f32) -> (bool, f32) {
    match opener.and_then(|o| o.sidebar) { Some(w) => (true, w), None => (false, width) }
}

/// A new window's size: a document's that of the main window it was opened from, else the main
/// window's last (`main`); a quick note's its own last (`quick`), first 640 × 800.
pub(crate) fn new_window_size(document: bool, opener: Option<Opener>, main: [f32; 2], quick: Option<[f32; 2]>) -> [f32; 2] {
    if document { opener.map_or(main, |o| o.size) } else { quick.unwrap_or([640., 800.]) }
}

#[cfg(target_os = "macos")]
pub(crate) mod hotkey {
    use super::*;
    use std::{cell::RefCell, ffi::c_void, ptr};
    type Ref = *mut c_void;
    #[repr(C)] struct EventType { class: u32, kind: u32 }
    #[repr(C)] struct HotkeyId { signature: u32, id: u32 }
    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" {
        fn GetApplicationEventTarget() -> Ref;
        fn GetEventKind(event: Ref) -> u32;
        fn GetEventParameter(event: Ref, name: u32, kind: u32, actual: *mut u32, size: usize, actual_size: *mut usize, data: Ref) -> i32;
        fn InstallEventHandler(target: Ref, handler: unsafe extern "C" fn(Ref, Ref, Ref) -> i32, count: u32, types: *const EventType, data: Ref, out: *mut Ref) -> i32;
        fn RegisterEventHotKey(key: u32, modifiers: u32, id: HotkeyId, target: Ref, options: u32, out: *mut Ref) -> i32;
        fn UnregisterEventHotKey(key: Ref) -> i32;
    }
    thread_local! { static KEY: RefCell<(Ref, String)> = const { RefCell::new((ptr::null_mut(), String::new())) }; static LAST_KEY: RefCell<(Ref, String)> = const { RefCell::new((ptr::null_mut(), String::new())) }; static TOGGLE_KEY: RefCell<(Ref, String)> = const { RefCell::new((ptr::null_mut(), String::new())) }; static HELD: RefCell<[bool; 3]> = const { RefCell::new([false; 3]) }; static APP: RefCell<Option<AsyncApp>> = const { RefCell::new(None) }; }
    unsafe extern "C" fn pressed(_: Ref, event: Ref, _: Ref) -> i32 {
        let mut id = HotkeyId { signature: 0, id: 0 };
        if unsafe { GetEventParameter(event, u32::from_be_bytes(*b"----"), u32::from_be_bytes(*b"hkid"), ptr::null_mut(), std::mem::size_of::<HotkeyId>(), ptr::null_mut(), &mut id as *mut _ as Ref) } != 0 || id.signature != u32::from_be_bytes(*b"FlNt") || !(1..=3).contains(&id.id) { return -9874; }
        let release = unsafe { GetEventKind(event) } == 6;
        let repeated = HELD.with(|held| { let mut held = held.borrow_mut(); let old = held[(id.id - 1) as usize]; held[(id.id - 1) as usize] = !release; old });
        if release || repeated { return 0; }
        APP.with(|app| {
            if let Some(cx) = app.borrow().clone() {
                cx.foreground_executor().clone().spawn(async move { cx.update(|cx| if let Some(pressed) = PRESSED.get() { pressed(id.id, cx) }); }).detach();
            }
        });
        0
    }
    pub fn suspend() {
        HELD.with(|h| *h.borrow_mut() = [false; 3]);
        for slot in [&KEY, &LAST_KEY, &TOGGLE_KEY] { slot.with(|k| { let mut k = k.borrow_mut(); if !k.0.is_null() { unsafe { UnregisterEventHotKey(k.0); } } *k = (ptr::null_mut(), String::new()); }); }
    }
    /// Hotkey `id` (1 快速笔记, 2 打开上次的文档, 3 显示 / 隐藏 Halo notes) on `combo`; an empty `combo` turns it off.
    pub fn install(cx: &mut App, id: u32, code: u32, modifiers: u32, combo: &str) -> Result<(), i32> {
        let slot = match id { 2 => &LAST_KEY, 3 => &TOGGLE_KEY, _ => &KEY };
        if slot.with(|k| k.borrow().1 == combo) { return Ok(()); }
        unsafe {
            let target = GetApplicationEventTarget();
            if APP.with(|a| a.borrow().is_none()) {
                let events = [EventType { class: u32::from_be_bytes(*b"keyb"), kind: 5 }, EventType { class: u32::from_be_bytes(*b"keyb"), kind: 6 }];
                let mut handler = ptr::null_mut();
                let status = InstallEventHandler(target, pressed, 2, events.as_ptr(), ptr::null_mut(), &mut handler);
                if status != 0 { return Err(status); }
                APP.with(|app| *app.borrow_mut() = Some(cx.to_async()));
            }
            let mut key = ptr::null_mut();
            if !combo.is_empty() {
                let status = RegisterEventHotKey(code, modifiers, HotkeyId { signature: u32::from_be_bytes(*b"FlNt"), id }, target, 0, &mut key);
                if status != 0 { return Err(status); }
            }
            slot.with(|k| { let mut k = k.borrow_mut(); if !k.0.is_null() { UnregisterEventHotKey(k.0); } *k = (key, combo.into()); });
            Ok(())
        }
    }
}

/// Why each global hotkey (快速笔记, 打开上次的文档, 显示 / 隐藏 Halo notes) isn't registered, if it failed.
pub(crate) static HOTKEY_ERROR: std::sync::Mutex<[Option<String>; 3]> = std::sync::Mutex::new([None, None, None]);
pub fn hotkey_error(id: u32) -> Option<String> { HOTKEY_ERROR.lock().unwrap()[id as usize - 1].clone() }

/// Window sizes seen this session (quick note and main), saved on quit.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Sizes { pub(crate) quick: Option<[f32; 2]>, document: Option<[f32; 2]>, pub(crate) main: Option<[f32; 2]>, main_pos: Option<([f32; 2], Option<String>)>, main_maximized: Option<bool> }
impl Global for Sizes {}
pub fn remember(window: &Window, frame: Frame, cx: &mut App) {
    // Windows and Linux reopen a window that was maximized maximized, the frame it restores to
    // written down as a windowed one's (a full screen one is left as it was before).
    let (bounds, maximized) = match window.window_bounds() {
        WindowBounds::Windowed(b) => (b, false),
        WindowBounds::Maximized(b) if cfg!(not(target_os = "macos")) => (b, true),
        _ => return,
    };
    // The display's UUID: a `DisplayId` is only meaningful inside one
    // run, so it cannot be the thing we write down.
    let display = if frame == Frame::Main { window.display(cx).and_then(|d| d.uuid().ok()).map(|u| u.to_string()) } else { None };
    let sizes = cx.try_global::<Sizes>().cloned().unwrap_or_default();
    let mut sizes = remembered(sizes, frame, bounds, display);
    if frame == Frame::Main { sizes.main_maximized = Some(maximized) }
    cx.set_global(sizes);
}
/// `sizes` with a window's new frame written down as its `frame` says.
pub(crate) fn remembered(mut sizes: Sizes, frame: Frame, bounds: gpui::Bounds<Pixels>, display: Option<String>) -> Sizes {
    let s = [f32::from(bounds.size.width), f32::from(bounds.size.height)];
    // A frame no window can have (none, a minimized one's) is not written down.
    if sane(s).is_none() || !(f32::from(bounds.origin.x).is_finite() && f32::from(bounds.origin.y).is_finite()) { return sizes }
    match frame {
        Frame::Quick => sizes.quick = Some(s),
        Frame::Main => { sizes.main = Some(s); sizes.main_pos = Some(([f32::from(bounds.origin.x), f32::from(bounds.origin.y)], display)); }
        Frame::Document => sizes.document = Some(s),
    }
    sizes
}
pub fn persist(cx: &mut App) {
    let (Some(sizes), Some(store)) = (cx.try_global::<Sizes>().cloned(), cx.try_global::<crate::shared_store::SharedStore>()) else { return };
    let mut settings = store.settings();
    if sizes.quick.is_some() { settings.quick_note_size = sizes.quick }
    if sizes.document.is_some() { settings.document_window_size = sizes.document }
    if sizes.main.is_some() { settings.window_size = sizes.main }
    if let Some((o, d)) = sizes.main_pos { settings.window_origin = Some(o); settings.window_display = d; }
    if let Some(m) = sizes.main_maximized { settings.window_maximized = m }
    if let Err(e) = store.save_settings(&settings) { eprintln!("无法保存窗口尺寸：{e}"); }
}

/// The main window's frame, and the display whose corner it is measured from:
/// the remembered spot clamped into that display's work area (clear of the menu
/// bar and Dock), else centred in the primary display's (#253). Before there is
/// a library there is nothing remembered, and the first window's size centres
/// in the same area.
pub fn main_window_bounds(cx: &App) -> (Option<DisplayId>, gpui::Bounds<Pixels>) {
    let wanted = main_window_size(cx);
    let saved = cx.try_global::<crate::shared_store::SharedStore>().map(|s| s.settings());
    let display = saved.as_ref().and_then(|s| s.window_display.as_deref())
        .and_then(|uuid| cx.displays().into_iter().find(|d| d.uuid().ok().is_some_and(|u| u.to_string() == uuid)))
        .or_else(|| cx.primary_display());
    let Some(display) = display else { return (None, gpui::Bounds { origin: point(px(0.), px(0.)), size: wanted }) };
    let usable = display.visible_bounds();
    let size = wanted.min(&usable.size);
    // A spot written down with a size no window has (a closing window's, before 0.2.2) is as bad: centred.
    let mut bounds = match saved.as_ref().filter(|s| s.window_size.and_then(sane).is_some()).and_then(|s| s.window_origin) {
        Some(o) => gpui::Bounds { origin: point(px(o[0]), px(o[1])), size },
        None => Bounds::centered_at(usable.center(), size),
    };
    // The Dock may sit somewhere else since the position was saved, or the
    // display changed; pull the frame back inside the work area.
    let clamp = |o: Pixels, low: Pixels, high: Pixels| px(f32::from(o).max(f32::from(low)).min(f32::from(high)));
    bounds.origin.x = clamp(bounds.origin.x, usable.origin.x, usable.right() - bounds.size.width);
    bounds.origin.y = clamp(bounds.origin.y, usable.origin.y, usable.bottom() - bounds.size.height);
    (Some(display.id()), bounds)
}

/// Whether the main window closed maximized (Windows, Linux), so it opens so again.
pub fn main_window_maximized(cx: &App) -> bool {
    cfg!(not(target_os = "macos")) && cx.try_global::<crate::shared_store::SharedStore>().is_some_and(|s| s.settings().window_maximized)
}

/// The main window's size: last used, or 1280 × 800 (also before there is a library, or when
/// what was written down is no size a window can have).
pub fn main_window_size(cx: &App) -> gpui::Size<Pixels> {
    let s = cx.try_global::<crate::shared_store::SharedStore>().and_then(|s| s.settings().window_size).and_then(sane).unwrap_or_else(|| first_window_size(cx));
    size(px(s[0].max(480.)), px(s[1].max(480.)))
}

/// A remembered window size, if a window can have it: about as large as the smallest one (480 × 480,
/// `window_min_size`) and a number. Anything else (a frame taken from a window not yet placed or
/// minimized, a hand-edited file) means the default instead of a sliver.
pub(crate) fn sane(s: [f32; 2]) -> Option<[f32; 2]> { s.iter().all(|v| v.is_finite() && *v >= 400. && *v <= 100_000.).then_some(s) }

/// The first window, before the user has sized one: 1280×800. At 16:10 the
/// first-launch film fills it with little cropped, and the 280pt sidebar
/// leaves the notes 1000. A screen too small for it gets the same shape,
/// shrunk to leave room for the menu bar and the Dock.
/// `HALO_NOTES_WINDOW=1280x800` sets it instead, for previews at a given size.
fn first_window_size(cx: &App) -> [f32; 2] {
    if let Some((w, h)) = std::env::var("HALO_NOTES_WINDOW").ok().and_then(|v| { let (w, h) = v.split_once('x')?; Some((w.parse().ok()?, h.parse().ok()?)) }) { return [w, h] }
    let Some(d) = cx.primary_display().map(|d| d.bounds().size) else { return [1280., 800.] };
    let k = ((f32::from(d.width) - 40.) / 1280.).min(f32::from(d.height) * 0.84 / 800.).min(1.);
    [(1280. * k).round(), (800. * k).round()]
}

pub fn suspend_hotkey() { #[cfg(target_os = "macos")] hotkey::suspend(); *HOTKEY_ERROR.lock().unwrap() = [None, None, None]; }

#[cfg(test)]
mod tests {
    use super::{Frame, Opener, Sizes, new_window_sidebar, new_window_size, remembered};
    use gpui::{point, px, size};
    const MAIN: [f32; 2] = [1280., 800.];

    #[test]
    fn a_document_window_takes_the_main_windows_size() {
        let opener = Opener { size: [1500., 900.], sidebar: None };
        // the main window it was opened from, else the main window's last; never the quick note's
        assert_eq!(new_window_size(true, Some(opener), MAIN, Some([640., 800.])), [1500., 900.]);
        assert_eq!(new_window_size(true, None, MAIN, Some([640., 800.])), MAIN);
        // a quick note keeps its own
        assert_eq!(new_window_size(false, Some(opener), MAIN, Some([700., 600.])), [700., 600.]);
        assert_eq!(new_window_size(false, None, MAIN, None), [640., 800.]);
    }

    #[test]
    fn a_document_window_takes_the_main_windows_sidebar() {
        let open = Opener { size: MAIN, sidebar: Some(320.) };
        assert_eq!(new_window_sidebar(Some(open), 280.), (true, 320.));
        assert_eq!(new_window_sidebar(Some(Opener { sidebar: None, ..open }), 280.), (false, 280.));
        // opened from no main window (a global shortcut, a file from Finder): closed, as before
        assert_eq!(new_window_sidebar(None, 280.), (false, 280.));
    }

    #[test]
    fn only_its_own_kind_of_window_writes_a_size_down() {
        let at = |x: f32, w: f32| gpui::Bounds { origin: point(px(x), px(40.)), size: size(px(w), px(700.)) };
        let start = Sizes { quick: Some([640., 800.]), document: None, main: Some(MAIN), main_pos: Some(([10., 20.], Some("d".into()))), main_maximized: None };
        // a document's window resized or moved: its own size, neither the quick note's nor the main window's frame (#572)
        assert_eq!(remembered(start.clone(), Frame::Document, at(300., 900.), None), Sizes { document: Some([900., 700.]), ..start.clone() });
        let quick = remembered(start.clone(), Frame::Quick, at(300., 900.), None);
        assert_eq!((quick.quick, quick.main, quick.main_pos.clone()), (Some([900., 700.]), start.main, start.main_pos.clone()));
        let main = remembered(start.clone(), Frame::Main, at(300., 1000.), Some("e".into()));
        assert_eq!((main.quick, main.main, main.main_pos), (start.quick, Some([1000., 700.]), Some(([300., 40.], Some("e".into())))));
    }

    #[test]
    fn a_size_no_window_can_have_is_neither_kept_nor_used() {
        let start = Sizes { quick: Some([640., 800.]), document: None, main: Some(MAIN), main_pos: Some(([10., 20.], None)), main_maximized: None };
        // a frame from a window not placed yet, or minimized, leaves the last good one
        for w in [0., 1., 160., f32::NAN, f32::INFINITY] {
            let b = gpui::Bounds { origin: point(px(-32000.), px(-32000.)), size: size(px(w), px(w)) };
            assert_eq!(remembered(start.clone(), Frame::Main, b, None), start);
            assert_eq!(super::sane([w, 800.]), None);
        }
        assert_eq!(super::sane([480., 480.]), Some([480., 480.]));
        assert_eq!(super::sane([2560., 1440.]), Some([2560., 1440.]));
    }
}
