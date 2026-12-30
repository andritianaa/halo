//! A file (Markdown, a PDF, HTML, a board, code) opened on its own (打开文件…, the Finder's Open With, the Dock):
//! edited where it is, never listed in the sidebar, which holds top-level folders only
//! (folders opened the same way are `local_folders.rs`). From outside with Halo notes running it gets
//! a window of its own (`Landing`), from inside Halo notes a tab.
//! The library keeps an id for it, for 最近浏览 and so it opens as the same page.

use crate::l10n::tr;
use gpui::*;
use std::path::PathBuf;

/// A file opened where it is: Markdown as a page, a PDF as its pages, an `.html` to read, a 画板 as one, whatever
/// Halo notes has no page for in the code editor (T68), which says so when it isn't text. Halo notes's own DocxXML and 数据库
/// and 思源's packages are imported.
/// The packages say so to the system (Open With): scripts/file-types.py.
pub fn opens_in_place(p: &std::path::Path) -> bool {
    let named = |f: fn(&str) -> bool| p.file_name().and_then(|n| n.to_str()).is_some_and(f);
    is_markdown_path(p) || cfg!(any(target_os = "macos", windows, target_os = "linux")) && !named(|n| n.to_lowercase().ends_with(".sy.zip")) && named(|n| fdl_core::doc_kind::is_pdf_name(n) || fdl_core::html_page::is_html_name(n) || fdl_core::table::obsidian_base::is_base_name(n) || fdl_core::doc_kind::DocKind::of_name(n).is_none_or(|k| k.0 == fdl_core::doc_kind::DocKind::Board))
}

/// Markdown's extensions, edited in place.
pub const MARKDOWN_EXTS: [&str; 4] = ["md", "markdown", "mdown", "mdx"];

pub fn is_markdown_path(p: &std::path::Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| MARKDOWN_EXTS.contains(&e.to_ascii_lowercase().as_str()))
}

/// A file Halo notes edits where it is, by the one list of what it opens
/// (`doc_kind::LIBRARY_FILES`): Markdown. `Store::open_local` keeps a 本机文件 as
/// Markdown only: a DocxXML page's file is named by its title and its links and
/// pictures are read from the library, a 数据库 is found by its place there, and a
/// 画板 keeps its pictures there, so those are not opened in place.
pub fn opens_here(p: &std::path::Path) -> bool {
    p.file_name().and_then(|n| n.to_str()).and_then(fdl_core::doc_kind::kind_of_name).is_some_and(|(kind, markdown)| kind.is_doc() && markdown)
}

/// Files to open (any: Markdown and text have too many names to list): the system open panel, or a scripted answer.
pub(crate) fn pick(cx: &mut App) -> impl std::future::Future<Output = Option<Vec<PathBuf>>> + use<> {
    let picked = crate::devtools::take_pick();
    let extensions = if cfg!(any(target_os = "macos", windows, target_os = "linux")) { None } else { Some(MARKDOWN_EXTS.iter().map(|e| SharedString::from(*e)).collect()) };
    let prompt = picked.is_none().then(|| cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: true, prompt: Some(tr("打开", "Open").into()), extensions }));
    async move {
        match prompt {
            Some(p) => p.await.ok().and_then(Result::ok).flatten(),
            None => picked,
        }
    }
}

/// A `halonotes://` link (`fdl_core::app_url`), as the system hands it over.
pub(crate) fn is_link(s: &str) -> bool { s.get(..fdl_core::app_url::SCHEME.len() + 3).is_some_and(|p| p.eq_ignore_ascii_case(&format!("{}://", fdl_core::app_url::SCHEME))) }

/// Opening it would run something (an app, a script, an installer): a link
/// in a note someone sent must not do so unasked (`external_link`), and an
/// attachment only shows in the Finder.
pub(crate) fn runs_program(p: &std::path::Path) -> bool {
    const RUN: &[&str] = &["app", "command", "tool", "terminal", "sh", "bash", "zsh", "csh", "fish", "py", "pyw", "pl", "rb", "php", "js", "jse",
        "scpt", "applescript", "workflow", "action", "pkg", "mpkg", "dmg", "jar", "exe", "com", "bat", "cmd", "msi", "msix", "ps1", "vbs", "vbe",
        "wsf", "wsh", "scr", "pif", "hta", "cpl", "reg", "lnk", "desktop", "appimage", "run", "url", "webloc", "inetloc", "fileloc",
        "prefpane", "mobileconfig", "msp", "psm1", "appref-ms", "jnlp"];
    // No extension: it may be a program.
    if p.extension().and_then(|e| e.to_str()).is_none_or(|e| RUN.contains(&e.to_ascii_lowercase().as_str())) { return true }
    // Linux runs a file marked executable whatever its name.
    #[cfg(target_os = "linux")]
    { use std::os::unix::fs::PermissionsExt; if std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0) { return true } }
    false
}

