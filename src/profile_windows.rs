//! Focus an already-open profile window without opening its storage a second time.
use std::{
    ffi::c_void,
    hash::{Hash, Hasher},
    path::Path,
};
type Hwnd = *mut c_void;
#[link(name = "user32")]
unsafe extern "system" {
    fn SetPropW(window: Hwnd, name: *const u16, value: Hwnd) -> i32;
    fn GetPropW(window: Hwnd, name: *const u16) -> Hwnd;
    fn RemovePropW(window: Hwnd, name: *const u16) -> Hwnd;
    fn EnumWindows(
        callback: unsafe extern "system" fn(Hwnd, isize) -> i32,
        parameter: isize,
    ) -> i32;
    fn IsIconic(window: Hwnd) -> i32;
    fn ShowWindow(window: Hwnd, command: i32) -> i32;
    fn SetForegroundWindow(window: Hwnd) -> i32;
}
fn key(root: &Path, id: &str) -> Vec<u16> {
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    root.to_string_lossy().to_lowercase().hash(&mut hash);
    id.hash(&mut hash);
    format!("Stride.Profile.{:016x}", hash.finish())
        .encode_utf16()
        .chain(Some(0))
        .collect()
}
pub fn register(window: isize, root: &Path, id: &str) {
    unsafe {
        SetPropW(window as Hwnd, key(root, id).as_ptr(), 1usize as Hwnd);
    }
}
pub fn unregister(window: isize, root: &Path, id: &str) {
    unsafe {
        RemovePropW(window as Hwnd, key(root, id).as_ptr());
    }
}
struct Search {
    key: Vec<u16>,
    found: Hwnd,
}
unsafe extern "system" fn visit(window: Hwnd, parameter: isize) -> i32 {
    let search = unsafe { &mut *(parameter as *mut Search) };
    if !unsafe { GetPropW(window, search.key.as_ptr()) }.is_null() {
        search.found = window;
        0
    } else {
        1
    }
}
pub fn focus(root: &Path, id: &str) -> bool {
    let mut search = Search {
        key: key(root, id),
        found: std::ptr::null_mut(),
    };
    unsafe {
        EnumWindows(visit, &mut search as *mut Search as isize);
        if search.found.is_null() {
            return false;
        }
        if IsIconic(search.found) != 0 {
            ShowWindow(search.found, 9);
        }
        SetForegroundWindow(search.found);
    }
    true
}
