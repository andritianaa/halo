//! The core's one door (docs/ARCHITECTURE.md): what the command line, the web build and, in time, the
//! desktop call, grouped by what they are for. Nothing outside the core reaches past it to a module of
//! its own; a use case that needs something new adds it here. The groups:
//! - [`library`]: a library on disk: its documents and folders, top-level folders, pins, the trash,
//!   history versions, the guides, what a folder shows.
//! - [`doc`]: a document as data: blocks and rich text, properties, block references, comments, changes.
//! - [`session`]: editing a document (`editor::Core`).
//! - [`table`]: 数据表 files, their views and queries.
//! - [`board`]: 画板, the Excalidraw engine and board files.
//! - [`convert`]: Markdown, DocxXML, pasted text and HTML, imports from other apps.
//! - [`sync`]: cloud and GitHub sync, history, conflicts, mirrors, the running app.
//! - [`render`]: what drawing needs from the core: the colour palettes.
//! - [`util`]: time, names in order, paths, where the app keeps its data, which agent is writing.
//!
//! Each group names the items it lets through, in modules of its own named after the core's
//! (`api::doc::diff::Kind`); none hands on a module of the core whole or with `::*`
//! (`crates/cli/tests/api_only.rs` checks both that and that nothing outside reaches past the door).
//!
//! Storage is the vfs's (`util::vfs`): the web build gives it a backend of its own, the api never
//! knows which.

pub mod board;
pub mod convert;
pub mod doc;
#[cfg(not(any(target_family = "wasm", target_os = "ios")))]
pub mod feishu;
pub mod library;
pub mod render;
pub mod session;
pub mod sync;
pub mod table;
pub mod util;
