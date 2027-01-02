//! Linux: the exported page laid out by the system's WebKitGTK, as WKWebView and WebView2 do on
//! the other two (#787). WebKitGTK is opened when asked for (`libloading`), never linked, so a
//! system without it still runs Halo notes and 下载为 › PDF says what to install.
//!
//! The work happens in a helper, this binary started again as `halo_notes --webkit-print`: GTK wants
//! its own main loop on its own main thread, which GPUI's isn't, and a WebKit that crashes or
//! hangs takes only the helper down. Inside the AppImage the helper looks for libraries in the
//! system's folders before the AppImage's own, so the system's WebKitGTK gets the libraries it was
//! built with (the AppImage bundles older ones for old distributions).
//!
//! WebKitGTK has no @page margin boxes, so 编辑 › 页码's numbers are written into the PDF afterwards
//! (`number_pages`); a page printed through the GTK dialog goes without them.

use std::ffi::{CString, c_char, c_double, c_int, c_uint, c_ulong, c_void};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// WebKitGTK for GTK 3: 4.1 (libsoup 3, current distributions), else 4.0 (libsoup 2, older ones).
const LIBRARIES: &[&str] = &["libwebkit2gtk-4.1.so.0", "libwebkit2gtk-4.0.so.37"];
/// The flag that starts the helper (`main.rs`).
pub const FLAG: &str = "--webkit-print";

// The helper's exit codes.
const DONE: i32 = 0;
const CANCELLED: i32 = 1;
const FAILED: i32 = 2;
const MISSING: i32 = 3;
const NO_DISPLAY: i32 = 4;

/// What to install, per family of distribution.
pub fn missing() -> String {
    crate::l10n::tr(
        "打印和导出 PDF 需要系统的 WebKitGTK。请先安装：Debian / Ubuntu 运行 sudo apt install libwebkit2gtk-4.1-0，Fedora 运行 sudo dnf install webkit2gtk4.1，Arch 运行 sudo pacman -S webkit2gtk-4.1",
        "Printing and PDF export need the system's WebKitGTK. Install it first: on Debian or Ubuntu, sudo apt install libwebkit2gtk-4.1-0; on Fedora, sudo dnf install webkit2gtk4.1; on Arch, sudo pacman -S webkit2gtk-4.1").into()
}

// Drain diagnostics while WebKit is running. A full stderr pipe stalls page
// layout, and a surviving web process can hold the writer after the helper exits.
fn drain_errors(err: &mut impl std::io::Read, log: &mut Vec<u8>) -> bool {
    let mut drained = false;
    let mut buf = [0; 8192];
    for _ in 0..32 {
        let Ok(n) = err.read(&mut buf) else { break };
        if n == 0 { break }
        drained = true;
        log.extend_from_slice(&buf[..n.min(8192usize.saturating_sub(log.len()))]);
    }
    drained
}

/// The helper, started with `args` (`<page.html> <out.pdf | -> <numbers 0|1>`, or `--check`): how it went, as its exit code.
fn helper(args: &[&str], wait: Option<Duration>) -> Result<i32, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut cmd = Command::new(exe);
    cmd.arg(FLAG).args(args);
    // The AppImage: the system's libraries first (see the top), and the system's X11 locale data.
    if std::env::var_os("APPDIR").is_some() {
        let system = "/usr/lib/x86_64-linux-gnu:/lib/x86_64-linux-gnu:/usr/lib64:/lib64:/usr/lib:/lib";
        let mine = std::env::var("LD_LIBRARY_PATH").unwrap_or_default();
        cmd.env("LD_LIBRARY_PATH", if mine.is_empty() { system.to_string() } else { format!("{system}:{mine}") }).env_remove("XLOCALEDIR");
    }
    run_command(cmd, wait)
}

