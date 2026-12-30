//! [`FeishuTree`] over the wiki (v2) and drive folders (docs/design/feishu-sync.md §2.2, §8.2 #6).
//!
//! One [`Tree`] serves both: the `root` each call gets says which. Under a wiki root, a node's
//! children are its sub-pages; under a drive folder, the items in it (a folder's are its own).
//! Deleting goes through drive either way (`DELETE /drive/v1/files/:obj?type=…`): deleting a
//! wiki node's document deletes the node and moves its children up a level (§8.2 #6).

use super::api::{Api, Call, Class, s};
use super::{Error, FeishuTree, Node, NodeKind, Parent, Result};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

pub fn kind(t: &str) -> NodeKind {
    match t {
        "docx" => NodeKind::Docx, "doc" => NodeKind::Doc, "sheet" => NodeKind::Sheet, "bitable" => NodeKind::Bitable, "mindnote" => NodeKind::Mindnote,
        "file" => NodeKind::File, "slides" => NodeKind::Slides, "shortcut" => NodeKind::Shortcut, "folder" => NodeKind::Folder, o => NodeKind::Other(o.into()),
    }
}

/// The drive `type` of a kind, for moving and deleting.
pub fn type_of(k: &NodeKind) -> &str {
    match k {
        NodeKind::Docx => "docx", NodeKind::Doc => "doc", NodeKind::Sheet => "sheet", NodeKind::Bitable => "bitable", NodeKind::Mindnote => "mindnote",
        NodeKind::File => "file", NodeKind::Slides => "slides", NodeKind::Shortcut => "shortcut", NodeKind::Folder => "folder", NodeKind::Other(o) => o,
    }
}

fn num(v: &Value, k: &str) -> u64 { v[k].as_u64().or_else(|| v[k].as_str().and_then(|x| x.parse().ok())).unwrap_or(0) }

/// A wiki node as listed; `parent` is what the caller asked under ("" for the root's top).
fn wiki_node(v: &Value, parent: &str) -> Node {
    let shortcut = s(v, "node_type") == "shortcut";
    Node {
        token: s(v, "node_token"), obj: s(v, "obj_token"),
        kind: if shortcut { NodeKind::Shortcut } else { kind(&s(v, "obj_type")) },
        title: s(v, "title"), parent: parent.into(), has_child: v["has_child"] == true,
        edited: num(v, "obj_edit_time"), url: s(v, "url"),
    }
}

fn drive_node(v: &Value, parent: &str) -> Node {
    let k = kind(&s(v, "type"));
    Node {
        token: s(v, "token"), obj: s(v, "token"), has_child: k == NodeKind::Folder, kind: k,
        title: s(v, "name"), parent: parent.into(), edited: num(v, "modified_time"), url: s(v, "url"),
    }
}

/// A docx node made in `space` under `parent` ("" = the top); the call [`super::doc::DocsAi::create`] needs too.
pub fn wiki_create(api: &Api, space: &str, parent: &str, title: &str) -> Result<Node> {
    let mut b = json!({ "obj_type": "docx", "node_type": "origin", "title": title });
    if !parent.is_empty() { b["parent_node_token"] = parent.into() }
    let d = api.call(&Call::post(format!("/wiki/v2/spaces/{space}/nodes"), Class::Wiki).json(b))?;
    Ok(wiki_node(&d["node"], parent))
}

/// A wiki space the person can see.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Space { pub id: String, pub name: String, pub description: String }

pub struct Tree {
    pub api: Arc<Api>,
    /// My Space's root folder token, once asked (a drive root of "").
    root: Mutex<Option<String>>,
}

impl Tree {
    pub fn new(api: Arc<Api>) -> Tree { Tree { api, root: Mutex::new(None) } }

    /// Every page of a listing: `items` (or `files`) of each.
    fn pages(&self, base: Call, key: &str) -> Result<Vec<Value>> {
        let (mut out, mut page) = (vec![], String::new());
        loop {
            let c = if page.is_empty() { base.clone() } else { base.clone().q("page_token", &page) };
            let mut d = self.api.call(&c)?;
            if let Some(a) = d[key].as_array_mut() { out.append(a) }
            page = Some(s(&d, "page_token")).filter(|p| !p.is_empty()).unwrap_or_else(|| s(&d, "next_page_token"));
            if d["has_more"] != true || page.is_empty() { return Ok(out) }
        }
    }

    /// The wiki spaces this person can see.
    pub fn spaces(&self) -> Result<Vec<Space>> {
        Ok(self.pages(Call::get("/wiki/v2/spaces", Class::Wiki).q("page_size", 50), "items")?.iter()
            .map(|v| Space { id: s(v, "space_id"), name: s(v, "name"), description: s(v, "description") }).collect())
    }

    /// A wiki node by its token (a pasted `/wiki/…` link); `parent` as Feishu has it.
    pub fn wiki_node(&self, token: &str) -> Result<(String, Node)> {
        let d = self.api.call(&Call::get("/wiki/v2/spaces/get_node", Class::Wiki).q("token", token))?;
        let n = &d["node"];
        Ok((s(n, "space_id"), wiki_node(n, &s(n, "parent_node_token"))))
    }

    /// The drive folder token for `f` ("" = My Space's root).
    pub fn folder(&self, f: &str) -> Result<String> {
        if !f.is_empty() { return Ok(f.into()) }
        let mut r = self.root.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(t) = &*r { return Ok(t.clone()) }
        let d = self.api.call(&Call::get("/drive/explorer/v2/root_folder/meta", Class::Read))?;
        let t = s(&d, "token");
        if t.is_empty() { return Err(Error::Other("Feishu didn't say where My Space is".into())) }
        *r = Some(t.clone());
        Ok(t)
    }

