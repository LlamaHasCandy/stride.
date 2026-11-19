//! Explicit secret copying, with clipboard history/cloud opt-out and ownership-aware expiry.
use std::ffi::c_void;
type Handle = *mut c_void;
#[link(name = "user32")]
unsafe extern "system" {
    fn OpenClipboard(owner: Handle) -> i32;
    fn CloseClipboard() -> i32;
    fn EmptyClipboard() -> i32;
    fn SetClipboardData(format: u32, data: Handle) -> Handle;
    fn GetClipboardSequenceNumber() -> u32;
    fn RegisterClipboardFormatW(name: *const u16) -> u32;
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GlobalAlloc(flags: u32, size: usize) -> Handle;
    fn GlobalLock(memory: Handle) -> Handle;
    fn GlobalUnlock(memory: Handle) -> i32;
    fn GlobalFree(memory: Handle) -> Handle;
}
struct Clipboard;
impl Drop for Clipboard {
    fn drop(&mut self) {
        unsafe {
            CloseClipboard();
        }
    }
}
unsafe fn put(format: u32, bytes: &[u8]) -> Result<(), String> {
    let memory = unsafe { GlobalAlloc(2, bytes.len()) };
    if memory.is_null() {
        return Err("Clipboard allocation failed.".into());
    }
    let pointer = unsafe { GlobalLock(memory) };
    if pointer.is_null() {
        unsafe {
            GlobalFree(memory);
        }
        return Err("Clipboard is unavailable.".into());
    }
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), pointer.cast(), bytes.len());
        GlobalUnlock(memory);
    }
    if unsafe { SetClipboardData(format, memory) }.is_null() {
        unsafe {
            let pointer = GlobalLock(memory);
            if !pointer.is_null() {
                crate::crypto::wipe(std::slice::from_raw_parts_mut(
                    pointer.cast::<u8>(),
                    bytes.len(),
                ));
                GlobalUnlock(memory);
            }
            GlobalFree(memory);
        }
        return Err("Clipboard copy failed.".into());
    }
    Ok(())
}
pub fn copy(secret: &str, owner: isize) -> Result<u32, String> {
    if owner == 0 || unsafe { OpenClipboard(owner as Handle) } == 0 {
        return Err("The clipboard is in use. Retry copying.".into());
    }
    let _guard = Clipboard;
    if unsafe { EmptyClipboard() } == 0 {
        return Err("The clipboard could not be cleared.".into());
    }
    for name in ["CanIncludeInClipboardHistory", "CanUploadToCloudClipboard"] {
        let name: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
        let format = unsafe { RegisterClipboardFormatW(name.as_ptr()) };
        if format == 0 {
            return Err("Clipboard privacy flags are unavailable; no password was copied.".into());
        }
        unsafe {
            put(format, &0u32.to_ne_bytes())?;
        }
    }
    let mut wide = Vec::with_capacity(secret.len() + 1);
    wide.extend(secret.encode_utf16());
    wide.push(0);
    let bytes = unsafe { std::slice::from_raw_parts(wide.as_ptr().cast::<u8>(), wide.len() * 2) };
    let result = unsafe { put(13, bytes) };
    for v in &mut wide {
        unsafe {
            std::ptr::write_volatile(v, 0);
        }
    }
    result?;
    Ok(unsafe { GetClipboardSequenceNumber() })
}
/// Copy ordinary user-requested browser text. Secret-only clipboard-history flags
/// are applied by `copy`; those flags must not be implied for routine link copying.
pub fn copy_text(text: &str, owner: isize) -> Result<(), String> {
    if owner == 0 || unsafe { OpenClipboard(owner as Handle) } == 0 { return Err("The clipboard is in use. Retry copying.".into()); }
    let _guard = Clipboard;
    if unsafe { EmptyClipboard() } == 0 { return Err("The clipboard could not be cleared.".into()); }
    let mut wide = Vec::with_capacity(text.len() + 1);
    wide.extend(text.encode_utf16()); wide.push(0);
    let bytes = unsafe { std::slice::from_raw_parts(wide.as_ptr().cast::<u8>(), wide.len() * 2) };
    let result = unsafe { put(13, bytes) };
    for value in &mut wide { unsafe { std::ptr::write_volatile(value, 0); } }
    result
}
pub fn clear_if_owned(sequence: u32) {
    unsafe {
        if GetClipboardSequenceNumber() == sequence && OpenClipboard(std::ptr::null_mut()) != 0 {
            let _guard = Clipboard;
            if GetClipboardSequenceNumber() == sequence {
                EmptyClipboard();
            }
        }
    }
}
