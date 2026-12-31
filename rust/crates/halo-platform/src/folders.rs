//! The user's own folders, wherever Windows or OneDrive keeps them.

use std::path::PathBuf;

use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{FOLDERID_Documents, KF_FLAG_DEFAULT, SHGetKnownFolderPath};

/// The Documents folder. It is often moved to OneDrive, so its path is asked to Windows.
pub fn documents() -> PathBuf {
    let known = unsafe {
        SHGetKnownFolderPath(&FOLDERID_Documents, KF_FLAG_DEFAULT, None).ok().and_then(|path| {
            let text = path.to_string().ok();
            CoTaskMemFree(Some(path.0 as *const _));
            text
        })
    };
    known.filter(|path| !path.is_empty()).map(PathBuf::from).unwrap_or_else(|| {
        std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Documents")
    })
}
