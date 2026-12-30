//! Who is writing: the app, the `halo-note --cli` CLI on its own or inside an agent
//! (Claude Code, Codex …), an MCP client, a script, a sync, or a program we
//! cannot name. Each process says once who it is (`set_actor`). Nothing here is
//! threaded through `Store`'s methods: the library asks `actor()` when it
//! writes; `writers` notes who wrote each file.

use serde::{Deserialize, Serialize};
use std::sync::Mutex;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActorKind {
    /// Halo notes itself, a person typing.
    #[default]
    App,
    /// The `halo-note --cli` command line tool (possibly inside an agent: see `Actor::name`).
    Cli,
    /// An MCP client through `halo-note --cli mcp`.
    Mcp,
    /// A `halo-note --cli run` script.
    Script,
    /// Cloud or GitHub sync bringing another device's change.
    Sync,
    /// A file changed on disk by a program we cannot name.
    External,
}

impl ActorKind {
    /// Not a person in Halo notes.
    pub fn is_agent(self) -> bool { matches!(self, ActorKind::Cli | ActorKind::Mcp | ActorKind::Script | ActorKind::External) }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Actor {
    pub kind: ActorKind,
    /// Who it is, as a person would say it: "Claude Code", "Codex", "Cursor",
    /// a device's name for the app or a sync; empty when unknown.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// More to tell it apart, e.g. the MCP client's version or the script's first line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

impl Actor {
    pub fn new(kind: ActorKind, name: impl Into<String>) -> Actor { Actor { kind, name: name.into(), detail: None } }
    pub fn external() -> Actor { Actor::new(ActorKind::External, "") }

    /// The `halo-note --cli` CLI, named after the agent it runs in (`HALO_NOTES_ACTOR` first: an
    /// agent or script that names itself; then the nearest agent among the processes
    /// above this one; then the environment, for a process the agent let go of).
    pub fn cli(kind: ActorKind) -> Actor {
        let env = |k: &str| std::env::var(k).ok().filter(|v| !v.trim().is_empty());
        let name = env("HALO_NOTES_ACTOR").or_else(|| agent_of(&ancestors(), &|k| env(k)).map(str::to_string)).unwrap_or_default();
        Actor::new(kind, name)
    }

    /// Who wrote, as the bar of a merged change names them: the agent's name, 「命令行」
    /// when the CLI runs on its own (the app words these in the interface's language).
    pub fn writer_name(&self) -> String {
        match self.kind {
            ActorKind::App => "你".into(),
            _ if !self.name.is_empty() => self.name.clone(),
            ActorKind::Cli | ActorKind::Script => "命令行".into(),
            ActorKind::Mcp => "MCP".into(),
            ActorKind::Sync => "同步".into(),
            ActorKind::External => "其他程序".into(),
        }
    }
}

/// Which agent a process runs in: the nearest of `chain` (the processes above it,
/// parent first) that is an agent, else the environment's. The chain comes first
/// because variables are inherited: a Codex that Claude Code started still has
/// Claude's, and only the chain says which of the two is the nearer.
pub fn agent_of(chain: &[String], get: &dyn Fn(&str) -> Option<String>) -> Option<&'static str> {
    chain.iter().find_map(|p| agent_from_process(p)).or_else(|| agent_from_env(get))
}

/// An agent's own program, by its name (`claude`, `codex`, `agy` …; a path or a
/// Windows `.exe` too). Agents that run as `node` or `python` can't be named so:
/// the environment tells those.
pub fn agent_from_process(name: &str) -> Option<&'static str> {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let base = base.strip_suffix(".exe").or_else(|| base.strip_suffix(".EXE")).unwrap_or(base);
    const KNOWN: &[(&str, &str)] = &[
        ("claude", "Claude Code"), ("codex", "Codex"), ("agy", "Antigravity"), ("gemini", "Gemini CLI"),
        ("cursor-agent", "Cursor"), ("opencode", "opencode"), ("goose", "Goose"),
    ];
    KNOWN.iter().find(|(k, _)| *k == base).map(|(_, n)| *n)
}

