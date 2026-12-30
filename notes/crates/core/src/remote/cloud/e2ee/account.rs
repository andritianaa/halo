//! The account's keys, read only (cloud-e2ee-removal.md): end-to-end encryption is gone, and what
//! is left opens the encrypted libraries still in the cloud so they can be made plaintext. Opened
//! on a device on the device log ([`unlock`]), or with the recovery code or the escrow key from the
//! system's sync ([`open_held`], nothing written); each library's key ([`Unlocked::vault`]). What the
//! service hands back is checked: the log by its signatures and against the last entry this device
//! saw, every root key against the check the log names for its epoch.
//!
//! Writing keys (setting them up, adding a device) is left only for the tests, which make the
//! encrypted libraries the migration starts from. Goes with the migration (cloud-e2ee-removal.md, 下线条件).

use super::keys::unwrap_library_key;
#[cfg(any(test, feature = "e2ee-fixtures"))]
use super::log::{Action, Body, ark_check};
use super::log::{Members, Recipient, Record, verify};
use super::recovery::RecoveryKey;
use super::vault::Vault;
use super::{Error, Result, Secret, b64, fail, hex, xwing};
#[cfg(any(test, feature = "e2ee-fixtures"))]
use crate::remote::cloud::api::BoxAt;
use crate::remote::cloud::api::{KeyBox, LibraryKey};
use ed25519_dalek::SigningKey;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use zeroize::Zeroizing;

/// What the service keeps for end-to-end encryption (`/v1/keys/*`, `/v1/libraries/:id/keys`).
/// Server seqs count from 1: a record's is its body's `seq` + 1.
pub trait KeyService {
    fn key_log(&self, after: u64) -> Result<Vec<(u64, String)>>;
    fn key_boxes(&self) -> Result<Vec<KeyBox>>;
    fn library_keys(&self, library: &str) -> Result<Vec<LibraryKey>>;
    /// Appends right after the last; `Err` when another device appended first.
    #[cfg(any(test, feature = "e2ee-fixtures"))]
    fn append_key(&self, seq: u64, body: &str) -> Result<()>;
    #[cfg(any(test, feature = "e2ee-fixtures"))]
    fn put_key_boxes(&self, put: &[KeyBox], remove: &[BoxAt]) -> Result<()>;
    #[cfg(any(test, feature = "e2ee-fixtures"))]
    fn put_library_keys(&self, library: &str, keys: &[LibraryKey]) -> Result<()>;
}

// ------------------------------------------------------------ this device's own keys

/// A device's own keys: what it signs log entries and commits with, and what root key boxes are
/// sealed to. Kept in the Keychain or Keystore ([`DeviceKeys::encode`]), never sent.
pub struct DeviceKeys {
    pub id: String,
    sign: SigningKey,
    seed: Secret,
    xwing: xwing::PrivateKey,
}

#[derive(Serialize, Deserialize)]
struct Stored { id: String, sign: String, xwing: String }

impl DeviceKeys {
    pub fn generate(id: &str) -> DeviceKeys { DeviceKeys::from_parts(id, super::random(), *super::secret()) }

    fn from_parts(id: &str, sign: [u8; 32], seed: [u8; 32]) -> DeviceKeys {
        DeviceKeys { id: id.into(), sign: SigningKey::from_bytes(&sign), xwing: xwing::PrivateKey::from_seed(&seed), seed: Zeroizing::new(seed) }
    }

    /// The secret form, for the Keychain.
    pub fn encode(&self) -> Zeroizing<String> {
        Zeroizing::new(serde_json::to_string(&Stored { id: self.id.clone(), sign: b64::enc(&self.sign.to_bytes()), xwing: b64::enc(&*self.seed) }).expect("keys encode"))
    }

    pub fn decode(s: &str) -> Result<DeviceKeys> {
        let k: Stored = serde_json::from_str(s).map_err(|_| Error("this device's keys don't read".into()))?;
        let a: [u8; 32] = Zeroizing::new(b64::dec(&k.sign)?).as_slice().try_into().map_err(|_| Error("this device's keys don't read".into()))?;
        let b: [u8; 32] = Zeroizing::new(b64::dec(&k.xwing)?).as_slice().try_into().map_err(|_| Error("this device's keys don't read".into()))?;
        Ok(DeviceKeys::from_parts(&k.id, a, b))
    }

