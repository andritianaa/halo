//! How cloud sync stores the objects of `object_model` (cloud-sync.md §2): as themselves, or sealed
//! under an encrypted library's keys (`Codec`, cloud-e2ee.md §3), until it is converted.

pub use crate::object_model::*;
use super::super::{Error, Result, Sha, blob_sha};

/// Reads a tree by id (from a cache or the service).
pub type FetchTree<'a> = crate::object_model::FetchTree<'a, Error>;

impl From<Bad> for Error {
    fn from(b: Bad) -> Error { Error::Other(b.0) }
}

/// How objects are stored: as themselves (a plain library, ids SHA-1 of the bytes), or sealed
/// under the library's keys (an encrypted one, cloud-e2ee.md §3; ids keyed, bytes envelopes).
#[derive(Clone, Default)]
pub enum Codec {
    #[default]
    Plain,
    Sealed(std::sync::Arc<crate::remote::cloud::e2ee::vault::Vault>),
}

/// What reading an end-to-end encrypted library without its keys says (the service says it too, refusing a
/// plaintext commit there): the folder is then marked encrypted, unlocked and synced again ([`super::local`]).
pub const ENCRYPTED: &str = "this folder is end-to-end encrypted";

impl Seal for Codec {
    fn epoch(&self) -> Option<u32> { Codec::epoch(self) }
    fn seal<'a>(&self, kind: Kind, plain: std::borrow::Cow<'a, [u8]>, refs: &[Sha]) -> (Sha, std::borrow::Cow<'a, [u8]>) { Codec::seal(self, kind, plain, refs) }
}

impl Codec {
    /// The epoch new objects are sealed in.
    pub fn epoch(&self) -> Option<u32> { match self { Codec::Plain => None, Codec::Sealed(v) => Some(v.current) } }

    /// `plain` as stored, and its id; `refs` (the ids it names) are readable in a sealed one.
    pub fn seal<'a>(&self, kind: Kind, plain: std::borrow::Cow<'a, [u8]>, refs: &[Sha]) -> (Sha, std::borrow::Cow<'a, [u8]>) {
        match self {
            Codec::Plain => (object_sha(kind, &plain), plain),
            Codec::Sealed(v) => { let (id, env) = v.now().seal_object(kind, &plain, refs); (id, env.into()) }
        }
    }
}

impl Codec {
    pub fn sealed(&self) -> bool { matches!(self, Codec::Sealed(_)) }

    /// Object `id` as stored → its contents, checked against the id.
    pub fn open(&self, id: &str, kind: Kind, stored: Vec<u8>) -> Result<Vec<u8>> {
        match self {
            Codec::Plain if object_sha(kind, &stored) == id => Ok(stored),
            Codec::Plain if stored.starts_with(crate::remote::cloud::e2ee::keys::MAGIC) => Err(Error::Other(ENCRYPTED.into())),
            Codec::Plain => Err(Error::Other(format!("object {id} came back different"))),
            Codec::Sealed(v) => {
                let o = v.open(id, &stored).map_err(|e| Error::Other(format!("object {id}: {e}")))?;
                if o.kind != kind { return Err(Error::Other(format!("object {id} is a {}, not a {}", o.kind.name(), kind.name()))) }
                Ok(o.plain.to_vec())
            }
        }
    }

    /// Files past this are chunked: 32 MB plain, 1 MiB sealed (§3.3).
    pub fn chunk_threshold(&self) -> u64 { if self.sealed() { crate::remote::cloud::e2ee::keys::CHUNK as u64 } else { CHUNK_THRESHOLD } }
    pub fn chunk_size(&self) -> u64 { if self.sealed() { crate::remote::cloud::e2ee::keys::CHUNK as u64 } else { CHUNK_SIZE } }
}

/// [`file_objects`], sealed by `codec`: the item keeps the plaintext's blob id in `sha` and names
/// the sealed blob (`id`) or chunk list (`chunks`) with its epoch.
pub fn file_objects_in<'a>(codec: &Codec, name: &str, bytes: &'a [u8]) -> (Item, Vec<(Sha, Kind, std::borrow::Cow<'a, [u8]>)>) {
    if !codec.sealed() { return file_objects(name, bytes) }
    let sha = blob_sha(bytes);
    let e = codec.epoch();
    if (bytes.len() as u64) <= codec.chunk_threshold() {
        let (id, env) = codec.seal(Kind::Blob, bytes.into(), &[]);
        let item = Item { id: Some(id.clone()), e, ..Item::file(name, sha, bytes.len() as u64, None) };
        return (item, vec![(id, Kind::Blob, env)]);
    }
    let mut out = vec![];
    let mut list = Chunks { size: bytes.len() as u64, sha: sha.clone(), chunks: vec![] };
    for part in bytes.chunks(codec.chunk_size() as usize) {
        let (id, env) = codec.seal(Kind::Blob, part.into(), &[]);
        list.chunks.push(id.clone());
        out.push((id, Kind::Blob, env));
    }
    let (ls, env) = codec.seal(Kind::Chunks, list.encode().into(), &list.chunks);
    out.push((ls.clone(), Kind::Chunks, env));
    (Item { e, ..Item::file(name, sha, bytes.len() as u64, Some(ls)) }, out)
}

