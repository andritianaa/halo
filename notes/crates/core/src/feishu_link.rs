//! What a folder and its pages keep of their Feishu (飞书) or Lark connection in the library's
//! metadata (docs/design/feishu-sync.md §4.6), shared with the folder's other devices: plain data,
//! so the store can keep it without knowing the sync. `remote::feishu` hands the same types on.
use serde::{Deserialize, Serialize};

/// Which of the two services, each with its own hosts and accounts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Brand { #[default] Feishu, Lark }

impl Brand {
    /// The open API's host.
    pub fn open(self) -> &'static str { match self { Brand::Feishu => "https://open.feishu.cn", Brand::Lark => "https://open.larksuite.com" } }
    /// The accounts host (OAuth v3 token, device flow, app registration).
    pub fn accounts(self) -> &'static str { match self { Brand::Feishu => "https://accounts.feishu.cn", Brand::Lark => "https://accounts.larksuite.com" } }
}



/// [`Parent`] as saved.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum SavedParent { Folder { token: String }, Wiki { space: String, node: String } }

/// What a page's metadata says of its Feishu counterpart: kept in Meta (field `feishu`), so a
/// device the folder comes to through Halo notes's cloud uses the same node instead of making one.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageLink {
    #[serde(default)]
    pub node: String,
    #[serde(default)]
    pub obj: String,
    #[serde(default)]
    pub url: String,
}

/// A folder's (or a lone document's) connection, in the folder's metadata (`_root`, field
/// `feishu`): the same on every device.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Connection {
    #[serde(default)]
    pub brand: Brand,
    /// The node tree it syncs with; None: a lone document ([`PageLink`]).
    #[serde(default)]
    pub root: Option<SavedParent>,
    #[serde(default)]
    pub url: String,
    /// The person chose 「也在飞书删除」: a page removed here deletes its node for good.
    #[serde(default)]
    pub delete_on_feishu: bool,
    /// Whoever set it up (the account's open id), so another device signed in otherwise says so.
    #[serde(default)]
    pub user_open_id: String,
}
