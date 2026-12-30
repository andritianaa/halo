//! The web build `halo-note --cli mcp --app` serves (PANEL.md, "The web build"), when neither `--web` nor `HALO_NOTES_WEB_DIR`
//! gives one. It is published apart from the packages (scripts/publish-web-panel.sh), so they don't carry its
//! ~33 MB: each build under `https://halo.araylab.com/web-panel/<build>/`, and per *channel* — the panel API
//! (`super::API`) and the library format (`library_paths::FORMAT`) it was built for, `a<API>-f<FORMAT>` — a list
//! `<channel>.json` naming the newest build that fits, with every file's SHA-256 and size. The list is signed
//! with the update key (packaging/update-key.pub; trusted comment `halo-web-panel <channel>`); a file that
//! doesn't match is not kept. Most files have a brotli copy beside them (`<file>.br`, a third: the wasm
//! 26 → 7 MB), fetched instead and unpacked here, several at once (each request waits a second for its
//! first byte through a proxy far away).
//! Fetched once into `<local data>/web-panel/<build>/`, the list kept beside as `<channel>.json`: from then
//! the panel opens offline at once, and each `halo-note --cli mcp --app` looks for a newer build in the background,
//! fetched for the next one (a process keeps serving the build it started with). Started with the server,
//! so it is usually under way, or done, when the panel opens; the panel shows how far it has got (`status`)
//! and can try again.

use fdl_core::api::sync::remote::UreqHttp;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant, SystemTime};

const BASE: &str = "https://halo.araylab.com/web-panel/";
const KEY: &str = match option_env!("HALO_NOTES_UPDATE_PUBKEY") { Some(k) => k, None => include_str!("../../../../packaging/update-key.pub") };
/// Files fetched at once.
const AT_ONCE: usize = 4;
/// Another build's folder is removed once no `halo-note --cli` has served it for this long.
const KEEP: Duration = Duration::from_secs(7 * 24 * 3600);

/// The builds that fit this `halo-note --cli`: `a<panel API>-f<library format>`.
pub fn channel() -> String { format!("a{}-f{}", super::API, fdl_core::api::library::library_paths::FORMAT) }

fn root() -> PathBuf { fdl_core::api::util::app_dirs::local_data_dir().join("web-panel") }

/// A folder holding a web build.
pub fn whole(dir: &Path) -> bool { dir.join("halo_notes.js").is_file() && dir.join("halo_notes_bg.wasm").is_file() }

/// The signature's trusted comment for a channel's list.
fn comment(ch: &str) -> String { format!("halo-web-panel {ch}") }

fn verified(list: &[u8], sig: &str, ch: &str) -> bool {
    let Ok(key) = minisign_verify::PublicKey::decode(KEY.trim()).or_else(|_| minisign_verify::PublicKey::from_base64(KEY.trim())) else { return false };
    minisign_verify::Signature::decode(sig).is_ok_and(|s| s.trusted_comment() == comment(ch) && key.verify(list, &s, false).is_ok())
}

/// The build fetched last for this channel, if it is all here.
fn local() -> Option<PathBuf> {
    let (root, ch) = (root(), channel());
    let list = std::fs::read(root.join(format!("{ch}.json"))).ok()?;
    let sig = std::fs::read_to_string(root.join(format!("{ch}.json.minisig"))).ok()?;
    if !verified(&list, &sig, &ch) { return None }
    let dir = root.join(list_of(&list, &ch).ok()?.build);
    whole(&dir).then_some(dir)
}