fn run_command(mut cmd: Command, wait: Option<Duration>) -> Result<i32, String> {
    let (mut err, writer) = std::os::unix::net::UnixStream::pair().map_err(|e| e.to_string())?;
    err.set_nonblocking(true).map_err(|e| e.to_string())?;
    let mut log = Vec::new();
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(std::os::fd::OwnedFd::from(writer));
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    drop(cmd);
    let started = Instant::now();
    loop {
        let drained = drain_errors(&mut err, &mut log);
        if let Some(status) = child.try_wait().map_err(|e| {
            let _ = child.kill();
            let _ = child.wait();
            e.to_string()
        })? {
            let code = status.code().unwrap_or(FAILED);
            if code == FAILED {
                drain_errors(&mut err, &mut log);
                crate::logging::write(&format!("webkit-print: {}", String::from_utf8_lossy(&log).trim()));
            }
            return Ok(code)
        }
        if wait.is_some_and(|w| started.elapsed() > w) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(crate::l10n::text("打印超时，请稍后重试").to_string())
        }
        std::thread::sleep(Duration::from_millis(if drained { 1 } else { 30 }));
    }
}

/// Whether WebKitGTK is here to print with: Err with what to install when not.
pub fn check() -> Result<(), String> {
    // Found once, found for the rest of the run: later exports don't start the helper twice.
    static FOUND: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if FOUND.load(std::sync::atomic::Ordering::Relaxed) { return Ok(()) }
    match helper(&["--check"], Some(Duration::from_secs(20)))? {
        DONE => { FOUND.store(true, std::sync::atomic::Ordering::Relaxed); Ok(()) }
        MISSING => Err(missing()),
        NO_DISPLAY => Err(crate::l10n::tr("打印和导出 PDF 需要图形桌面", "Printing and PDF export need a graphical desktop").into()),
        _ => Err(crate::l10n::text("导出失败，请重试").to_string()),
    }
}

// Only remove a file we created, including after a short write or a failed helper.
struct StagedPage(PathBuf);
impl StagedPage {
    fn create(path: PathBuf, write: impl FnOnce(std::fs::File) -> std::io::Result<()>) -> std::io::Result<Self> {
        let file = std::fs::File::create_new(&path)?;
        let page = Self(path);
        write(file)?;
        Ok(page)
    }
}
impl Drop for StagedPage {
    fn drop(&mut self) { let _ = std::fs::remove_file(&self.0); }
}

/// Lays out `html` and runs the job (blocking: run it off the UI thread); `Ok(false)` when the
/// print dialog was cancelled.
pub fn run(html: &str, pdf: Option<&Path>, numbers: bool) -> Result<bool, String> {
    let print = pdf.is_none();
    let fail = || crate::l10n::text(if print { "打印失败，请重试" } else { "导出失败，请重试" }).to_string();
    // In the user's cache, not /tmp: a WebKit in a sandbox of its own may have a /tmp of its own.
    let dir = fdl_core::app_dirs::cache().unwrap_or_else(fdl_core::vfs::temp_dir).join("halo-note");
    let _ = std::fs::create_dir_all(&dir);
    let page = dir.join(format!("print-{}.html", uuid::Uuid::new_v4()));
    use std::io::Write as _;
    let page = StagedPage::create(page, |mut file| file.write_all(html.as_bytes())).map_err(|_| fail())?;
    let out = pdf.map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|| "-".into());
    // A PDF that takes this long is stuck; the print dialog waits for the user.
    let r = helper(&[&page.0.to_string_lossy(), &out, if numbers { "1" } else { "0" }], (!print).then_some(Duration::from_secs(120)));
    match r? {
        DONE => Ok(true),
        CANCELLED => Ok(false),
        MISSING => Err(missing()),
        _ => Err(fail()),
    }
}

// ---- The helper's side: GTK and WebKit through their C interfaces.

type GCallback = unsafe extern "C" fn();

