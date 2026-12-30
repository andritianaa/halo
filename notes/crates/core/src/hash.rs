//! Git's ids for content: what sync, history and the object store all name a file's bytes by.

/// A commit's or blob's id: 40 hex digits.
pub type Sha = String;

/// The git blob SHA-1 of `bytes`, lowercase hex (what `git hash-object` prints).
pub fn blob_sha(bytes: &[u8]) -> String {
    let mut h = sha1_smol::Sha1::new();
    h.update(format!("blob {}\0", bytes.len()).as_bytes());
    h.update(bytes);
    h.digest().to_string()
}