#[derive(Clone, Default)]
enum Phase { #[default] Idle, Fetching, Ready(PathBuf), Failed(String) }

/// How the fetch goes: bytes so far of each file (what came, of the copy fetched), and of all.
#[derive(Default)]
struct Progress { phase: Phase, got: Vec<u64>, total: u64, files: usize, done: usize, started: Option<Instant>, checked: bool }

static STATE: Mutex<Progress> = Mutex::new(Progress { phase: Phase::Idle, got: vec![], total: 0, files: 0, done: 0, started: None, checked: false });
static SETTLED: Condvar = Condvar::new();

fn state() -> std::sync::MutexGuard<'static, Progress> { STATE.lock().unwrap_or_else(|e| e.into_inner()) }

/// The build this process serves, if it is here (the first answer stays: a newer one waits for the next process).
pub fn ready() -> Option<PathBuf> {
    let mut s = state();
    if let Phase::Ready(d) = &s.phase { return Some(d.clone()) }
    if matches!(s.phase, Phase::Fetching) { return None }
    let dir = local()?;
    let _ = std::fs::write(dir.join(".used"), b"");
    s.phase = Phase::Ready(dir.clone());
    Some(dir)
}

/// Fetch it in the background unless it is here or under way (again after a failure); when it is here,
/// look once for a newer build, for the next process.
pub fn start() {
    if let Some(serving) = ready() {
        let mut s = state();
        if std::mem::replace(&mut s.checked, true) { return }
        drop(s);
        std::thread::spawn(move || {
            match fetch_now(false) {
                Ok(d) if d != serving => eprintln!("halo-note: the panel's web build {} is here, for the next panel", d.display()),
                Ok(_) => {}
                Err(e) => eprintln!("halo-note: looking for a newer web build for the panel: {e}"),
            }
            prune(&serving);
        });
        return;
    }
    let mut s = state();
    if matches!(s.phase, Phase::Fetching) { return }
    *s = Progress { phase: Phase::Fetching, started: Some(Instant::now()), checked: true, ..Progress::default() };
    drop(s);
    std::thread::spawn(|| {
        let r = fetch_now(true);
        if let Err(e) = &r { eprintln!("halo-note: the panel's web build: {e}") }
        if let Ok(d) = &r { let _ = std::fs::write(d.join(".used"), b""); prune(d); }
        let mut s = state();
        s.phase = match r { Ok(d) => Phase::Ready(d), Err(e) => Phase::Failed(e) };
        SETTLED.notify_all();
    });
}

/// The other builds no `halo-note --cli` has served for a week (`.used`: touched by the one serving it), and the
/// per-version folders of 0.2.10–0.2.12 (`<local data>/web/<version>`) are left to those versions.
fn prune(serving: &Path) {
    let Ok(dirs) = std::fs::read_dir(root()) else { return };
    let newest = local();
    for d in dirs.flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
        if d == serving || Some(&d) == newest.as_ref() { continue }
        let used = std::fs::metadata(d.join(".used")).or_else(|_| std::fs::metadata(&d)).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
        if SystemTime::now().duration_since(used).is_ok_and(|a| a > KEEP) { let _ = std::fs::remove_dir_all(&d); }
    }
}

/// The newest web build, waiting for it to be fetched if it isn't here or a newer one is published
/// (`halo-note --cli mcp --fetch-web`: the app getting it ready). `tick`: called now and then with the status while it comes.
pub fn fetch(tick: &dyn Fn(&Value)) -> Result<PathBuf, String> {
    if let Some(here) = ready() {
        state().checked = true;
        return Ok(match fetch_now(false) { Ok(d) => { prune(&d); d } Err(e) => { eprintln!("halo-note: looking for a newer web build: {e}"); here } });
    }
    start();
    let mut s = state();
    loop {
        match &s.phase {
            Phase::Ready(d) => return Ok(d.clone()),
            Phase::Failed(e) => return Err(e.clone()),
            _ => {}
        }
        drop(s);
        tick(&status());
        s = SETTLED.wait_timeout(state(), Duration::from_millis(500)).unwrap_or_else(|e| e.into_inner()).0;
    }
}

/// For the panel (`/web/status`): `{ state: "fetching", got, total, files, done, eta }` (bytes, seconds;
/// `total` 0 until the list says), `{ state: "ready" }` or `{ state: "failed", error }`.
pub fn status() -> Value {
    if ready().is_some() { return json!({ "state": "ready" }) }
    let s = state();
    match &s.phase {
        Phase::Failed(e) => json!({ "state": "failed", "error": e }),
        Phase::Idle => json!({ "state": "idle" }),
        _ => {
            let got: u64 = s.got.iter().sum();
            let secs = s.started.map_or(0., |t| t.elapsed().as_secs_f64());
            // from the bytes so far, after a second of them (the first ones wait for the connections)
            let eta = (s.total > got && got > 0 && secs > 1.).then(|| ((s.total - got) as f64 * secs / got as f64).ceil());
            json!({ "state": "fetching", "got": got, "total": s.total, "files": s.files, "done": s.done, "eta": eta })
        }
    }
}

/// One file of the list: its path, SHA-256, size, and the size of its brotli copy if there is one.
struct Item { file: String, sum: String, size: u64, br: Option<u64> }

/// A channel's list: the build it names and that build's files.
struct List { build: String, items: Vec<Item> }