/// The functions the helper calls, looked up in WebKitGTK (and through it GTK, GLib and GObject).
struct Api {
    _lib: libloading::Library,
    gtk_init_check: unsafe extern "C" fn(*mut c_int, *mut *mut *mut c_char) -> c_int,
    gtk_offscreen_window_new: unsafe extern "C" fn() -> *mut c_void,
    gtk_window_set_default_size: unsafe extern "C" fn(*mut c_void, c_int, c_int),
    gtk_container_add: unsafe extern "C" fn(*mut c_void, *mut c_void),
    gtk_widget_show_all: unsafe extern "C" fn(*mut c_void),
    gtk_main: unsafe extern "C" fn(),
    gtk_main_quit: unsafe extern "C" fn(),
    g_signal_connect_data: unsafe extern "C" fn(*mut c_void, *const c_char, GCallback, *mut c_void, *mut c_void, c_uint) -> c_ulong,
    g_timeout_add: unsafe extern "C" fn(c_uint, unsafe extern "C" fn(*mut c_void) -> c_int, *mut c_void) -> c_uint,
    gtk_print_settings_new: unsafe extern "C" fn() -> *mut c_void,
    gtk_print_settings_set: unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char),
    gtk_page_setup_new: unsafe extern "C" fn() -> *mut c_void,
    gtk_paper_size_new: unsafe extern "C" fn(*const c_char) -> *mut c_void,
    gtk_page_setup_set_paper_size: unsafe extern "C" fn(*mut c_void, *mut c_void),
    gtk_page_setup_set_top_margin: unsafe extern "C" fn(*mut c_void, c_double, c_int),
    gtk_page_setup_set_bottom_margin: unsafe extern "C" fn(*mut c_void, c_double, c_int),
    gtk_page_setup_set_left_margin: unsafe extern "C" fn(*mut c_void, c_double, c_int),
    gtk_page_setup_set_right_margin: unsafe extern "C" fn(*mut c_void, c_double, c_int),
    webkit_settings_new: unsafe extern "C" fn() -> *mut c_void,
    webkit_settings_set_hardware_acceleration_policy: unsafe extern "C" fn(*mut c_void, c_int),
    webkit_web_view_new_with_settings: unsafe extern "C" fn(*mut c_void) -> *mut c_void,
    webkit_web_view_load_uri: unsafe extern "C" fn(*mut c_void, *const c_char),
    webkit_print_operation_new: unsafe extern "C" fn(*mut c_void) -> *mut c_void,
    webkit_print_operation_set_print_settings: unsafe extern "C" fn(*mut c_void, *mut c_void),
    webkit_print_operation_set_page_setup: unsafe extern "C" fn(*mut c_void, *mut c_void),
    webkit_print_operation_print: unsafe extern "C" fn(*mut c_void),
    webkit_print_operation_run_dialog: unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_int,
}

impl Api {
    fn load() -> Option<Api> {
        let lib = LIBRARIES.iter().find_map(|n| unsafe { libloading::Library::new(n) }.ok())?;
        macro_rules! f { ($name:ident) => { *unsafe { lib.get(concat!(stringify!($name), "\0").as_bytes()) }.ok()? } }
        Some(Api {
            gtk_init_check: f!(gtk_init_check), gtk_offscreen_window_new: f!(gtk_offscreen_window_new),
            gtk_window_set_default_size: f!(gtk_window_set_default_size), gtk_container_add: f!(gtk_container_add),
            gtk_widget_show_all: f!(gtk_widget_show_all), gtk_main: f!(gtk_main), gtk_main_quit: f!(gtk_main_quit),
            g_signal_connect_data: f!(g_signal_connect_data), g_timeout_add: f!(g_timeout_add),
            gtk_print_settings_new: f!(gtk_print_settings_new), gtk_print_settings_set: f!(gtk_print_settings_set),
            gtk_page_setup_new: f!(gtk_page_setup_new), gtk_paper_size_new: f!(gtk_paper_size_new),
            gtk_page_setup_set_paper_size: f!(gtk_page_setup_set_paper_size),
            gtk_page_setup_set_top_margin: f!(gtk_page_setup_set_top_margin), gtk_page_setup_set_bottom_margin: f!(gtk_page_setup_set_bottom_margin),
            gtk_page_setup_set_left_margin: f!(gtk_page_setup_set_left_margin), gtk_page_setup_set_right_margin: f!(gtk_page_setup_set_right_margin),
            webkit_settings_new: f!(webkit_settings_new),
            webkit_settings_set_hardware_acceleration_policy: f!(webkit_settings_set_hardware_acceleration_policy),
            webkit_web_view_new_with_settings: f!(webkit_web_view_new_with_settings),
            webkit_web_view_load_uri: f!(webkit_web_view_load_uri),
            webkit_print_operation_new: f!(webkit_print_operation_new),
            webkit_print_operation_set_print_settings: f!(webkit_print_operation_set_print_settings),
            webkit_print_operation_set_page_setup: f!(webkit_print_operation_set_page_setup),
            webkit_print_operation_print: f!(webkit_print_operation_print),
            webkit_print_operation_run_dialog: f!(webkit_print_operation_run_dialog),
            _lib: lib,
        })
    }
}

