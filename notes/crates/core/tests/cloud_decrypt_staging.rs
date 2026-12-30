//! Making an end-to-end encrypted folder plaintext against a deployed service (staging; cloud-e2ee-removal.md),
//! through the app's own path (`remote::cloud::local`): a folder encrypted as 0.2.8–0.2.13 did, then a device
//! with no keys locked out until the recovery code opens them, its sync making the folder plaintext with its
//! history as it was; the device that encrypted it goes on in the clear; an app still speaking protocol 3 is
//! asked to update. While such an app syncs the account, a device with the keys converts nothing. Ignored by default; run with
//!
//! ```sh
//! HALO_NOTES_CLOUD_BASE=https://staging.api.halo.invalid \
//! HALO_NOTES_CLOUD_TEST_SECRET="$(security find-generic-password -s halo-cloud-test-secret -a staging -w)" \
//!   cargo test --profile quick -p fdl_core --features e2ee-fixtures --test cloud_decrypt_staging -- --ignored --nocapture
//! ```

use fdl_core::remote::cloud::e2ee::account::{DeviceKeys, setup};
use fdl_core::remote::cloud::local::{self, Home, Link, Run};
use fdl_core::remote::engine::{Dir, Folder};
use fdl_core::remote::{Error, Http, Request, UreqHttp};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

fn base() -> String { std::env::var("HALO_NOTES_CLOUD_BASE").expect("HALO_NOTES_CLOUD_BASE") }
fn secret() -> String { std::env::var("HALO_NOTES_CLOUD_TEST_SECRET").expect("HALO_NOTES_CLOUD_TEST_SECRET") }
fn curl() -> Arc<dyn Http + Send + Sync> { Arc::new(UreqHttp::new(None)) }

fn temp(what: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("halo-decrypt-staging-{what}-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&p).unwrap();
    p
}

/// One device: its own home (its keys, its state), signed in to the shared test account.
struct Pc { home: Home, root: PathBuf }

impl Pc {
    fn new(email: &str, name: &str) -> Pc {
        let home = Home::at(&temp(&format!("{name}-home")), &base());
        local::sign_in(&home, curl(), &format!("test:{}:{email}", secret()), "cli").unwrap();
        Pc { home, root: temp(name) }
    }
    fn run(&self) -> Run<'_> {
        Run { home: &self.home, http: curl(), token: self.home.token().unwrap(), user: self.home.load().user.unwrap().id, device: self.home.device().unwrap(), stop: None, app: local::app_header("e2e") }
    }
    fn api(&self) -> local::Api { self.run().api() }
    fn link(&self) -> Link { self.home.load().link("k").cloned().unwrap() }
    fn sync(&self) -> Result<(), Error> { local::sync_folder(&self.run(), &self.link(), &|| false, &|_, _, _, _| {}).map(|_| ()) }
    fn write(&self, p: &str, s: &str) { Dir(self.root.clone()).write(p, s.as_bytes()).unwrap() }
    fn files(&self) -> BTreeMap<String, String> {
        let f = Dir(self.root.clone());
        f.list().unwrap().into_iter().filter(|l| !l.path.starts_with(".halo")).map(|l| (l.path.clone(), String::from_utf8_lossy(&f.read(&l.path).unwrap()).into_owned())).collect()
    }
}

#[test]
#[ignore]
fn an_encrypted_folder_becomes_plaintext_on_the_service() {
    let email = format!("decrypt-{}@example.com", &uuid::Uuid::new_v4().simple().to_string()[..8]);
    let (a, b) = (Pc::new(&email, "Mac"), Pc::new(&email, "PC"));
    a.write("a.md", "one");
    a.write("计划/秘密.md", "绝密-alpha");
    let lib = local::turn_on(&a.home, &a.api(), "k", &a.root, "Notes", None).unwrap().library;
    a.sync().unwrap();
    a.write("a.md", "two");
    a.sync().unwrap();
    let (u, rk) = setup(&a.api(), DeviceKeys::generate(&a.home.device().unwrap().id), "Mac").unwrap();
    a.home.keep_unlocked(u);
    local::encrypt_folder(&a.run(), &a.link(), "Notes", &|_, _| {}).unwrap();
    assert!(a.api().libraries().unwrap().iter().any(|l| l.id == lib && l.encrypted()));

    // While an app that encrypts (0.2.7–0.2.13, protocol 3) syncs the account, nothing is converted: the Mac,
    // with the keys, goes on encrypted, and the service says which app holds it back.
    let old = Pc::new(&email, "Old");
    let token = old.home.token().unwrap();
    let headers = vec![("Halo-Protocol".into(), "3".into()), ("Halo-App".into(), "0.2.13/macos".into()), ("Authorization".into(), format!("Bearer {token}"))];
    assert_eq!(curl().send(Request { method: "GET".into(), url: format!("{}/v1/libraries", base()), headers, body: None }).unwrap().status, 200);
    std::thread::sleep(std::time::Duration::from_secs(2)); // the session's protocol is written after the answer
    a.write("a.md", "two, still sealed");
    a.sync().unwrap();
    assert!(a.api().libraries().unwrap().iter().any(|l| l.id == lib && l.encrypted()), "converted with an old app about");
    a.write("a.md", "two");
    a.sync().unwrap();
    let before = a.api().log(&lib, 100).unwrap().commits;

    // A device with nothing: locked until the code; then its sync makes the folder plaintext.
    b.write(".halo/format.json", "{}");
    local::turn_on(&b.home, &b.api(), "k", &b.root, "Notes", Some(&format!("+{lib}"))).unwrap();
    assert!(matches!(b.sync(), Err(Error::Locked(_))));
    assert!(b.home.unlock_with_code(&b.api(), "0000-0000-0000-0000-0000-0000-0000").is_err());
    b.home.unlock_with_code(&b.api(), &rk.code().unwrap()).unwrap();
    b.sync().unwrap();
    assert_eq!(b.files()["a.md"], "two");
    assert_eq!(b.files()["计划/秘密.md"], "绝密-alpha");
    let listed = b.api().libraries().unwrap().into_iter().find(|l| l.id == lib).unwrap();
    assert!(!listed.encrypted() && listed.name == "Notes", "{listed:?}");
    let after = b.api().log(&lib, 100).unwrap().commits;
    // Every version copied (a sealed log's times are when it was sealed, so only the count is compared); the PC's
    // own first commit (its .halo/format.json) may come after them. Their device names readable again.
    assert!(after.len() >= before.len(), "every version copied: {before:?} {after:?}");
    assert!(after.iter().all(|e| !e.device_name.is_empty()), "by the device that made it: {after:?}");

    // The Mac, which encrypted it, goes on in the clear.
    a.write("a.md", "three");
    a.sync().unwrap();
    assert!(!a.home.is_encrypted(&lib));
    b.sync().unwrap();
    assert_eq!(b.files()["a.md"], "three");

    // An app still on protocol 3 is asked to update for this library.
    let token = a.home.token().unwrap();
    let headers = vec![("Halo-Protocol".into(), "3".into()), ("Authorization".into(), format!("Bearer {token}")), ("Content-Type".into(), "application/json".into())];
    let r = curl().send(Request { method: "GET".into(), url: format!("{}/v1/libraries/{lib}/head", base()), headers, body: None }).unwrap();
    assert_eq!(r.status, 426, "{}", String::from_utf8_lossy(&r.body));
}
