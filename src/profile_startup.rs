//! Select a profile before ACTIVE is initialized or any profile data is opened.
use crate::profiles::Catalog;
use windows::{core::{BOOL,PCWSTR},Win32::UI::Controls::*};
fn wide(value:&str)->Vec<u16>{value.encode_utf16().chain(Some(0)).collect()}
pub fn should_show(catalog:&Catalog,args:&[String])->bool{
    catalog.show_picker&&catalog.profiles.len()>1&&!args.iter().any(|arg|arg.starts_with("--profile=")||arg.starts_with("--ui-self-test")||arg=="--private"||arg.starts_with("--benchmark"))
}
pub fn choose()->Result<bool,String>{
    let root=crate::profiles::root_directory()?;let catalog=Catalog::load(&root)?;
    if !should_show(&catalog,&std::env::args().collect::<Vec<_>>()){return Ok(true);}
    let child=std::env::current_exe().ok().and_then(|exe|std::process::Command::new(exe).arg("--profile-chooser").status().ok());
    if let Some(status)=child{match status.code(){Some(0)=>return Ok(true),Some(2)=>return Ok(false),_=>{}}}
    let Some((selected,show))=prompt(&catalog,None,0)?else{return Ok(false);};
    Catalog::edit(&root,|current|{
        if !current.profiles.iter().any(|p|p.id==selected){return Err("That profile was removed. Restart Stride to choose another.".into());}
        current.selected=selected.clone();current.show_picker=show;Ok(())
    })?;
    if !std::env::args().any(|a|a.starts_with("--url="))&&crate::profile_windows::focus(&root,&selected){return Ok(false);}Ok(true)
}
fn prompt(catalog:&Catalog,callback:PFTASKDIALOGCALLBACK,callback_data:isize)->Result<Option<(String,bool)>,String>{
    let title=wide("Stride profiles");let heading=wide("Who's browsing?");
    let content=wide("Choose a profile. Each profile keeps its own history, bookmarks, cookies and passwords.");
    let check=wide("Show the profile picker when Stride starts");
    let labels=catalog.profiles.iter().map(|p|wide(&format!("{}  ·  {}",p.name,p.icon))).collect::<Vec<_>>();
    let buttons=labels.iter().enumerate().map(|(i,label)|TASKDIALOG_BUTTON{nButtonID:100+i as i32,pszButtonText:PCWSTR(label.as_ptr())}).collect::<Vec<_>>();
    let config=TASKDIALOGCONFIG{
        cbSize:std::mem::size_of::<TASKDIALOGCONFIG>() as u32,
        dwFlags:TDF_ALLOW_DIALOG_CANCELLATION|TDF_SIZE_TO_CONTENT|TDF_VERIFICATION_FLAG_CHECKED,
        dwCommonButtons:TDCBF_CANCEL_BUTTON,pszWindowTitle:PCWSTR(title.as_ptr()),
        pszMainInstruction:PCWSTR(heading.as_ptr()),pszContent:PCWSTR(content.as_ptr()),
        cRadioButtons:buttons.len() as u32,pRadioButtons:buttons.as_ptr(),
        nDefaultRadioButton:100+catalog.profiles.iter().position(|p|p.id==catalog.selected).unwrap_or(0) as i32,
        pszVerificationText:PCWSTR(check.as_ptr()),..Default::default()
    };
    // Radio choices keep even a large catalog compact and fully keyboard accessible.
    let mut config=config;config.dwCommonButtons=TDCBF_OK_BUTTON|TDCBF_CANCEL_BUTTON;
    config.pfCallback=callback;config.lpCallbackData=callback_data;
    let mut button=0;let mut radio=0;let mut show=BOOL(1);
    unsafe{TaskDialogIndirect(&config,Some(&mut button),Some(&mut radio),Some(&mut show))}.map_err(|_|"Stride could not open the profile picker. Launch with --profile=<id> to select a profile explicitly.")?;
    if button!=1{return Ok(None);}
    let identity=catalog.profiles.get((radio-100).try_into().unwrap_or(usize::MAX)).ok_or("No profile was selected.")?;
    Ok(Some((identity.id.clone(),show.as_bool())))
}
#[cfg(test)]mod tests{
    use super::*;
    unsafe extern "system" fn automate(window:windows::Win32::Foundation::HWND,message:TASKDIALOG_NOTIFICATIONS,_:windows::Win32::Foundation::WPARAM,_:windows::Win32::Foundation::LPARAM,mode:isize)->windows::core::HRESULT{
        #[link(name="user32")]unsafe extern "system"{fn SendMessageW(window:*mut std::ffi::c_void,message:u32,wparam:usize,lparam:isize)->isize;fn PostMessageW(window:*mut std::ffi::c_void,message:u32,wparam:usize,lparam:isize)->i32;}
        if message==TDN_CREATED{unsafe{SendMessageW(window.0,TDM_CLICK_RADIO_BUTTON.0 as u32,101,0);SendMessageW(window.0,TDM_CLICK_VERIFICATION.0 as u32,0,0);PostMessageW(window.0,TDM_CLICK_BUTTON.0 as u32,if mode==1{1}else{2},0);}}windows::core::HRESULT(0)
    }
    #[test]fn real_windows_picker_selects_the_requested_profile_and_cancel_returns_none(){let mut catalog=Catalog::default();let id="0123456789abcdef0123456789abcdef";catalog.profiles.push(crate::profiles::Identity{id:id.into(),name:"Synthetic Work".into(),icon:"leaf".into()});assert_eq!(prompt(&catalog,Some(automate),1).unwrap(),Some((id.into(),false)));assert!(prompt(&catalog,Some(automate),2).unwrap().is_none());}
    #[test]fn chooser_is_only_for_unspecified_normal_multi_profile_launches(){let mut c=Catalog::default();assert!(!should_show(&c,&[]));c.profiles.push(crate::profiles::Identity{id:"0123456789abcdef0123456789abcdef".into(),name:"Work".into(),icon:"leaf".into()});assert!(should_show(&c,&[]));for arg in ["--profile=default","--private","--ui-self-test","--benchmark-run"]{assert!(!should_show(&c,&[arg.into()]));}c.show_picker=false;assert!(!should_show(&c,&[]));}
    #[test]fn old_catalogs_enable_picker_without_changing_selection(){let c:Catalog=serde_json::from_str(r#"{"selected":"default","profiles":[{"id":"default","name":"Personal","icon":"orbit"}]}"#).unwrap();assert!(c.show_picker);assert_eq!(c.selected,"default");}
}
