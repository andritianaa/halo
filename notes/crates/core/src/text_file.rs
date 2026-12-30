//! A code or text file read for its editor and written back as it was (T68): its encoding, byte order mark
//! and line ends kept, never over a change made elsewhere. The editor (src/editor/code) is the only writer; the
//! store lists these files and does not look inside (`doc_kind::is_code_name`).

use std::path::{Path, PathBuf};

/// The largest file opened: all of it is held, twice while it is saved.
pub const MOST_BYTES: u64 = 64 << 20;

/// How a file's text is written: found when it is read, used when it is saved.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Format { enc: Enc, bom: bool, pub crlf: bool }

#[derive(Clone, Copy, Debug, PartialEq)]
enum Enc { Utf8, Utf16Le, Utf16Be, Other(&'static encoding_rs::Encoding) }

impl Format {
    pub fn utf8(crlf: bool) -> Self { Format { enc: Enc::Utf8, bom: false, crlf } }
    /// The encoding's name (`UTF-8`, `GBK`, `UTF-16LE` …).
    pub fn encoding(&self) -> &'static str { match self.enc { Enc::Utf8 => "UTF-8", Enc::Utf16Le => "UTF-16LE", Enc::Utf16Be => "UTF-16BE", Enc::Other(e) => e.name() } }
}

/// The file as it was last read or written here: a save goes ahead only over this.
#[derive(Clone, Debug, PartialEq)]
pub struct Base { len: u64, sha: [u8; 20] }

/// A file as its editor shows it: `\n` line ends, no byte order mark.
pub struct Loaded {
    pub text: String,
    pub format: Format,
    pub base: Base,
    /// Its bytes do not come back from the text (a wrong guess at the encoding, a torn file): shown, never written.
    pub lossy: bool,
}

#[derive(Debug, PartialEq)]
pub enum ReadError { Gone, TooBig, Binary, Other(String) }

#[derive(Debug, PartialEq)]
pub enum SaveError {
    /// The file is not what was read: changed by another program, or gone.
    Changed,
    /// A character the file's encoding does not have.
    Unmappable(char),
    Other(String),
}

fn sha(b: &[u8]) -> [u8; 20] { sha1_smol::Sha1::from(b).digest().bytes() }

/// Reads `path`; call it off the window's thread.
pub fn load(path: &Path) -> Result<Loaded, ReadError> {
    let meta = std::fs::metadata(path).map_err(|_| ReadError::Gone)?;
    if !meta.is_file() { return Err(ReadError::Gone) }
    if meta.len() > MOST_BYTES { return Err(ReadError::TooBig) }
    let bytes = std::fs::read(path).map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { ReadError::Gone } else { ReadError::Other(e.to_string()) })?;
    let base = Base { len: bytes.len() as u64, sha: sha(&bytes) };
    let (text, enc, bom) = decode(&bytes)?;
    // the line ends most of its lines have; the others follow when it is saved, as in VS Code
    let (crlf, all) = (text.matches("\r\n").count(), text.matches('\n').count());
    let format = Format { enc, bom, crlf: crlf * 2 > all };
    let text = if text.contains('\r') { text.replace("\r\n", "\n") } else { text };
    let mixed = crlf != 0 && crlf != all;
    let lossy = !mixed && encode(&text, format).map_or(true, |b| b != bytes);
    Ok(Loaded { text, format, base, lossy })
}

/// The first `most` bytes' text, cut at a line's end where there is one: for a card. `\n` line ends.
pub fn head(path: &Path, most: usize) -> Result<String, ReadError> {
    use std::io::Read as _;
    let other = |e: std::io::Error| ReadError::Other(e.to_string());
    let mut b = vec![];
    std::fs::File::open(path).map_err(other)?.take(most as u64 + 1).read_to_end(&mut b).map_err(other)?;
    if b.len() > most {
        b.truncate(most & !1);
        if !(b.starts_with(b"\xFF\xFE") || b.starts_with(b"\xFE\xFF")) {
            if let Some(i) = b.iter().rposition(|c| *c == b'\n') { b.truncate(i); }
            else if let Err(e) = std::str::from_utf8(&b) && e.error_len().is_none() { b.truncate(e.valid_up_to()); }
        }
    }
    Ok(decode(&b)?.0.replace("\r\n", "\n"))
}

/// The text of `b` in whichever encoding it is: an `.html` page not in UTF-8.
pub fn text_of(b: &[u8]) -> Option<String> { decode(b).ok().map(|d| d.0) }

fn decode(b: &[u8]) -> Result<(String, Enc, bool), ReadError> {
    if let Some(rest) = b.strip_prefix(b"\xEF\xBB\xBF") { return Ok((String::from_utf8_lossy(rest).into_owned(), Enc::Utf8, true)) }
    let wide = |rest: &[u8], le: bool| {
        let units: Vec<u16> = rest.chunks(2).map(|c| { let c = [c[0], *c.get(1).unwrap_or(&0)]; if le { u16::from_le_bytes(c) } else { u16::from_be_bytes(c) } }).collect();
        String::from_utf16_lossy(&units)
    };
    if let Some(rest) = b.strip_prefix(b"\xFF\xFE") { return Ok((wide(rest, true), Enc::Utf16Le, true)) }
    if let Some(rest) = b.strip_prefix(b"\xFE\xFF") { return Ok((wide(rest, false), Enc::Utf16Be, true)) }
    // a NUL near the start: a program, a picture, a binary property list
    if b[..b.len().min(8 << 10)].contains(&0) { return Err(ReadError::Binary) }
    if let Ok(s) = std::str::from_utf8(b) { return Ok((s.to_string(), Enc::Utf8, false)) }
    let mut d = chardetng::EncodingDetector::new(chardetng::Iso2022JpDetection::Deny);
    d.feed(b, true);
    let enc = d.guess(None, chardetng::Utf8Detection::Deny);
    Ok((enc.decode_without_bom_handling(b).0.into_owned(), Enc::Other(enc), false))
}

fn encode(text: &str, f: Format) -> Result<Vec<u8>, SaveError> {
    let text = if f.crlf { std::borrow::Cow::Owned(text.replace('\n', "\r\n")) } else { text.into() };
    Ok(match f.enc {
        Enc::Utf8 => { let mut v = if f.bom { b"\xEF\xBB\xBF".to_vec() } else { vec![] }; v.extend_from_slice(text.as_bytes()); v }
        Enc::Utf16Le => std::iter::once(0xFEFF).chain(text.encode_utf16()).flat_map(u16::to_le_bytes).collect(),
        Enc::Utf16Be => std::iter::once(0xFEFF).chain(text.encode_utf16()).flat_map(u16::to_be_bytes).collect(),
        Enc::Other(e) => {
            let (b, _, bad) = e.encode(&text);
            if bad { return Err(SaveError::Unmappable(text.chars().find(|c| e.encode(c.encode_utf8(&mut [0; 4])).2).unwrap_or('\u{FFFD}'))) }
            b.into_owned()
        }
    })
}

/// Whether the file is no longer what `base` says; a file only touched is not.
pub fn changed(path: &Path, base: &Base) -> bool {
    // Two writes in one filesystem tick can have the same size and modification time.
    let Ok(meta) = std::fs::metadata(path) else { return true };
    !meta.is_file() || meta.len() != base.len || std::fs::read(path).map_or(true, |b| sha(&b) != base.sha)
}

/// Writes `text` over the file, whole or not at all, keeping its permissions and, through a link, the
/// link. `base`: `None` writes whatever is there now (the person chose theirs over the other change).
pub fn save(path: &Path, text: &str, format: Format, base: Option<&Base>) -> Result<Base, SaveError> {
    let other = |e: std::io::Error| SaveError::Other(e.to_string());
    if base.is_some_and(|b| changed(path, b)) { return Err(SaveError::Changed) }
    let bytes = encode(text, format)?;
    let sha = sha(&bytes);
    // (one gone, saved all the same: made again)
    let real: PathBuf = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let perms = std::fs::metadata(&real).ok().map(|m| m.permissions());
    if perms.as_ref().is_some_and(|p| p.readonly()) { return Err(other(std::io::ErrorKind::PermissionDenied.into())) }
    let mut tmp = real.clone().into_os_string();
    tmp.push(format!(".{}.tmp", uuid::Uuid::new_v4()));
    let tmp = PathBuf::from(tmp);
    let done = (|| {
        use std::io::Write as _;
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        f.write_all(&bytes)?;
        if let Some(p) = perms { f.set_permissions(p)?; }
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, &real)
    })();
    if done.is_err() { let _ = std::fs::remove_file(&tmp); }
    done.map_err(other)?;
    Ok(Base { len: bytes.len() as u64, sha })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(name: &str, b: &[u8]) -> (crate::vfs::TestDir, PathBuf) { let d = crate::vfs::TestDir::new("text-file"); std::fs::create_dir_all(d.path()).unwrap(); let p = d.path().join(name); std::fs::write(&p, b).unwrap(); (d, p) }

