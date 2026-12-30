//! Some crashes end the process before it can write anything. Windows keeps its own report of
//! those (`Report.wer`): the module, the offset and the code are read from it.
use crate::Record;
use serde_json::json;
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// Its date is when this copy first looked: older crashes are not reported.
const SINCE: &str = ".since";
/// A record of ours this close to the report of Windows is the same crash.
const SAME: u64 = 60;

fn stores() -> Vec<PathBuf> {
    ["LOCALAPPDATA", "PROGRAMDATA"]
        .into_iter()
        .filter_map(std::env::var_os)
        .map(|folder| PathBuf::from(folder).join("Microsoft\\Windows\\WER"))
        .flat_map(|folder| ["ReportArchive", "ReportQueue"].map(|name| folder.join(name)))
        .collect()
}

/// Adds the crashes of `exe` that Windows saw to the records of `folder`. Slow: not for the
/// thread of a window.
pub fn import(folder: &Path, (app, exe): (&str, &str)) {
    let _ = read(&stores(), folder, (app, exe));
}

fn read(stores: &[PathBuf], folder: &Path, (app, exe): (&str, &str)) -> io::Result<()> {
    let mark = folder.join(SINCE);
    let Ok(since) = fs::metadata(&mark).and_then(|data| data.modified()) else {
        fs::create_dir_all(folder)?;
        return fs::write(mark, "");
    };
    let ours: Vec<u64> = fs::read_dir(folder)?
        .flatten()
        .filter_map(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .split('-')
                .next()?
                .parse()
                .ok()
        })
        .collect();
    let mut newest = since;
    for store in stores {
        for entry in fs::read_dir(store).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            let exe = exe.to_lowercase();
            if !["appcrash", "apphang"]
                .iter()
                .any(|kind| name.starts_with(&format!("{kind}_{exe}_")))
            {
                continue;
            }
            let path = entry.path().join("Report.wer");
            let Ok(at) = fs::metadata(&path).and_then(|data| data.modified()) else {
                continue;
            };
            if at <= since {
                continue;
            }
            newest = newest.max(at);
            let secs = at.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
            if ours.iter().any(|&known| known.abs_diff(secs) <= SAME) {
                continue;
            }
            if let Some(record) = fs::read(path)
                .ok()
                .and_then(|bytes| parse(&text(&bytes), app))
            {
                record.with("at", secs).save(folder)?;
            }
        }
    }
    if newest > since {
        // The file system may round the date down.
        let next = newest + Duration::from_millis(1);
        fs::File::options()
            .append(true)
            .open(mark)?
            .set_modified(next.min(SystemTime::now()).max(newest))?;
    }
    Ok(())
}

/// These reports are written in UTF-16.
fn text(bytes: &[u8]) -> String {
    match bytes {
        [0xFF, 0xFE, rest @ ..] => {
            let units: Vec<_> = rest
                .chunks_exact(2)
                .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
                .collect();
            String::from_utf16_lossy(&units)
        }
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

fn parse(report: &str, app: &str) -> Option<Record> {
    let value = |name: &str| {
        report.lines().find_map(|line| {
            let (key, value) = line.split_once('=')?;
            (key.trim() == name).then(|| value.trim())
        })
    };
    // Names are translated by Windows; places are not.
    let part = |index: usize| value(&format!("Sig[{index}].Value")).unwrap_or_default();
    let hex = |text: &str| u64::from_str_radix(text.trim_start_matches("0x"), 16).ok();
    let digits = |c: &char| c.is_ascii_digit() || *c == '.';
    let version: String = part(1).chars().filter(digits).collect();
    // Windows adds a fourth number.
    let version = version.split('.').take(3).collect::<Vec<_>>().join(".");
    let event = value("EventType")?;
    let record = Record::new(app, &version, "windows");
    let (code, offset) = match event {
        "APPCRASH" => (part(6), part(7)),
        "BEX" | "BEX64" => (part(7), part(6)),
        "AppHangB1" | "AppHangXProcB1" => return Some(record.with("code", "hang")),
        _ => return None,
    };
    let module: String = part(3)
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || "._+-".contains(*c))
        .take(64)
        .collect();
    Some(
        record
            .with("code", format!("0x{:08X}", hex(code)?))
            .with("frames", json!([[module, hex(offset)?]])),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const REPORT: &str = "Version=1\r\nEventType=APPCRASH\r\nEventTime=134114321123456789\r\nSig[0].Name=Nom d’application\r\nSig[0].Value=Halo.exe\r\nSig[1].Name=Version\r\nSig[1].Value=1.0.2.0\r\nSig[3].Value=d2d1.dll\r\nSig[6].Name=Code\r\nSig[6].Value=c0000005\r\nSig[7].Value=000000000001a2b3\r\nLoadedModule[0]=C:\\Users\\Rose\\Halo.exe\r\n";

    fn folders() -> io::Result<[PathBuf; 2]> {
        let root = std::env::temp_dir().join(format!("halo-wer-{}", std::process::id()));
        let both = [root.join("records"), root.join("store")];
        for folder in &both {
            fs::create_dir_all(folder)?;
        }
        Ok(both)
    }

    #[test]
    fn a_report_of_windows_gives_the_place_and_nothing_else() {
        let record = Record::opened(parse(REPORT, "Halo").unwrap());
        let text = String::from_utf8(record).unwrap();
        for part in [
            "\"version\":\"1.0.2\"",
            "0xC0000005",
            "[[\"d2d1.dll\",107187]]",
        ] {
            assert!(text.contains(part), "{part} in {text}");
        }
        assert!(!text.contains("Rose"));
        let bex = REPORT
            .replace("APPCRASH", "BEX64")
            .replace("c0000005", "1f")
            .replace("000000000001a2b3", "c0000409");
        let text = String::from_utf8(parse(&bex, "Halo").unwrap().opened()).unwrap();
        assert!(text.contains("0xC0000409") && text.contains("[[\"d2d1.dll\",31]]"));
        assert!(parse("EventType=Other", "Halo").is_none());
    }

    #[test]
    fn only_new_reports_of_this_app_are_read_and_once() -> io::Result<()> {
        let [records, store] = folders()?;
        let add = |name: &str, ahead: u64| -> io::Result<()> {
            let folder = store.join(name);
            fs::create_dir_all(&folder)?;
            let mut bytes = vec![0xFF, 0xFE];
            bytes.extend(REPORT.encode_utf16().flat_map(u16::to_le_bytes));
            fs::write(folder.join("Report.wer"), bytes)?;
            let file = fs::File::options()
                .append(true)
                .open(folder.join("Report.wer"))?;
            file.set_modified(SystemTime::now() + Duration::from_secs(ahead))
        };
        let count = || pending_count(&records);
        let look = || read(&[store.clone()], &records, ("Halo", "Halo.exe"));
        add("AppCrash_Halo.exe_1", 0)?;
        std::thread::sleep(Duration::from_millis(30));
        look()?;
        assert_eq!(count(), 0, "from before");
        std::thread::sleep(Duration::from_millis(30));
        add("AppCrash_Halo.exe_2", 0)?;
        add("AppCrash_Other.exe_3", 0)?;
        look()?;
        assert_eq!(count(), 1);
        look()?;
        assert_eq!(count(), 1, "read once");
        fs::remove_dir_all(records.parent().unwrap())
    }

    fn pending_count(folder: &Path) -> usize {
        crate::pending(folder).len()
    }
}
