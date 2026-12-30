//! Win32 uninstaller UI dialogs (`MessageBoxW` + dynamic `ComCtl32` v6 `TaskDialogIndirect`) and UI language lookup.

use std::mem::{size_of, transmute, zeroed};
use std::ptr::{null, null_mut};

use vnotch_core::VnCoreError;
use windows_sys::Win32::Foundation::{FreeLibrary, HMODULE, HWND};
use windows_sys::Win32::Globalization::{GetUserDefaultUILanguage, LCIDToLocaleName};
use windows_sys::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows_sys::Win32::UI::Controls::{
    TASKDIALOGCONFIG, TD_INFORMATION_ICON, TD_WARNING_ICON, TDCBF_NO_BUTTON, TDCBF_OK_BUTTON,
    TDCBF_YES_BUTTON, TDF_ALLOW_DIALOG_CANCELLATION,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    IDNO, IDYES, MB_DEFBUTTON2, MB_ICONINFORMATION, MB_ICONWARNING, MB_OK, MB_SETFOREGROUND,
    MB_YESNO, MessageBoxW,
};
use windows_sys::core::BOOL;

use super::setup_fs::to_wide_null;

/// Maximum text/title code-unit length enforced by `vn_setup_show_message`.
pub const MAX_DIALOG_TEXT_LEN: usize = 32_768;

struct LoadedLibrary(HMODULE);

impl Drop for LoadedLibrary {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: `self.0` was returned by `LoadLibraryExW` and is owned exclusively by this guard.
            unsafe {
                let _ = FreeLibrary(self.0);
            }
        }
    }
}

fn show_message_wide_z(text_z: &[u16], title_z: &[u16], mode: i32) -> Result<i32, VnCoreError> {
    let buttons = match mode {
        0 => MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
        1 => MB_OK | MB_ICONINFORMATION,
        2 => MB_OK | MB_ICONWARNING,
        _ => return Err(VnCoreError::InvalidArg("invalid message mode")),
    };
    // SAFETY: `text_z` and `title_z` are NUL-terminated UTF-16LE strings.
    let rc = unsafe {
        MessageBoxW(
            null_mut() as HWND,
            text_z.as_ptr(),
            title_z.as_ptr(),
            buttons | MB_SETFOREGROUND,
        )
    };
    if rc == 0 {
        return Err(VnCoreError::Failure("MessageBoxW failed".to_owned()));
    }
    Ok(rc)
}

/// Displays an uninstaller dialog preferring manifest-gated `TaskDialogIndirect`, falling back to `MessageBoxW`.
///
/// # Errors
/// Returns [`VnCoreError`] on invalid arguments or if both dialog paths fail.
pub fn show_uninstall_dialog_utf8(text: &str, title: &str, mode: i32) -> Result<i32, VnCoreError> {
    if !(0..=2).contains(&mode) {
        return Err(VnCoreError::InvalidArg("invalid dialog mode"));
    }
    let text_z = to_wide_null(text)?;
    let title_z = to_wide_null(title)?;
    if text_z.len() - 1 > MAX_DIALOG_TEXT_LEN || title_z.len() - 1 > MAX_DIALOG_TEXT_LEN {
        return Err(VnCoreError::InvalidArg("dialog text exceeds 32768 units"));
    }
    if let Some((button, _)) = try_task_dialog_indirect(&text_z, &title_z, mode, None) {
        return Ok(button);
    }
    show_message_wide_z(&text_z, &title_z, mode)
}

/// Asks to confirm the uninstall, with a check box that starts unticked. Returns whether it was
/// ticked, or `None` when the user declined.
///
/// Without `TaskDialogIndirect` there is no check box, and the answer is the safe one: unticked.
///
/// # Errors
/// Returns [`VnCoreError`] on invalid arguments or if both dialog paths fail.
pub fn confirm_uninstall_utf8(
    text: &str,
    title: &str,
    checkbox: &str,
) -> Result<Option<bool>, VnCoreError> {
    let (text_z, title_z) = (to_wide_null(text)?, to_wide_null(title)?);
    let checkbox_z = to_wide_null(checkbox)?;
    let (button, ticked) = match try_task_dialog_indirect(&text_z, &title_z, 0, Some(&checkbox_z)) {
        Some(answer) => answer,
        None => (show_message_wide_z(&text_z, &title_z, 0)?, false),
    };
    Ok((button == IDYES).then_some(ticked))
}