/// Files the system asked us to open (Finder's Open With, a double-click,
/// the command line), and `halonotes://` links (`halo-note --cli open`), waiting for a main window.
#[derive(Clone, Default)]
pub struct Incoming(pub(crate) std::rc::Rc<std::cell::RefCell<(Vec<PathBuf>, Vec<String>)>>);

/// The app in front and `window` its key window, the keyboard in it. A script never takes either.
pub(crate) fn bring_forward(window: &mut Window, cx: &mut App) {
    if crate::devtools::scripted() { return }
    cx.activate(true);
    window.activate_window();
}

thread_local! {
    /// The latest files and links that came were only links asking to stay behind.
    pub(crate) static BEHIND: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The next main window opens without the keyboard (`open_behind`).
    static OPEN_BEHIND: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether what the system handed over last asked to stay behind: a launch for it does not
/// activate the app (`main`), as macOS's `open -g` does not.
#[cfg(not(target_family = "wasm"))]
pub(crate) fn came_behind() -> bool { BEHIND.get() }

/// The next main window opens without taking the keyboard (a launch, or a window reopened, for a
/// link that asks to stay behind).
pub(crate) fn open_behind() { OPEN_BEHIND.set(true) }

/// Whether the main window being opened is to stay behind; asked once per window.
pub(crate) fn opening_behind() -> bool { OPEN_BEHIND.replace(false) }

/// Where a file opened goes when no tab shows it yet.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Landing {
    /// A new tab of the window (打开文件…, an attachment opened from a document).
    Tab,
    /// A window of its own: opened from outside with Halo notes running (the Finder, the Dock, another
    /// program, a second copy started with it), as a browser opens a link from outside.
    Window,
    /// In place of the window's page: the window just started for it.
    Here,
}

thread_local! { pub(crate) static DELIVERING: std::cell::RefCell<Option<Incoming>> = const { std::cell::RefCell::new(None) }; }

/// `file://` and `halonotes://` links handed over as the system hands them (`on_open_urls`): a
/// script's `openfile`.
#[cfg(feature = "devtools")]
pub(crate) fn hand_over(urls: Vec<String>) { DELIVERING.with(|d| if let Some(i) = &*d.borrow() { i.push_urls(urls) }) }

/// Wakes `Incoming::deliver` when files or links arrive (from any thread).
static ARRIVED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static WAITER: std::sync::Mutex<Option<std::task::Waker>> = std::sync::Mutex::new(None);
#[cfg(not(target_family = "wasm"))]
pub(crate) fn arrived() {
    ARRIVED.store(true, std::sync::atomic::Ordering::Release);
    if let Some(w) = WAITER.lock().ok().and_then(|mut w| w.take()) { w.wake(); }
}
pub(crate) fn next_arrival() -> impl std::future::Future<Output = ()> {
    use std::sync::atomic::Ordering;
    std::future::poll_fn(|cx| {
        if ARRIVED.swap(false, Ordering::AcqRel) { return std::task::Poll::Ready(()) }
        if let Ok(mut w) = WAITER.lock() { *w = Some(cx.waker().clone()); }
        // one that arrived while the waker was being stored
        if ARRIVED.swap(false, Ordering::AcqRel) { std::task::Poll::Ready(()) } else { std::task::Poll::Pending }
    })
}

/// Whether this system can show a file where it lives: not the browser (files in memory), not
/// Android (the app's files are its own; no file manager sees them).
pub(crate) fn can_reveal() -> bool { !cfg!(any(target_family = "wasm", target_os = "android")) }

/// "在访达中显示", in the system's words.
pub(crate) fn show_in_files() -> &'static str {
    if cfg!(target_os = "ios") { tr("在“文件”中打开", "Open in Files") } else if cfg!(target_os = "macos") { tr("在访达中显示", "Show in Finder") } else if cfg!(target_os = "windows") { tr("在文件资源管理器中显示", "Show in File Explorer") } else { tr("在文件管理器中显示", "Show in File Manager") }
}

