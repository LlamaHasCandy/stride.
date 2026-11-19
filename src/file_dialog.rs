use std::path::PathBuf;use windows::{core::{PCWSTR,PWSTR},Win32::{Foundation::HWND,UI::Controls::Dialogs::*}};
pub fn password_csv(owner:isize)->Result<Option<PathBuf>,String>{open(owner,false)}
pub fn history(owner:isize)->Result<Option<PathBuf>,String>{open(owner,true)}
fn open(owner:isize,history:bool)->Result<Option<PathBuf>,String>{
    let mut path=vec![0u16;32768];let title=(if history{"Import browsing history export"}else{"Import exported browser passwords"}).encode_utf16().chain(Some(0)).collect::<Vec<_>>();let filter=(if history{"History JSON or CSV\0*.json;*.csv\0\0"}else{"Password CSV\0*.csv\0\0"}).encode_utf16().collect::<Vec<_>>();
    let mut config=OPENFILENAMEW{lStructSize:std::mem::size_of::<OPENFILENAMEW>() as u32,hwndOwner:HWND(owner as *mut _),lpstrFile:PWSTR(path.as_mut_ptr()),nMaxFile:path.len()as u32,lpstrTitle:PCWSTR(title.as_ptr()),lpstrFilter:PCWSTR(filter.as_ptr()),Flags:OFN_FILEMUSTEXIST|OFN_PATHMUSTEXIST|OFN_NOCHANGEDIR|OFN_DONTADDTORECENT,..Default::default()};
    if !unsafe{GetOpenFileNameW(&mut config)}.as_bool(){return if unsafe{CommDlgExtendedError()}.0==0{Ok(None)}else{Err("Windows could not open the CSV chooser.".into())};}
    let end=path.iter().position(|c|*c==0).ok_or("Invalid selected CSV path")?;Ok(Some(PathBuf::from(String::from_utf16(&path[..end]).map_err(|_|"Invalid selected CSV path")?)))
}