    pub fn sign_hex(&self) -> String { hex(self.sign.verifying_key().as_bytes()) }
    pub fn signer(&self) -> SigningKey { self.sign.clone() }
    pub fn public(&self) -> xwing::Public { self.xwing.public() }
    pub fn fingerprint(&self) -> String { self.public().fingerprint() }
}

fn box_info(epoch: u32) -> String { format!("root {epoch}") }
fn name_aad(device: &str) -> Vec<u8> { format!("QX1 device name {device}").into_bytes() }

// ------------------------------------------------------------ the unlocked account

/// The account's keys, open on this device: the device log as checked, and the root key of
/// every epoch this device was given. Never the recovery key: a device that kept it could, once
/// removed, sign itself back in and open every later epoch (cloud-sec-review 2026-12-10, finding 6);
/// it exists only while shown ([`Unlocked::new_recovery_key`]).
pub struct Unlocked {
    pub device: DeviceKeys,
    pub members: Members,
    records: Vec<Record>,
    arks: BTreeMap<u32, Secret>,
    /// Opened with a key held off the devices ([`open_held`]): `device` is on no log, and nothing is kept.
    held: bool,
}

#[cfg(any(test, feature = "e2ee-fixtures"))]
fn now_ms() -> u64 { crate::remote::cloud::now() }

fn records_of(svc: &dyn KeyService) -> Result<Vec<Record>> {
    let mut out = vec![];
    for (seq, body) in svc.key_log(0)? {
        let r: Record = serde_json::from_str(&body).map_err(|_| Error("a device log entry that doesn't read".into()))?;
        if seq != out.len() as u64 + 1 { return fail("the device log has a gap") }
        out.push(r);
    }
    Ok(out)
}

fn open_boxes(svc: &dyn KeyService, me: &xwing::PrivateKey, members: &Members) -> Result<BTreeMap<u32, Secret>> {
    let fp = me.public().fingerprint();
    let mut arks = BTreeMap::new();
    for b in svc.key_boxes()?.into_iter().filter(|b| b.recipient == fp) {
        let k = xwing::open_box(me, &box_info(b.epoch), &b64::dec(&b.sealed)?)?;
        let k: [u8; 32] = k.as_slice().try_into().map_err(|_| Error("a root key of the wrong size".into()))?;
        members.check_ark(b.epoch, &k)?;
        arks.insert(b.epoch, Zeroizing::new(k));
    }
    Ok(arks)
}

/// What unlocking on a device the log says was removed says.
pub const REMOVED: &str = "this device was removed from end-to-end encryption";

/// Opens the keys on a device already on the log. `trusted`: the last log entry this device saw
/// (kept with its keys): the service can't roll the list back, fork it, or hand a log of its own
/// making to a device that lost track (cloud-sec-review 2026-12-10, finding 4).
pub fn unlock(svc: &dyn KeyService, device: DeviceKeys, trusted: &(u64, String)) -> Result<Unlocked> {
    let records = records_of(svc)?;
    let members = verify(&records, None, Some(trusted))?;
    match members.devices.get(&device.id) {
        Some(d) if d.sign == device.sign_hex() && d.revoked.is_none() => {}
        Some(d) if d.revoked.is_some() => return fail(REMOVED),
        _ => return fail("this device isn't on the account's device list"),
    }
    let arks = open_boxes(svc, &device.xwing, &members)?;
    if arks.is_empty() { return fail("this device wasn't given the account's keys") }
    Ok(Unlocked { device, members, records, arks, held: false })
}