/// What the helper is doing, reached from GTK's callbacks (one thread: GTK's main loop).
struct Job { api: Api, view: *mut c_void, out: Option<String>, code: i32 }

const WEBKIT_LOAD_FINISHED: c_int = 3;
/// `WEBKIT_HARDWARE_ACCELERATION_POLICY_NEVER`. Printing only lays out and draws static pages, so
/// software rendering also avoids GDK aborting when a Wayland/GL driver in the helper cannot make
/// an OpenGL context (seen with Plasma Wayland and NVIDIA).
const WEBKIT_HARDWARE_ACCELERATION_POLICY_NEVER: c_int = 2;
const GTK_UNIT_POINTS: c_int = 1;
const WEBKIT_PRINT_OPERATION_RESPONSE_PRINT: c_int = 0;

fn quit(job: &mut Job, code: i32) { job.code = code; unsafe { (job.api.gtk_main_quit)() } }

unsafe extern "C" fn load_changed(_view: *mut c_void, event: c_int, data: *mut c_void) {
    if event != WEBKIT_LOAD_FINISHED { return }
    let job = unsafe { &mut *(data as *mut Job) };
    // Let pictures decode and the page settle before it is paginated (as WebView2's).
    unsafe { (job.api.g_timeout_add)(300, settled, data) };
}

unsafe extern "C" fn load_failed(_view: *mut c_void, _event: c_int, uri: *const c_char, _error: *mut c_void, data: *mut c_void) -> c_int {
    let job = unsafe { &mut *(data as *mut Job) };
    let uri = if uri.is_null() { String::new() } else { unsafe { std::ffi::CStr::from_ptr(uri) }.to_string_lossy().into_owned() };
    eprintln!("the page did not load: {uri}");
    quit(job, FAILED);
    1
}

unsafe extern "C" fn print_finished(_op: *mut c_void, data: *mut c_void) {
    let job = unsafe { &mut *(data as *mut Job) };
    if job.code == -1 { quit(job, DONE) }
}

unsafe extern "C" fn print_failed(_op: *mut c_void, _error: *mut c_void, data: *mut c_void) {
    let job = unsafe { &mut *(data as *mut Job) };
    eprintln!("printing failed");
    quit(job, FAILED);
}

unsafe extern "C" fn timed_out(data: *mut c_void) -> c_int {
    let job = unsafe { &mut *(data as *mut Job) };
    eprintln!("timed out");
    quit(job, FAILED);
    0
}

