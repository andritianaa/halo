//! Two-way sync with Feishu (Lark) docs and wiki (docs/design/feishu-sync.md).
//! A connector of its own beside [`super::cloud`]: Feishu has no commits, so a
//! document syncs block by block against a per-device base snapshot (§6.1) and
//! a folder against a wiki node tree (§6.2).
//!
//! What lives where (each a lane of §9, built against the types here):
//! - [`FeishuDoc`]: one document read and edited a block at a time; the real
//!   ones over `docs_ai` and docx v1 (`doc`), an in-memory one for tests (`fake`).
//! - [`FeishuTree`]: wiki nodes and drive folders listed, made, moved, renamed, deleted.
//! - [`FeishuMedia`]: images and files up and down.
//! - [`Error`] / [`Result`] are the remote's ([`super::Error`]): the interface
//!   already says those in plain words.

pub use super::{Error, Result};

// The client (L1): Feishu's HTTP API, sign-in, documents, trees, media and events. Not in the browser build.
pub use crate::feishu_link::Brand;

#[cfg(not(target_family = "wasm"))]
pub mod api;
#[cfg(not(target_family = "wasm"))]
pub mod auth;
#[cfg(not(target_family = "wasm"))]
pub mod doc;
#[cfg(not(target_family = "wasm"))]
pub mod events;
#[cfg(not(target_family = "wasm"))]
pub mod media;
#[cfg(not(target_family = "wasm"))]
pub mod tree;
// This device's account and a library folder as the engine's pages: the app's and the CLI's.
#[cfg(not(target_family = "wasm"))]
pub mod local;
#[cfg(all(test, not(target_family = "wasm")))]
mod client_tests;
// The format (L2): the lens between Halo notes's documents and what Feishu holds, block JSON, enum tables.
pub mod blockjson;
pub mod enums;
pub mod lens;
// Boards (L6): Excalidraw elements ⇄ Feishu whiteboard nodes.
pub mod board;
#[cfg(test)]
mod board_tests;

// The sync engine (L3), its state and an in-memory Feishu.
pub mod engine;
pub mod fake;
pub mod pages;
pub mod state;

// 多维表格 ⇄ 数据表 (L7): the bitable client and field map, and the table sync.
#[cfg(not(target_family = "wasm"))]
pub mod bitable;
#[cfg(not(target_family = "wasm"))]
pub mod table_sync;

/// Where the app the person signed in through came from (§3).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum AppSource {
    /// Route A: Halo notes's store app; tokens are exchanged and refreshed by Halo notes's server.
    Store,
    /// Route B: a personal app registered for this person by scanning a code; its secret is in the keychain.
    Registered { app_id: String },
    /// Route C: a self-built app the person (or their admin) made and pasted in.
    Custom { app_id: String },
}

/// One signed-in Feishu account on this device.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Link {
    pub brand: Brand,
    /// The tenant's key; empty for a personal edition that has none.
    #[serde(default)]
    pub tenant: String,
    pub user_open_id: String,
    #[serde(default)]
    pub user_name: String,
    pub app: AppSource,
}

/// A document's version on Feishu: grows by one or more with every edit.
pub type Revision = i64;
/// A Feishu block's id (`doxcn…`); a document's own (the title's) is its document id.
pub type BlockId = String;

/// A document as Feishu has it now.
#[derive(Clone, Debug, PartialEq)]
pub struct Fetched {
    pub revision: Revision,
    /// Feishu's document XML with every block's `id="…"` (§8.2): kept as the base
    /// snapshot as it came, read with [`crate::docxml::parse`] after the lens strips ids.
    pub xml: String,
}

/// Where new blocks go.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Anchor {
    /// Right after this block, as its sibling.
    After(BlockId),
    /// First child of this block (the document id: the top of the document).
    Start(BlockId),
    /// Last child of this block (the document id: the end of the document).
    End(BlockId),
}

/// One edit of a document. Text-only changes go as [`Op::EditText`] so Feishu keeps
/// the block's id and the comments on it; the rest as whole blocks of Feishu XML.
#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    /// Blocks (one or more, each may nest) put at `at`.
    Insert { at: Anchor, xml: String },
    /// The siblings `first..=last` replaced by `xml` (new ids).
    Replace { first: BlockId, last: BlockId, xml: String },
    /// A text block's runs replaced: `xml` is the block's new inline content (what goes between its tags).
    EditText { block: BlockId, xml: String },
    /// Blocks moved, in this order, to `to`; they keep their ids.
    Move { to: Anchor, blocks: Vec<BlockId> },
    /// The siblings `first..=last` and all inside them.
    Delete { first: BlockId, last: BlockId },
    /// A block's own attributes (align, colours, folded, language, widths) set; text untouched.
    SetAttrs { block: BlockId, attrs: Vec<(String, String)> },
}