/// The channel's newest build, fetched unless it is here; its folder. `shown`: the fetch is the one the
/// panel waits for, its progress in `STATE`.
fn fetch_now(shown: bool) -> Result<PathBuf, String> {
    let (root, ch) = (root(), channel());
    let base = std::env::var("HALO_NOTES_WEB_URL").unwrap_or_else(|_| BASE.into());
    let base = if base.ends_with('/') { base } else { base + "/" };
    // a test server on this computer may be plain http
    let http = if base.starts_with("http://127.0.0.1:") || base.starts_with("http://localhost:") { UreqHttp::local() } else { UreqHttp::new(None) };
    let get = |name: &str, got: &dyn Fn(u64)| -> Result<Vec<u8>, String> {
        let r = http.get_counted(&format!("{base}{name}"), got).map_err(|e| format!("{name}: {e}"))?;
        if r.status != 200 { return Err(format!("{name}: HTTP {}", r.status)) }
        Ok(r.body)
    };
    let name = format!("{ch}.json");
    let (list, sig) = std::thread::scope(|sc| {
        let sig = sc.spawn(|| get(&format!("{name}.minisig"), &|_| {}));
        (get(&name, &|_| {}), sig.join().unwrap_or_else(|_| Err("signature: the fetch stopped".into())))
    });
    let (list, sig) = (list?, String::from_utf8(sig?).map_err(|_| "signature: not text".to_string())?);
    if !verified(&list, &sig, &ch) { return Err(format!("{name}: the signature doesn't match")) }
    let List { build, mut items } = list_of(&list, &ch)?;
    let dir = root.join(&build);
    // kept for offline starts, once its build is all here
    let keep = || -> Result<(), String> {
        let tmp = root.join(format!("{name}.part-{}", std::process::id()));
        let w = |to: &Path, b: &[u8]| std::fs::write(&tmp, b).and_then(|_| std::fs::rename(&tmp, to)).map_err(|e| format!("{}: {e}", to.display()));
        w(&root.join(format!("{name}.minisig")), sig.as_bytes())?;
        w(&root.join(&name), &list)
    };
    if whole(&dir) { keep()?; return Ok(dir) }
    // the biggest first: the wasm sets how long it all takes
    items.sort_by_key(|i| std::cmp::Reverse(i.br.unwrap_or(i.size)));
    if shown {
        let mut s = state();
        s.files = items.len();
        s.got = vec![0; items.len()];
        s.total = if items.iter().all(|i| i.size > 0) { items.iter().map(|i| i.br.unwrap_or(i.size)).sum() } else { 0 };
    }
    let part = root.join(format!("{build}.part-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&part);
    let next = Arc::new(Mutex::new(0usize));
    let one = |n: usize| -> Result<(), String> {
        let it = &items[n];
        let counted = |b: u64| { if shown && let Some(g) = state().got.get_mut(n) { *g = b } };
        let file = format!("{build}/{}", it.file);
        let bytes = match it.br {
            Some(_) => match get(&format!("{file}.br"), &counted) {
                Ok(packed) => {
                    let mut out = Vec::with_capacity(it.size as usize);
                    brotli_decompressor::Decompressor::new(&packed[..], 64 * 1024).read_to_end(&mut out).map_err(|e| format!("{file}.br: {e}"))?;
                    out
                }
                Err(_) => get(&file, &counted)?,
            },
            None => get(&file, &counted)?,
        };
        if hex(&Sha256::digest(&bytes)) != it.sum { return Err(format!("{file}: not the file the list names")) }
        let to = part.join(&it.file);
        if let Some(d) = to.parent() { std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))? }
        std::fs::write(&to, bytes).map_err(|e| format!("{}: {e}", to.display()))?;
        if shown { state().done += 1; }
        Ok(())
    };
    let failed: Mutex<Option<String>> = Mutex::new(None);
    let count = items.len();
    std::thread::scope(|sc| for _ in 0..AT_ONCE.min(count) {
        let (next, failed, one) = (next.clone(), &failed, &one);
        sc.spawn(move || loop {
            if failed.lock().unwrap_or_else(|e| e.into_inner()).is_some() { return }
            let n = { let mut x = next.lock().unwrap_or_else(|e| e.into_inner()); let n = *x; *x += 1; n };
            if n >= count { return }
            if let Err(e) = one(n) { failed.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert(e); return }
        });
    });
    let r = match failed.into_inner().unwrap_or_else(|e| e.into_inner()) {
        Some(e) => Err(e),
        None if !whole(&part) => Err(format!("{build}: no halo_notes.js / halo_notes_bg.wasm")),
        // another `halo-note --cli` may have brought the same build meanwhile
        None if whole(&dir) => { let _ = std::fs::remove_dir_all(&part); Ok(()) }
        None => { let _ = std::fs::remove_dir_all(&dir); std::fs::rename(&part, &dir).map_err(|e| format!("{}: {e}", dir.display())) }
    };
    if r.is_err() { let _ = std::fs::remove_dir_all(&part); }
    r.and_then(|_| keep()).map(|_| dir)
}