unsafe extern "C" fn settled(data: *mut c_void) -> c_int {
    let job = unsafe { &mut *(data as *mut Job) };
    let a = &job.api;
    unsafe {
        let settings = (a.gtk_print_settings_new)();
        let set = |k: &str, v: &str| { let (k, v) = (CString::new(k).unwrap(), CString::new(v).unwrap()); (a.gtk_print_settings_set)(settings, k.as_ptr(), v.as_ptr()) };
        // A4 and macOS's margins: 595.28 × 841.89 pt, 48 pt at the sides, 40 pt top and bottom.
        let setup = (a.gtk_page_setup_new)();
        let a4 = CString::new("iso_a4").unwrap();
        (a.gtk_page_setup_set_paper_size)(setup, (a.gtk_paper_size_new)(a4.as_ptr()));
        (a.gtk_page_setup_set_top_margin)(setup, 40., GTK_UNIT_POINTS);
        (a.gtk_page_setup_set_bottom_margin)(setup, 40., GTK_UNIT_POINTS);
        (a.gtk_page_setup_set_left_margin)(setup, 48., GTK_UNIT_POINTS);
        (a.gtk_page_setup_set_right_margin)(setup, 48., GTK_UNIT_POINTS);
        let op = (a.webkit_print_operation_new)(job.view);
        (a.webkit_print_operation_set_page_setup)(op, setup);
        connect(a, op, "finished", print_finished as unsafe extern "C" fn(*mut c_void, *mut c_void) as *const (), data);
        connect(a, op, "failed", print_failed as unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) as *const (), data);
        match &job.out {
            Some(out) => {
                // GTK's file printer, by its untranslated name (the helper runs with LANGUAGE=C).
                set("printer", "Print to File");
                set("output-file-format", "pdf");
                set("output-uri", &file_url(Path::new(out)));
                (a.webkit_print_operation_set_print_settings)(op, settings);
                (a.webkit_print_operation_print)(op);
            }
            None => {
                (a.webkit_print_operation_set_print_settings)(op, settings);
                if (a.webkit_print_operation_run_dialog)(op, std::ptr::null_mut()) != WEBKIT_PRINT_OPERATION_RESPONSE_PRINT { quit(job, CANCELLED) }
            }
        }
    }
    0
}

unsafe fn connect(a: &Api, instance: *mut c_void, signal: &str, f: *const (), data: *mut c_void) {
    let s = CString::new(signal).unwrap();
    // SAFETY: GObject calls back with the signal's own arguments; `f` is declared with them.
    unsafe { (a.g_signal_connect_data)(instance, s.as_ptr(), std::mem::transmute::<*const (), GCallback>(f), data, std::ptr::null_mut(), 0) };
}

/// `path` as a file:// URL, every byte but the unreserved ones escaped.
pub(crate) fn file_url(path: &Path) -> String {
    use std::fmt::Write as _;
    let mut url = String::from("file://");
    for b in path.to_string_lossy().bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) { url.push(b as char) } else { let _ = write!(url, "%{b:02X}"); }
    }
    url
}

/// `halo_notes --webkit-print …` (`main.rs`): the helper itself; its exit code.
pub fn helper_main(args: &[String]) -> i32 {
    // The file printer's name as GTK knows it untranslated; the page keeps its own language.
    unsafe { std::env::set_var("LANGUAGE", "C") };
    let Some(api) = Api::load() else { return MISSING };
    if unsafe { (api.gtk_init_check)(std::ptr::null_mut(), std::ptr::null_mut()) } == 0 { return NO_DISPLAY }
    let [page, out, numbers] = args else { return if args.first().is_some_and(|a| a == "--check") { DONE } else { FAILED } };
    let page = PathBuf::from(page);
    let out = (out != "-").then(|| out.clone());
    let pdf = out.is_some();
    let job = Box::into_raw(Box::new(Job { view: std::ptr::null_mut(), out, code: -1, api }));
    let code = unsafe {
        let a = &(*job).api;
        let window = (a.gtk_offscreen_window_new)();
        (a.gtk_window_set_default_size)(window, 800, 1000);
        let settings = (a.webkit_settings_new)();
        (a.webkit_settings_set_hardware_acceleration_policy)(settings, WEBKIT_HARDWARE_ACCELERATION_POLICY_NEVER);
        let view = (a.webkit_web_view_new_with_settings)(settings);
        (*job).view = view;
        (a.gtk_container_add)(window, view);
        (a.gtk_widget_show_all)(window);
        connect(a, view, "load-changed", load_changed as unsafe extern "C" fn(*mut c_void, c_int, *mut c_void) as *const (), job as *mut c_void);
        connect(a, view, "load-failed", load_failed as unsafe extern "C" fn(*mut c_void, c_int, *const c_char, *mut c_void, *mut c_void) -> c_int as *const (), job as *mut c_void);
        if pdf { (a.g_timeout_add)(100_000, timed_out, job as *mut c_void); }
        let url = CString::new(file_url(&page)).unwrap_or_default();
        (a.webkit_web_view_load_uri)(view, url.as_ptr());
        (a.gtk_main)();
        (*job).code
    };
    if code == DONE && let Some(out) = unsafe { &(*job).out } && let Ok(html) = std::fs::read_to_string(&page) {
        super::linux_links::restore(Path::new(out), &html);
    }
    // With 编辑 › 页码 on, the number at the bottom centre of each page (WebKitGTK has no @page margin boxes).
    if code == DONE && numbers == "1" && let Some(out) = unsafe { &(*job).out } && let Err(e) = number_pages(Path::new(out)) {
        eprintln!("page numbers: {e}");
        return FAILED
    }
    // The process ends here: WebKit's own threads are not wound down, nor the job freed.
    if code == -1 { FAILED } else { code }
}

