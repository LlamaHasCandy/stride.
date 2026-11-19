//! Per-profile external navigation mailbox. One profile writer remains authoritative.
use std::path::Path;use serde::{Serialize,Deserialize};
#[derive(Serialize,Deserialize)]#[serde(deny_unknown_fields)]struct Request{version:u32,url:String,expires:u64}
fn now()->u64{std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs()}
pub fn safe_url(text:&str)->Option<String>{let url=url::Url::parse(text).ok()?;(matches!(url.scheme(),"http"|"https")&&url.username().is_empty()&&url.password().is_none()&&text.len()<=8192).then(||url.into())}
pub fn enqueue(directory:&Path,url:&str)->Result<(),String>{
    let url=safe_url(url).ok_or("External navigation accepts only HTTP(S) URLs without embedded credentials.")?;
    let parent=directory.join("WindowRequests");crate::profiles::no_link(&parent)?;std::fs::create_dir_all(&parent).map_err(|_|"Could not queue the window request.")?;
    let path=parent.join(format!("{}.json",crate::crypto::id()?));crate::profiles::atomic_write(&path,&serde_json::to_vec(&Request{version:1,url,expires:now()+120}).map_err(|_|"Could not encode a window request.")?)
}
pub fn take(directory:&Path)->Vec<String>{
    let parent=directory.join("WindowRequests");if crate::profiles::no_link(&parent).is_err(){return vec![];}let Ok(entries)=std::fs::read_dir(parent)else{return vec![]};let mut urls=Vec::new();
    for entry in entries.flatten().take(16){let path=entry.path();let Some(id)=path.file_stem().and_then(|s|s.to_str())else{continue};if !crate::profiles::valid_id(id)||id=="default"||path.extension().is_none_or(|s|s!="json")||crate::profiles::no_link(&path).is_err(){continue;}
        if std::fs::metadata(&path).is_ok_and(|m|m.is_file()&&m.len()<=12000){if let Ok(bytes)=std::fs::read(&path){if let Ok(request)=serde_json::from_slice::<Request>(&bytes){if request.version==1&&request.expires>=now()&&request.expires<=now()+120{if let Some(url)=safe_url(&request.url){urls.push(url);}}let _=std::fs::remove_file(path);}}}
    }urls
}
pub fn handoff()->Result<bool,String>{
    let args=std::env::args().collect::<Vec<_>>();if args.iter().any(|a|a=="--private"||a.starts_with("--ui-self-test")||a=="--benchmark-run"){return Ok(false);}
    let root=crate::profiles::root_directory()?;let catalog=crate::profiles::Catalog::load(&root)?;let id=args.iter().find_map(|a|a.strip_prefix("--profile=")).unwrap_or(&catalog.selected);
    if !catalog.profiles.iter().any(|p|p.id==id){return Err("The requested profile does not exist.".into());}
    if !crate::profile_windows::focus(&root,id){return Ok(false);}
    if let Some(url)=args.iter().find_map(|a|a.strip_prefix("--url=")){enqueue(&crate::profiles::data_path(&root,id)?,url)?;}Ok(true)
}
#[cfg(test)]mod tests{use super::*;
    #[test]fn external_navigation_rejects_script_file_and_credentials(){for u in["javascript:alert(1)","file:///C:/test","https://user:synthetic@example.test/"]{assert!(safe_url(u).is_none());}assert!(safe_url("https://example.test/").is_some());}
    #[test]fn queued_requests_are_profile_specific_and_consumed_once(){let root=std::env::current_dir().unwrap().join("build-tools").join(format!("window-requests-{}",crate::crypto::id().unwrap()));let a=root.join("a");let b=root.join("b");enqueue(&a,"https://synthetic.test/").unwrap();assert!(take(&b).is_empty());assert_eq!(take(&a),vec!["https://synthetic.test/"]);assert!(take(&a).is_empty());}
}
