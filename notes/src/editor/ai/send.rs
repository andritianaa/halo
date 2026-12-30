//! One question to the user's own AI provider, its answer read as it comes. The key goes to that
//! provider only: redirects are never followed.

use halo_ai::{Answer, Ask, Problem, Setup};
use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State { Running, Done { cut: bool }, Failed(Problem) }

/// What the thread has read so far.
#[derive(Debug)]
pub struct Got { pub text: String, pub state: State }

/// A question under way. Dropped, it stops.
pub struct Run { got: Arc<Mutex<Got>>, stop: Arc<AtomicBool> }

impl Drop for Run {
    fn drop(&mut self) { self.stop.store(true, Ordering::Relaxed) }
}

impl Run {
    pub fn start(setup: Setup, system: String, text: String) -> Self {
        let run = Run { got: Arc::new(Mutex::new(Got { text: String::new(), state: State::Running })), stop: Arc::default() };
        let (got, stop) = (run.got.clone(), run.stop.clone());
        let thread = std::thread::Builder::new().name("ai".into()).spawn(move || {
            let end = ask(&setup, &system, &text, &stop, &|more| lock(&got).text.push_str(more));
            lock(&got).state = end.map_or_else(State::Failed, |cut| State::Done { cut });
        });
        if thread.is_err() { lock(&run.got).state = State::Failed(Problem::Down) }
        run
    }
    #[cfg(test)]
    pub fn ended(text: &str, state: State) -> Self { Run { got: Arc::new(Mutex::new(Got { text: text.into(), state })), stop: Arc::default() } }
    pub fn read<T>(&self, f: impl FnOnce(&Got) -> T) -> T { f(&lock(&self.got)) }
    pub fn running(&self) -> bool { self.read(|g| g.state == State::Running) }
    /// What came stays; it is not a whole answer.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
        let mut got = lock(&self.got);
        if got.state == State::Running { got.state = State::Failed(Problem::Cut) }
    }
}

fn lock(got: &Mutex<Got>) -> std::sync::MutexGuard<'_, Got> { got.lock().unwrap_or_else(|e| e.into_inner()) }

/// Blocks until the answer ended; whether the model stopped at its limit.
fn ask(setup: &Setup, system: &str, text: &str, stop: &AtomicBool, got: &dyn Fn(&str)) -> Result<bool, Problem> {
    let (provider, account) = (setup.active, setup.account(setup.active));
    let request = halo_ai::chat(provider, &account.address, &account.key, Ask { model: &account.model, system, text, stream: true })?;
    let body = request.body.as_ref().map(ToString::to_string).unwrap_or_default();
    // A program on this PC or its network is never asked through a proxy.
    let ways = if provider.own_address() { vec![None] } else { fdl_core::proxy::route().ways() };
    let mut last = Problem::Offline;
    for way in ways {
        let proxy = match way.as_deref().map(ureq::Proxy::new).transpose() { Ok(p) => p, Err(_) => continue };
        let agent: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).max_redirects(0).proxy(proxy)
            .timeout_connect(Some(Duration::from_secs(15))).timeout_per_read(Some(Duration::from_secs(90))).build().into();
        let mut post = agent.post(&request.url);
        for (name, value) in &request.headers { post = post.header(*name, value) }
        let mut response = match post.header("Content-Type", "application/json").send(body.as_str()) {
            Ok(r) => r,
            // Only a connection that was never made is tried another way: the text left in the others.
            Err(ureq::Error::ConnectionFailed | ureq::Error::HostNotFound | ureq::Error::ConnectProxyFailed(_)) => continue,
            Err(ureq::Error::Timeout(ureq::Timeout::Connect | ureq::Timeout::Resolve)) => { last = Problem::Slow; continue }
            Err(ureq::Error::Timeout(_)) => return Err(Problem::Slow),
            Err(ureq::Error::Io(e)) if e.kind() == std::io::ErrorKind::ConnectionRefused => continue,
            Err(_) => return Err(Problem::Offline),
        };
        let status = response.status().as_u16();
        if !(200..300).contains(&status) {
            let said = response.body_mut().with_config().limit(64 * 1024).read_to_string().unwrap_or_default();
            return Err(halo_ai::problem(status, &said));
        }
        let mut answer = Answer::new(provider);
        let mut reader = response.body_mut().as_reader();
        let mut bytes = [0; 8192];
        loop {
            if stop.load(Ordering::Relaxed) { return Err(Problem::Cut) }
            match reader.read(&mut bytes) {
                Ok(0) => break,
                Ok(n) => { let more = answer.feed(&bytes[..n])?; if !stop.load(Ordering::Relaxed) { got(&more) } }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                // `finish` says whether the end was already there.
                Err(_) => break,
            }
        }
        let (rest, cut) = answer.finish()?;
        got(&rest);
        return Ok(cut);
    }
    Err(last)
}

#[cfg(test)]
mod tests {
    use super::*;
    use halo_ai::mock::{KEY, Server};
    use halo_ai::{Account, Provider};

    fn end(server: &Server, key: &str, model: &str) -> (String, State) {
        let mut setup = Setup { active: Provider::Custom, ..Setup::default() };
        setup.accounts.insert(Provider::Custom, Account { key: key.into(), model: model.into(), address: server.address.clone() });
        let run = Run::start(setup, "Correct.".into(), "Some text".into());
        for _ in 0..400 {
            if !run.running() { break }
            std::thread::sleep(Duration::from_millis(25));
        }
        run.read(|g| (g.text.clone(), g.state))
    }

    #[test]
    fn an_answer_is_read_to_its_end_or_said_to_be_cut() {
        let server = Server::start();
        let (text, state) = end(&server, KEY, "normal");
        assert_eq!(state, State::Done { cut: false });
        assert!(!text.is_empty());
        let (text, state) = end(&server, KEY, "cut");
        assert_eq!(state, State::Failed(Problem::Cut));
        assert!(!text.is_empty());
        for (key, model, wrong) in [("bad-key", "normal", Problem::WrongKey), (KEY, "poor", Problem::NoCredit), (KEY, "busy", Problem::TooMany), (KEY, "moved", Problem::Moved)] {
            assert_eq!(end(&server, key, model).1, State::Failed(wrong), "{model}");
        }
    }

    #[test]
    fn nothing_there_is_no_connection() {
        let gone = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        let server = Server { address: format!("http://{gone}/v1"), seen: Arc::default() };
        assert_eq!(end(&server, KEY, "normal").1, State::Failed(Problem::Offline));
    }
}
