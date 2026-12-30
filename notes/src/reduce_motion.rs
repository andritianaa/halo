//! Whether the system is set to show less motion (减弱动态效果): macOS's and iOS's Reduce Motion, Windows'
//! animation effects off, GNOME's animations off, the browser's `prefers-reduced-motion`.

#[cfg(target_os = "macos")]
pub fn on() -> bool {
    use objc::runtime::{BOOL, NO, Object};
    use objc::{class, msg_send, sel, sel_impl};
    unsafe {
        let ws: *mut Object = msg_send![class!(NSWorkspace), sharedWorkspace];
        let on: BOOL = msg_send![ws, accessibilityDisplayShouldReduceMotion];
        on != NO
    }
}

#[cfg(target_os = "windows")]
pub fn on() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW};
    let mut animate = windows::core::BOOL(1);
    let read = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut animate as *mut _ as *mut std::ffi::c_void), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
    read.is_ok() && !animate.as_bool()
}

/// Asked once, off the main thread: a process to start.
#[cfg(target_os = "linux")]
pub fn on() -> bool {
    use std::sync::{Once, atomic::{AtomicBool, Ordering}};
    static ON: AtomicBool = AtomicBool::new(false);
    static ASKED: Once = Once::new();
    ASKED.call_once(|| {
        std::thread::spawn(|| {
            let out = std::process::Command::new("gsettings").args(["get", "org.gnome.desktop.interface", "enable-animations"]).output();
            if out.is_ok_and(|o| o.stdout.trim_ascii() == b"false") { ON.store(true, Ordering::Relaxed) }
        });
    });
    ON.load(Ordering::Relaxed)
}

#[cfg(target_family = "wasm")]
pub fn on() -> bool { web_sys::window().and_then(|w| w.match_media("(prefers-reduced-motion: reduce)").ok().flatten()).is_some_and(|m| m.matches()) }

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux", target_family = "wasm")))]
pub fn on() -> bool { crate::platform::system().reduce_motion }