/// What [`FeishuDoc::apply`] did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Applied {
    pub revision: Revision,
    /// The ids Feishu gave the blocks each [`Op::Insert`] / [`Op::Replace`] made, in op order.
    pub new_blocks: Vec<Vec<BlockId>>,
    /// What Feishu kept out and why (an unsupported tag, an unknown user): shown as the loss list.
    pub warnings: Vec<String>,
    /// The empty blocks made for uploads, by their number: an `<img src="upload:N"/>` or a
    /// `<source token="upload:N" name="…"/>` (in its `<figure>`) in an op's XML is made as an empty
    /// image or attachment block, without the source, and its id given here as `(N, id)`; sync
    /// then puts the file in with [`FeishuMedia::put_image`] / [`FeishuMedia::put_file`] (§6.4).
    pub uploads: Vec<(usize, BlockId)>,
}

/// One Feishu document, edited a block at a time.
///
/// Feishu does not refuse an edit made against an older revision (§8.2 #4): it applies it over
/// whatever is there. So `apply` takes the revision the ops were worked out against, reads the
/// current one first and gives [`Error::Rejected`] when they differ; the window left is the
/// round trip between that read and the write.
pub trait FeishuDoc {
    fn fetch(&self, doc: &str) -> Result<Fetched>;
    fn revision(&self, doc: &str) -> Result<Revision>;
    /// `token` names this edit: the same `token` again (a retry after the answer was lost)
    /// does not apply it twice. docx v1 writes carry tokens made from it, so Feishu drops the
    /// repeat; `docs_ai` has no such thing, so a successful result is remembered in this process
    /// and given again (across restarts the engine reads the revision and the content first).
    fn apply(&self, doc: &str, base: Revision, ops: &[Op], token: &str) -> Result<Applied>;
    /// A new document under `parent` (a drive folder or a wiki node token) from Feishu XML; its document id.
    fn create(&self, parent: &Parent, xml: &str) -> Result<String>;
}

/// Where a new document or node goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Parent {
    /// A drive folder ("" = the root of My Space).
    Folder(String),
    /// Under a wiki node (`node` empty = the top of the space).
    Wiki { space: String, node: String },
}

/// What a node is on Feishu.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NodeKind { Docx, Doc, Sheet, Bitable, Mindnote, File, Slides, Shortcut, Folder, Other(String) }

/// A wiki node or a drive item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    /// The wiki node token, or the drive file token.
    pub token: String,
    /// The document behind it (a docx id); equal to `token` for drive items.
    pub obj: String,
    pub kind: NodeKind,
    pub title: String,
    /// Children's parent: "" for the top.
    pub parent: String,
    pub has_child: bool,
    /// When the content last changed (Unix seconds): the tree diff's cheap check.
    pub edited: u64,
    pub url: String,
}

/// A folder's counterpart on Feishu: a wiki space or node's subtree, or a drive folder.
pub trait FeishuTree {
    /// The children of `parent` ("" = the top), all pages followed.
    fn children(&self, root: &Parent, parent: &str) -> Result<Vec<Node>>;
    /// A new docx node under `parent` with `title`; the node.
    fn create(&self, root: &Parent, parent: &str, title: &str) -> Result<Node>;
    fn rename(&self, root: &Parent, node: &Node, title: &str) -> Result<()>;
    /// Moved under `parent` ("" = the top), its children with it.
    fn move_to(&self, root: &Parent, node: &Node, parent: &str) -> Result<()>;
    /// Deleted for good (the docx; its children move up a level, §8.2 #6). Sync moves to the
    /// 「从 Halo notes 删除」 node instead unless the person chose real deletion.
    fn delete(&self, node: &Node) -> Result<()>;
    /// A new folder under `parent`: in a drive folder a drive folder (a document there can't
    /// hold others); in a wiki a docx node, as [`create`](Self::create).
    fn make_folder(&self, root: &Parent, parent: &str, title: &str) -> Result<Node> { self.create(root, parent, title) }
    /// A moment for Feishu to finish deletes, which it does asynchronously (deleting a node whose
    /// children aren't gone yet lifts them instead).
    fn settle(&self) {}
}

/// Images and attachments.
pub trait FeishuMedia {
    fn download(&self, token: &str) -> Result<Vec<u8>>;
    /// Uploaded into the image block `block` of `doc` and set as its image; the media token.
    fn put_image(&self, doc: &str, block: &str, name: &str, bytes: &[u8]) -> Result<String>;
    /// Uploaded into the attachment block `block` of `doc` and set as its file; the media token.
    fn put_file(&self, doc: &str, block: &str, name: &str, bytes: &[u8]) -> Result<String>;
}
