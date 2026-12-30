//! `halo-note --cli window`: Halo notes's windows from the command line — bring it forward, full screen, center,
//! size, place, maximize, minimize, and where they are. Through `fdl_core::api::sync::control`, the running
//! app's own channel (never a `halonotes://` link a web page could open too); `front` starts Halo notes
//! when it is not running.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use fdl_core::api::sync::control::{self, Instance};
use serde_json::{Value, json};

use crate::Args;
use crate::fail::{R, fail};

pub fn window(a: &Args, out: &mut String) -> R<()> {
    let action = a.pos.first().map(String::as_str).unwrap_or("status");
    let mut req = json!({ "op": "window", "action": action });
    if let Some(w) = a.get("window") { req["window"] = json!(w); }
    match action {
        "front" | "center" | "maximize" | "minimize" | "status" => { if a.pos.len() > 1 { return Err(fail("usage", format!("halo-note --cli window {action} takes no {:?}", a.pos[1]))); } }
        "fullscreen" => { if a.has("exit") { req["exit"] = json!(true); } }
        "size" => {
            let (w, h) = pair(a.pos.get(1).map(String::as_str), &['x', 'X', '×', '*', ','], "size WxH, e.g. 1280x800")?;
            if w < 200. || h < 150. { return Err(fail("bad_args", format!("{w}x{h} is too small for a window")).hint("at least 200x150")); }
            (req["width"], req["height"]) = (json!(w), json!(h));
        }
        "move" => {
            let (x, y) = pair(a.pos.get(1).map(String::as_str), &[','], "move X,Y, e.g. 100,80 (from the screen's top-left)")?;
            (req["x"], req["y"]) = (json!(x), json!(y));
        }
        _ => return Err(fail("usage", format!("unknown window command {action:?}")).hint("halo-note --cli window front|fullscreen [--exit]|center|size WxH|move X,Y [--screen N]|maximize|minimize|status")),
    }
    if let Some(n) = a.get("screen") {
        if !matches!(action, "move" | "center") { return Err(fail("usage", "--screen goes with move and center")); }
        req["screen"] = json!(n.parse::<u64>().ok().filter(|n| *n >= 1).ok_or_else(|| fail("bad_args", format!("--screen {n}: a number from 1 (halo-note --cli window status shows each window's)")))?);
    }
    if a.has("dry-run") { *out += &if a.has("json") { format!("{}\n", json!({ "request": req, "dry_run": true })) } else { format!("would ask Halo notes: {req}\n") }; return Ok(()); }
    // A note whose app no longer listens (killed, its pid since taken by another program) is
    // dropped and the next one asked; with none left, `front` starts Halo notes.
    let v = loop {
        let app = match running() {
            Some(app) => app,
            None if action == "front" => start()?,
            None => return Err(fail("not_running", "Halo notes is not running").hint("halo-note --cli window front starts it")),
        };
        match control::ask(&app, &req, Duration::from_secs(12)) {
            Ok(v) => break v,
            Err(e) if matches!(e.kind(), std::io::ErrorKind::ConnectionRefused | std::io::ErrorKind::NotFound) => control::forget(app.pid),
            Err(e) => return Err(fail("not_running", format!("Halo notes did not answer: {e}")).hint("is it still starting? try again in a moment")),
        }
    };
    if let Some(e) = v.get("error") {
        let mut f = fail(e["code"].as_str().unwrap_or("error").to_string(), e["message"].as_str().unwrap_or_default().to_string());
        if let Some(h) = e["hint"].as_str() { f = f.hint(h); }
        return Err(f);
    }
    if a.has("json") { *out += &format!("{v}\n"); return Ok(()); }
    for w in v.get("windows").and_then(Value::as_array).into_iter().flatten().chain(v.get("window")) { *out += &line(w); }
    if v.get("windows").and_then(Value::as_array).is_some_and(|l| l.is_empty()) { *out += "Halo notes is running with no window open (halo-note --cli window front opens one)\n"; }
    let screens: Vec<String> = v.get("screens").and_then(Value::as_array).into_iter().flatten()
        .map(|d| format!("{} {}×{}{}", d["screen"], n(&d["width"]), n(&d["height"]), if d["main"] == true { " (main)" } else { "" })).collect();
    if !screens.is_empty() { *out += &format!("screens: {}\n", screens.join(", ")); }
    Ok(())
}

/// `1280x800` / `100,80`: two numbers.
fn pair(s: Option<&str>, seps: &[char], usage: &str) -> R<(f64, f64)> {
    let s = s.ok_or_else(|| fail("usage", format!("halo-note --cli window {usage}")))?;
    let mut it = s.splitn(2, |c| seps.contains(&c)).map(|p| p.trim().trim_end_matches("px").parse::<f64>());
    match (it.next(), it.next()) {
        (Some(Ok(a)), Some(Ok(b))) if a.is_finite() && b.is_finite() => Ok((a, b)),
        _ => Err(fail("bad_args", format!("{s:?}: halo-note --cli window {usage}"))),
    }
}