#[cfg(test)]
mod tests {
    /// `halo-note --cli open` without --focus: links asking to stay behind are told apart, so neither a launch
    /// for them nor their delivery activates the app (`came_behind`, `Incoming::behind`).
    #[test]
    fn links_asking_to_stay_behind_do_not_activate() {
        let url = fdl_core::app_url::in_background("halonotes://open?doc=d");
        let q = super::Incoming::default();
        q.push_urls(vec![url.clone()]);
        assert!(q.behind() && super::came_behind());
        q.push_urls(vec!["halonotes://open?doc=e".into()]);
        assert!(!q.behind() && !super::came_behind(), "a link without bg=1 comes forward");
        let q = super::Incoming::default();
        q.push_urls(vec![url]);
        assert!(q.behind());
        q.push_args(vec![std::env::temp_dir().to_string_lossy().into_owned()]);
        assert!(!q.behind() && !super::came_behind(), "a folder opened from outside comes forward");
        super::open_behind();
        assert!(super::opening_behind() && !super::opening_behind(), "once per window");
    }

    #[test]
    fn programs_only_show() {
        for p in ["a/报告.pdf", "幻灯片.PPTX", "页.html", "表.xlsx"] { assert!(!super::runs_program(std::path::Path::new(p)), "{p}"); }
        for p in ["安装.pkg", "x.command", "run.SH", "a.app", "setup.exe", "无扩展名"] { assert!(super::runs_program(std::path::Path::new(p)), "{p}"); }
    }

    /// What `open_link` says, by its Chinese key.
    #[test]
    fn every_language_says_why_a_link_did_not_open() {
        const TEXTS: [&str; 5] = ["无法打开链接：{}", "找不到这篇文档：它可能已被移走或删除，或者所在的文件夹不在侧栏里", "已打开文档，但找不到那个块：文档可能已经改过", "找不到这个文件夹：它不在侧栏里", "找不到这个文件夹：它可能已被移走或删除"];
        for l in crate::l10n::Lang::ALL.into_iter().filter(|l| !matches!(l, crate::l10n::Lang::Zh | crate::l10n::Lang::En)) {
            for k in TEXTS { assert!(crate::l10n::get(l, k).is_some(), "{l:?}: {k}"); }
        }
    }

    #[cfg(any(target_os = "macos", windows, target_os = "linux"))]
    #[test]
    fn text_opens_in_place() {
        for p in ["a.md", "main.rs", "a/b.JSON", "表.csv", "Makefile", ".env", "x.weird", "报告.PDF", "页.html", "页.HTM", "图.excalidraw", "库.base"] { assert!(super::opens_in_place(std::path::Path::new(p)), "{p}"); }
        for p in ["页.xml", "表.sqlite", "笔记.sy.zip"] { assert!(!super::opens_in_place(std::path::Path::new(p)), "{p}"); }
    }

    /// What the packages say Halo notes opens (Open With) is what it opens where it is. Fails: run scripts/file-types.py.
    #[cfg(target_os = "macos")]
    #[test]
    fn packages_declare_what_opens() {
        let (mac, win, linux) = (include_str!("../packaging/macos/file-types.xml"), include_str!("../packaging/windows/file-types.iss"), include_str!("../packaging/linux/com.araylab.halonotes.desktop"));
        let supported: Vec<&str> = win.lines().filter(|l| l.contains("SupportedTypes")).filter_map(|l| l.split("ValueName: \".").nth(1)?.split('"').next()).collect();
        for e in fdl_core::doc_kind::CODE_EXTS.iter().chain(&super::MARKDOWN_EXTS) {
            assert!(mac.contains(&format!("<string>{e}</string>")) && supported.contains(e), "{e}");
        }
        assert!(mac.contains("com.adobe.pdf") && mac.contains("public.html") && mac.contains("<string>excalidraw</string>") && linux.contains("application/pdf;text/html;text/plain;"));
        for e in ["pdf", "html", "htm", "excalidraw"] { assert!(supported.contains(&e), "{e}"); }
        for e in supported { assert!(super::opens_in_place(std::path::Path::new(&format!("a.{e}"))), "{e}"); }
    }

    /// Only Markdown is edited where it is; the list is `doc_kind::LIBRARY_FILES`.
    #[test]
    fn markdown_opens_here() {
        for p in ["a/会议记录.md", ".assets/files/x/notes.MD", "b.markdown", "c.mdown"] { assert!(super::opens_here(std::path::Path::new(p)), "{p}"); }
        for p in ["报告.pdf", "页.xml", "图.excalidraw", "表.sqlite", "幻灯片.pptx", "a.txt", ".md", "无扩展名"] { assert!(!super::opens_here(std::path::Path::new(p)), "{p}"); }
        for (ext, _, markdown) in fdl_core::doc_kind::LIBRARY_FILES { assert_eq!(super::opens_here(std::path::Path::new(&format!("x.{ext}"))), markdown, "{ext}"); }
    }
}
