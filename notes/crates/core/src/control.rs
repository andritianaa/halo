//! The channel `halo-note --cli window` drives the running app through. Each running app listens on a
//! socket (a named pipe on Windows) only its user can open, one per process, and leaves a note
//! of itself beside it (`<pid>.json`); the CLI reads the notes, picks an app and sends it one
//! request. A request and its answer are one line of JSON each. Not a `halonotes://` link: a
//! web page can open those, and it must not move or resize anyone's windows.
//!
//! Where: a folder of this user's (macOS: the per-user temporary folder; Linux:
//! `$XDG_RUNTIME_DIR`, else a 0700 folder of its own in the temporary one; Windows: Halo notes's
//! local data), named after Halo notes's local data (`app_dirs::local_data_dir`), so a run with
//! `HALO_NOTES_HOME` (tests, previews on a library of their own) finds only apps on that library.

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::time::Duration;

use serde_json::{Value, json};

/// Longest request or answer read.
const MAX: u64 = 1 << 20;

/// A running app as its note says.
#[derive(Clone, Debug)]
pub struct Instance {
    pub pid: u32,
    /// The program it runs (`halo_notes`).
    pub exe: PathBuf,
    /// When it started, seconds since 1970: the newest is asked first.
    pub started: u64,
}

fn scope() -> String {
    use sha2::{Digest, Sha256};
    // Halo notes's local data is the user's own (their home's, or the run's HALO_NOTES_HOME's)
    let d = Sha256::digest(crate::app_dirs::local_data_dir().display().to_string());
    d[..4].iter().map(|b| format!("{b:02x}")).collect()
}

/// The folder of notes (and, but on Windows, of sockets); made private to this user.
pub fn dir() -> std::io::Result<PathBuf> {
    #[cfg(target_os = "macos")]
    let d = std::env::temp_dir().join(format!("qmd-{}", scope()));
    #[cfg(target_os = "linux")]
    let d = match std::env::var_os("XDG_RUNTIME_DIR").filter(|d| !d.is_empty()) {
        Some(r) => PathBuf::from(r).join(format!("qmd-{}", scope())),
        None => std::env::temp_dir().join(format!("qmd-{}", scope())),
    };
    #[cfg(windows)]
    let d = crate::app_dirs::local_data_dir().join("control");
    #[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
    let d = std::env::temp_dir().join(format!("qmd-{}", scope()));
    std::fs::create_dir_all(&d)?;
    private(&d)?;
    Ok(d)
}

/// Made 0700: only its owner may do that, so one somebody else made in a shared temporary folder fails here.
fn private(d: &std::path::Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(d, std::fs::Permissions::from_mode(0o700))?;
    }
    let _ = d;
    Ok(())
}

#[cfg(unix)]
fn socket(dir: &std::path::Path, pid: u32) -> PathBuf { dir.join(format!("{pid}.sock")) }

#[cfg(windows)]
fn pipe(pid: u32) -> String { format!(r"\\.\pipe\halo-notes-{}-{pid}", scope()) }

/// The apps that left a note, newest first. Notes of apps that are gone are removed.
pub fn instances() -> Vec<Instance> { dir().map(|d| instances_in(&d)).unwrap_or_default() }

fn instances_in(d: &std::path::Path) -> Vec<Instance> {
    let mut out = vec![];
    for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
        let p = e.path();
        if p.extension().and_then(|x| x.to_str()) != Some("json") { continue; }
        let Some(v) = std::fs::read(&p).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) else { continue };
        let Some(pid) = v["pid"].as_u64().map(|p| p as u32) else { continue };
        if !alive(pid) { remove_note(d, pid); continue; }
        out.push(Instance { pid, exe: PathBuf::from(v["exe"].as_str().unwrap_or_default()), started: v["started"].as_u64().unwrap_or(0) });
    }
    out.sort_by_key(|i| std::cmp::Reverse(i.started));
    out
}