/// Which agent a process runs in, from the variables each sets for the tools
/// it starts. Order matters only where two could both be present. Not a
/// variable a person sets for themselves (`CODEX_HOME`): every command typed in
/// that terminal would count as the agent's.
pub fn agent_from_env(get: &dyn Fn(&str) -> Option<String>) -> Option<&'static str> {
    const KNOWN: &[(&str, &str)] = &[
        ("CLAUDECODE", "Claude Code"), ("CLAUDE_CODE_ENTRYPOINT", "Claude Code"),
        ("CODEX_SANDBOX", "Codex"), ("CODEX_THREAD_ID", "Codex"), ("CODEX_MANAGED_BY_NPM", "Codex"),
        ("ANTIGRAVITY_AGENT", "Antigravity"),
        ("CURSOR_TRACE_ID", "Cursor"), ("CURSOR_AGENT", "Cursor"),
        ("GEMINI_CLI", "Gemini CLI"),
        ("WINDSURF_SESSION_ID", "Windsurf"),
        ("AIDER_MODEL", "Aider"),
        ("OPENCODE", "opencode"),
        ("GOOSE_PROVIDER", "Goose"),
        ("CLINE_TASK_ID", "Cline"),
        ("ZED_TERM", "Zed"),
    ];
    KNOWN.iter().find(|(k, _)| get(k).is_some()).map(|(_, n)| *n)
}

/// The names of the processes above this one, parent first (at most 32; empty
/// where we can't look).
pub fn ancestors() -> Vec<String> {
    let mut out = vec![];
    if cfg!(target_family = "wasm") { return out }
    let mut pid = parent(crate::vfs::process_id());
    while let Some((p, name)) = pid && p > 1 && out.len() < 32 {
        out.push(name);
        pid = parent(p);
    }
    out
}

/// A process's parent, with the parent's name.
#[cfg(target_os = "macos")]
fn parent(pid: u32) -> Option<(u32, String)> {
    fn info(pid: u32) -> Option<libc::proc_bsdinfo> {
        let mut i: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
        let size = std::mem::size_of::<libc::proc_bsdinfo>() as libc::c_int;
        let n = unsafe { libc::proc_pidinfo(pid as libc::c_int, libc::PROC_PIDTBSDINFO, 0, (&raw mut i).cast(), size) };
        (n == size).then_some(i)
    }
    let pp = info(pid)?.pbi_ppid;
    let comm = info(pp)?.pbi_comm;
    let name: Vec<u8> = comm.iter().take_while(|c| **c != 0).map(|c| *c as u8).collect();
    Some((pp, String::from_utf8_lossy(&name).into_owned()))
}

#[cfg(target_os = "linux")]
fn parent(pid: u32) -> Option<(u32, String)> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // pid (comm) state ppid …: comm may hold spaces and parentheses, so after the last ')'.
    let pp: u32 = stat.rsplit_once(')')?.1.split_whitespace().nth(1)?.parse().ok()?;
    let name = std::fs::read_to_string(format!("/proc/{pp}/comm")).ok()?;
    Some((pp, name.trim_end().to_string()))
}

#[cfg(windows)]
fn parent(pid: u32) -> Option<(u32, String)> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS};
    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snap == INVALID_HANDLE_VALUE { return None }
    let mut all: Vec<(u32, u32, String)> = vec![];
    let mut e: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
    let mut ok = unsafe { Process32FirstW(snap, &mut e) } != 0;
    while ok {
        let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len());
        all.push((e.th32ProcessID, e.th32ParentProcessID, String::from_utf16_lossy(&e.szExeFile[..n])));
        ok = unsafe { Process32NextW(snap, &mut e) } != 0;
    }
    unsafe { CloseHandle(snap) };
    let pp = all.iter().find(|(p, ..)| *p == pid)?.1;
    all.iter().find(|(p, ..)| *p == pp).map(|(p, _, name)| (*p, name.clone()))
}

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
fn parent(_: u32) -> Option<(u32, String)> { None }

static ACTOR: Mutex<Option<Actor>> = Mutex::new(None);

/// This process's actor from now on (the CLI and MCP say so at start; the app
/// is `Actor::app()` without saying).
pub fn set_actor(actor: Actor) { *ACTOR.lock().unwrap() = Some(actor); }