/// A channel's list (web/manifest.py): `channel` this one, `build` a plain name, `files` relative paths (no
/// `..`, nothing rooted) with their SHA-256 in hex; with their sizes (`sizes`, 0 when not given) and those of
/// their brotli copies (`br`) when the list has them.
fn list_of(list: &[u8], ch: &str) -> Result<List, String> {
    let v: Value = serde_json::from_slice(list).map_err(|e| format!("list: {e}"))?;
    if v.get("channel").and_then(Value::as_str) != Some(ch) { return Err(format!("list: not for {ch}")) }
    let build = v.get("build").and_then(Value::as_str).filter(|b| !b.is_empty() && !b.starts_with('.') && b.bytes().all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c)))
        .ok_or("list: build")?.to_string();
    Ok(List { build, items: items_of(&v)? })
}

fn items_of(v: &Value) -> Result<Vec<Item>, String> {
    let files = v.get("files").and_then(Value::as_object).ok_or("list: no files")?;
    let n = |k: &str, f: &str| v.get(k).and_then(|m| m.get(f)).and_then(Value::as_u64);
    files.iter().map(|(k, h)| {
        let safe = !k.is_empty() && !k.starts_with('/') && k.split(['/', '\\']).all(|s| !s.is_empty() && s != ".." && s != "." && !s.contains(':'));
        let h = h.as_str().filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit())).ok_or(format!("list: {k}"))?;
        if safe { Ok(Item { file: k.clone(), sum: h.to_ascii_lowercase(), size: n("sizes", k).unwrap_or(0), br: n("br", k) }) } else { Err(format!("list: {k}")) }
    }).collect()
}

fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_only_files_inside() {
        let h = "a".repeat(64);
        let list = |files: &str, more: &str| format!(r#"{{"channel":"a1-f6","build":"0.2.13-1a2b3c4d",{more}"files":{{{files}}}}}"#);
        let l = list_of(list(&format!(r#""halo_notes.js":"{h}","fonts/Inter.ttf":"{h}""#), r#""sizes":{"halo_notes.js":10},"br":{"halo_notes.js":4},"#).as_bytes(), "a1-f6").unwrap();
        assert_eq!((l.build.as_str(), l.items.len()), ("0.2.13-1a2b3c4d", 2));
        let js = l.items.iter().find(|i| i.file == "halo_notes.js").unwrap();
        assert_eq!((js.size, js.br), (10, Some(4)));
        assert_eq!(l.items.iter().find(|i| i.file == "fonts/Inter.ttf").unwrap().br, None);
        for bad in ["../x", "/etc/x", "fonts//x", "C:x", "./x"] {
            assert!(list_of(list(&format!(r#""{bad}":"{h}""#), "").as_bytes(), "a1-f6").is_err(), "{bad}");
        }
        assert!(list_of(list(r#""halo_notes.js":"short""#, "").as_bytes(), "a1-f6").is_err());
        // another channel's list, or a build that isn't a plain name, is refused
        assert!(list_of(list(&format!(r#""halo_notes.js":"{h}""#), "").as_bytes(), "a2-f6").is_err());
        for build in ["../x", "", ".x", "a/b"] {
            let l = format!(r#"{{"channel":"a1-f6","build":"{build}","files":{{}}}}"#);
            assert!(list_of(l.as_bytes(), "a1-f6").is_err(), "{build}");
        }
    }

    #[test]
    fn a_list_signed_for_another_channel_is_refused() {
        // not signed with the update key at all
        assert!(!verified(b"{}", "untrusted comment: x\nRWQ\ntrusted comment: halo-web-panel a1-f6\nx\n", "a1-f6"));
        assert_eq!(comment("a1-f6"), "halo-web-panel a1-f6");
        assert!(channel().starts_with(&format!("a{}-f", super::super::API)));
    }
}