/// The recovery code, or the escrow key from the system's sync: the root keys from that key's boxes,
/// with nothing written (no device added to the log). The log needs no anchor here: a key comes onto
/// it only with its own signature on the entry, so a log that names it as the account's current key
/// is the account's (finding 2).
pub fn open_held(svc: &dyn KeyService, rk: &RecoveryKey) -> Result<Unlocked> {
    let records = records_of(svc)?;
    let members = verify(&records, None, None)?;
    let me = hex(rk.signer().verifying_key().as_bytes());
    let named = |r: &Option<Recipient>| r.as_ref().is_some_and(|r| r.sign == me);
    // Words copied with two swapped can pass their checksum (1 in 256) and make another key: refused here.
    if !named(&members.recovery) && !named(&members.escrow) && !named(&members.password) { return fail("that isn't this account's recovery code: check each word and their order, or it was replaced by a newer one") }
    let arks = open_boxes(svc, &rk.recipient(), &members)?;
    if arks.is_empty() { return fail("the recovery code wasn't given the account's keys") }
    Ok(Unlocked { device: DeviceKeys::generate("held"), members, records, arks, held: true })
}

impl Unlocked {
    /// The last entry this device has seen: keep it, and pass it to [`unlock`] next time.
    pub fn trusted(&self) -> (u64, String) { self.members.last.clone() }
    pub fn epoch(&self) -> u32 { self.members.epoch }
    /// Opened with the recovery code or the escrow key, not this device's own keys: nothing of it is kept.
    pub fn held(&self) -> bool { self.held }

    /// A device's name on the log (sealed under the root key it was added in).
    pub fn device_name(&self, id: &str) -> Option<String> {
        let d = self.members.devices.get(id)?;
        let sealed = b64::dec(&d.name).ok()?;
        self.arks.values().find_map(|k| super::open(k, &name_aad(id), &sealed).ok()).and_then(|n| String::from_utf8(n.to_vec()).ok())
    }

    /// Reads entries other devices added since (a device paired, one removed, the keys rotated).
    pub fn refresh(&mut self, svc: &dyn KeyService) -> Result<()> {
        let records = records_of(svc)?;
        let members = verify(&records, None, Some(&self.members.last))?;
        if !self.held && !members.devices.get(&self.device.id).is_some_and(|d| d.revoked.is_none()) { return fail(REMOVED) }
        let arks = open_boxes(svc, &self.device.xwing, &members);
        if let Ok(arks) = arks { self.arks.extend(arks) }
        self.records = records;
        self.members = members;
        Ok(())
    }

    /// What reading `library` needs: its key at every epoch this device holds, and whose commits to take.
    pub fn vault(&self, svc: &dyn KeyService, library: &str) -> Result<Vault> {
        let mut keys = vec![];
        for k in svc.library_keys(library)? {
            let Some(ark) = self.arks.get(&k.epoch) else { continue };
            keys.push((k.epoch, *unwrap_library_key(ark, library, k.epoch, &b64::dec(&k.sealed)?)?));
        }
        if keys.is_empty() { return fail("this device has no key for that folder") }
        let v = Vault::new(library, &keys, self.device.signer())?.with_signers(&self.members);
        keys.iter_mut().for_each(|k| zeroize::Zeroize::zeroize(&mut k.1));
        Ok(v)
    }

    /// The library's sealed name (`meta`), opened.
    pub fn open_name(&self, v: &Vault, meta: &str) -> Result<String> {
        let b = b64::dec(meta)?;
        for e in (1..=v.current).rev() {
            if let Ok(k) = v.key(e) && let Ok(n) = k.open_meta(&b) { return String::from_utf8(n.to_vec()).map_err(|_| Error("a folder name that isn't text".into())) }
        }
        fail("the folder's name doesn't open")
    }
}

// ------------------------------------------------------------ what the tests make encrypted libraries with

#[cfg(any(test, feature = "e2ee-fixtures"))]
fn held_recipient(kind: &str, k: &RecoveryKey) -> Recipient {
    Recipient { kind: kind.into(), sign: hex(k.signer().verifying_key().as_bytes()), xwing: b64::enc(&k.recipient().public().to_bytes()), params: None }
}

