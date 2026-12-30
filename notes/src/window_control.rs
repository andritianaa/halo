//! `halo-note --cli window`: the CLI brings Halo notes forward, sizes and places its windows and reads where they
//! are, through `fdl_core::control` (a socket or pipe only this user opens; never a `halonotes://`
//! link, which any web page can open). Requests wait for the main thread; each answer is the
//! window as it is after the change (or every window, for `status`).

use std::time::Duration;

use gpui::*;
use serde_json::{Value, json};

type Request = (Value, std::sync::mpsc::Sender<Value>);

/// Requests from the listening thread, and the main thread's waker for them.
static QUEUE: std::sync::Mutex<Vec<Request>> = std::sync::Mutex::new(Vec::new());
static WAKER: std::sync::Mutex<Option<std::task::Waker>> = std::sync::Mutex::new(None);

/// The next request, waiting without waking the app until one comes.
fn next() -> impl std::future::Future<Output = Request> {
    std::future::poll_fn(|t| {
        if let Ok(mut q) = QUEUE.lock() && !q.is_empty() { return std::task::Poll::Ready(q.remove(0)); }
        if let Ok(mut w) = WAKER.lock() { *w = Some(t.waker().clone()); }
        // one that came while the waker was stored
        match QUEUE.lock() { Ok(mut q) if !q.is_empty() => std::task::Poll::Ready(q.remove(0)), _ => std::task::Poll::Pending }
    })
}

/// Starts listening; the notes go when the app quits.
pub fn listen(cx: &mut App) {
    let served = fdl_core::control::serve(move |r| {
        let (tx, rx) = std::sync::mpsc::channel();
        let Ok(mut q) = QUEUE.lock() else { return fail("gone", "Halo notes is quitting") };
        q.push((r, tx));
        drop(q);
        if let Some(w) = WAKER.lock().ok().and_then(|mut w| w.take()) { w.wake(); }
        rx.recv_timeout(Duration::from_secs(10)).unwrap_or_else(|_| fail("busy", "Halo notes did not answer in time"))
    });
    if let Err(e) = served { crate::logging::write(&format!("halo-note --cli window: no control channel: {e}")); return; }
    cx.on_app_quit(|_| { fdl_core::control::stop(); async {} }).detach();
    cx.spawn(async move |cx| {
        loop {
            let (r, tx) = next().await;
            let done = cx.update(|cx| act(&r, cx));
            // Moves and sizes land a moment later (the platform's own run loop): look then.
            let answer = match done {
                Ok(Some(at)) => { cx.background_executor().timer(Duration::from_millis(250)).await; cx.update(|cx| describe(at, cx)) }
                Ok(None) => cx.update(|cx| {
                    let list: Vec<Value> = windows(cx).into_iter().enumerate().filter_map(|(i, w)| window_json(i, w, cx)).collect();
                    let screens: Vec<Value> = screens(cx).iter().enumerate().map(|(i, d)| json!({ "screen": i + 1, "width": round(d.bounds().size.width), "height": round(d.bounds().size.height), "main": cx.primary_display().is_some_and(|p| p.id() == d.id()) })).collect();
                    json!({ "windows": list, "screens": screens })
                }),
                Err(e) => e,
            };
            let _ = tx.send(answer);
        }
    }).detach();
}

/// Logical pixels to a tenth.
fn round(p: Pixels) -> f32 { (p.as_f32() * 10.).round() / 10. }

fn fail(code: &str, message: impl Into<String>) -> Value { json!({ "error": { "code": code, "message": message.into() } }) }

/// The windows, the front one first.
fn windows(cx: &App) -> Vec<AnyWindowHandle> {
    let all = cx.windows();
    let mut out: Vec<AnyWindowHandle> = cx.window_stack().unwrap_or_default().into_iter().filter(|w| all.contains(w)).collect();
    if let Some(a) = cx.active_window() && !out.contains(&a) { out.insert(0, a); }
    let rest: Vec<AnyWindowHandle> = all.into_iter().filter(|w| !out.contains(w)).collect();
    out.extend(rest);
    out
}

/// The displays as `halo-note --cli window` numbers them: the main one 1, then left to right, top to bottom.
fn screens(cx: &App) -> Vec<std::rc::Rc<dyn PlatformDisplay>> {
    let main = cx.primary_display().map(|d| d.id());
    let mut all = cx.displays();
    all.sort_by(|a, b| (Some(a.id()) != main).cmp(&(Some(b.id()) != main)).then(a.bounds().origin.x.as_f32().total_cmp(&b.bounds().origin.x.as_f32())).then(a.bounds().origin.y.as_f32().total_cmp(&b.bounds().origin.y.as_f32())));
    all
}

fn window_json(i: usize, w: AnyWindowHandle, cx: &mut App) -> Option<Value> {
    let screens = screens(cx);
    w.update(cx, |_, window, cx| {
        let b = window.bounds();
        let display = window.display(cx);
        let screen = display.as_ref().and_then(|d| screens.iter().position(|s| s.id() == d.id())).map(|n| n + 1);
        let at = window.position_on_display();
        let n = round;
        json!({
            "window": i + 1, "id": w.window_id().as_u64(), "title": window.window_title(), "front": i == 0 && window.is_window_active(),
            "x": at.map(|p| n(p.x)), "y": at.map(|p| n(p.y)), "width": n(b.size.width), "height": n(b.size.height),
            "screen": screen, "screen_size": display.map(|d| json!({ "width": n(d.bounds().size.width), "height": n(d.bounds().size.height) })),
            "fullscreen": window.is_fullscreen(), "maximized": window.is_maximized(),
        })
    }).ok()
}