    /// Every encoding, mark and line end comes back byte for byte, and an edit changes only its own words.
    #[test]
    fn a_file_is_written_as_it_was() {
        let gbk = encoding_rs::GBK.encode("第一行，中文内容的说明文档\r\n第二行，还是中文\r\n").0.into_owned();
        let wide: Vec<u8> = std::iter::once(0xFEFF).chain("甲\r\nb".encode_utf16()).flat_map(u16::to_le_bytes).collect();
        for (b, enc, crlf) in [(&b"a\nb\n"[..], "UTF-8", false), (b"\xEF\xBB\xBFa\r\nb", "UTF-8", true), (&gbk, "GBK", true), (&wide, "UTF-16LE", true), (b"", "UTF-8", false), (b"no end", "UTF-8", false)] {
            let (_d, p) = at("a.txt", b);
            let l = load(&p).unwrap();
            assert_eq!((l.format.encoding(), l.format.crlf, l.lossy), (enc, crlf, false));
            assert!(!l.text.contains('\r'));
            let base = save(&p, &l.text, l.format, Some(&l.base)).unwrap();
            assert_eq!(std::fs::read(&p).unwrap(), b);
            save(&p, &format!("{}x", l.text), l.format, Some(&base)).unwrap();
            assert!(std::fs::read(&p).unwrap().starts_with(b));
        }
    }

