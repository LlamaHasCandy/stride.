//! Winit's undecorated window keeps native sizing/system-menu styles. A narrow
//! host-owned border remains outside every WebView so websites cannot eat resize hits.
use std::{cell::Cell, ffi::c_void};
use winit::{
    platform::windows::WindowAttributesExtWindows,
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::{Theme, Window, WindowAttributes},
};

pub const BORDER: f64 = 4.;
pub fn inset(maximized: bool) -> f64 {
    if maximized { 0. } else { BORDER }
}
pub fn attributes() -> WindowAttributes {
    Window::default_attributes()
        .with_class_name("StrideBrowserWindow")
        .with_decorations(false)
        .with_undecorated_shadow(true)
}
pub fn theme(value: &str) -> Option<Theme> {
    match value {
        "dark" => Some(Theme::Dark),
        "light" => Some(Theme::Light),
        _ => None,
    }
}
type Hwnd = *mut c_void;
type Proc = unsafe extern "system" fn(Hwnd, u32, usize, isize, usize, usize) -> isize;
#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}
#[cfg(test)]
#[repr(C)]
#[derive(Default)]
struct Point {
    x: i32,
    y: i32,
}
#[link(name = "user32")]
unsafe extern "system" {
    fn GetWindowRect(window: Hwnd, rect: *mut Rect) -> i32;
    fn GetClientRect(window: Hwnd, rect: *mut Rect) -> i32;
    fn GetDpiForWindow(window: Hwnd) -> u32;
    fn IsZoomed(window: Hwnd) -> i32;
    fn FillRect(dc: *mut c_void, rect: *const Rect, brush: *mut c_void) -> i32;
    fn InvalidateRect(window: Hwnd, rect: *const Rect, erase: i32) -> i32;
}
#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateSolidBrush(color: u32) -> *mut c_void;
    fn DeleteObject(object: *mut c_void) -> i32;
}
#[link(name = "comctl32")]
unsafe extern "system" {
    fn SetWindowSubclass(window: Hwnd, callback: Option<Proc>, id: usize, data: usize) -> i32;
    fn RemoveWindowSubclass(window: Hwnd, callback: Option<Proc>, id: usize) -> i32;
    fn DefSubclassProc(window: Hwnd, message: u32, wparam: usize, lparam: isize) -> isize;
}
const ID: usize = 0x53545244;
struct State {
    color: Cell<u32>,
}
pub struct Frame {
    window: Hwnd,
    state: Box<State>,
}
impl Frame {
    pub fn raw_window(&self) -> isize {
        self.window as isize
    }
    pub fn new(window: &Window, preference: &str) -> Result<Self, String> {
        let handle = window.window_handle().map_err(|e| e.to_string())?;
        let RawWindowHandle::Win32(handle) = handle.as_raw() else {
            return Err("Expected a Windows window.".into());
        };
        let frame = Self {
            window: handle.hwnd.get() as Hwnd,
            state: Box::new(State {
                color: Cell::new(color(window, preference)),
            }),
        };
        if unsafe {
            SetWindowSubclass(
                frame.window,
                Some(procedure),
                ID,
                (&*frame.state as *const State) as usize,
            )
        } == 0
        {
            return Err("Could not initialize the browser window frame.".into());
        }
        Ok(frame)
    }
    pub fn update(&self, window: &Window, preference: &str) {
        let next = color(window, preference);
        if self.state.color.replace(next) != next {
            unsafe {
                InvalidateRect(self.window, std::ptr::null(), 1);
            }
        }
    }
}
impl Drop for Frame {
    fn drop(&mut self) {
        unsafe {
            RemoveWindowSubclass(self.window, Some(procedure), ID);
        }
    }
}
fn color(window: &Window, preference: &str) -> u32 {
    if theme(preference).or_else(|| window.theme()) == Some(Theme::Dark) {
        0x002b1d13
    } else {
        0x00f2ece9
    }
}
/// Win32 HT* codes, in physical client pixels. Interior points remain WebView input.
fn resize_hit(
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    border: i32,
    maximized: bool,
) -> Option<isize> {
    if maximized || x < 0 || y < 0 || x >= width || y >= height {
        return None;
    }
    let left = x < border;
    let right = x >= width - border;
    let top = y < border;
    let bottom = y >= height - border;
    let corner = border * 3;
    if (top && x < corner) || (left && y < corner) {
        Some(13)
    } else if (top && x >= width - corner) || (right && y < corner) {
        Some(14)
    } else if (bottom && x < corner) || (left && y >= height - corner) {
        Some(16)
    } else if (bottom && x >= width - corner) || (right && y >= height - corner) {
        Some(17)
    } else if left {
        Some(10)
    } else if right {
        Some(11)
    } else if top {
        Some(12)
    } else if bottom {
        Some(15)
    } else {
        None
    }
}
unsafe extern "system" fn procedure(
    window: Hwnd,
    message: u32,
    wparam: usize,
    lparam: isize,
    _id: usize,
    data: usize,
) -> isize {
    match message {
        0x0084 => {
            // WM_NCHITTEST: signed screen coordinates also handle monitors left of the primary.
            let mut rect = Rect::default();
            if unsafe { GetWindowRect(window, &mut rect) } != 0 {
                let x = (lparam as u32 & 0xffff) as u16 as i16 as i32 - rect.left;
                let y = ((lparam as u32 >> 16) & 0xffff) as u16 as i16 as i32 - rect.top;
                let border = (BORDER * f64::from(unsafe { GetDpiForWindow(window) }.max(96)) / 96.)
                    .ceil() as i32;
                if let Some(hit) = resize_hit(
                    x,
                    y,
                    rect.right - rect.left,
                    rect.bottom - rect.top,
                    border,
                    unsafe { IsZoomed(window) } != 0,
                ) {
                    return hit;
                }
            }
        }
        0x0014 => {
            // WM_ERASEBKGND: paint the narrow exposed resize border with the active theme.
            let mut rect = Rect::default();
            if data != 0 && unsafe { GetClientRect(window, &mut rect) } != 0 {
                let color = unsafe { &*(data as *const State) }.color.get();
                let brush = unsafe { CreateSolidBrush(color) };
                if !brush.is_null() {
                    unsafe {
                        FillRect(wparam as *mut c_void, &rect, brush);
                        DeleteObject(brush);
                    }
                    return 1;
                }
            }
        }
        0x0082 => unsafe {
            RemoveWindowSubclass(window, Some(procedure), ID);
        },
        _ => {}
    }
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resizing_handles_all_edges_scaled_corners_and_maximization() {
        for scale in [1, 2, 3] {
            let (w, h, b) = (800 * scale, 600 * scale, 4 * scale);
            for (x, y, expected) in [
                (0, 0, 13),
                (w - 1, 0, 14),
                (0, h - 1, 16),
                (w - 1, h - 1, 17),
                (0, h / 2, 10),
                (w - 1, h / 2, 11),
                (w / 2, 0, 12),
                (w / 2, h - 1, 15),
            ] {
                assert_eq!(resize_hit(x, y, w, h, b, false), Some(expected));
                assert_eq!(resize_hit(x, y, w, h, b, true), None);
            }
            assert_eq!(resize_hit(w / 2, h / 2, w, h, b, false), None);
            assert_eq!(resize_hit(-1, 0, w, h, b, false), None);
        }
        assert_eq!(inset(true), 0.);
        assert_eq!(inset(false), BORDER);
    }
    #[test]
    #[allow(deprecated)]
    fn native_frame_removes_caption_and_preserves_resize_and_system_menu() {
        use winit::{event_loop::EventLoop, platform::windows::EventLoopBuilderExtWindows};
        #[link(name = "user32")]
        unsafe extern "system" {
            fn SendMessageW(window: Hwnd, message: u32, wparam: usize, lparam: isize) -> isize;
            fn GetWindowLongPtrW(window: Hwnd, index: i32) -> isize;
            fn GetSystemMenu(window: Hwnd, revert: i32) -> Hwnd;
            fn ClientToScreen(window: Hwnd, point: *mut Point) -> i32;
        }
        let event_loop = EventLoop::builder().with_any_thread(true).build().unwrap();
        let window = event_loop
            .create_window(
                attributes()
                    .with_visible(false)
                    .with_inner_size(winit::dpi::LogicalSize::new(800., 600.)),
            )
            .unwrap();
        let frame = Frame::new(&window, "system").unwrap();
        unsafe {
            let style = GetWindowLongPtrW(frame.window, -16);
            for flag in [0x40000, 0x10000, 0x20000] {
                assert_ne!(
                    style & flag,
                    0,
                    "native resize/maximize/minimize styles retained"
                );
            }
            assert!(!GetSystemMenu(frame.window, 0).is_null());
            let mut rect = Rect::default();
            assert_ne!(GetWindowRect(frame.window, &mut rect), 0);
            let mut origin = Point::default();
            assert_ne!(ClientToScreen(frame.window, &mut origin), 0);
            assert!(
                origin.y - rect.top <= 2,
                "no separate native caption above client area"
            );
            let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
            for (x, y, expected) in [
                (0, 0, 13),
                (w - 1, 0, 14),
                (0, h - 1, 16),
                (w - 1, h - 1, 17),
                (0, h / 2, 10),
                (w - 1, h / 2, 11),
                (w / 2, 0, 12),
                (w / 2, h - 1, 15),
            ] {
                let position =
                    (((y + rect.top) as u16 as u32) << 16) | ((x + rect.left) as u16 as u32);
                assert_eq!(
                    SendMessageW(frame.window, 0x0084, 0, position as isize),
                    expected
                );
            }
        }
    }
}