/// Writes each page's number into the PDF at `path`, at the bottom centre in the bottom margin, as
/// macOS and WebView2 put it: 9 pt, #737373, in Helvetica (one of the fonts every PDF reader has).
pub(crate) fn number_pages(path: &Path) -> Result<(), String> {
    use lopdf::{Dictionary, Document, Object, Stream};
    let e = |e: lopdf::Error| e.to_string();
    let mut doc = Document::load(path).map_err(e)?;
    let font = doc.add_object(Dictionary::from_iter([("Type", Object::Name(b"Font".to_vec())), ("Subtype", Object::Name(b"Type1".to_vec())), ("BaseFont", Object::Name(b"Helvetica".to_vec())), ("Encoding", Object::Name(b"WinAnsiEncoding".to_vec()))]));
    for (n, page) in doc.get_pages() {
        // The page's width (its own MediaBox, else the page tree's), A4 when it says none.
        let width = (|| {
            let mut at = doc.get_dictionary(page).ok()?;
            loop {
                if let Ok(b) = at.get(b"MediaBox").and_then(Object::as_array) {
                    let v: Vec<f64> = b.iter().filter_map(|o| o.as_float().map(f64::from).ok().or_else(|| o.as_i64().ok().map(|i| i as f64))).collect();
                    return (v.len() == 4).then(|| v[2] - v[0])
                }
                at = doc.get_dictionary(at.get(b"Parent").and_then(Object::as_reference).ok()?).ok()?;
            }
        })().unwrap_or(595.28);
        let fonts = {
            let res = doc.get_or_create_resources(page).and_then(Object::as_dict_mut).map_err(e)?;
            if !res.has(b"Font") { res.set("Font", Dictionary::new()) }
            match res.get(b"Font").map_err(e)? { Object::Reference(id) => Some(*id), _ => None }
        };
        let fonts = match fonts {
            Some(id) => doc.get_object_mut(id).and_then(Object::as_dict_mut).map_err(e)?,
            None => doc.get_or_create_resources(page).and_then(Object::as_dict_mut).and_then(|r| r.get_mut(b"Font")).and_then(Object::as_dict_mut).map_err(e)?,
        };
        fonts.set("HaloPageNumber", Object::Reference(font));
        // Helvetica's digits are 0.556 em wide; the baseline halfway down the 40 pt margin.
        let label = n.to_string();
        let x = (width - 9. * 0.556 * label.len() as f64) / 2.;
        let ours = format!("Q q 0.451 0.451 0.451 rg BT /HaloPageNumber 9 Tf {x:.2} 17 Td ({label}) Tj ET Q");
        // The page's own drawing between q and Q, so whatever it leaves set doesn't move the number.
        let mut contents = match doc.get_dictionary(page).map_err(e)?.get(b"Contents") {
            Ok(Object::Reference(id)) => match doc.get_object(*id) { Ok(Object::Array(a)) => a.clone(), _ => vec![Object::Reference(*id)] },
            Ok(Object::Array(a)) => a.clone(),
            _ => vec![],
        };
        let open = doc.add_object(Stream::new(Dictionary::new(), b"q".to_vec()));
        let close = doc.add_object(Stream::new(Dictionary::new(), ours.into_bytes()));
        contents.insert(0, Object::Reference(open));
        contents.push(Object::Reference(close));
        doc.get_object_mut(page).and_then(Object::as_dict_mut).map_err(e)?.set("Contents", contents);
    }
    let tmp = path.with_extension("numbered.pdf");
    doc.save(&tmp).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn print_diagnostics_drain_even_after_the_log_is_full() {
        use std::io::Write as _;
        let (mut err, mut writer) = std::os::unix::net::UnixStream::pair().unwrap();
        err.set_nonblocking(true).unwrap();
        writer.set_nonblocking(true).unwrap();
        let mut log = vec![];
        for _ in 0..256 {
            writer.write_all(&[b'x'; 4096]).unwrap();
            assert!(super::drain_errors(&mut err, &mut log));
        }
        assert!(!super::drain_errors(&mut err, &mut log));
        assert_eq!(log, vec![b'x'; 8192]);
    }

    #[test]
    fn print_helper_large_failure_does_not_block_retry() {
        // Exercise the real child wait loop without GTK, a display or a printer.
        let run = |script: &str| {
            let mut cmd = std::process::Command::new("/bin/sh");
            cmd.args(["-c", script]);
            super::run_command(cmd, Some(std::time::Duration::from_secs(5))).unwrap()
        };
        assert_eq!(run("printf '%1048576s' x >&2 || exit 4; exit 2"), super::FAILED);
        assert_eq!(run("exit 0"), super::DONE);
    }

    #[test]
    fn print_chatty_helper_still_times_out() {
        let mut cmd = std::process::Command::new("/bin/sh");
        cmd.args(["-c", "while :; do printf '%8192s' x >&2 || exit 4; done"]);
        assert!(super::run_command(cmd, Some(std::time::Duration::from_millis(150))).is_err());
    }

    #[test]
    fn print_page_cleanup_after_short_write_or_cancel_preserves_existing_file() {
        use std::io::Write as _;
        let dir = fdl_core::vfs::TestDir::new("webkit-staged-page");
        let path = dir.join("page.html");
        let partial = super::StagedPage::create(path.clone(), |mut file| {
            file.write_all(b"partial")?;
            Err(std::io::Error::other("write failed"))
        });
        assert!(partial.is_err());
        assert!(!path.exists());
        let page = super::StagedPage::create(path.clone(), |mut file| file.write_all(b"complete")).unwrap();
        assert!(super::StagedPage::create(path.clone(), |_| Ok(())).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"complete");
        drop(page);
        assert!(!path.exists());
    }

    /// A one-page PDF gets "1" drawn at its bottom centre, its own drawing kept, and still reads.
    #[test]
    fn page_numbers_go_into_the_pdf() {
        use lopdf::{Dictionary, Document, Object, Stream};
        let mut doc = Document::with_version("1.4");
        let pages = doc.new_object_id();
        let content = doc.add_object(Stream::new(Dictionary::new(), b"0 0 1 rg 10 10 50 50 re f".to_vec()));
        let page = doc.add_object(Dictionary::from_iter([("Type", Object::Name(b"Page".to_vec())), ("Parent", Object::Reference(pages)), ("Contents", Object::Reference(content))]));
        doc.objects.insert(pages, Object::Dictionary(Dictionary::from_iter([("Type", Object::Name(b"Pages".to_vec())), ("Kids", Object::Array(vec![Object::Reference(page)])), ("Count", Object::Integer(1)),
            ("MediaBox", Object::Array(vec![0.into(), 0.into(), Object::Real(595.28), Object::Real(841.89)]))])));
        let catalog = doc.add_object(Dictionary::from_iter([("Type", Object::Name(b"Catalog".to_vec())), ("Pages", Object::Reference(pages))]));
        doc.trailer.set("Root", catalog);
        let dir = fdl_core::vfs::TestDir::new("halo-page-numbers");
        let path = dir.join("a.pdf");
        doc.save(&path).unwrap();
        super::number_pages(&path).unwrap();
        let back = Document::load(&path).unwrap();
        let page = back.get_pages()[&1];
        let text = String::from_utf8_lossy(&back.get_page_content(page)).into_owned();
        assert!(text.starts_with("q") && text.contains("10 10 50 50 re f") && text.contains("(1) Tj"), "{text}");
        assert!(text.contains("295.14 17 Td"), "centred on A4: {text}");
    }
}
