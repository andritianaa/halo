//! What picture some bytes are: by their magic bytes (`sniff`, `image_mime`), and the picture a
//! `data:image/…;base64,…` source holds (`inline_image`). Pure; used where pictures are read, written,
//! copied and exported.

use base64::Engine;

/// The most a pasted or inline picture may be.
pub const MAX_BYTES: u64 = 20 * 1024 * 1024;

/// The bytes and extension of a `data:image/…;base64,…` source.
pub fn inline_image(src: &str) -> Option<(Vec<u8>, &'static str)> {
    let data = src.strip_prefix("data:image/")?;
    let (head, payload) = data.split_once(',')?;
    if !head.ends_with(";base64") {
        return None;
    }
    let mime = head.trim_end_matches(";base64");
    let payload = payload.trim();
    // Base64 is 4 chars per 3 bytes; refuse before decoding what can't fit.
    if payload.len() as u64 / 4 * 3 > MAX_BYTES {
        return None;
    }
    let bytes = base64::engine::general_purpose::STANDARD.decode(payload).ok()?;
    if bytes.is_empty() || bytes.len() as u64 > MAX_BYTES {
        return None;
    }
    // The declared type only names the file; the bytes decide whether it is an
    // image this app shows. SVG stays out, as it does everywhere else.
    let ext = sniff(&bytes).or(match mime {
        "image/png" => Some("png"),
        "image/jpeg" | "image/jpg" => Some("jpg"),
        "image/gif" => Some("gif"),
        "image/webp" => Some("webp"),
        "image/bmp" => Some("bmp"),
        _ => None,
    })?;
    Some((bytes, ext))
}

/// The extension of an image by its magic bytes; None for anything else.
pub fn sniff(b: &[u8]) -> Option<&'static str> {
    match b {
        [0x89, b'P', b'N', b'G', ..] => Some("png"),
        [0xff, 0xd8, 0xff, ..] => Some("jpg"),
        [b'G', b'I', b'F', b'8', ..] => Some("gif"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("webp"),
        [b'B', b'M', ..] => Some("bmp"),
        _ => None,
    }
}

/// The MIME type of an image by its magic bytes (`sniff`).
pub fn image_mime(b: &[u8]) -> Option<&'static str> {
    Some(match sniff(b)? { "png" => "image/png", "jpg" => "image/jpeg", "gif" => "image/gif", "webp" => "image/webp", _ => "image/bmp" })
}
