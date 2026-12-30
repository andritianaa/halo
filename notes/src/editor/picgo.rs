//! Desktop PicGo / PicList client. The service reads one named file per request.
use super::{core::EditKind, view::Editor};
use crate::{editor_ui::ToastKind, l10n::tr, model::{Block, BlockId, BlockKind}, prefs::prefs};
use gpui::*;
use std::{collections::{HashMap, HashSet}, net::{IpAddr, Ipv4Addr}, path::Path, time::Duration};
use url::{Host, Url};

pub(crate) const DEFAULT: &str = "http://127.0.0.1:36677/upload";

fn endpoint(raw: &str) -> Option<Url> {
    let mut url = Url::parse(if raw.is_empty() { DEFAULT } else { raw }).ok()?;
    if url.scheme() != "http" || url.path() != "/upload" || url.fragment().is_some()
        || !url.username().is_empty() || url.password().is_some() { return None }
    let ip = match url.host()? {
        Host::Ipv4(ip) if ip.is_loopback() => IpAddr::V4(ip),
        Host::Ipv6(ip) if ip.is_loopback() => IpAddr::V6(ip),
        Host::Domain("localhost") => IpAddr::V4(Ipv4Addr::LOCALHOST),
        _ => return None,
    };
    url.set_ip_host(ip).ok()?;
    Some(url)
}

fn post(url: &Url, body: &str, seconds: u64) -> Option<serde_json::Value> {
    let agent: ureq::Agent = ureq::Agent::config_builder().proxy(None).max_redirects(0)
        .timeout_global(Some(Duration::from_secs(seconds))).build().into();
    let mut response = agent.post(url.as_str()).header("Content-Type", "application/json").send(body).ok()?;
    if !response.status().is_success() { return None }
    let bytes = response.body_mut().with_config().limit(1024 * 1024).read_to_vec().ok()?;
    serde_json::from_slice(&bytes).ok()
}

pub(crate) fn reachable(raw: &str) -> bool {
    let Some(mut url) = endpoint(raw) else { return false };
    url.set_path("/heartbeat");
    url.set_query(None);
    post(&url, "{}", 3).is_some_and(|v| v["success"] == true && v["result"] == "alive")
}

fn upload(url: &Url, path: &Path) -> Option<String> {
    if !crate::pictures::is_local_image_file(path) || crate::pictures::shown_dims(path).is_none() { return None }
    let body = serde_json::json!({ "list": [path.to_str()?] }).to_string();
    let data = post(url, &body, 90)?;
    if data["success"] != true { return None }
    let [result] = data["result"].as_array()?.as_slice() else { return None };
    let raw = result.as_str()?;
    if !raw.starts_with("https://") && !raw.starts_with("http://") { return None }
    if raw.chars().any(|c| c.is_control() || c.is_whitespace()) || raw.contains(['\\', '<', '>', '"']) { return None }
    let link = Url::parse(raw).ok()?;
    if !link.has_host() || !link.username().is_empty() || link.password().is_some() { return None }
    Some(link.to_string())
}

pub(super) fn local_source(kind: &BlockKind) -> Option<&str> {
    let BlockKind::Image { src, .. } = kind else { return None };
    if src.starts_with("//") || src.starts_with(r"\\") || src.contains("://") && !src.starts_with("file://") { return None }
    Some(src)
}

type Targets = Vec<(BlockId, String)>;

impl Editor {
    // paste_blocks gives every pasted block a fresh ID. Match only the imported
    // paths on IDs that did not exist before this particular paste/drop.
    pub(super) fn new_uploads(&self, blocks: &[Block]) -> Option<(HashSet<String>, HashSet<BlockId>)> {
        if !prefs().picgo_auto { return None }
        let paths: HashSet<_> = blocks.iter().filter_map(|b| local_source(&b.kind).map(str::to_owned)).collect();
        let mut old = HashSet::new();
        self.core.doc.for_each_block(|b| {
            if local_source(&b.kind).is_some_and(|s| paths.contains(s)) { old.insert(b.id); }
        });
        Some((paths, old))
    }

