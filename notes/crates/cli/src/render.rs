//! `halo-note --cli render DOC[#REF] --png`: a document, a block of it, a 画板 (or part of one) as Halo notes
//! draws it, into a PNG, for an agent to look at what it wrote. The app draws it: this starts
//! `halo_notes --render REQUEST` (src/render.rs), which opens no window on screen, takes no focus,
//! writes nothing in the library and quits once the picture is saved.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::Args;
use crate::fail::{R, fail};
use crate::session::Session;

/// How long the app may take (its first start reads the fonts).
const WAIT: Duration = Duration::from_secs(90);

pub fn render(a: &Args, out: &mut String) -> R<()> {
    let spec = a.nth(0, "a document: halo-note --cli render DOC[#REF] --png")?;
    if a.pos.len() > 1 { return Err(fail("usage", format!("halo-note --cli render takes one document, not {:?}", a.pos[1])).hint("a block: halo-note --cli render 'DOC#REF' --png")); }
    if let Some(f) = a.get("format").filter(|f| *f != "png") { return Err(fail("bad_args", format!("--format {f}: render writes PNG only"))); }
    let width = num(a, "width", 900.)?;
    if !(320. ..=4000.).contains(&width) { return Err(fail("bad_args", format!("--width {width}: from 320 to 4000 points"))); }
    let scale = num(a, "scale", 2.)?;
    if !(0.5..=4.).contains(&scale) { return Err(fail("bad_args", format!("--scale {scale}: from 0.5 to 4"))); }
    let theme = a.get("theme").unwrap_or("light");
    if !matches!(theme, "light" | "dark") { return Err(fail("bad_args", format!("--theme {theme}: light or dark"))); }
    let region = match a.get("region") {
        None => None,
        Some(r) => {
            let n: Vec<f64> = r.split(',').map(|x| x.trim().parse::<f64>()).collect::<Result<_, _>>().map_err(|_| fail("bad_args", format!("--region {r}: X,Y,W,H in the board's coordinates")))?;
            if n.len() != 4 || n[2] <= 0. || n[3] <= 0. { return Err(fail("bad_args", format!("--region {r}: X,Y,W,H with W and H above 0"))); }
            Some(n)
        }
    };
    let elements: Vec<String> = a.get("elements").map(|e| e.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()).unwrap_or_default();
    let frame = a.get("frame");

    let mut s = Session::open(a.get("library"))?;
    let input = s.call("render_input", &json!({ "doc": spec, "split": true, "section": a.has("section") }))?;
    if a.has("section") && input["block"].is_null() { return Err(fail("usage", "--section goes with a heading: halo-note --cli render 'DOC#HEADING' --section")); }
    let kind = input["kind"].as_str().unwrap_or("doc");
    let board_only = region.is_some() || !elements.is_empty() || frame.is_some();
    if board_only && kind != "board" { return Err(fail("bad_args", format!("--region, --elements and --frame are for a 画板; {} is a {kind}", input["path"].as_str().unwrap_or(spec)))); }
    if board_only && !input["block"].is_null() { return Err(fail("bad_args", "a 画板 has no blocks: --region, --elements or --frame pick a part of it")); }

    let file = match a.get("out").or(a.get("o")) {
        Some(f) => {
            let f = std::path::absolute(f).map_err(|e| fail("bad_args", e.to_string()))?;
            if f.extension().is_none_or(|e| !e.eq_ignore_ascii_case("png")) { return Err(fail("bad_args", format!("{}: render writes a .png", f.display()))); }
            if f.parent().is_some_and(|p| !p.is_dir()) { return Err(fail("not_found", format!("no folder {}", f.parent().unwrap_or(&f).display()))); }
            f
        }
        None => default_out(&input, theme)?,
    };
    if a.has("dry-run") {
        *out += &if a.has("json") { format!("{}\n", json!({ "path": input["path"], "ref": input["ref"], "file": file, "width": width, "scale": scale, "theme": theme, "dry_run": true })) }
            else { format!("would render {}{} to {}\n", input["path"].as_str().unwrap_or(spec), input["ref"].as_str().unwrap_or(""), file.display()) };
        return Ok(());
    }

    let app = crate::window::own_app().ok_or_else(|| fail("no_app", "rendering needs Halo notes itself, and this halo-note --cli came without it").hint("use the halo-note --cli that comes with the app (Halo notes.app/Contents/MacOS/halo-note-cli, the install folder's halo-note-cli.exe)"))?;
    let work = std::env::temp_dir().join(format!("halo-render-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_nanos())));
    std::fs::create_dir_all(&work).map_err(|e| fail("io", e.to_string()))?;
    let cleanup = Cleanup(work.clone());
    let xml = work.join("doc.xml");
    std::fs::write(&xml, input["xml"].as_str().unwrap_or_default()).map_err(|e| fail("io", e.to_string()))?;
    let result = work.join("result.json");
    let request = json!({
        "xml": xml, "root": input["root"], "kind": kind, "title": input["title"], "block": input["block"], "block_end": input["block_end"], "ref": input["ref"],
        "width": width, "scale": scale, "theme": theme, "out": file, "result": result,
        "region": region, "elements": elements, "frame": frame, "titles": input["titles"],
    });
    let req = work.join("request.json");
    std::fs::write(&req, request.to_string()).map_err(|e| fail("io", e.to_string()))?;

    // its log in a file (a pipe nobody reads while it runs would fill and stop it)
    let log = work.join("log.txt");
    let err_to = match std::env::var_os("HALO_NOTES_RENDER_DEBUG") { Some(_) => std::process::Stdio::inherit(), None => std::fs::File::create(&log).map_or(std::process::Stdio::null(), Into::into) };
    let mut child = std::process::Command::new(&app).arg("--render").arg(&req)
        .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(err_to)
        .spawn().map_err(|e| fail("launch", format!("could not start {}: {e}", app.display())))?;
    let until = Instant::now() + WAIT;
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) if Instant::now() < until => std::thread::sleep(Duration::from_millis(50)),
            _ => { let _ = child.kill(); let _ = child.wait(); return Err(fail("timeout", format!("Halo notes took longer than {}s to draw it", WAIT.as_secs()))); }
        }
    };
    let v: Value = std::fs::read(&result).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_else(|| {
        let err = std::fs::read_to_string(&log).unwrap_or_default();
        json!({ "error": { "code": "render", "message": format!("Halo notes stopped without a picture ({status}){}", err.lines().rev().find(|l| !l.trim().is_empty()).map(|l| format!(": {l}")).unwrap_or_default()) } })
    });
    drop(cleanup);
    if let Some(e) = v.get("error") {
        let mut f = fail(e["code"].as_str().unwrap_or("render").to_string(), e["message"].as_str().unwrap_or_default().to_string());
        if let Some(h) = e["hint"].as_str() { f = f.hint(h); }
        return Err(f);
    }
    let mut v = v;
    v["path"] = input["path"].clone();
    if !input["ref"].is_null() { v["ref"] = input["ref"].clone(); }
    if a.has("json") { *out += &format!("{v}\n"); return Ok(()); }
    *out += &format!("rendered {}{} to {}  {}×{} px ({} theme, {}x)\n", input["path"].as_str().unwrap_or(spec), input["ref"].as_str().unwrap_or(""), v["file"].as_str().unwrap_or_default(),
        v["width"], v["height"], theme, scale);
    if let Some(w) = v["warning"].as_str() { eprintln!("note: {w}"); }
    Ok(())
}

fn num(a: &Args, k: &str, default: f64) -> R<f64> {
    match a.get(k) { None => Ok(default), Some(n) => n.trim().trim_end_matches("px").parse::<f64>().ok().filter(|n| n.is_finite()).ok_or_else(|| fail("bad_args", format!("--{k} {n}: a number"))) }
}

/// `<temp>/halo-render/<title>[ #ref][-dark].png`: where an agent finds it again.
fn default_out(input: &Value, theme: &str) -> R<PathBuf> {
    let dir = std::env::temp_dir().join("halo-render");
    std::fs::create_dir_all(&dir).map_err(|e| fail("io", e.to_string()))?;
    let mut name: String = input["title"].as_str().unwrap_or("document").chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' || c > '\u{2e80}' { c } else { '_' }).take(60).collect();
    if let Some(r) = input["ref"].as_str() { name += &format!("-{}", r.trim_start_matches('#').replace('~', "-")); }
    if theme == "dark" { name += "-dark"; }
    Ok(dir.join(format!("{name}.png")))
}

struct Cleanup(PathBuf);
impl Drop for Cleanup { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
