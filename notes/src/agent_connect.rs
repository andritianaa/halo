//! 设置 › Agent: how to let an AI agent (Claude Code, Codex, …)
//! read and write the library: the skill and the `halo-note --cli` CLI it drives, a
//! pair. First the line that installs the skill (`npx skills add`, pasted to
//! the agent), then a sentence that has the agent set up both by following
//! docs/AGENT_INSTALL.md, then the CLI.

use crate::design::{Badge, color, geo};
use gpui::{prelude::FluentBuilder, *};
// Only macOS installs the CLI from this page.
#[cfg(target_os = "macos")]
use std::path::PathBuf;

/// What the agent follows to install the skill and the CLI (`docs/AGENT_INSTALL.md`).
const GUIDE: &str = "https://github.com/andritianaa/halo/blob/main/docs/AGENT_INSTALL.md";

/// The sentence to paste to the agent.
pub(crate) fn prompt() -> String {
    crate::localized_format!("按照 {} 安装 Halo notes 的 skill 和 CLI。", "Install the Halo notes skill and CLI by following {}", GUIDE)
}

/// The skill's install line (Vercel's `skills` CLI, the agents' common installer).
pub(crate) const SKILL_ADD: &str = "npx skills add andritianaa/halo";

/// The `halo-note --cli` beside the app's own binary (in the .app on macOS, the install
/// folder on Windows, `bin/` on Linux).
#[cfg(target_os = "macos")]
pub(crate) fn bundled_cli() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let p = exe.parent()?.join(if cfg!(windows) { "halo-note-cli.exe" } else { "halo-note-cli" });
    p.is_file().then_some(p)
}

/// macOS: the link 安装命令行工具 makes, in a folder of the user's own (no
/// administrator password).
#[cfg(target_os = "macos")]
fn link_path() -> Option<PathBuf> { dirs::home_dir().map(|h| h.join(".local/bin/halo-note-cli")) }

/// Whether `halo-note --cli` in the link folder is this app's.
#[cfg(target_os = "macos")]
pub(crate) fn linked() -> bool {
    match (link_path().and_then(|l| std::fs::canonicalize(l).ok()), bundled_cli().and_then(|b| std::fs::canonicalize(b).ok())) { (Some(a), Some(b)) => a == b, _ => false }
}

#[cfg(target_os = "macos")]
pub(crate) fn install_link() -> std::io::Result<PathBuf> {
    let (link, cli) = (link_path().ok_or(std::io::ErrorKind::NotFound)?, bundled_cli().ok_or(std::io::ErrorKind::NotFound)?);
    std::fs::create_dir_all(link.parent().unwrap())?;
    // Only a link (an older one, or one to another copy of the app) is replaced, never a file.
    if std::fs::symlink_metadata(&link).is_ok_and(|m| m.file_type().is_symlink()) { std::fs::remove_file(&link)?; }
    std::os::unix::fs::symlink(&cli, &link)?;
    Ok(link)
}

/// Halo notes's side panel in Codex or Claude (`halo-note --cli mcp --app`, integrations/codex/PANEL.md) runs the web build,
/// which the `halo-note --cli` command fetches on first use (crates/cli/src/panel/web.rs; ~11 MB): when one of their
/// Halo notes plugins is installed, the app's own `halo-note --cli` fetches it now, in the background a little after the
/// launch, so the panel opens at once. Nothing when it is here already, or no plugin is installed (the
/// plugins have no install step that could fetch it).
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
pub fn prefetch_panel_web() {
    use std::path::PathBuf;
    let Some(home) = dirs::home_dir() else { return };
    let has = |p: PathBuf, mark: &str| std::fs::read_to_string(p).is_ok_and(|t| t.contains(mark));
    let codex = std::env::var_os("CODEX_HOME").map_or_else(|| home.join(".codex"), PathBuf::from);
    if !has(codex.join("config.toml"), "[plugins.\"halo-notes@") && !has(home.join(".claude/plugins/installed_plugins.json"), "\"halo-notes@") { return }
    let web = fdl_core::app_dirs::local_data_dir().join("web").join(env!("CARGO_PKG_VERSION"));
    if web.join("halo_notes_bg.wasm").is_file() { return }
    let Some(cli) = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join(if cfg!(windows) { "halo-note-cli.exe" } else { "halo-note-cli" }))).filter(|p| p.is_file()) else { return };
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(20));
        let r = std::process::Command::new(&cli).args(["mcp", "--fetch-web"]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
        if !r.as_ref().is_ok_and(|s| s.success()) { log::info!("the panel's web build wasn't fetched ahead ({r:?}): the panel fetches it when opened"); }
    });
}

/// A block of the section: title (with a badge), a short line, then what to copy.
pub(crate) fn part(title: &'static str, badge: Option<&'static str>, line: &'static str, body: Vec<AnyElement>) -> AnyElement {
    let g = geo();
    div().w_full().px(px(g.item_px)).py(px(g.item_py)).flex().flex_col().gap(px(10.))
        .child(div().flex().flex_col().gap(px(4.))
            .child(div().flex().items_center().gap(px(8.)).text_size(px(g.text)).line_height(px(g.text * 1.375)).text_color(color::foreground()).child(title).when_some(badge, |d, b| d.child(Badge::secondary(b))))
            .child(div().text_size(px(g.text)).line_height(px(g.text * 1.5)).text_color(color::muted_foreground()).child(line)))
        .children(body)
        .into_any_element()
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
pub(crate) fn small(s: &'static str) -> Div { div().text_size(px(geo().text_xs)).line_height(px(geo().text_xs * 1.5)).text_color(color::muted_foreground()).child(s) }