fn remove_note(d: &std::path::Path, pid: u32) {
    let _ = std::fs::remove_file(d.join(format!("{pid}.json")));
    #[cfg(unix)]
    let _ = std::fs::remove_file(socket(d, pid));
}

/// Whether process `pid` still runs; unknown: yes (the request then says).
fn alive(pid: u32) -> bool {
    #[cfg(target_os = "linux")]
    return std::path::Path::new(&format!("/proc/{pid}")).exists();
    #[cfg(target_os = "macos")]
    return unsafe { libc::kill(pid as i32, 0) == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM) };
    #[cfg(windows)]
    return unsafe {
        use windows_sys::Win32::Foundation::{CloseHandle, STILL_ACTIVE};
        use windows_sys::Win32::System::Threading::{GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() { return std::io::Error::last_os_error().raw_os_error() == Some(5); } // ERROR_ACCESS_DENIED: there, not ours
        let mut code = 0u32;
        let running = GetExitCodeProcess(h, &mut code) == 0 || code == STILL_ACTIVE as u32;
        CloseHandle(h);
        running
    };
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    { let _ = pid; true }
}

/// Sends `request` to app `to` and waits up to `wait` for its answer.
pub fn ask(to: &Instance, request: &Value, wait: Duration) -> std::io::Result<Value> { ask_in(&dir()?, to, request, wait) }

fn ask_in(d: &std::path::Path, to: &Instance, request: &Value, wait: Duration) -> std::io::Result<Value> {
    let mut line = serde_json::to_vec(request)?;
    line.push(b'\n');
    #[cfg(unix)]
    let stream = {
        let s = std::os::unix::net::UnixStream::connect(socket(d, to.pid))?;
        s.set_read_timeout(Some(wait))?;
        s.set_write_timeout(Some(wait))?;
        s
    };
    #[cfg(windows)]
    let stream = {
        let name = pipe(to.pid);
        let start = std::time::Instant::now();
        // between two clients the app makes its pipe anew (not found), or another is being answered (busy, 231)
        loop {
            match std::fs::OpenOptions::new().read(true).write(true).open(&name) {
                Ok(f) => break f,
                Err(e) if start.elapsed() < wait && (e.kind() == std::io::ErrorKind::NotFound || e.raw_os_error() == Some(231)) => std::thread::sleep(Duration::from_millis(50)),
                Err(e) => return Err(e),
            }
        }
    };
    #[cfg(windows)]
    let _ = d;
    #[cfg(not(any(unix, windows)))]
    let stream: std::fs::File = { let _ = (d, to, wait); return Err(std::io::ErrorKind::Unsupported.into()) };
    let mut w = &stream;
    w.write_all(&line)?;
    w.flush()?;
    read_line(&stream)
}

fn read_line(from: impl std::io::Read) -> std::io::Result<Value> {
    let mut buf = Vec::new();
    BufReader::new(from.take(MAX)).read_until(b'\n', &mut buf)?;
    serde_json::from_slice(&buf).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
}

/// The app's side: listens in the background, answering each request with `answer` (which may
/// wait for the app's main thread); leaves its note while it runs.
pub fn serve(answer: impl Fn(Value) -> Value + Send + 'static) -> std::io::Result<()> { serve_in(&dir()?, answer) }

fn serve_in(d: &std::path::Path, answer: impl Fn(Value) -> Value + Send + 'static) -> std::io::Result<()> {
    let pid = std::process::id();
    #[cfg(unix)]
    let listener = {
        let p = socket(d, pid);
        let _ = std::fs::remove_file(&p);
        let l = std::os::unix::net::UnixListener::bind(&p)?;
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600))?;
        l
    };
    let started = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_secs());
    let exe = std::env::current_exe().unwrap_or_default();
    let note = json!({ "pid": pid, "exe": exe, "started": started, "version": env!("CARGO_PKG_VERSION") });
    std::fs::write(d.join(format!("{pid}.json")), serde_json::to_vec(&note)?)?;
    std::thread::Builder::new().name("control".into()).spawn(move || {
        let reply = |request: std::io::Result<Value>| -> Vec<u8> {
            let v = match request { Ok(r) => answer(r), Err(e) => json!({ "error": { "code": "bad_request", "message": e.to_string() } }) };
            let mut out = serde_json::to_vec(&v).unwrap_or_default();
            out.push(b'\n');
            out
        };
        #[cfg(unix)]
        for s in listener.incoming().flatten() {
            let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
            let out = reply(read_line(&s));
            let _ = (&s).write_all(&out);
        }
        #[cfg(windows)]
        windows_pipe::serve(&pipe(pid), &reply);
    })?;
    Ok(())
}