thread_local! { static HERE: std::cell::RefCell<Option<Actor>> = const { std::cell::RefCell::new(None) }; }

/// Who writes now: this thread's (`as_actor`), else the process's.
pub fn actor() -> Actor { HERE.with(|h| h.borrow().clone()).unwrap_or_else(|| ACTOR.lock().unwrap().clone().unwrap_or_else(Actor::app)) }

/// Run `f` as `actor` on this thread (an MCP client's call, a test).
pub fn as_actor<R>(actor: Actor, f: impl FnOnce() -> R) -> R {
    let before = HERE.with(|h| h.replace(Some(actor)));
    struct Back(Option<Option<Actor>>);
    impl Drop for Back { fn drop(&mut self) { let b = self.0.take().flatten(); HERE.with(|h| *h.borrow_mut() = b) } }
    let _back = Back(Some(before));
    f()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agents_are_told_apart_by_their_environment() {
        let env = |pairs: &'static [(&'static str, &'static str)]| move |k: &str| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| v.to_string());
        assert_eq!(agent_from_env(&env(&[("CLAUDECODE", "1")])), Some("Claude Code"));
        assert_eq!(agent_from_env(&env(&[("CODEX_SANDBOX", "seatbelt")])), Some("Codex"));
        assert_eq!(agent_from_env(&env(&[("CURSOR_TRACE_ID", "x")])), Some("Cursor"));
        assert_eq!(agent_from_env(&env(&[("HOME", "/h")])), None);
        assert_eq!(agent_from_env(&env(&[("CODEX_THREAD_ID", "01a2")])), Some("Codex"));
        assert_eq!(agent_from_env(&env(&[("ANTIGRAVITY_AGENT", "1")])), Some("Antigravity"));
        // A person's own setting, in every terminal: not an agent.
        assert_eq!(agent_from_env(&env(&[("CODEX_HOME", "/Users/me/.codex")])), None);
        assert!(ActorKind::Cli.is_agent() && ActorKind::External.is_agent() && !ActorKind::App.is_agent() && !ActorKind::Sync.is_agent());
        assert_eq!(Actor::new(ActorKind::Cli, "Codex").writer_name(), "Codex");
        assert_eq!(Actor::new(ActorKind::Cli, "").writer_name(), "命令行");
    }

    #[test]
    fn the_nearest_agent_above_wins_over_inherited_variables() {
        let none = |_: &str| None;
        let claude = |k: &str| (k == "CLAUDECODE").then(|| "1".to_string());
        let chain = |names: &[&str]| names.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        // Codex started from Claude Code: Claude's variables are still there, Codex is nearer.
        assert_eq!(agent_of(&chain(&["zsh", "codex", "zsh", "claude", "launchd"]), &claude), Some("Codex"));
        assert_eq!(agent_of(&chain(&["bash", "/Users/me/Library/Application Support/Claude/claude-code/claude"]), &none), Some("Claude Code"));
        assert_eq!(agent_of(&chain(&["cmd.exe", "codex.exe", "explorer.exe"]), &none), Some("Codex"));
        assert_eq!(agent_of(&chain(&["zsh", "agy"]), &claude), Some("Antigravity"));
        // Nothing above: the variables say (a process the agent started and let go of).
        assert_eq!(agent_of(&chain(&["zsh", "Terminal"]), &claude), Some("Claude Code"));
        // A person in a terminal with CODEX_HOME set is no agent.
        let home = |k: &str| (k == "CODEX_HOME").then(|| "/Users/me/.codex".to_string());
        assert_eq!(agent_of(&chain(&["zsh", "login", "Terminal"]), &home), None);
        // Claude the chat app isn't Claude Code; a program merely named like one isn't either.
        assert_eq!(agent_from_process("Claude"), None);
        assert_eq!(agent_from_process("claude-helper"), None);
    }

    #[test]
    fn this_process_has_ancestors_where_we_can_look() {
        if cfg!(any(target_os = "macos", target_os = "linux", windows)) { assert!(!ancestors().is_empty()) }
    }
}