    /// The node under a wiki root whose children `parent` means.
    fn wiki_parent<'a>(node: &'a str, parent: &'a str) -> &'a str { if parent.is_empty() { node } else { parent } }

    /// A drive subfolder made under `parent` ("" = My Space's root).
    pub fn create_folder(&self, parent: &str, name: &str) -> Result<Node> {
        let f = self.folder(parent)?;
        let d = self.api.call(&Call::post("/drive/v1/files/create_folder", Class::Write).json(json!({ "name": name, "folder_token": f })))?;
        Ok(Node { token: s(&d, "token"), obj: s(&d, "token"), kind: NodeKind::Folder, title: name.into(), parent: parent.into(), has_child: true, edited: self.api.clock.unix(), url: s(&d, "url") })
    }
}

impl FeishuTree for Tree {
    fn children(&self, root: &Parent, parent: &str) -> Result<Vec<Node>> {
        match root {
            Parent::Wiki { space, node } => {
                let p = Self::wiki_parent(node, parent);
                let mut c = Call::get(format!("/wiki/v2/spaces/{space}/nodes"), Class::Wiki).q("page_size", 50);
                if !p.is_empty() { c = c.q("parent_node_token", p) }
                Ok(self.pages(c, "items")?.iter().map(|v| wiki_node(v, parent)).collect())
            }
            Parent::Folder(f) => {
                let folder = self.folder(if parent.is_empty() { f } else { parent })?;
                let c = Call::get("/drive/v1/files", Class::Read).q("folder_token", folder).q("page_size", 200);
                Ok(self.pages(c, "files")?.iter().map(|v| drive_node(v, parent)).collect())
            }
        }
    }

    fn create(&self, root: &Parent, parent: &str, title: &str) -> Result<Node> {
        match root {
            Parent::Wiki { space, node } => { let mut n = wiki_create(&self.api, space, Self::wiki_parent(node, parent), title)?; n.parent = parent.into(); Ok(n) }
            Parent::Folder(f) => {
                let folder = self.folder(if parent.is_empty() { f } else { parent })?;
                let d = self.api.call(&Call::post("/docx/v1/documents", Class::Write).json(json!({ "folder_token": folder, "title": title })))?;
                let id = s(&d["document"], "document_id");
                Ok(Node { url: format!("{}/docx/{id}", self.api.brand.open().replace("open.", "")), token: id.clone(), obj: id, kind: NodeKind::Docx, title: title.into(), parent: parent.into(), has_child: false, edited: self.api.clock.unix() })
            }
        }
    }

    fn rename(&self, root: &Parent, node: &Node, title: &str) -> Result<()> {
        match (root, &node.kind) {
            (Parent::Wiki { space, .. }, _) => self.api.call(&Call::post(format!("/wiki/v2/spaces/{space}/nodes/{}/update_title", node.token), Class::Wiki).json(json!({ "title": title }))).map(|_| ()),
            // A drive document's name is its title: the page block's text.
            (Parent::Folder(_), NodeKind::Docx) => {
                let req = json!({ "requests": [{ "block_id": node.obj, "update_text_elements": { "elements": [{ "text_run": { "content": title } }] } }] });
                self.api.call(&Call::new("PATCH", format!("/docx/v1/documents/{}/blocks/batch_update", node.obj), Class::Write).doc(&node.obj).q("document_revision_id", -1).client_token().json(req)).map(|_| ())
            }
            (Parent::Folder(_), k) => Err(Error::Other(format!("Feishu can't rename a {} in a drive folder", type_of(k)))),
        }
    }

    fn move_to(&self, root: &Parent, node: &Node, parent: &str) -> Result<()> {
        match root {
            Parent::Wiki { space, node: top } => {
                let to = Self::wiki_parent(top, parent);
                self.api.call(&Call::post(format!("/wiki/v2/spaces/{space}/nodes/{}/move", node.token), Class::Wiki).json(json!({ "target_parent_token": to, "target_space_id": space })).repeatable()).map(|_| ())
            }
            Parent::Folder(f) => {
                let folder = self.folder(if parent.is_empty() { f } else { parent })?;
                self.api.call(&Call::post(format!("/drive/v1/files/{}/move", node.obj), Class::Write).json(json!({ "type": type_of(&node.kind), "folder_token": folder })).repeatable()).map(|_| ())
            }
        }
    }

    fn make_folder(&self, root: &Parent, parent: &str, title: &str) -> Result<Node> {
        match root {
            Parent::Folder(f) => { let mut n = self.create_folder(if parent.is_empty() { f } else { parent }, title)?; n.parent = parent.into(); Ok(n) }
            Parent::Wiki { .. } => FeishuTree::create(self, root, parent, title),
        }
    }

    fn settle(&self) { std::thread::sleep(std::time::Duration::from_secs(2)) }

    fn delete(&self, node: &Node) -> Result<()> {
        if node.kind == NodeKind::Shortcut { return Err(Error::Other("Feishu has no way to delete a wiki shortcut from outside".into())) }
        match self.api.call(&Call::new("DELETE", format!("/drive/v1/files/{}", node.obj), Class::Write).q("type", type_of(&node.kind)).repeatable()) {
            // Gone already (a retry after the first went through): what was asked.
            Ok(_) | Err(Error::NotFound(_)) => Ok(()),
            Err(e) => Err(e),
        }
    }
}
