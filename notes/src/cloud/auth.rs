//! Signing in from the app (cloud-sync.md §4.2), and adding a way to sign in to the account
//! (Settings › Sync › 登录方式): Google's page in the system browser with the answer on a loopback
//! port (iOS: the system's sheet with the app's own client), or Sign in with Apple (iOS: the
//! system's sheet; elsewhere app.halo.invalid's page, which hands Apple's answer on to a loopback
//! port, Apple answering only to an https address). `fdl_core::remote::cloud::{signin, local}`
//! do the work, shared with `halo-note --cli sync login`. With `HALO_NOTES_CLOUD_TEST_SECRET` and
//! `HALO_NOTES_CLOUD_TEST_EMAIL` set, Google is the service's test sign-in instead (staging only),
//! which is how automated runs sign in.

use super::Provider;
use super::runtime::{Event, background};
use fdl_core::remote::cloud::local::{self, Home};
use fdl_core::remote::cloud::{api, signin};
use fdl_core::remote::{Error, Http};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;

/// How long a sign-in sheet has to come back.
#[cfg(target_os = "ios")]
const WAIT: std::time::Duration = signin::WAIT;

/// What came back: Google's id token (a phone's own sheet), the code from Google's page in the
/// browser (for the service to trade), or Sign in with Apple's answer with the raw nonce.
enum Proof { Google(String), GoogleCode(signin::Code), Apple(local::Apple) }

type Wait = Box<dyn FnOnce(&dyn Fn() -> bool) -> Result<Proof, Error> + Send>;

/// A sign-in started: the page to open in the browser and (iOS) the URL scheme its sheet closes
/// on (None: nothing to open, the test sign-in or Apple's own sheet), then the wait for its answer.
struct Begun { open: Option<(String, String)>, wait: Wait }

fn begin(provider: Provider, home: &Home, http: &Arc<dyn Http + Send + Sync>) -> Result<Begun, String> {
    // iOS's own sheet trades with it; the browser's code goes to the service.
    #[cfg(not(target_os = "ios"))]
    let _ = http;
    // The website's "you can go back to Halo notes" (iOS: the sheet closes on its own scheme, `ios_auth`).
    #[cfg(target_os = "ios")]
    let signed_in = crate::ios_auth::DONE_URL.to_string();
    #[cfg(not(target_os = "ios"))]
    let signed_in = format!("{}/signed-in", local::web_base(&home.base));
    match provider {
        Provider::Google => {
            if let Some(t) = signin::test_id_token() { return Ok(Begun { open: None, wait: Box::new(move |_| Ok(Proof::Google(t))) }) }
            // iOS with the app's own client: the answer comes back on the sheet's scheme, traded without a secret.
            #[cfg(target_os = "ios")]
            if let Some(client) = crate::ios_auth::google_client() {
                let m = signin::begin_mobile(&client).map_err(|e| e.to_string())?;
                let open = Some((m.url.clone(), m.scheme.clone()));
                let http = http.clone();
                return Ok(Begun { open, wait: Box::new(move |cancelled| {
                    let t0 = std::time::Instant::now();
                    let callback = loop {
                        if cancelled() { return Err(Error::Other("cancelled".into())) }
                        if let Some(c) = crate::ios_auth::take_callback() { break c }
                        if t0.elapsed() > WAIT { return Err(Error::Other("the sign-in took too long; try again".into())) }
                        std::thread::sleep(std::time::Duration::from_millis(100));
                    };
                    m.finish(&*http, &callback).map(Proof::Google)
                }) });
            }
            // Android with Google Play services: the system's account sheet, its id token for the web client.
            // When it has nothing to offer ("unavailable": no Google account it can use), Google's page
            // in the browser instead, as without Play services.
            #[cfg(target_os = "android")]
            if crate::android::has_play_services() {
                let (nonce, _) = signin::apple_nonce();
                if !crate::android::google_sign_in(&nonce) { return Err("Sign in with Google isn't available on this device".into()) }
                return Ok(Begun { open: None, wait: Box::new(move |cancelled| {
                    let t0 = std::time::Instant::now();
                    loop {
                        if cancelled() { crate::android::cancel_google_sign_in(); return Err(Error::Other("cancelled".into())) }
                        match crate::android::take_google() {
                            Some(Err(e)) if e == "unavailable" => break,
                            Some(r) => return r.map(Proof::Google).map_err(Error::Other),
                            None => {}
                        }
                        if t0.elapsed() > signin::WAIT { crate::android::cancel_google_sign_in(); return Err(Error::Other("the sign-in took too long; try again".into())) }
                        std::thread::sleep(std::time::Duration::from_millis(100));
                    }
                    let pending = signin::begin()?;
                    crate::android::open_url(&pending.url);
                    pending.wait_code(&signed_in, cancelled).map(Proof::GoogleCode)
                }) });
            }
            let pending = signin::begin().map_err(|e| e.to_string())?;
            #[cfg(target_os = "ios")]
            let scheme = crate::ios_auth::SCHEME.to_string();
            #[cfg(not(target_os = "ios"))]
            let scheme = String::new();
            let open = Some((pending.url.clone(), scheme));
            Ok(Begun { open, wait: Box::new(move |cancelled| pending.wait_code(&signed_in, cancelled).map(Proof::GoogleCode)) })
        }
        // iOS: the system's sheet with a fresh nonce's hash (opened here, on the main thread); closing it cancels.
        #[cfg(target_os = "ios")]
        Provider::Apple => {
            let _ = (home, signed_in);
            let (nonce, hash) = signin::apple_nonce();
            if !crate::ios_apple::present(&hash) { return Err("Sign in with Apple isn't available on this device".into()) }
            Ok(Begun { open: None, wait: Box::new(move |cancelled| {
                let t0 = std::time::Instant::now();
                let a = loop {
                    if cancelled() { return Err(Error::Other("cancelled".into())) }
                    if let Some(a) = crate::ios_apple::take() { break a.map_err(Error::Other)? }
                    if t0.elapsed() > WAIT { return Err(Error::Other("the sign-in took too long; try again".into())) }
                    std::thread::sleep(std::time::Duration::from_millis(100));
                };
                Ok(Proof::Apple(local::Apple { identity_token: a.identity_token, authorization_code: a.authorization_code, nonce, name: a.name }))
            }) })
        }
        // Typed in the app's own dialog (`ui::email`, `desktop::email_verify`), never a page to wait on.
        Provider::Email => Err("signing in with email happens in its own dialog".into()),
        #[cfg(not(target_os = "ios"))]
        Provider::Apple => {
            let pending = signin::begin_apple(&local::web_base(&home.base)).map_err(|e| e.to_string())?;
            Ok(Begun { open: Some((pending.url.clone(), String::new())), wait: Box::new(move |cancelled| pending.wait(&signed_in, cancelled).map(Proof::Apple)) })
        }
    }
}

