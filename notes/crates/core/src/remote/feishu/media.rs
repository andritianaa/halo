//! [`FeishuMedia`]: images and attachments in documents (docs/design/feishu-sync.md §2.5, §6.4, §8.2 #7).
//!
//! An image goes in three steps: an empty image block ([`Media::image_block`]), the bytes
//! uploaded with that block as their parent (`medias/upload_all`, `parent_type=docx_image`;
//! over 20 MB in parts: `upload_prepare` / `upload_part` / `upload_finish`), then the block
//! pointed at them (`replace_image`). Attachments the same with `docx_file` and `replace_file`.

use super::api::{Api, Call, Class, multipart, s};
use super::{Error, FeishuMedia, Result};
use serde_json::json;
use std::sync::Arc;

/// Larger than this goes up in parts.
pub const WHOLE: usize = 20 * 1024 * 1024;

pub struct Media {
    pub api: Arc<Api>,
    /// Uploads above this many bytes go in parts ([`WHOLE`]; smaller in tests).
    pub whole: usize,
}

/// docx v1 block types for media.
const IMAGE: u32 = 27;
const FILE: u32 = 23;
const VIEW: u64 = 33;

impl Media {
    pub fn new(api: Arc<Api>) -> Media { Media { api, whole: WHOLE } }

    /// An empty image block made under `parent` at `index` (-1: last); its id.
    pub fn image_block(&self, doc: &str, parent: &str, index: i64) -> Result<String> { self.empty(doc, parent, index, json!({ "block_type": IMAGE, "image": {} })) }

    /// An empty attachment block (Feishu wraps it in a view block); the attachment block's id.
    pub fn file_block(&self, doc: &str, parent: &str, index: i64) -> Result<String> {
        let d = self.api.call(&Call::post(format!("/docx/v1/documents/{doc}/blocks/{parent}/children"), Class::Write).doc(doc).q("document_revision_id", -1).client_token()
            .json(json!({ "children": [{ "block_type": FILE, "file": { "token": "" } }], "index": index })))?;
        // The answer names the view block; the file block is its only child.
        let c = &d["children"][0];
        Ok(c["children"][0].as_str().map(str::to_string).unwrap_or_else(|| s(c, "block_id")))
    }

    fn empty(&self, doc: &str, parent: &str, index: i64, block: serde_json::Value) -> Result<String> {
        let d = self.api.call(&Call::post(format!("/docx/v1/documents/{doc}/blocks/{parent}/children"), Class::Write).doc(doc).q("document_revision_id", -1).client_token()
            .json(json!({ "children": [block], "index": index })))?;
        Some(s(&d["children"][0], "block_id")).filter(|b| !b.is_empty()).ok_or_else(|| Error::Other("Feishu made no block".into()))
    }

    /// Bytes uploaded under `block` of `doc` (`kind`: `docx_image` / `docx_file`); the media token.
    pub fn upload(&self, doc: &str, block: &str, kind: &str, name: &str, bytes: &[u8]) -> Result<String> {
        let extra = json!({ "drive_route_token": doc }).to_string();
        let size = bytes.len().to_string();
        if bytes.len() <= self.whole {
            let (ct, body) = multipart(&[("file_name", name), ("parent_type", kind), ("parent_node", block), ("size", &size), ("extra", &extra)], (name, bytes));
            let d = self.api.call(&Call::post("/drive/v1/medias/upload_all", Class::Write).doc(doc).raw(ct, body))?;
            return Some(s(&d, "file_token")).filter(|t| !t.is_empty()).ok_or_else(|| Error::Other("Feishu kept no file".into()));
        }
        let p = self.api.call(&Call::post("/drive/v1/medias/upload_prepare", Class::Write).doc(doc).repeatable()
            .json(json!({ "file_name": name, "parent_type": kind, "parent_node": block, "size": bytes.len(), "extra": extra })))?;
        let (id, part) = (s(&p, "upload_id"), p["block_size"].as_u64().unwrap_or(4 << 20).max(1) as usize);
        let mut n = 0;
        for (seq, chunk) in bytes.chunks(part).enumerate() {
            let (seq_s, len) = (seq.to_string(), chunk.len().to_string());
            let sum = adler32(chunk).to_string();
            let (ct, body) = multipart(&[("upload_id", &id), ("seq", &seq_s), ("size", &len), ("checksum", &sum)], (name, chunk));
            // A part sent twice just lands again in its place.
            self.api.call(&Call::post("/drive/v1/medias/upload_part", Class::Write).doc(doc).raw(ct, body).repeatable())?;
            n += 1;
        }
        let d = self.api.call(&Call::post("/drive/v1/medias/upload_finish", Class::Write).doc(doc).repeatable().json(json!({ "upload_id": id, "block_num": n })))?;
        Some(s(&d, "file_token")).filter(|t| !t.is_empty()).ok_or_else(|| Error::Other("Feishu kept no file".into()))
    }

    /// An attachment uploaded into the file block `block` (or the view block around it, which
    /// Feishu XML calls the attachment's `<figure>`) and set as its file; the media token.
    pub fn put_file(&self, doc: &str, block: &str, name: &str, bytes: &[u8]) -> Result<String> {
        let b = self.api.call(&Call::get(format!("/docx/v1/documents/{doc}/blocks/{block}"), Class::Read))?;
        let block = match b["block"]["block_type"].as_u64() { Some(VIEW) => b["block"]["children"][0].as_str().map(str::to_string).unwrap_or_else(|| block.into()), _ => block.into() };
        let block = block.as_str();
        let token = self.upload(doc, block, "docx_file", name, bytes)?;
        self.point(doc, json!({ "block_id": block, "replace_file": { "token": token } }))?;
        Ok(token)
    }

    /// All three steps: an image block made under `parent` at `index`, filled; (block id, media token).
    pub fn insert_image(&self, doc: &str, parent: &str, index: i64, name: &str, bytes: &[u8]) -> Result<(String, String)> {
        let block = self.image_block(doc, parent, index)?;
        let token = self.put_image(doc, &block, name, bytes)?;
        Ok((block, token))
    }

    fn point(&self, doc: &str, req: serde_json::Value) -> Result<()> {
        self.api.call(&Call::new("PATCH", format!("/docx/v1/documents/{doc}/blocks/batch_update"), Class::Write).doc(doc).q("document_revision_id", -1).client_token().json(json!({ "requests": [req] }))).map(|_| ())
    }
}

/// zlib's Adler-32, the checksum `upload_part` takes.
pub fn adler32(b: &[u8]) -> u32 {
    let (mut a, mut c) = (1u32, 0u32);
    for chunk in b.chunks(5552) { for &x in chunk { a += x as u32; c += a } a %= 65521; c %= 65521 }
    (c << 16) | a
}

impl FeishuMedia for Media {
    fn download(&self, token: &str) -> Result<Vec<u8>> { self.api.bytes(&Call::get(format!("/drive/v1/medias/{token}/download"), Class::Read)) }

    fn put_image(&self, doc: &str, block: &str, name: &str, bytes: &[u8]) -> Result<String> {
        let token = self.upload(doc, block, "docx_image", name, bytes)?;
        self.point(doc, json!({ "block_id": block, "replace_image": { "token": token } }))?;
        Ok(token)
    }

    fn put_file(&self, doc: &str, block: &str, name: &str, bytes: &[u8]) -> Result<String> { Media::put_file(self, doc, block, name, bytes) }
}
