//! Keys at rest: encrypted by Windows for the signed-in user, written as `enc:<base64>`.
use base64::{Engine as _, engine::general_purpose::STANDARD};
use std::io;

const PREFIX: &str = "enc:";

pub fn seal(text: &str) -> io::Result<String> {
    if text.is_empty() {
        return Ok(String::new());
    }
    Ok(PREFIX.to_owned() + &STANDARD.encode(run(text.as_bytes(), true)?))
}

pub fn open(stored: &str) -> Option<String> {
    let bytes = STANDARD.decode(stored.strip_prefix(PREFIX)?).ok()?;
    String::from_utf8(run(&bytes, false).ok()?).ok()
}

#[cfg(windows)]
fn run(data: &[u8], seal: bool) -> io::Result<Vec<u8>> {
    use std::{
        ffi::c_void,
        ptr::{null, null_mut},
    };

    #[repr(C)]
    struct Blob {
        size: u32,
        data: *mut u8,
    }
    const NO_WINDOW: u32 = 1;
    #[link(name = "crypt32")]
    unsafe extern "system" {
        fn CryptProtectData(
            input: *const Blob,
            description: *const u16,
            entropy: *const Blob,
            reserved: *const c_void,
            prompt: *const c_void,
            flags: u32,
            output: *mut Blob,
        ) -> i32;
        fn CryptUnprotectData(
            input: *const Blob,
            description: *mut *mut u16,
            entropy: *const Blob,
            reserved: *const c_void,
            prompt: *const c_void,
            flags: u32,
            output: *mut Blob,
        ) -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LocalFree(memory: *mut c_void) -> *mut c_void;
    }

    let input = Blob {
        size: u32::try_from(data.len()).map_err(io::Error::other)?,
        data: data.as_ptr().cast_mut(),
    };
    let mut output = Blob {
        size: 0,
        data: null_mut(),
    };
    // SAFETY: `input` points to `data`, which is only read; `output` is written by Windows; the
    // other parameters may be null.
    let done = unsafe {
        if seal {
            CryptProtectData(
                &raw const input,
                null(),
                null(),
                null(),
                null(),
                NO_WINDOW,
                &raw mut output,
            )
        } else {
            CryptUnprotectData(
                &raw const input,
                null_mut(),
                null(),
                null(),
                null(),
                NO_WINDOW,
                &raw mut output,
            )
        }
    };
    if done == 0 || output.data.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: On success Windows gives `size` bytes, ours until LocalFree.
    unsafe {
        let bytes = std::slice::from_raw_parts(output.data, output.size as usize).to_vec();
        LocalFree(output.data.cast());
        Ok(bytes)
    }
}

/// Only Windows encrypts here: elsewhere a key is refused rather than written in clear.
#[cfg(not(windows))]
fn run(_: &[u8], _: bool) -> io::Result<Vec<u8>> {
    Err(io::ErrorKind::Unsupported.into())
}
