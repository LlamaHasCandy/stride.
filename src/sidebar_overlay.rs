//! Clip only the covered pixels of website child windows; never change their viewport.
use std::ffi::c_void;
type Handle = *mut c_void;
#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateRectRgn(left: i32, top: i32, right: i32, bottom: i32) -> Handle;
    fn DeleteObject(object: Handle) -> i32;
    fn CombineRgn(destination:Handle,source1:Handle,source2:Handle,mode:i32)->i32;
}
#[link(name = "user32")]
unsafe extern "system" {
    fn SetWindowRgn(window: Handle, region: Handle, redraw: i32) -> i32;
}
pub fn apply(window: isize, covered: i32, width: i32, height: i32) -> Result<(), String> {
    apply_with_hole(window,covered,width,height,None)
}
pub fn apply_with_hole(window:isize,covered:i32,width:i32,height:i32,hole:Option<(i32,i32,i32,i32)>)->Result<(),String>{
    unsafe {
        if covered <= 0 && hole.is_none() {
            return if SetWindowRgn(window as Handle, std::ptr::null_mut(), 1) != 0 {
                Ok(())
            } else {
                Err("Could not restore website clipping.".into())
            };
        }
        let region = CreateRectRgn(covered.min(width).max(0), 0, width.max(0), height.max(0));
        if region.is_null() {
            return Err("Could not allocate sidebar clipping region.".into());
        }
        if let Some((x,y,w,h))=hole {
            let left=x.max(0);let top=y.max(0);let right=(x+w).min(width);let bottom=(y+h).min(height);
            if right>left&&bottom>top {
                let cutout=CreateRectRgn(left,top,right,bottom);
                if cutout.is_null(){DeleteObject(region);return Err("Could not allocate context-menu overlay region.".into());}
                let combined=CombineRgn(region,region,cutout,4);
                DeleteObject(cutout);
                if combined==0{DeleteObject(region);return Err("Could not combine browser overlay regions.".into());}
            }
        }
        if SetWindowRgn(window as Handle, region, 1) == 0 {
            DeleteObject(region);
            return Err("Could not overlay the sidebar.".into());
        } // Windows owns region after success.
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[allow(deprecated)]
    fn real_windows_keep_geometry_and_clip_only_the_overlay() {
        #[repr(C)]
        #[derive(Default, Debug, PartialEq)]
        struct Rect {
            left: i32,
            top: i32,
            right: i32,
            bottom: i32,
        }
        #[link(name = "user32")]
        unsafe extern "system" {
            fn GetWindowRect(window: Handle, rect: *mut Rect) -> i32;
            fn GetWindowRgn(window: Handle, region: Handle) -> i32;
        }
        #[link(name = "gdi32")]
        unsafe extern "system" {
            fn PtInRegion(region: Handle, x: i32, y: i32) -> i32;
        }
        for (width, height, scale) in [(640, 420, 1), (1280, 850, 1), (1280, 900, 2)] {
            #[link(name = "user32")]
            unsafe extern "system" {
                fn CreateWindowExW(
                    ex: u32,
                    class: *const u16,
                    title: *const u16,
                    style: u32,
                    x: i32,
                    y: i32,
                    width: i32,
                    height: i32,
                    parent: Handle,
                    menu: Handle,
                    instance: Handle,
                    param: Handle,
                ) -> Handle;
                fn DestroyWindow(window: Handle) -> i32;
            }
            struct Window(Handle);
            impl Drop for Window {
                fn drop(&mut self) {
                    unsafe {
                        DestroyWindow(self.0);
                    }
                }
            }
            let class = [83u16, 84, 65, 84, 73, 67, 0];
            let window = Window(unsafe {
                CreateWindowExW(
                    0,
                    class.as_ptr(),
                    std::ptr::null(),
                    0,
                    0,
                    0,
                    width,
                    height,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            });
            assert!(!window.0.is_null());
            let hwnd = window.0 as isize;
            let mut before = Rect::default();
            unsafe { assert_ne!(GetWindowRect(hwnd as Handle, &mut before), 0) };
            for cut in [1, 48, 120, 182] {
                apply_with_hole(hwnd, cut * scale, width as i32, height as i32,Some((width/2,height/3,width/4,height/4))).unwrap();
                unsafe {
                    let region = CreateRectRgn(0, 0, 0, 0);
                    assert_ne!(GetWindowRgn(hwnd as Handle, region), 0);
                    assert_eq!(PtInRegion(region, 0, 20), 0);
                    assert_ne!(PtInRegion(region, cut * scale + 1, 20), 0);
                    assert_eq!(PtInRegion(region,width/2+1,height/3+1),0);
                    assert_ne!(PtInRegion(region,width-4,height-4),0);
                    DeleteObject(region);
                }
                let mut after = Rect::default();
                unsafe {
                    GetWindowRect(hwnd as Handle, &mut after);
                }
                assert_eq!(before, after);
            }
            apply(hwnd, 0, width as i32, height as i32).unwrap();
        }
    }
}