type TaskDialogIndirectFn =
    unsafe extern "system" fn(*const TASKDIALOGCONFIG, *mut i32, *mut i32, *mut BOOL) -> i32;

fn try_task_dialog_indirect(
    text_z: &[u16],
    title_z: &[u16],
    mode: i32,
    checkbox_z: Option<&[u16]>,
) -> Option<(i32, bool)> {
    let comctl_w = to_wide_null("comctl32.dll").ok()?;
    // SAFETY: Loads `comctl32.dll` strictly from `System32` (never CWD/app directory).
    let module =
        unsafe { LoadLibraryExW(comctl_w.as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32) };
    if module.is_null() {
        return None;
    }
    let _guard = LoadedLibrary(module);
    // SAFETY: Probes optional `ComCtl32` v6 export `TaskDialogIndirect` dynamically.
    let proc = unsafe { GetProcAddress(module, c"TaskDialogIndirect".as_ptr().cast::<u8>()) }?;
    // SAFETY: `proc` is the `TaskDialogIndirect` entry point matching `TaskDialogIndirectFn`.
    let task_dialog: TaskDialogIndirectFn = unsafe { transmute(proc) };
    let mut cfg = build_task_dialog_config(text_z, title_z, mode)?;
    cfg.pszVerificationText = checkbox_z.map_or(null(), <[u16]>::as_ptr);
    let mut pressed = 0i32;
    let mut ticked: BOOL = 0;
    let (pressed_ptr, ticked_ptr) = (&raw mut pressed, &raw mut ticked);
    // SAFETY: `cfg` and its pointed UTF-16 slices live across this synchronous call.
    let hr = unsafe { task_dialog(&raw const cfg, pressed_ptr, null_mut(), ticked_ptr) };
    if hr >= 0 && pressed != 0 {
        let button = if mode == 0 && pressed != IDYES {
            IDNO
        } else {
            pressed
        };
        Some((button, ticked != 0))
    } else {
        None
    }
}

fn build_task_dialog_config(
    text_z: &[u16],
    title_z: &[u16],
    mode: i32,
) -> Option<TASKDIALOGCONFIG> {
    // SAFETY: `TASKDIALOGCONFIG` is a plain POD C struct; `cbSize` is initialized below.
    let mut cfg: TASKDIALOGCONFIG = unsafe { zeroed() };
    cfg.cbSize = u32::try_from(size_of::<TASKDIALOGCONFIG>()).ok()?;
    cfg.dwFlags = TDF_ALLOW_DIALOG_CANCELLATION;
    cfg.pszWindowTitle = title_z.as_ptr();
    cfg.pszContent = text_z.as_ptr();
    if mode == 0 {
        cfg.dwCommonButtons = TDCBF_YES_BUTTON | TDCBF_NO_BUTTON;
        cfg.nDefaultButton = IDNO;
        cfg.Anonymous1.pszMainIcon = TD_WARNING_ICON;
    } else {
        cfg.dwCommonButtons = TDCBF_OK_BUTTON;
        cfg.Anonymous1.pszMainIcon = if mode == 1 {
            TD_INFORMATION_ICON
        } else {
            TD_WARNING_ICON
        };
    }
    Some(cfg)
}

/// Resolves the current Windows user's two-letter UI language tag (falling back to `"en"`).
#[must_use]
pub fn get_user_default_ui_language_code() -> String {
    // SAFETY: `GetUserDefaultUILanguage` has no preconditions.
    let lang_id = unsafe { GetUserDefaultUILanguage() };
    let mut buf = [0u16; 85];
    let cap = i32::try_from(buf.len()).unwrap_or(85);
    // SAFETY: `buf` has `cap` writable `u16` elements for `LCIDToLocaleName`.
    let len = unsafe { LCIDToLocaleName(u32::from(lang_id), buf.as_mut_ptr(), cap, 0) };
    let Ok(u16_len) = usize::try_from(len.saturating_sub(1)) else {
        return "en".to_owned();
    };
    if u16_len == 0 {
        return "en".to_owned();
    }
    let tag = String::from_utf16_lossy(&buf[..u16_len]);
    tag.split('-').next().unwrap_or("en").to_ascii_lowercase()
}