/// Starts a sign-in; what to open (see [`Begun`]), or why it can't start (sign-in not set up in
/// this build). The result comes as [`Event::SignedIn`] (`Err("cancelled")` when the person
/// cancelled on the page or sheet); `cancelled` stops the wait.
pub fn sign_in(provider: Provider, home: Home, http: Arc<dyn Http + Send + Sync>, cancelled: Arc<AtomicBool>, tx: Sender<Event>) -> Result<Option<(String, String)>, String> {
    let b = begin(provider, &home, &http)?;
    background("cloud-sign-in", move || {
        let proof = (b.wait)(&|| cancelled.load(Ordering::SeqCst));
        if cancelled.load(Ordering::SeqCst) { return }
        let r = proof.and_then(|p| {
            let user = match p {
                Proof::Google(t) => local::sign_in(&home, http, &t, local::platform())?,
                Proof::GoogleCode(c) => { let h = http.clone(); local::sign_in_code(&home, http, &c.google, &|| c.exchange(&*h), local::platform())? }
                Proof::Apple(a) => local::sign_in_apple(&home, http, &a, local::platform())?,
            };
            Ok((user, home.token().unwrap_or_default()))
        });
        // The closed beta's sentence alone, and which server couldn't be reached: the page says either in the person's language.
        let _ = tx.send(Event::SignedIn(r.map_err(|e| match e { Error::Auth(m) if m == api::CLOSED_BETA => m, e => unreachable(e) })));
    });
    Ok(b.open)
}

/// Adds a way to sign in to the account signed in with `token`: the same page or sheet as
/// signing in, then the service. The result comes as [`Event::SignIns`]: the account's ways now,
/// or `cancelled`, `in_use` (it signs in to another account that has folders), `has_one` (this
/// account has another of that kind) or what went wrong.
pub fn link(provider: Provider, home: Home, http: Arc<dyn Http + Send + Sync>, token: String, cancelled: Arc<AtomicBool>, tx: Sender<Event>) -> Result<Option<(String, String)>, String> {
    let b = begin(provider, &home, &http)?;
    background("cloud-link", move || {
        let proof = (b.wait)(&|| cancelled.load(Ordering::SeqCst));
        if cancelled.load(Ordering::SeqCst) { return }
        let r = proof.and_then(|p| {
            let mut api = home.api(http.clone(), local::platform());
            api.token = Some(token);
            let google = |id_token: String| api::LinkSignIn::Google { id_token, code: None };
            api.link(&match p {
                Proof::Google(id_token) => google(id_token),
                Proof::GoogleCode(c) => match api.link(&api::LinkSignIn::Google { id_token: String::new(), code: Some(c.google.clone()) }) {
                    Err(e) if local::traded_here(&e) => google(c.exchange(&*http)?),
                    r => return r,
                },
                Proof::Apple(a) => api::LinkSignIn::Apple { identity_token: a.identity_token, authorization_code: a.authorization_code, nonce: a.nonce, name: a.name },
            })
        });
        let _ = tx.send(Event::SignIns(r.map_err(|e| match e {
            Error::Auth(m) if m == api::LINK_IN_USE => "in_use".into(),
            Error::Auth(m) if m == api::LINK_HAS_ONE => "has_one".into(),
            e => unreachable(e),
        })));
    });
    Ok(b.open)
}

/// An error to show: when a server couldn't be reached, `unreachable:google:<what was said>` or
/// `unreachable:halo:…` (Google's sign-in servers, or Halo notes's), which the page puts in words
/// with what to try ([`super::ui::page::unreachable_text`]); else as it is.
fn unreachable(e: Error) -> String {
    match e {
        Error::Offline(m) => format!("unreachable:{}:{m}", if m.starts_with("oauth2.googleapis.com") || m.starts_with("accounts.google.com") || m.starts_with("www.googleapis.com") { "google" } else { "halo" }),
        e => e.to_string(),
    }
}
