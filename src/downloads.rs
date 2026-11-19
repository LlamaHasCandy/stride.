//! Explicit file actions resolve only a path already recorded by Stride's download events.
use std::path::Path;
pub fn open(path:&Path,reveal:bool)->Result<(),String>{
    if !path.is_absolute()||!path.is_file(){return Err("This downloaded file is unavailable. It may have been moved or removed.".into());}
    for part in path.ancestors(){crate::profiles::no_link(part)?;}
    if reveal{return std::process::Command::new("explorer.exe").arg(format!("/select,{}",path.display())).spawn().map(|_|()).map_err(|_|"Windows could not show this file in its folder.".into());}
    let extension=path.extension().and_then(|s|s.to_str()).unwrap_or("").to_ascii_lowercase();
    if !matches!(extension.as_str(),"pdf"|"txt"|"png"|"jpg"|"jpeg"|"webp"|"gif"|"bmp"|"mp3"|"mp4"|"wav"|"webm"|"csv"|"json"|"zip"){return Err("Use Show in folder to inspect this file before opening it. Stride does not launch downloaded programs or scripts.".into());}
    #[link(name="shell32")]unsafe extern "system"{fn ShellExecuteW(owner:*mut std::ffi::c_void,operation:*const u16,file:*const u16,parameters:*const u16,directory:*const u16,show:i32)->isize;}
    let operation="open\0".encode_utf16().collect::<Vec<_>>();let file=path.as_os_str().to_string_lossy().encode_utf16().chain(Some(0)).collect::<Vec<_>>();
    let result=unsafe{ShellExecuteW(std::ptr::null_mut(),operation.as_ptr(),file.as_ptr(),std::ptr::null(),std::ptr::null(),1)};
    if result>32{Ok(())}else{Err("Windows could not open this file with its associated application.".into())}
}
