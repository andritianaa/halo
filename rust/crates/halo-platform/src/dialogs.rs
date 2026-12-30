//! Windows' own file and folder pickers. They block until closed: call them off the UI thread.

use std::path::PathBuf;

use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize,
};
use windows::Win32::UI::Shell::{
    FILEOPENDIALOGOPTIONS, FOS_ALLOWMULTISELECT, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog,
    IFileOpenDialog, SIGDN_FILESYSPATH,
};

fn show(options: FILEOPENDIALOGOPTIONS) -> windows::core::Result<Vec<PathBuf>> {
    unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        dialog.SetOptions(dialog.GetOptions()? | options | FOS_FORCEFILESYSTEM)?;
        // Cancelling is reported as an error: treat it as "nothing chosen".
        if dialog.Show(None).is_err() {
            return Ok(Vec::new());
        }
        let items = dialog.GetResults()?;
        let mut paths = Vec::new();
        for i in 0..items.GetCount()? {
            let name = items.GetItemAt(i)?.GetDisplayName(SIGDN_FILESYSPATH)?;
            if let Ok(path) = name.to_string() {
                paths.push(PathBuf::from(path));
            }
            CoTaskMemFree(Some(name.0 as *const _));
        }
        Ok(paths)
    }
}

fn pick(options: FILEOPENDIALOGOPTIONS) -> Vec<PathBuf> {
    unsafe {
        let ready = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let paths = show(options).unwrap_or_else(|e| {
            log::warn!("file dialog: {e}");
            Vec::new()
        });
        if ready {
            CoUninitialize();
        }
        paths
    }
}

/// One or more existing files; empty when cancelled.
pub fn files() -> Vec<PathBuf> {
    pick(FOS_ALLOWMULTISELECT | FOS_FILEMUSTEXIST)
}

/// One folder, unless cancelled.
pub fn folder() -> Option<PathBuf> {
    pick(FOS_PICKFOLDERS).into_iter().next()
}
