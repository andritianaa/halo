//! Catching a crash inside the process: panics, and the faults that are not panics.
use crate::{Record, record};
use serde_json::json;
use std::{
    ffi::c_void,
    panic::PanicHookInfo,
    path::PathBuf,
    sync::{
        OnceLock,
        atomic::{AtomicUsize, Ordering},
    },
    time::Instant,
};

const FRAMES: usize = 62;
/// A panic caught in a thread can happen again and again.
const MOST: usize = 5;
/// Kept free on the stack, so that a stack overflow can still be written down.
const RESERVE: u32 = 48 * 1024;

#[repr(C)]
struct ExceptionRecord {
    code: u32,
    flags: u32,
    next: *mut ExceptionRecord,
    address: *mut c_void,
}

#[repr(C)]
struct Pointers {
    record: *const ExceptionRecord,
    context: *mut c_void,
}

type Filter = unsafe extern "system" fn(*const Pointers) -> i32;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn SetUnhandledExceptionFilter(filter: Option<Filter>) -> Option<Filter>;
    fn SetThreadStackGuarantee(size: *mut u32) -> i32;
    fn GetModuleHandleExW(flags: u32, address: *const c_void, module: *mut *mut c_void) -> i32;
    fn GetModuleFileNameW(module: *mut c_void, name: *mut u16, size: u32) -> u32;
    fn RtlCaptureStackBackTrace(
        skip: u32,
        count: u32,
        frames: *mut *mut c_void,
        hash: *mut u32,
    ) -> u16;
}

struct App {
    name: &'static str,
    version: &'static str,
    folder: PathBuf,
    started: Instant,
    /// The record of a fault, ready to be completed without allocating.
    path: PathBuf,
    opened: Vec<u8>,
}

static APP: OnceLock<App> = OnceLock::new();
static PANICS: AtomicUsize = AtomicUsize::new(0);

/// Text built in place: a crashed process may no longer allocate.
struct Text {
    bytes: [u8; 8192],
    length: usize,
}

impl Text {
    fn put(&mut self, more: &[u8]) {
        let end = (self.length + more.len()).min(self.bytes.len());
        self.bytes[self.length..end].copy_from_slice(&more[..end - self.length]);
        self.length = end;
    }

    fn number(&mut self, mut value: u64) {
        let mut digits = [0; 20];
        let mut at = digits.len();
        loop {
            at -= 1;
            digits[at] = b'0' + (value % 10) as u8;
            value /= 10;
            if value == 0 {
                break;
            }
        }
        self.put(&digits[at..]);
    }

    fn hex(&mut self, value: u32) {
        for index in (0..8).rev() {
            self.put(&[b"0123456789ABCDEF"[(value >> (index * 4)) as usize & 0xF]]);
        }
    }

    /// `[["Halo.exe",1234],…]`: each address as its module's name, without the folder, and offset.
    fn frames(&mut self, frames: &[*mut c_void]) {
        self.put(b"[");
        for (index, &address) in frames.iter().enumerate() {
            let mut name = [0; 64];
            let (length, base) = module(address, &mut name);
            self.put(if index == 0 { b"[\"" } else { b",[\"" });
            self.put(&name[..length]);
            self.put(b"\",");
            self.number((address as u64).wrapping_sub(base));
            self.put(b"]");
        }
        self.put(b"]");
    }
}

/// The name (letters, digits and `._+-`) and the start of the module holding an address.
fn module(address: *const c_void, name: &mut [u8; 64]) -> (usize, u64) {
    const FROM_ADDRESS: u32 = 4;
    const NOT_COUNTED: u32 = 2;
    let mut module = std::ptr::null_mut();
    let mut path = [0; 260];
    // SAFETY: Windows only looks the address up, and writes at most the size given.
    let length = unsafe {
        if GetModuleHandleExW(FROM_ADDRESS | NOT_COUNTED, address, &raw mut module) == 0 {
            return (0, 0);
        }
        GetModuleFileNameW(module, path.as_mut_ptr(), path.len() as u32)
    };
    let path = &path[..length as usize];
    let start = path
        .iter()
        .rposition(|&c| c == u16::from(b'\\'))
        .map_or(0, |at| at + 1);
    let letters = path[start..].iter().filter_map(|&c| u8::try_from(c).ok());
    let mut count = 0;
    for (to, letter) in name
        .iter_mut()
        .zip(letters.filter(|c| c.is_ascii_alphanumeric() || b"._+-".contains(c)))
    {
        *to = letter;
        count += 1;
    }
    (count, module as u64)
}

fn stack(into: &mut [*mut c_void]) -> usize {
    // SAFETY: Writes at most as many addresses as the slice holds.
    unsafe {
        RtlCaptureStackBackTrace(
            0,
            into.len() as u32,
            into.as_mut_ptr(),
            std::ptr::null_mut(),
        )
    }
    .into()
}