/// Drops the note of an app that no longer answers.
pub fn forget(pid: u32) { if let Ok(d) = dir() { remove_note(&d, pid); } }

/// The app leaves no note when it quits.
pub fn stop() { if let Ok(d) = dir() { remove_note(&d, std::process::id()); } }

#[cfg(windows)]
mod windows_pipe {
    use std::os::windows::io::FromRawHandle;
    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_PIPE_CONNECTED, GetLastError, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{FlushFileBuffers, PIPE_ACCESS_DUPLEX};
    use windows_sys::Win32::System::Pipes::{ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT};

    /// One client at a time; the pipe's default security lets only this user, the system and
    /// administrators write to it (others may at most read, and there is nothing to read).
    pub fn serve(name: &str, reply: &dyn Fn(std::io::Result<serde_json::Value>) -> Vec<u8>) {
        let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
        loop {
            let h = unsafe { CreateNamedPipeW(wide.as_ptr(), PIPE_ACCESS_DUPLEX, PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS, 1, 1 << 16, 1 << 16, 0, std::ptr::null()) };
            if h == INVALID_HANDLE_VALUE { return; }
            if unsafe { ConnectNamedPipe(h, std::ptr::null_mut()) } == 0 && unsafe { GetLastError() } != ERROR_PIPE_CONNECTED {
                unsafe { CloseHandle(h) };
                continue;
            }
            // the handle as a file for reading and writing; it closes it
            let f = unsafe { std::fs::File::from_raw_handle(h as _) };
            let out = reply(super::read_line(&f));
            use std::io::Write;
            let _ = (&f).write_all(&out);
            unsafe { FlushFileBuffers(h); DisconnectNamedPipe(h); }
            drop(f);
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn a_request_reaches_the_app_and_its_answer_comes_back() {
        let t = crate::vfs::TestDir::new("control");
        let d = t.to_path_buf();
        private(&d).unwrap();
        // one gone: its note is cleared away
        std::fs::write(d.join("999999.json"), r#"{"pid": 999999, "exe": "x", "started": 1}"#).unwrap();
        serve_in(&d, |r| json!({ "echo": r["op"] })).unwrap();
        let all = instances_in(&d);
        assert_eq!(all.iter().map(|i| i.pid).collect::<Vec<_>>(), [std::process::id()]);
        assert!(!d.join("999999.json").exists());
        assert_eq!(ask_in(&d, &all[0], &json!({ "op": "window" }), Duration::from_secs(5)).unwrap(), json!({ "echo": "window" }));
        assert_eq!(ask_in(&d, &all[0], &json!({ "op": "again" }), Duration::from_secs(5)).unwrap(), json!({ "echo": "again" }));
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&d).unwrap().permissions().mode() & 0o777, 0o700);
        assert_eq!(std::fs::metadata(d.join(format!("{}.sock", std::process::id()))).unwrap().permissions().mode() & 0o777, 0o600);
        // a note left by an app that was killed, its pid alive in another program: refused, not hung
        std::fs::write(d.join("1.json"), r#"{"pid": 1, "exe": "x", "started": 0}"#).unwrap();
        let old = instances_in(&d).into_iter().find(|i| i.pid == 1).expect("pid 1 runs");
        assert!(matches!(ask_in(&d, &old, &json!({}), Duration::from_secs(5)).unwrap_err().kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::ConnectionRefused));
    }
}
