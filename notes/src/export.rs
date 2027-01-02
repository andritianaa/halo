//! 下载为 › PDF / Markdown and 打印 of a page: the page as it is now (`Workspace::page_now`), laid
//! out on A4 by the system's web view for PDF and printing (`printing`), or written as Markdown
//! where the user picks after 导出 Markdown 设置 (`ExportMd`, a dialog of its own).

use crate::design::{Button, Dialog, scrim};
use crate::design::Pointer;
use crate::model::Document;
use crate::printing::{self, Job};
use crate::shell::Ask;
use crate::transfer::{file_name, radio, save_path};
use crate::ui::ToastKind;
use fdl_core::vfs::PathExt as _;
use gpui::*;
use std::path::PathBuf;

fn toast(window: AnyWindowHandle, kind: ToastKind, msg: &str, cx: &mut App) {
    crate::design::toast::show(window, crate::design::Toast::new(kind, msg.to_string()), cx);
}

fn done(window: AnyWindowHandle, busy: &'static str, cx: &mut App) {
    crate::design::toast::dismiss_where(window, |tone, t| tone == ToastKind::Info && t == busy, cx);
}

/// Printing and PDF need macOS, Windows or Linux: says so in `window` when not.
fn supported(window: AnyWindowHandle, cx: &mut App) -> bool {
    if !printing::SUPPORTED { toast(window, ToastKind::Error, crate::l10n::tr("打印和导出 PDF 需要 macOS 或 Windows", "Printing and PDF export need macOS or Windows"), cx); }
    printing::SUPPORTED
}

pub(crate) type PrintPage = (Document, Vec<String>, PathBuf);

// A renderer can leave a file with a valid header but no final trailer. Check only
// the ends, even for large files on network drives, before replacing an earlier PDF.
fn complete_pdf(path: &std::path::Path) -> std::io::Result<bool> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = fdl_core::vfs::File::open(path)?;
    let mut head = [0; 5];
    file.read_exact(&mut head)?;
    if &head != b"%PDF-" { return Ok(false) }
    let mut tail = [0; 1024];
    let len = file.seek(SeekFrom::End(0))?.min(tail.len() as u64) as usize;
    file.seek(SeekFrom::End(-(len as i64)))?;
    file.read_exact(&mut tail[..len])?;
    Ok(tail[..len].trim_ascii_end().ends_with(b"%%EOF"))
}

// Publish without replacing a file that appeared while rendering. On volumes
// without hard links, reserve the name exclusively before streaming the result.
fn publish_new_pdf(tmp: &std::path::Path, path: &std::path::Path) -> std::io::Result<()> {
    #[cfg(not(target_family = "wasm"))]
    match fdl_core::vfs::hard_link(tmp, path) {
        Ok(()) => return Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => return Err(e),
        Err(_) => {}
    }
    copy_new_pdf(tmp, path)
}

fn copy_new_pdf(tmp: &std::path::Path, path: &std::path::Path) -> std::io::Result<()> {
    let mut src = fdl_core::vfs::File::open(tmp)?;
    let mut dst = fdl_core::vfs::OpenOptions::new().write(true).create_new(true).open(path)?;
    let result = std::io::copy(&mut src, &mut dst).and_then(|_| dst.sync_all());
    drop(dst);
    if result.is_err() { let _ = fdl_core::vfs::remove_file(path); }
    result
}

fn finish_export(tmp: &std::path::Path, path: &std::path::Path, completed: bool, replace: bool) -> bool {
    let ok = completed && complete_pdf(tmp).unwrap_or(false) && if replace {
        fdl_core::vfs::rename(tmp, path).is_ok()
    } else {
        publish_new_pdf(tmp, path).is_ok()
    };
    if !replace || !ok { let _ = fdl_core::vfs::remove_file(tmp); }
    ok
}