fn describe(w: AnyWindowHandle, cx: &mut App) -> Value {
    let i = windows(cx).iter().position(|x| *x == w).unwrap_or(0);
    window_json(i, w, cx).map(|v| json!({ "window": v })).unwrap_or_else(|| fail("gone", "the window closed"))
}

/// What a request asks, done: Some(the window) to describe once it settles, None for `status`.
fn act(r: &Value, cx: &mut App) -> Result<Option<AnyWindowHandle>, Value> {
    if r["op"] != "window" { return Err(fail("bad_request", format!("unknown request {}", r["op"]))); }
    let action = r["action"].as_str().unwrap_or("status");
    let all = windows(cx);
    if all.is_empty() && action == "front" { crate::open_main_window(false, None, cx); cx.activate(true); return Ok(windows(cx).first().copied()); }
    let target = match r["window"].as_str().filter(|s| !s.is_empty()) {
        None if action == "status" => return Ok(None),
        None => all.first().copied().ok_or_else(|| fail("no_window", "Halo notes has no window open").hint("halo-note --cli window front opens one"))?,
        Some(spec) => pick(spec, &all, cx)?,
    };
    if action == "status" { return Ok(Some(target)); }
    let screens = screens(cx);
    let num = |k: &str| r[k].as_f64().map(|v| v as f32);
    let screen = match r["screen"].as_u64() {
        None => None,
        Some(n) => Some(screens.get((n as usize).wrapping_sub(1)).map(|d| d.id()).ok_or_else(|| fail("bad_args", format!("no screen {n}: there {}", if screens.len() == 1 { "is 1".to_string() } else { format!("are {}", screens.len()) })))?),
    };
    let done = target.update(cx, |_, window, cx| -> Result<(), Value> {
        if matches!(action, "maximize" | "size" | "move" | "center") && window.is_fullscreen() {
            return Err(fail("bad_state", "the window is full screen").hint("halo-note --cli window fullscreen --exit first"));
        }
        match action {
            "front" => { window.activate_window(); cx.activate(true); }
            "fullscreen" => { if window.is_fullscreen() == r["exit"].as_bool().unwrap_or(false) { window.toggle_fullscreen(); } }
            "maximize" => { if !window.is_maximized() { window.zoom_window(); } }
            "minimize" => window.minimize_window(),
            "size" => {
                let (Some(w), Some(h)) = (num("width"), num("height")) else { return Err(fail("bad_args", "size needs a width and a height")) };
                window.resize(size(px(w), px(h)));
            }
            "move" | "center" => {
                let display = match screen { Some(id) => cx.find_display(id), None => window.display(cx) };
                let to = if action == "move" {
                    let (Some(x), Some(y)) = (num("x"), num("y")) else { return Err(fail("bad_args", "move needs x,y")) };
                    point(px(x), px(y))
                } else {
                    let d = display.ok_or_else(|| fail("no_screen", "no screen to center on"))?;
                    let (all, free, me) = (d.bounds(), d.visible_bounds(), window.bounds().size);
                    point(free.origin.x - all.origin.x + (free.size.width - me.width).max(px(0.)) / 2., free.origin.y - all.origin.y + (free.size.height - me.height).max(px(0.)) / 2.)
                };
                if !window.move_to(to, screen) {
                    return Err(fail("unsupported", "this system does not let an app place its windows (Wayland)").hint("move and center the window yourself; size, fullscreen, maximize and minimize work"));
                }
            }
            a => return Err(fail("bad_args", format!("unknown window action {a:?}"))),
        }
        Ok(())
    }).map_err(|_| fail("gone", "the window closed"))?;
    done.map(|_| Some(target))
}

/// `--window`: its number as `status` lists them (1 the front one), its id, or words of its title.
fn pick(spec: &str, all: &[AnyWindowHandle], cx: &mut App) -> Result<AnyWindowHandle, Value> {
    if let Ok(n) = spec.parse::<usize>() {
        if let Some(w) = n.checked_sub(1).and_then(|i| all.get(i)) { return Ok(*w); }
        if let Some(w) = all.iter().find(|w| w.window_id().as_u64() == n as u64) { return Ok(*w); }
        return Err(fail("not_found", format!("no window {n}: {} open", all.len())).hint("halo-note --cli window status lists them"));
    }
    let low = spec.to_lowercase();
    let hits: Vec<AnyWindowHandle> = all.iter().copied().filter(|w| w.update(cx, |_, window, _| window.window_title().to_lowercase().contains(&low)).unwrap_or(false)).collect();
    match hits.as_slice() {
        [w] => Ok(*w),
        [] => Err(fail("not_found", format!("no window's title has {spec:?}")).hint("halo-note --cli window status lists them")),
        many => Err(fail("ambiguous", format!("{} windows' titles have {spec:?}", many.len())).hint("pick one by its number from halo-note --cli window status")),
    }
}

trait Hint { fn hint(self, h: &str) -> Value; }
impl Hint for Value { fn hint(mut self, h: &str) -> Value { self["error"]["hint"] = json!(h); self } }
