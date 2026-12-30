//! Feishu (飞书) and Lark sync: the account, the connections a folder keeps, and the engine that
//! syncs a folder's documents, boards and tables with a wiki space or drive folder (docs/design/feishu-sync.md).

pub use crate::remote::feishu::{Anchor, AppSource, Applied, Brand, FeishuDoc, FeishuMedia, FeishuTree, Fetched, Link, Node, NodeKind, Op, Parent, Result, Revision};
/// Feishu's open API, as the engine and the command line call it.
pub mod client { pub use crate::remote::feishu::api::{Api, SystemClock}; }
/// A document's content through Feishu's docs_ai.
pub mod doc { pub use crate::remote::feishu::doc::{DocsAi}; }
/// Images and files up and down.
pub mod media { pub use crate::remote::feishu::media::{Media}; }
pub mod auth { pub use crate::remote::feishu::auth::{App, Browser, DeviceFlow, PORT, Refresher, Registration, SCOPES, Session, grant_key, keep_app, kept_app, redirect_uri, user_info, wait}; }
pub mod engine { pub use crate::remote::feishu::engine::{Assets, BoardSync, DocOptions, FolderAssets, LocalDoc, Pages, TRASH_TITLE, TableSync, TreeOptions, folder_losses, read_tagged, sync_doc, sync_tree, web_of}; }
pub mod local { pub use crate::remote::feishu::local::{Extras, Home, Subscriptions, Target, doc_url, http, listen, loss_text, parent_of, saved, state_dir, target}; }
pub mod state { pub use crate::remote::feishu::state::{Connection, PageLink, Reason, StateDir, SyncState}; }
pub mod tree { pub use crate::remote::feishu::tree::{Space, Tree}; }
/// A Feishu that lives in memory, for tests.
pub mod fake { pub use crate::remote::feishu::fake::{FakeFeishu, paragraphs}; }
/// A library's pages as the engine sees them.
pub mod pages { pub use crate::remote::feishu::pages::{StorePages}; }
/// The connections kept in a folder's metadata, shared with its other devices.
pub mod connection { pub use crate::store::{feishu_connection, save_feishu_connection}; }
