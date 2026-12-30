//! The recovery key (cloud-e2ee.md §6.2), read back from its code: the one way left into an encrypted
//! folder no device has the keys for, so it can be made plaintext (cloud-e2ee-removal.md).
//!
//! The recovery key is shown as a code of 28 Crockford Base32 characters in 7 groups of four
//! (`ABCD-EFGH-…`), the same in every interface language: 128 random bits and a 12-bit check.
//! Its 32 bytes are HKDF of those 128 bits. Codes made before 0.2.10 were 256 random bits shown
//! as 24 BIP39 words (English or Chinese); they are still read, and stand for their bytes as they
//! are. Both a key and a password stand for an X-Wing key pair (a recipient of the root key's
//! boxes, so a device can box a new root key to them without knowing either) and an Ed25519 key
//! (the recovery key's signs the device log's genesis and the devices it adds).

use super::{Error, Result, Secret, fail, hkdf, xwing};
use bip39::{Language, Mnemonic};
use sha2::Digest;
use zeroize::Zeroizing;

/// The recovery key: 32 bytes, and the code they came from when made from one (only the tests show it again).
#[derive(Clone)]
pub struct RecoveryKey(Secret, #[cfg_attr(not(any(test, feature = "e2ee-fixtures")), allow(dead_code))] Option<Zeroizing<[u8; 16]>>);

/// Crockford's Base32: digits and capitals without I, L, O, U.
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
/// Characters in a code: 128 bits and a 12-bit check, five bits each.
pub const CODE_LEN: usize = 28;

impl RecoveryKey {
    /// A new recovery key, as 0.2.8–0.2.13 made them (the tests' encrypted libraries).
    #[cfg(any(test, feature = "e2ee-fixtures"))]
    pub fn generate() -> RecoveryKey { Self::from_code_bytes(super::random::<16>()) }
    pub fn from_bytes(b: [u8; 32]) -> RecoveryKey { RecoveryKey(Zeroizing::new(b), None) }
    #[cfg(any(test, feature = "e2ee-fixtures"))]
    pub fn from_code_bytes_for_test(c: [u8; 16]) -> RecoveryKey { Self::from_code_bytes(c) }
    fn from_code_bytes(c: [u8; 16]) -> RecoveryKey { RecoveryKey(hkdf::<32>(&c, b"", b"quiet/e2ee/1/recovery/code"), Some(Zeroizing::new(c))) }
    pub fn bytes(&self) -> &[u8; 32] { &self.0 }

    /// The code, `XXXX-XXXX-…` (7 groups); `None` for a key that wasn't made from one (an old
    /// one read from its words, the escrow key).
    #[cfg(any(test, feature = "e2ee-fixtures"))]
    pub fn code(&self) -> Option<String> {
        let c = self.1.as_ref()?;
        let check = sha2::Sha256::digest(&c[..]);
        // 128 bits, then the check's first 12: 140 bits, 28 characters.
        let mut bits: Vec<bool> = c.iter().chain(&check[..2]).flat_map(|b| (0..8).rev().map(move |i| b >> i & 1 == 1)).collect();
        bits.truncate(CODE_LEN * 5);
        let chars: Vec<char> = bits.chunks(5).map(|g| ALPHABET[g.iter().fold(0usize, |a, &b| a << 1 | b as usize)] as char).collect();
        Some(chars.chunks(4).map(|g| g.iter().collect::<String>()).collect::<Vec<_>>().join("-"))
    }

    /// The 24 words of a key made before codes (tests; nothing shows them any more).
    #[cfg(any(test, feature = "e2ee-fixtures"))]
    pub fn words(&self, chinese: bool) -> Vec<String> {
        let lang = if chinese { Language::SimplifiedChinese } else { Language::English };
        Mnemonic::from_entropy_in(lang, &*self.0).expect("32 bytes make 24 words").words().map(String::from).collect()
    }

    /// Reads a code back: any case, spaces and dashes anywhere, O read as 0 and I, L as 1. A
    /// wrong length, a character not in the code, or a wrong check says which. The 24 words of an
    /// older code are read too, in either list: case, extra spaces, commas and a run of Chinese
    /// characters without spaces are all taken.
    pub fn parse(text: &str) -> Result<RecoveryKey> {
        let compact: String = text.chars().filter(|c| !(c.is_whitespace() || matches!(c, '-' | '–' | '—' | '_' | '.' | ',' | '，'))).collect();
        if compact.chars().all(|c| c.is_ascii_alphanumeric()) && (CODE_LEN - 6..=CODE_LEN + 6).contains(&compact.len()) { return Self::parse_code(&compact) }
        Self::parse_words(text)
    }

    fn parse_code(compact: &str) -> Result<RecoveryKey> {
        if compact.len() != CODE_LEN { return fail(&format!("{} characters, not {CODE_LEN}", compact.len())) }
        let mut bits = Vec::with_capacity(CODE_LEN * 5);
        for (i, c) in compact.chars().enumerate() {
            let c = match c.to_ascii_uppercase() { 'O' => '0', 'I' | 'L' => '1', c => c };
            let Some(v) = ALPHABET.iter().position(|&a| a as char == c) else { return fail(&format!("character {} isn't in the code", i + 1)) };
            bits.extend((0..5).rev().map(|k| v >> k & 1 == 1));
        }
        let byte = |i: usize| bits[i * 8..i * 8 + 8].iter().fold(0u8, |a, &b| a << 1 | b as u8);
        let c: [u8; 16] = std::array::from_fn(byte);
        let check = sha2::Sha256::digest(c);
        let got = bits[128..140].iter().fold(0u16, |a, &b| a << 1 | b as u16);
        if got != (u16::from(check[0]) << 4 | u16::from(check[1]) >> 4) { return fail("a character is wrong: the check doesn't add up") }
        Ok(Self::from_code_bytes(c))
    }

    fn parse_words(text: &str) -> Result<RecoveryKey> {
        let words = split(text);
        if words.len() != 24 { return fail(&format!("{} words, not 24", words.len())) }
        let joined = words.join(" ");
        for lang in [Language::English, Language::SimplifiedChinese] {
            if let Ok(m) = Mnemonic::parse_in_normalized(lang, &joined) {
                let e = m.to_entropy();
                return Ok(Self::from_bytes(e.as_slice().try_into().map_err(|_| Error("not 24 words".into()))?));
            }
        }
        for lang in [Language::English, Language::SimplifiedChinese] {
            let list = lang.word_list();
            if words.iter().filter(|w| list.contains(&w.as_str())).count() * 2 > words.len() {
                return match words.iter().position(|w| !list.contains(&w.as_str())) {
                    Some(i) => fail(&format!("word {} isn't on the list", i + 1)),
                    None => fail("a word is wrong: the check doesn't add up"),
                };
            }
        }
        fail("not a recovery code")
    }

    pub fn recipient(&self) -> xwing::PrivateKey { xwing::PrivateKey::from_seed(&hkdf::<32>(&*self.0, b"", b"quiet/e2ee/1/recovery/recipient")) }
    pub fn signer(&self) -> ed25519_dalek::SigningKey { ed25519_dalek::SigningKey::from_bytes(&hkdf::<32>(&*self.0, b"", b"quiet/e2ee/1/recovery/sign")) }
}

fn split(text: &str) -> Vec<String> {
    let mut out = vec![];
    for w in text.split(|c: char| c.is_whitespace() || c == ',' || c == '，' || c == '、' || c == '-') {
        if w.is_empty() { continue }
        // Chinese words are one character each: a run typed without spaces is that many words.
        if w.chars().all(|c| c as u32 >= 0x3400) { out.extend(w.chars().map(String::from)) } else { out.push(w.to_lowercase()) }
    }
    out
}

/// The recovery password's Argon2id parameters, as the device log names them (the password itself is
/// no longer taken: the recovery code is the way in).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PasswordParams {
    /// KiB of memory.
    pub m: u32,
    pub t: u32,
    pub p: u32,
    #[serde(with = "super::b64::serde_bytes")]
    pub salt: Vec<u8>,
}
