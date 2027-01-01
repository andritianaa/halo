//! Sends the crash records of earlier runs to Halo's server, unless the user turned that off. A
//! new copy also says once that it was installed.
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
    time::Duration,
};
use vnotch_core::settings::NotchSettings;

const APP: &str = "Halo";
/// The start of Halo comes first.
const AFTER: Duration = Duration::from_secs(15);
const TIMEOUT: Duration = Duration::from_secs(20);

/// The choice as Halo last knew it. Halo notes may have changed it since.
static KNOWN: Mutex<bool> = Mutex::new(true);

fn known(now: bool) -> bool {
    let mut known = KNOWN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    std::mem::replace(&mut *known, now)
}

fn folder() -> PathBuf {
    halo_crash::folder().join("crashes")
}

pub fn install() {
    halo_crash::install(folder(), (APP, env!("CARGO_PKG_VERSION")));
}

/// The switch may have been changed in Halo notes since the last time.
pub fn read_choice(settings: &mut NotchSettings) {
    settings.send_crash_reports = halo_crash::wanted();
    known(settings.send_crash_reports);
}

/// Saves the choice where Halo notes sees it too, only when it was made here: another setting
/// must not bring back what was turned off in Halo notes.
pub fn follow(settings: &NotchSettings) {
    let wanted = settings.send_crash_reports;
    let saved = if known(wanted) == wanted {
        Ok(())
    } else {
        halo_crash::want(wanted)
    };
    let saved = halo_crash::local_only(settings.enable_local_only_mode).and(saved);
    if let Err(error) = saved {
        crate::media::report(format_args!("Saving the choice of crash reports: {error}"));
    }
}

pub fn start() {
    let thread = std::thread::Builder::new().name("Halo crash reports".into());
    let started = thread.spawn(|| {
        std::thread::sleep(AFTER);
        // Copies made while working on Halo do not count.
        if !cfg!(debug_assertions) && !halo_crash::counted() && halo_crash::allowed() {
            count(halo_crash::INSTALLED);
        }
        send(halo_crash::ADDRESS, &folder());
    });
    if let Err(error) = started {
        crate::media::report(format_args!("Crash reports: {error}"));
    }
}

fn client() -> reqwest::Result<reqwest::Client> {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(TIMEOUT)
        .build()
}

/// One word, and nothing that tells this PC from another. Offline, the next start tries again.
fn count(address: &str) {
    let (Ok(client), Ok(runtime)) = (client(), vnotch_rust::sys::m09::shared_tokio_runtime())
    else {
        return;
    };
    let post = client.post(address).body("installed");
    let heard = runtime.block_on(async { post.send().await });
    if heard.is_ok_and(|answer| answer.status().is_success())
        && let Err(error) = halo_crash::set_counted()
    {
        crate::media::report(format_args!("Remembering the installation: {error}"));
    }
}

fn send(address: &str, folder: &Path) {
    halo_crash::import(folder, (APP, "Halo.exe"));
    let Ok(client) = client() else {
        return;
    };
    let Ok(runtime) = vnotch_rust::sys::m09::shared_tokio_runtime() else {
        return;
    };
    for (path, text) in halo_crash::pending(folder) {
        // Asked each time: the user may turn it off meanwhile.
        if !halo_crash::allowed() {
            return;
        }
        let post = client
            .post(address)
            .header("Content-Type", "application/json")
            .body(text);
        // Offline or refused: the record waits for the next start.
        if !runtime
            // Inside the runtime: the time limit is set as soon as the request is made.
            .block_on(async { post.send().await })
            .is_ok_and(|answer| answer.status().is_success())
        {
            return;
        }
        halo_crash::sent(&path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    /// What one request holds, until its last byte is `last`.
    fn hear(
        server: std::net::TcpListener,
        last: u8,
    ) -> std::thread::JoinHandle<std::io::Result<String>> {
        std::thread::spawn(move || {
            let (mut stream, _) = server.accept()?;
            let mut text = Vec::new();
            while text.last() != Some(&last) {
                let mut part = [0; 1024];
                let length = stream.read(&mut part)?;
                text.extend_from_slice(&part[..length]);
            }
            stream.write_all(b"HTTP/1.1 400 Bad Request\r\nConnection: close\r\n\r\n")?;
            Ok(String::from_utf8_lossy(&text).into_owned())
        })
    }

    #[test]
    fn a_new_copy_says_one_word_and_nothing_about_the_pc() -> std::io::Result<()> {
        let server = std::net::TcpListener::bind("127.0.0.1:0")?;
        let address = format!("http://{}/installed", server.local_addr()?);
        let received = hear(server, b'd');
        // Refused here, so that this test leaves no mark on the PC.
        count(&address);
        let text = received.join().map_err(|_| std::io::ErrorKind::Other)??;
        let (head, body) = text
            .split_once("\r\n\r\n")
            .ok_or(std::io::ErrorKind::Other)?;
        assert!(head.starts_with("POST /installed "));
        assert_eq!(body, "installed");
        for line in head.lines().skip(1) {
            let name = line
                .split(':')
                .next()
                .unwrap_or_default()
                .to_ascii_lowercase();
            assert!(
                ["host", "accept", "content-length"].contains(&name.as_str()),
                "{line}"
            );
        }
        Ok(())
    }

    #[test]
    fn a_record_is_sent_once_and_stays_on_the_pc() -> std::io::Result<()> {
        let folder = std::env::temp_dir().join(format!("halo-send-{}", std::process::id()));
        std::fs::create_dir_all(&folder)?;
        std::fs::write(folder.join("1-1-0-panic.json"), r#"{"app":"Halo"}"#)?;
        let server = std::net::TcpListener::bind("127.0.0.1:0")?;
        let address = format!("http://{}/crash", server.local_addr()?);
        let received = std::thread::spawn(move || -> std::io::Result<String> {
            let (mut stream, _) = server.accept()?;
            let mut text = Vec::new();
            while !text.ends_with(b"}") {
                let mut part = [0; 1024];
                let length = stream.read(&mut part)?;
                text.extend_from_slice(&part[..length]);
            }
            stream.write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n")?;
            Ok(String::from_utf8_lossy(&text).into_owned())
        });
        send(&address, &folder);
        let received = received.join().map_err(|_| std::io::ErrorKind::Other)??;
        assert!(received.starts_with("POST /crash") && received.ends_with(r#"{"app":"Halo"}"#));
        assert!(folder.join("1-1-0-panic.sent.json").exists());
        assert!(halo_crash::pending(&folder).is_empty());
        std::fs::remove_dir_all(folder)
    }
}