    #[test]
    fn same_size_and_time_do_not_hide_an_external_edit() {
        let (_d, p) = at("a.rs", b"one\n");
        let time = std::fs::metadata(&p).unwrap().modified().unwrap();
        let l = load(&p).unwrap();
        std::fs::write(&p, "two\n").unwrap();
        std::fs::File::options().write(true).open(&p).unwrap().set_modified(time).unwrap();
        assert!(changed(&p, &l.base));
        assert_eq!(save(&p, "mine\n", l.format, Some(&l.base)), Err(SaveError::Changed));
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "two\n");
        std::fs::write(&p, "one\n").unwrap();
        assert!(!changed(&p, &l.base));
    }

    /// Changed by another program since it was read: not written over, unless asked to.
    #[test]
    fn a_change_made_elsewhere_is_kept() {
        let (_d, p) = at("a.rs", b"one\n");
        let l = load(&p).unwrap();
        std::fs::write(&p, "two two\n").unwrap();
        assert_eq!(save(&p, "mine\n", l.format, Some(&l.base)), Err(SaveError::Changed));
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "two two\n");
        save(&p, "mine\n", l.format, None).unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "mine\n");
        std::fs::remove_file(&p).unwrap();
        assert_eq!(save(&p, "mine\n", l.format, Some(&l.base)), Err(SaveError::Changed), "one deleted does not come back by itself");
    }

    #[test]
    fn not_text_and_not_in_the_encoding() {
        let (_d, p) = at("a.txt", b"\x7fELF\0\0\0");
        assert_eq!(load(&p).err(), Some(ReadError::Binary));
        let gbk = encoding_rs::GBK.encode("第一行，中文内容的说明文档\n").0.into_owned();
        let (_d, p) = at("b.txt", &gbk);
        let l = load(&p).unwrap();
        assert_eq!(save(&p, "表情😀", l.format, Some(&l.base)), Err(SaveError::Unmappable('😀')));
        assert_eq!(std::fs::read(&p).unwrap(), gbk);
        assert_eq!(load(&p.with_file_name("none.txt")).err(), Some(ReadError::Gone));
    }

    #[cfg(unix)]
    #[test]
    fn links_and_permissions_stay() {
        use std::os::unix::fs::PermissionsExt as _;
        let (d, p) = at("run.sh", b"echo 1\n");
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        let link = d.path().join("link.sh");
        std::os::unix::fs::symlink(&p, &link).unwrap();
        let l = load(&link).unwrap();
        save(&link, "echo 2\n", l.format, Some(&l.base)).unwrap();
        assert!(std::fs::symlink_metadata(&link).unwrap().is_symlink());
        assert_eq!((std::fs::read_to_string(&p).unwrap().as_str(), std::fs::metadata(&p).unwrap().permissions().mode() & 0o777), ("echo 2\n", 0o755));
        assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 2, "no temporary file left");
    }
}
