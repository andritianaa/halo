//! What a crash record holds, and what is taken out of it.
use serde_json::{Map, Value, json};
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

/// Records kept on disk, sent or not; the oldest go.
const KEEP: usize = 30;
/// The most reports sent at one start: an app that crashes in a loop must not flood the server.
pub const SEND_AT_ONCE: usize = 10;
const MESSAGE: usize = 300;

pub(crate) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub struct Record(Map<String, Value>);

impl Record {
    /// `kind` is where it was caught: `panic`, `exception` or `windows`.
    #[must_use]
    pub fn new(app: &str, version: &str, kind: &str) -> Self {
        let fields = json!({
            "v": 1, "app": app, "version": version, "kind": kind, "os": "windows",
            "os_build": os_build(), "arch": std::env::consts::ARCH, "at": now(),
        });
        Self(fields.as_object().cloned().unwrap_or_default())
    }

    #[must_use]
    pub fn with(mut self, name: &str, value: impl Into<Value>) -> Self {
        self.0.insert(name.into(), value.into());
        self
    }

    /// The JSON text without its closing brace, for a handler that must not allocate.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub(crate) fn opened(self) -> Vec<u8> {
        let mut text = Value::Object(self.0).to_string().into_bytes();
        text.pop();
        text.push(b',');
        text
    }

    /// # Errors
    /// When the file could not be written.
    pub fn save(self, folder: &Path) -> io::Result<()> {
        fs::create_dir_all(folder)?;
        let path = new_path(folder, self.0["kind"].as_str().unwrap_or("crash"));
        let part = path.with_extension("part");
        fs::write(&part, Value::Object(self.0).to_string())?;
        fs::rename(part, path)
    }
}

/// A name no other record has: when, which process, which one of it.
pub(crate) fn new_path(folder: &Path, kind: &str) -> PathBuf {
    use std::sync::atomic::{AtomicU32, Ordering};
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let next = NEXT.fetch_add(1, Ordering::Relaxed);
    folder.join(format!(
        "{}-{}-{next}-{kind}.json",
        now(),
        std::process::id()
    ))
}

/// The build of Windows, such as 26100; 0 elsewhere.
fn os_build() -> u32 {
    #[cfg(windows)]
    {
        #[repr(C)]
        struct Info {
            size: u32,
            major: u32,
            minor: u32,
            build: u32,
            platform: u32,
            pack: [u16; 128],
        }
        #[link(name = "ntdll")]
        unsafe extern "system" {
            fn RtlGetVersion(info: *mut Info) -> i32;
        }
        let mut info = Info {
            size: size_of::<Info>() as u32,
            major: 0,
            minor: 0,
            build: 0,
            platform: 0,
            pack: [0; 128],
        };
        // SAFETY: Windows fills a structure whose size is given.
        if unsafe { RtlGetVersion(&raw mut info) } == 0 {
            return info.build;
        }
    }
    0
}

/// A message with what could be the user's taken out: anything quoted, paths, addresses, long
/// numbers, and text that is not plain English letters.
#[must_use]
pub fn scrub(message: &str) -> String {
    let mut text = String::new();
    let mut quote = None;
    for c in message.chars() {
        if let Some(end) = quote {
            if c == end {
                quote = None;
            }
            continue;
        }
        let opens = matches!(c, '"' | '`')
            || c == '\'' && !text.ends_with(|p: char| p.is_ascii_alphanumeric());
        if opens {
            quote = Some(c);
        }
        if opens || !c.is_ascii() || c.is_ascii_control() {
            if !text.ends_with('…') {
                text.push('…');
            }
            continue;
        }
        text.push(c);
    }
    let words: Vec<_> = text
        .split(' ')
        .map(|word| {
            let digits = word.chars().filter(char::is_ascii_digit).count();
            if word.contains(['/', '\\', '@']) || digits > 4 {
                "…"
            } else {
                word
            }
        })
        .collect();
    words.join(" ").chars().take(MESSAGE).collect()
}

/// `src/board/mod.rs:12:5`: the end of a path of the source code, never a folder of this PC.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn place(file: &str, line: u32, column: u32) -> String {
    let file = file.replace('\\', "/");
    let parts: Vec<_> = file.split('/').collect();
    format!(
        "{}:{line}:{column}",
        parts[parts.len().saturating_sub(4)..].join("/")
    )
}

fn records(folder: &Path) -> Vec<PathBuf> {
    let mut files: Vec<_> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .collect();
    files.sort();
    files
}

/// The records not sent yet, newest first. The oldest of all leave the disk.
#[must_use]
pub fn pending(folder: &Path) -> Vec<(PathBuf, String)> {
    let files = records(folder);
    for old in files.iter().take(files.len().saturating_sub(KEEP)) {
        let _ = fs::remove_file(old);
    }
    files
        .iter()
        .rev()
        .take(KEEP)
        .filter(|path| !path.to_string_lossy().ends_with(".sent.json"))
        .filter_map(|path| Some((path.clone(), fs::read_to_string(path).ok()?)))
        // A crash can cut its own record short.
        .filter(|(_, text)| serde_json::from_str::<Value>(text).is_ok())
        .take(SEND_AT_ONCE)
        .collect()
}

/// Marks a record as sent. It stays on the PC, where the user can read it.
pub fn sent(path: &Path) {
    let _ = fs::rename(path, path.with_extension("sent.json"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_of_the_user_stays_in_a_message() {
        let said = scrub(
            "byte index 5 is not a char boundary; it is inside 'é' (bytes 4..6) of `Mon journal secret` at C:\\Users\\Rose\\notes.md é 123456",
        );
        for private in ["journal", "Rose", "notes.md", "é", "123456"] {
            assert!(!said.contains(private), "{private} in {said}");
        }
        assert!(said.starts_with("byte index 5 is not a char boundary"));
        let plain = "index out of bounds: the len is 3 but the index is 7";
        assert_eq!(scrub(plain), plain);
        assert!(scrub(&"a ".repeat(900)).len() <= MESSAGE);
    }

    #[test]
    fn a_place_is_the_end_of_the_path() {
        assert_eq!(
            place("C:\\Users\\Rose\\halo\\rust\\crates\\app\\src\\a.rs", 3, 9),
            "crates/app/src/a.rs:3:9"
        );
        assert_eq!(place("src/a.rs", 1, 2), "src/a.rs:1:2");
    }

    #[test]
    fn records_wait_until_sent_and_the_oldest_leave() -> io::Result<()> {
        let folder = std::env::temp_dir().join(format!("halo-crash-{}", std::process::id()));
        fs::create_dir_all(&folder)?;
        for index in 0..KEEP + 5 {
            let path = folder.join(format!("{:03}-panic.json", index));
            fs::write(path, "{}")?;
        }
        fs::write(folder.join("900-cut.json"), "{\"v\":1,")?;
        Record::new("Halo", "1.0.2", "panic")
            .with("message", "x")
            .save(&folder)?;
        let first = pending(&folder);
        assert_eq!(first.len(), SEND_AT_ONCE);
        assert_eq!(records(&folder).len(), KEEP);
        let left = records(&folder).len();
        sent(&first[0].0);
        assert_eq!(records(&folder).len(), left, "it stays on the PC");
        assert!(pending(&folder).iter().all(|(path, _)| *path != first[0].0));
        fs::remove_dir_all(folder)
    }
}