    pub(super) fn upload_new(&mut self, pending: Option<(HashSet<String>, HashSet<BlockId>)>, window: &mut Window, cx: &mut Context<Self>) {
        let Some((paths, old)) = pending else { return };
        let mut targets = vec![];
        self.core.doc.for_each_block(|b| {
            if let Some(src) = local_source(&b.kind) && paths.contains(src) && !old.contains(&b.id) {
                targets.push((b.id, src.to_owned()));
            }
        });
        if !targets.is_empty() { self.start_upload(targets, window, cx); }
    }

    pub(crate) fn upload_pictures(&mut self, one: Option<BlockId>, window: &mut Window, cx: &mut Context<Self>) {
        if self.read_only { return self.read_only_toast(cx) }
        let mut targets = vec![];
        self.core.doc.for_each_block(|b| {
            if one.is_none_or(|id| id == b.id) && let Some(src) = local_source(&b.kind) {
                targets.push((b.id, src.to_owned()));
            }
        });
        self.start_upload(targets, window, cx);
    }

    fn start_upload(&mut self, mut targets: Targets, window: &mut Window, cx: &mut Context<Self>) {
        if self.read_only { return }
        if targets.is_empty() { return self.toast_kind(ToastKind::Info, tr("没有本地图片", "No local images"), cx) }
        let Some(url) = endpoint(&prefs().picgo_endpoint) else {
            return self.toast(tr("请检查图床的本机接口地址", "Check the local image server URL"), cx)
        };
        targets.retain(|(id, _)| self.uploading.insert(*id));
        self.toast_kind(ToastKind::Info, tr("正在上传图片…", "Uploading images…"), cx);
        if targets.is_empty() { return }
        let doc = self.doc_id.clone();
        let root = crate::store::Store::active_dir();
        cx.spawn_in(window, async move |this, cx| {
            let valid = |e: &Editor, id, src: &str| !e.read_only && e.doc_id == doc && crate::store::Store::active_dir() == root
                && e.core.kind_of(id).and_then(local_source) == Some(src);
            let mut links = HashMap::<String, Option<String>>::new();
            let mut results = vec![];
            let mut failed = vec![];
            for (id, src) in &targets {
                if !this.update_in(cx, |e, _, _| valid(e, *id, src)).unwrap_or(false) { continue }
                // Multiple references in one batch share the request, never the edit target.
                let link = if let Some(link) = links.get(src) { link.clone() } else {
                    let (url, source, root) = (url.clone(), src.clone(), root.clone());
                    let link = cx.background_spawn(async move {
                        let path = fdl_core::library_paths::image_path_in(&root, &source)?;
                        upload(&url, &path)
                    }).await;
                    links.insert(src.clone(), link.clone());
                    link
                };
                if let Some(link) = link { results.push((*id, src.clone(), link)); } else { failed.push((*id, src.clone())); }
            }
            let _ = this.update_in(cx, |e, window, cx| {
                for (id, _) in &targets { e.uploading.remove(id); }
                results.retain(|(id, src, _)| valid(e, *id, src));
                let done = results.len();
                if done > 0 {
                    e.core.checkpoint(EditKind::Other);
                    for (id, _, link) in results {
                        if let Some(Block { kind: BlockKind::Image { src_kind, src, .. }, .. }) = e.core.block_mut(id) {
                            *src_kind = "href".into();
                            *src = link;
                        }
                    }
                    e.changed_preserving_viewport(window, cx);
                }
                if e.doc_id != doc || e.read_only { return }
                failed.retain(|(id, src)| valid(e, *id, src));
                if !failed.is_empty() {
                    let msg = crate::localized_format!("已更新 {} 张，{} 张上传失败，保留本地图片", "Updated {} images. {} uploads failed and stayed local.", done, failed.len());
                    let me = cx.entity().downgrade();
                    let original = doc.clone();
                    let toast = crate::design::Toast::new(ToastKind::Error, msg).action(crate::l10n::text("重试"), move |window, cx| {
                        let _ = me.update(cx, |e, cx| {
                            if e.doc_id != original || e.read_only { return }
                            let retry: Targets = failed.iter().filter(|(id, src)| e.core.kind_of(*id).and_then(local_source) == Some(src.as_str())).cloned().collect();
                            if !retry.is_empty() { e.start_upload(retry, window, cx); }
                        });
                    });
                    e.toast_with(toast, cx);
                } else if done > 0 {
                    e.toast_kind(ToastKind::Success, tr("图片已上传", "Images uploaded"), cx);
                }
            });
        }).detach();
    }
}