#[cfg(all(test, not(target_family = "wasm")))]
#[::core::prelude::v1::test]
fn failed_pdf_export_cleans_staging_and_preserves_previous_file() {
    let dir = fdl_core::vfs::TestDir::new("halo-export");
    let tmp = dir.join("staged.pdf");
    let path = dir.join("saved.pdf");
    std::fs::write(&path, b"previous").unwrap();
    for (completed, data) in [(false, "%PDF-1.7\n%%EOF"), (true, "invalid\n%%EOF"), (true, "%PDF-1.7\npartial"),
        (true, "%PDF-1.7\n%%EOF\ntruncated update"), (true, "")] {
        std::fs::write(&tmp, data).unwrap();
        assert!(!finish_export(&tmp, &path, completed, true));
        assert!(!tmp.exists());
        assert_eq!(std::fs::read(&path).unwrap(), b"previous");
    }
    let pdf = format!("%PDF-1.7\n{}\n%%EOF\r\n", "x".repeat(4096));
    std::fs::write(&tmp, &pdf).unwrap();
    assert!(!finish_export(&tmp, &dir.join("missing").join("out.pdf"), true, true));
    assert!(!tmp.exists());
    std::fs::write(&tmp, &pdf).unwrap();
    // The target did not exist when the user chose the name, but appeared during rendering.
    assert!(!finish_export(&tmp, &path, true, false));
    assert_eq!(std::fs::read(&path).unwrap(), b"previous");
    assert!(!tmp.exists());
    std::fs::write(&tmp, &pdf).unwrap();
    assert!(finish_export(&tmp, &path, true, true));
    let copied = dir.join("copied.pdf");
    copy_new_pdf(&path, &copied).unwrap();
    assert_eq!(std::fs::read(&copied).unwrap(), pdf.as_bytes());
    std::fs::write(&copied, b"late arrival").unwrap();
    assert!(copy_new_pdf(&path, &copied).is_err());
    assert_eq!(std::fs::read(&copied).unwrap(), b"late arrival");
    let fresh = dir.join("fresh.pdf");
    std::fs::write(&tmp, &pdf).unwrap();
    assert!(finish_export(&tmp, &fresh, true, false));
    assert_eq!(std::fs::read(&fresh).unwrap(), pdf.as_bytes());
    assert!(!tmp.exists());
    assert_eq!(std::fs::read(&path).unwrap(), pdf.as_bytes());
}

/// 下载为 › PDF: `doc` laid out on A4 by WebKit, saved where the user picks.
pub(crate) fn pdf(doc: Option<PrintPage>, window: &mut Window, cx: &mut App) {
    let h = window.window_handle();
    if !supported(h, cx) { return }
    let Some((doc, subs, root)) = doc else { return };
    let name = file_name(&doc);
    cx.spawn(async move |cx| {
        // What's missing (Linux: WebKitGTK) is said before the save panel, not after it.
        if let Err(e) = printing::ready(cx).await { cx.update(|cx| toast(h, ToastKind::Error, &e, cx)); return }
        let path = cx.update(|cx| save_path(&format!("{name}.pdf"), cx));
        let Some(mut path) = path.await else { return };
        // The save panel lets the name lose its `.pdf`; add it back, but never
        // replace a file the panel didn't ask about.
        let explicit = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf"));
        if !explicit {
            let mut p = path.into_os_string();
            p.push(".pdf");
            path = PathBuf::from(p);
        }
        let target = path.clone();
        let replace = cx.background_executor().spawn(async move { target.fs_exists() }).await;
        if replace && !explicit {
            let msg = crate::localized_format!("已有同名文件：{}", "A file with this name already exists: {}", path.display());
            cx.update(|cx| toast(h, ToastKind::Error, &msg, cx));
            return;
        }
        let busy = crate::l10n::text("正在导出文档");
        cx.update(|cx| toast(h, ToastKind::Info, busy, cx));
        let style = crate::themes::active();
        let html = crate::html::print_html(doc, root, subs, style, cx).await;
        // Never remove the previous export while WebKit or WebView2 can still fail (#730).
        let tmp = path.with_file_name(format!(".halo-{}.pdf", uuid::Uuid::new_v4()));
        let res = printing::run(html, name, Job::Pdf(tmp.clone()), h, cx).await;
        let completed = matches!(res, Ok(true));
        let ok = cx.background_executor().spawn(async move { finish_export(&tmp, &path, completed, replace) }).await;
        // A failure with its own message (no WebView2, no WebKitGTK) says it.
        let why = match res { Err(e) => e, _ => crate::l10n::text("导出失败，请重试").to_string() };
        cx.update(|cx| {
            done(h, busy, cx);
            if !ok { toast(h, ToastKind::Error, &why, cx); }
        });
    })
    .detach();
}