/// A number as a person writes it: 1920, 12.5.
fn n(v: &Value) -> String { v.as_f64().map_or("?".to_string(), |x| if x.fract() == 0. { format!("{}", x as i64) } else { format!("{x}") }) }

/// One window as `status` prints it.
fn line(w: &Value) -> String {
    let num = |k: &str| n(&w[k]);
    let mut s = format!("{}{} {}×{}", w["window"], if w["front"] == true { "*" } else { " " }, num("width"), num("height"));
    if w["x"].is_number() { s += &format!(" at {},{}", num("x"), num("y")); }
    if let Some(n) = w["screen"].as_u64() { s += &format!(" on screen {n}"); }
    if let Some(d) = w["screen_size"].as_object() { s += &format!(" ({}×{})", n(&d["width"]), n(&d["height"])); }
    if w["fullscreen"] == true { s += "  fullscreen"; } else if w["maximized"] == true { s += "  maximized"; }
    if let Some(t) = w["title"].as_str().filter(|t| !t.is_empty()) { s += &format!("  {t:?}"); }
    s + "\n"
}

/// The running Halo notes to ask: one started from beside this `halo-note --cli` first (the installed app's own
/// CLI drives the installed app), else the newest.
fn running() -> Option<Instance> {
    let all = control::instances();
    let here = own_app();
    let same = |i: &Instance| here.as_ref().is_some_and(|h| canonical(&i.exe) == canonical(h));
    all.iter().find(|i| same(i)).or(all.first()).cloned()
}

fn canonical(p: &std::path::Path) -> PathBuf { p.canonicalize().unwrap_or_else(|_| p.to_path_buf()) }

/// The app this `halo-note --cli` came with: `halo_notes` beside it (in Halo notes.app, the install folder, the
/// .tar.gz), this program itself when it is the app run as `halo-note --cli` (Windows' `--cli`, a link on
/// macOS), or the AppImage.
pub(crate) fn own_app() -> Option<PathBuf> {
    if let Some(a) = std::env::var_os("APPIMAGE") { return Some(PathBuf::from(a)); }
    let me = canonical(&std::env::current_exe().ok()?);
    let name = if cfg!(windows) { "halo-note.exe" } else { "halo_notes" };
    if me.file_name().is_some_and(|n| n == name) { return Some(me); }
    let beside = me.parent()?.join(name);
    beside.exists().then_some(beside)
}

/// Starts Halo notes and waits for it to listen.
fn start() -> R<Instance> {
    let before: Vec<u32> = control::instances().iter().map(|i| i.pid).collect();
    let app = own_app();
    // Through the system on macOS, so it starts as an app (in front, in the Dock); a library of
    // the run's own (HALO_NOTES_HOME) needs the environment the system would not pass on.
    let bundle = app.as_ref().and_then(|a| a.ancestors().nth(3).filter(|b| b.extension().is_some_and(|x| x == "app")).map(PathBuf::from));
    let own_env = std::env::var_os("HALO_NOTES_HOME").is_some() || std::env::var_os("HALO_NOTES_FOLDERS").is_some();
    let started = match (&app, &bundle) {
        (_, Some(b)) if cfg!(target_os = "macos") && !own_env => std::process::Command::new("open").arg("-a").arg(b).status().map(|s| s.success()),
        (Some(a), _) => detached(a).map(|_| true),
        (None, _) if cfg!(target_os = "macos") => std::process::Command::new("open").args(["-b", "com.araylab.halonotes"]).status().map(|s| s.success()),
        (None, _) => return Err(fail("not_running", "Halo notes is not running, and this halo-note --cli came without it").hint("start Halo notes yourself, or use the halo-note --cli that comes with it")),
    };
    if !started.unwrap_or(false) { return Err(fail("launch", "could not start Halo notes")); }
    let until = Instant::now() + Duration::from_secs(30);
    while Instant::now() < until {
        if let Some(i) = control::instances().into_iter().find(|i| !before.contains(&i.pid)) { return Ok(i); }
        std::thread::sleep(Duration::from_millis(200));
    }
    Err(fail("launch", "Halo notes was started but did not answer within 30 seconds"))
}

/// The app on its own, not tied to this terminal.
fn detached(app: &std::path::Path) -> std::io::Result<std::process::Child> {
    let mut c = std::process::Command::new(app);
    c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; c.creation_flags(0x0000_0008 | 0x0000_0200); } // DETACHED_PROCESS, CREATE_NEW_PROCESS_GROUP
    #[cfg(unix)]
    { use std::os::unix::process::CommandExt; c.process_group(0); }
    c.spawn()
}