fn panicked(info: &PanicHookInfo<'_>) {
    let Some(app) = APP.get() else { return };
    if PANICS.fetch_add(1, Ordering::Relaxed) >= MOST {
        return;
    }
    let payload = info.payload();
    let message = payload
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
        .unwrap_or_default();
    let place = info
        .location()
        .map(|at| record::place(at.file(), at.line(), at.column()));
    let thread = std::thread::current();
    let thread = thread.name().map_or_else(|| "other".into(), record::scrub);
    let mut addresses = [std::ptr::null_mut(); FRAMES];
    let count = stack(&mut addresses);
    let frames: Vec<_> = addresses[..count]
        .iter()
        .map(|&address| {
            let mut name = [0; 64];
            let (length, base) = module(address, &mut name);
            json!([
                String::from_utf8_lossy(&name[..length]),
                (address as u64).wrapping_sub(base)
            ])
        })
        .collect();
    let _ = Record::new(app.name, app.version, "panic")
        .with("code", "panic")
        .with("message", record::scrub(message))
        .with("location", place.unwrap_or_default())
        .with("thread", thread)
        .with("uptime", app.started.elapsed().as_secs())
        .with("frames", frames)
        .save(&app.folder);
}

/// Writes the record, then lets Windows end the process as it would have.
unsafe extern "system" fn fault(pointers: *const Pointers) -> i32 {
    const CONTINUE_SEARCH: i32 = 0;
    let Some(app) = APP.get() else {
        return CONTINUE_SEARCH;
    };
    // SAFETY: Windows gives a valid structure for the time of this call, or null.
    let record = unsafe {
        pointers
            .as_ref()
            .and_then(|pointers| pointers.record.as_ref())
    };
    let (code, address) = record.map_or((0, std::ptr::null_mut()), |record| {
        (record.code, record.address)
    });
    let mut frames = [std::ptr::null_mut(); FRAMES];
    frames[0] = address;
    let count = 1 + stack(&mut frames[1..]);
    let mut text = Text {
        bytes: [0; 8192],
        length: 0,
    };
    text.put(&app.opened);
    text.put(b"\"code\":\"0x");
    text.hex(code);
    text.put(b"\",\"uptime\":");
    text.number(app.started.elapsed().as_secs());
    text.put(b",\"frames\":");
    text.frames(&frames[..count]);
    text.put(b"}");
    let _ = std::fs::write(&app.path, &text.bytes[..text.length]);
    CONTINUE_SEARCH
}

/// Watches the whole process from now on. The records go to `folder`.
pub fn install(folder: PathBuf, (name, version): (&'static str, &'static str)) {
    let app = App {
        name,
        version,
        path: record::new_path(&folder, "exception"),
        opened: Record::new(name, version, "exception").opened(),
        started: Instant::now(),
        folder,
    };
    let _ = std::fs::create_dir_all(&app.folder);
    if APP.set(app).is_err() {
        return;
    }
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        panicked(info);
        before(info);
    }));
    let mut reserve = RESERVE;
    // SAFETY: The filter and what it reads live as long as the process.
    unsafe {
        SetThreadStackGuarantee(&raw mut reserve);
        SetUnhandledExceptionFilter(Some(fault));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run again as another process by the test below: crashes on purpose.
    #[test]
    #[ignore = "crashes on purpose"]
    fn crash() {
        let Some(folder) = std::env::var_os("HALO_CRASH_TEST") else {
            return;
        };
        install(folder.into(), ("Halo", "9.9.9"));
        let text = "Mon journal secret";
        let _ = std::thread::Builder::new()
            .name("Halo test".into())
            .spawn(move || {
                panic!("cannot read \"{text}\" at C:\\Users\\Rose");
            })
            .map(std::thread::JoinHandle::join);
        // SAFETY: None, on purpose: this is the fault to be written down.
        unsafe { std::ptr::write_volatile(8 as *mut u64, 1) };
    }

    #[test]
    fn a_panic_and_a_fault_are_written_without_what_the_user_wrote() -> std::io::Result<()> {
        let folder = std::env::temp_dir().join(format!("halo-crash-native-{}", std::process::id()));
        let ended = std::process::Command::new(std::env::current_exe()?)
            .args([
                "native::tests::crash",
                "--exact",
                "--ignored",
                "--test-threads=1",
            ])
            .env("HALO_CRASH_TEST", &folder)
            .output()?;
        assert!(!ended.status.success());
        let found: Vec<String> = crate::pending(&folder)
            .into_iter()
            .map(|(_, text)| text)
            .collect();
        assert_eq!(found.len(), 2, "{found:?}");
        for text in &found {
            assert!(
                !text.contains("journal") && !text.contains("Rose"),
                "{text}"
            );
            assert!(
                text.contains("\"version\":\"9.9.9\"") && text.contains("halo_crash-"),
                "{text}"
            );
        }
        assert!(found.iter().any(|text| text.contains("0xC0000005")));
        assert!(
            found
                .iter()
                .any(|text| text.contains("native.rs:") && text.contains("Halo test"))
        );
        std::fs::remove_dir_all(folder)
    }
}