/// 打印: the system print panel over the same A4 layout as PDF.
pub(crate) fn print(doc: Option<PrintPage>, window: &mut Window, cx: &mut App) {
    let h = window.window_handle();
    if !supported(h, cx) { return }
    let Some((doc, subs, root)) = doc else { return };
    let name = file_name(&doc);
    cx.spawn(async move |cx| {
        if let Err(e) = printing::ready(cx).await { cx.update(|cx| toast(h, ToastKind::Error, &e, cx)); return }
        let busy = crate::l10n::text("文档打印中");
        cx.update(|cx| toast(h, ToastKind::Info, busy, cx));
        let html = crate::html::print_html(doc, root, subs, crate::themes::active(), cx).await;
        let res = printing::run(html, name, Job::Print, h, cx).await;
        cx.update(|cx| {
            done(h, busy, cx);
            if let Err(e) = res { toast(h, ToastKind::Error, &e, cx); }
        });
    })
    .detach();
}

/// 导出 Markdown 设置: what goes with the page (its text only, or its pictures and attachments
/// too), then the .md where the user picks; 所有内容 copies local images into `<name>.assets`
/// beside it.
pub struct ExportMd {
    doc: Document,
    subs: Vec<String>,
    all: bool,
    library: PathBuf,
    /// The window's dialog keys (`Workspace::dialog_focus`), which this one holds while open.
    keys: FocusHandle,
}

impl EventEmitter<Ask> for ExportMd {}

impl ExportMd {
    pub fn new(doc: Document, subs: Vec<String>, all: bool, keys: FocusHandle) -> Self { ExportMd { doc, subs, all, keys, library: crate::store::Store::active_dir() } }

    /// 导出: written off the main thread once the user picked where, saying in the window how it went.
    pub fn export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (doc, subs, all, h) = (self.doc.clone(), self.subs.clone(), self.all, window.window_handle());
        let library = self.library.clone();
        let path = save_path(&format!("{}.md", file_name(&doc)), cx);
        cx.spawn(async move |_, cx| {
            let Some(path) = path.await else { return };
            let written = cx.background_executor().spawn(async move {
                crate::markdown::export_to(&doc, &path, &subs, all, &library, Some(fdl_core::table::block_markdown))
            }).await;
            let missing = *written.as_ref().unwrap_or(&0);
            if written.is_err() {
                cx.update(|cx| toast(h, ToastKind::Error, crate::l10n::text("导出失败，请重试"), cx));
            } else if missing > 0 {
                cx.update(|cx| toast(h, ToastKind::Error, &crate::localized_count!(missing, "已导出，{missing} 个图片或附件复制失败", "Exported; {missing} image or attachment failed to copy", "Exported; {missing} images or attachments failed to copy"), cx));
            }
        })
        .detach();
        cx.emit(Ask::Close);
    }
}

impl Render for ExportMd {
    /// A `Dialog`: its title, the options, the buttons on the right.
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let all = self.all;
        let option = |id: &'static str, on: bool, label: &'static str, value: bool| {
            div()
                .id(id)
                .flex()
                .items_center()
                .cursor_control()
                .child(radio(on))
                .child(div().ml(px(8.)).child(label))
                .on_click(cx.listener(move |e, _, _, cx| { e.all = value; cx.notify(); }))
        };
        let (this, this2) = (cx.entity().downgrade(), cx.entity().downgrade());
        let dialog = Dialog::new("export-md")
            .keys_on(&self.keys, move |_, cx| { let _ = this.update(cx, |_, cx| cx.emit(Ask::Close)); },
                Some(move |window: &mut Window, cx: &mut App| { let _ = this2.update(cx, |e, cx| e.export(window, cx)); }))
            .relative()
            .w(px(720.))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .title(crate::l10n::text("导出 Markdown 设置"))
            .closable(cx.listener(|_, _, _, cx| cx.emit(Ask::Close)))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_y(px(12.))
                    .child(div().mr(px(40.)).text_color(crate::design::color::muted_foreground()).child(crate::l10n::text("内容范围")))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_x(px(24.))
                            .gap_y(px(12.))
                            .child(option("export-md-text", !all, crate::l10n::text("仅文本（不含图片和附件）"), false))
                            .child(option("export-md-all", all, crate::l10n::text("所有内容"), true)),
                    ),
            )
            .footer(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(8.))
                    .child(Button::outline("export-md-cancel").label(crate::l10n::text("取消")).min_w(px(80.)).on_click(cx.listener(|_, _, _, cx| cx.emit(Ask::Close))))
                    .child(Button::primary("export-md-ok").label(crate::l10n::text("导出")).min_w(px(80.)).on_click(cx.listener(|e, _, window, cx| e.export(window, cx)))),
            );
        deferred(scrim().id("export-md-mask").on_mouse_down(MouseButton::Left, cx.listener(|_, _, _, cx| cx.emit(Ask::Close))).child(dialog)).with_priority(crate::design::layer::DIALOG)
    }
}