#[cfg(any(test, feature = "e2ee-fixtures"))]
fn add_device(d: &DeviceKeys, name: &str, ark: &[u8; 32]) -> Action {
    Action::AddDevice { device: d.id.clone(), sign: d.sign_hex(), xwing: b64::enc(&d.public().to_bytes()), name: b64::enc(&super::seal(ark, &name_aad(&d.id), name.as_bytes())) }
}

#[cfg(any(test, feature = "e2ee-fixtures"))]
fn seal_box(to: &xwing::Public, epoch: u32, ark: &[u8; 32]) -> KeyBox {
    KeyBox { epoch, recipient: to.fingerprint(), sealed: b64::enc(&xwing::seal_to(to, &box_info(epoch), ark)) }
}

/// The account's keys made, as 0.2.8–0.2.13 did on a first device: the recovery key that signs the
/// genesis, this device on the log.
#[cfg(any(test, feature = "e2ee-fixtures"))]
pub fn setup(svc: &dyn KeyService, device: DeviceKeys, name: &str) -> Result<(Unlocked, RecoveryKey)> {
    let rk = RecoveryKey::generate();
    let ark = super::secret();
    let signer = rk.signer();
    let signer_hex = hex(signer.verifying_key().as_bytes());
    let genesis = Record::sign(&Body { seq: 0, prev: String::new(), signer: signer_hex.clone(), time: now_ms(), action: Action::Genesis { recovery: held_recipient("recovery", &rk), check: ark_check(&ark, 1) } }, &signer);
    let add = Record::sign(&Body { seq: 1, prev: genesis.hash(), signer: signer_hex, time: now_ms(), action: add_device(&device, name, &ark) }, &signer);
    let records = vec![genesis, add];
    let members = verify(&records, None, None)?;
    svc.put_key_boxes(&[seal_box(&device.public(), 1, &ark), seal_box(&rk.recipient().public(), 1, &ark)], &[])?;
    for (i, r) in records.iter().enumerate() { svc.append_key(i as u64 + 1, &serde_json::to_string(r).expect("a record encodes"))? }
    Ok((Unlocked { device, members, records, arks: BTreeMap::from([(1, ark)]), held: false }, rk))
}

/// Another device added with the recovery key, as 0.2.8–0.2.13 did.
#[cfg(any(test, feature = "e2ee-fixtures"))]
pub fn recover(svc: &dyn KeyService, rk: &RecoveryKey, device: DeviceKeys, name: &str) -> Result<Unlocked> {
    let mut u = open_held(svc, rk)?;
    u.device = device;
    u.held = false;
    let ark = u.arks[&u.members.epoch].clone();
    let boxes: Vec<KeyBox> = u.arks.iter().map(|(e, k)| seal_box(&u.device.public(), *e, k)).collect();
    svc.put_key_boxes(&boxes, &[])?;
    let (seq, prev) = u.members.last.clone();
    let r = Record::sign(&Body { seq: seq + 1, prev, signer: hex(rk.signer().verifying_key().as_bytes()), time: now_ms(), action: add_device(&u.device, name, &ark) }, &rk.signer());
    let mut records = u.records.clone();
    records.push(r.clone());
    u.members = verify(&records, None, Some(&u.members.last))?;
    svc.append_key(seq + 2, &serde_json::to_string(&r).expect("a record encodes"))?;
    u.records = records;
    Ok(u)
}

#[cfg(any(test, feature = "e2ee-fixtures"))]
impl Unlocked {
    /// A new library's first key (in the current epoch), put on the service.
    pub fn new_library(&self, svc: &dyn KeyService, library: &str) -> Result<Vault> {
        let epoch = self.members.epoch;
        let k = super::keys::new_library_key();
        svc.put_library_keys(library, &[LibraryKey { epoch, sealed: b64::enc(&super::keys::wrap_library_key(&self.arks[&epoch], library, epoch, &k)) }])?;
        self.vault(svc, library)
    }
    /// The library's sealed name for the service (`meta`).
    pub fn seal_name(&self, v: &Vault, name: &str) -> String { b64::enc(&v.now().seal_meta(name.as_bytes())) }
}
