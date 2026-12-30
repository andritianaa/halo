//! What is left of end-to-end encryption on the desktop and phones (cloud-e2ee-removal.md; the user,
//! 2026-12-18): the runtime's side of 输入恢复码 for a folder still encrypted that no device here can open
//! (the keys opened for this run, nothing written; the next sync makes the folder plaintext). Goes with the
//! migration (下线条件 there).

use super::runtime::{Event, background, log};
use fdl_core::remote::cloud::local::{self, Api, Home};
use fdl_core::remote::cloud::status::E2ee;
use fdl_core::remote::Http;
use std::sync::Arc;
use std::sync::mpsc::Sender;

/// What the thread tells the runtime: the code opened the keys, or why not.
#[derive(Debug)]
pub enum News { Recovered(Result<(), String>) }

/// The runtime's part: a code being tried, and why the last one didn't open the keys.
#[derive(Default)]
pub struct State { recovering: bool, recover_error: Option<String> }

/// What the runtime gives an action to run with.
pub struct With { pub home: Home, pub http: Arc<dyn Http + Send + Sync>, pub token: String, pub tx: Sender<Event> }

impl With {
    pub fn api(&self) -> Api { let mut api = self.home.api(self.http.clone(), local::platform()); api.token = Some(self.token.clone()); api }
}

impl State {
    /// 输入恢复码's dialog's part of the status.
    pub fn status(&self) -> E2ee { E2ee { recovering: self.recovering, recover_error: self.recover_error.clone() } }

    pub fn reset(&mut self) { *self = State::default() }

    /// Tries `code` off the main thread.
    pub fn recover(&mut self, code: String, w: With) {
        if self.recovering { return }
        self.recovering = true;
        self.recover_error = None;
        background("quiet-cloud-recover", move || {
            let r = w.home.unlock_with_code(&w.api(), &code).map_err(|e| e.to_string());
            let _ = w.tx.send(Event::E2ee(News::Recovered(r)));
        });
    }

    /// The news in: true when the folders should sync now (the keys open).
    pub fn took(&mut self, n: News) -> bool {
        match n {
            News::Recovered(r) => {
                self.recovering = false;
                if let Err(e) = &r { log(&format!("cloud: recovery code: {e}")) }
                self.recover_error = r.as_ref().err().map(|e| super::ui::e2ee::stopped_text(e));
                r.is_ok()
            }
        }
    }
}
