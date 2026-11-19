//! One branded root, verified legacy copies, no merges of incompatible engine stores.
use crate::profiles::{self,Catalog,Identity,Lease};
use serde::{Deserialize,Serialize};
use std::{fs::{self,File,OpenOptions},io::{Read,Write},os::windows::fs::OpenOptionsExt,path::{Path,PathBuf}};
pub const APP_ID:&str="Stride.Browser";
const LEGACY:&[&str]=&["AirFlight","AirFlight Browser","AirFlight-Wry-Test"];
#[derive(Default,Serialize,Deserialize)]#[serde(deny_unknown_fields)]struct Receipt{version:u32,completed:Vec<String>}
#[derive(Serialize,Deserialize)]#[serde(deny_unknown_fields)]struct Mapping{old:String,identity:Identity}
#[derive(Serialize,Deserialize)]#[serde(deny_unknown_fields)]struct Journal{version:u32,source:String,token:String,profiles:Vec<Mapping>}
fn error(message:&str)->String{format!("{message} Existing browser data was preserved.")}
pub fn set_windows_identity()->Result<(),String>{
    #[link(name="shell32")]unsafe extern "system"{fn SetCurrentProcessExplicitAppUserModelID(id:*const u16)->i32;}
    let id=APP_ID.encode_utf16().chain(Some(0)).collect::<Vec<_>>();
    if unsafe{SetCurrentProcessExplicitAppUserModelID(id.as_ptr())}<0{return Err("Windows could not set Stride's application identity.".into());}Ok(())
}
pub fn override_allowed(path:&Path,local:&Path)->bool{
    if !path.is_absolute()||path.components().any(|c|c==std::path::Component::ParentDir){return false;}
    let normalize=|p:&Path|p.to_string_lossy().replace('/',"\\").trim_start_matches("\\\\?\\").trim_end_matches('\\').to_ascii_lowercase();
    let normalized=normalize(path);
    !LEGACY.iter().any(|name|{let old=normalize(&local.join(name));normalized==old||normalized.starts_with(&(old+"\\"))})
}
pub fn prepare(local:&Path)->Result<PathBuf,String>{prepare_with(local,||{
    if profiles::other_stride_running()?{return Err("Close other Stride/AirFlight browser windows before migrating legacy data.".into());}Ok(())
})}
fn load_receipt(root:&Path)->Result<Receipt,String>{
    let path=root.join("identity-migration.json");profiles::no_link(&path)?;
    if !path.exists(){return Ok(Receipt{version:1,..Default::default()});}
    let receipt:Receipt=serde_json::from_slice(&fs::read(path).map_err(|_|error("The migration receipt cannot be read."))?).map_err(|_|error("The migration receipt is damaged."))?;
    if receipt.version!=1{return Err(error("Unsupported migration receipt version."));}Ok(receipt)
}
fn save_receipt(root:&Path,receipt:&Receipt)->Result<(),String>{profiles::atomic_write(&root.join("identity-migration.json"),&serde_json::to_vec_pretty(receipt).map_err(|_|"Could not encode the migration receipt.")?)}
fn recognized(root:&Path)->bool{root.join("profile.json").is_file()||root.join("profiles.json").is_file()||root.join("WebView2").is_dir()}
fn validate_store(root:&Path)->Result<Catalog,String>{
    profiles::no_link(root)?;let catalog=Catalog::load(root)?;
    for identity in &catalog.profiles{let data=profiles::data_path(root,&identity.id)?;profiles::no_link(&data)?;let profile=data.join("profile.json");profiles::no_link(&profile)?;if profile.exists(){let _:crate::profile::Profile=serde_json::from_slice(&fs::read(profile).map_err(|_|error("A legacy profile cannot be read."))?).map_err(|_|error("A legacy profile is damaged; migration stopped."))?;}}
    Ok(catalog)
}
fn prepare_with(local:&Path,quiescent:impl FnOnce()->Result<(),String>)->Result<PathBuf,String>{
    profiles::no_link(local)?;
    let root=local.join("Stride");profiles::no_link(&root)?;
    let receipt=load_receipt(&root)?;
    let wry=LEGACY.iter().filter(|name|{let p=local.join(name);recognized(&p)&&!receipt.completed.contains(&format!("{name}/webview2"))}).copied().collect::<Vec<_>>();
    let cef=local.join("AirFlight Browser").join("CEF");
    let cef_pending=cef.is_dir()&&!receipt.completed.contains(&"AirFlight Browser/CEF".into());
    let pending=root.join(".profile-migration.pending.json").exists();
    if wry.is_empty()&&!cef_pending&&!pending{fs::create_dir_all(&root).map_err(|_|"Stride's application-data directory is not writable.")?;return Ok(root);}
    quiescent()?;
    let _migration_lease=Lease::acquire(&local.join(".Stride-storage-migration.lock"))?;
    // Publish a complete legacy root atomically only when Stride has no existing directory.
    if !root.exists(){if let Some(name)=wry.first(){
        let source=local.join(name);validate_store(&source)?;
        let staging=local.join(".Stride-root-migration");profiles::no_link(&staging)?;
        copy_tree(&source,&staging,false,0)?;
        let mut adopted=Receipt{version:1,..Default::default()};adopted.completed.push(format!("{name}/webview2"));save_receipt(&staging,&adopted)?;
        fs::rename(&staging,&root).map_err(|_|error("Could not publish the verified Stride directory."))?;
    }}
    fs::create_dir_all(&root).map_err(|_|"Stride's application-data directory is not writable.")?;
    let mut receipt=load_receipt(&root)?;
    if pending{resume_profiles(local,&root,&mut receipt)?;}
    for name in wry{let key=format!("{name}/webview2");if receipt.completed.contains(&key){continue;}import_profiles(local,&root,name,&mut receipt)?;}
    if cef_pending{migrate_cef(&cef,&root,&mut receipt)?;}
    Ok(root)
}
fn ignored(name:&str,profile:bool)->bool{
    name==".catalog.lock"||name.starts_with(".profile-")&&name.ends_with(".lock")||name=="identity-migration.json"||name==".profile-migration.pending.json"||name=="MigrationStaging"||profile&&matches!(name,"Profiles"|"profiles.json"|"CEF"|"Private")
}
fn equal_files(a:&Path,b:&Path)->Result<bool,String>{
    profiles::no_link(a)?;profiles::no_link(b)?;
    let mut a=OpenOptions::new().read(true).share_mode(1).open(a).map_err(|_|error("A migration source is busy or unreadable. Close the old browser and retry."))?;
    let mut b=File::open(b).map_err(|_|error("A migration copy cannot be read."))?;
    if a.metadata().map_err(|_|"File metadata unavailable")?.len()!=b.metadata().map_err(|_|"File metadata unavailable")?.len(){return Ok(false);}
    let mut left=[0u8;65536];let mut right=[0u8;65536];loop{let n=a.read(&mut left).map_err(|_|error("Migration source verification failed."))?;if n==0{return Ok(true);}b.read_exact(&mut right[..n]).map_err(|_|error("Migration copy verification failed."))?;if left[..n]!=right[..n]{return Ok(false);}}
}
fn verify_tree(source:&Path,target:&Path,profile:bool,depth:usize)->Result<(),String>{
    if depth>64{return Err(error("Legacy verification exceeds the depth limit."));}
    profiles::no_link(source)?;profiles::no_link(target)?;
    for item in fs::read_dir(source).map_err(|_|error("A legacy directory cannot be verified."))?{
        let item=item.map_err(|_|error("A legacy entry cannot be verified."))?;let name=item.file_name();if depth==0&&ignored(&name.to_string_lossy(),profile){continue;}
        let from=item.path();let to=target.join(name);profiles::no_link(&from)?;profiles::no_link(&to)?;
        if from.is_dir(){verify_tree(&from,&to,false,depth+1)?;}else if !to.is_file()||!equal_files(&from,&to)?{return Err(error("An existing migration destination does not match. It was not overwritten."));}
    }Ok(())
}
// Copies are created exclusively. Existing staged files must match; none are overwritten.
fn copy_tree(source:&Path,target:&Path,profile:bool,depth:usize)->Result<(),String>{
    if depth>64{return Err(error("The legacy directory exceeds the migration depth limit."));}
    profiles::no_link(source)?;profiles::no_link(target)?;
    fs::create_dir_all(target).map_err(|_|error("Could not create Stride migration staging."))?;
    for item in fs::read_dir(source).map_err(|_|error("A legacy directory cannot be read."))?{
        let item=item.map_err(|_|error("A legacy entry cannot be read."))?;let name=item.file_name();
        if depth==0&&ignored(&name.to_string_lossy(),profile){continue;}
        let from=item.path();let to=target.join(name);profiles::no_link(&from)?;profiles::no_link(&to)?;
        let metadata=fs::symlink_metadata(&from).map_err(|_|error("Legacy metadata is unavailable."))?;
        if metadata.is_dir(){copy_tree(&from,&to,false,depth+1)?;}else if metadata.is_file(){
            if !to.exists(){
                let mut input=OpenOptions::new().read(true).share_mode(1).open(&from).map_err(|_|error("Legacy data is in use. Close the old browser and retry."))?;
                let mut output=OpenOptions::new().write(true).create_new(true).open(&to).map_err(|_|error("Could not create a migration copy."))?;
                std::io::copy(&mut input,&mut output).map_err(|_|error("Could not copy legacy data."))?;output.flush().and_then(|_|output.sync_all()).map_err(|_|error("Could not flush migrated data."))?;
            }
            if !equal_files(&from,&to)?{return Err(error("A migration copy differs from its source. Both were retained; migration stopped."));}
        }else{return Err(error("Unsupported legacy filesystem entry."));}
    }Ok(())
}
fn import_profiles(local:&Path,root:&Path,name:&str,receipt:&mut Receipt)->Result<(),String>{
    let source=local.join(name);let catalog=validate_store(&source)?;let current=Catalog::load(root)?;
    if current.profiles.len()+catalog.profiles.len()>32{return Err(error("Legacy profiles exceed Stride's 32-profile limit."));}
    let profiles=catalog.profiles.into_iter().map(|old|Ok(Mapping{old:old.id,identity:Identity{id:crate::crypto::id()?,name:format!("{} (migrated)",old.name.chars().take(36).collect::<String>()),icon:old.icon}})).collect::<Result<Vec<_>,String>>()?;
    let journal=Journal{version:1,source:name.into(),token:crate::crypto::id()?,profiles};
    profiles::atomic_write(&root.join(".profile-migration.pending.json"),&serde_json::to_vec_pretty(&journal).map_err(|_|"Migration journal encoding failed")?)?;
    resume_profiles(local,root,receipt)
}
fn resume_profiles(local:&Path,root:&Path,receipt:&mut Receipt)->Result<(),String>{
    let journal_path=root.join(".profile-migration.pending.json");profiles::no_link(&journal_path)?;
    let journal:Journal=serde_json::from_slice(&fs::read(&journal_path).map_err(|_|error("Migration journal is unavailable."))?).map_err(|_|error("Migration journal is damaged."))?;
    let unique=journal.profiles.iter().map(|m|&m.identity.id).collect::<std::collections::HashSet<_>>().len()==journal.profiles.len();
    if journal.version!=1||!LEGACY.contains(&journal.source.as_str())||!profiles::valid_id(&journal.token)||journal.token=="default"||journal.profiles.is_empty()||journal.profiles.len()>31||!unique||journal.profiles.iter().any(|m|!profiles::valid_id(&m.old)||!profiles::valid_id(&m.identity.id)||m.identity.id=="default"||m.identity.name.trim().is_empty()||m.identity.name.chars().count()>48||!matches!(m.identity.icon.as_str(),"orbit"|"mountain"|"leaf"|"wave"|"bolt"|"star")){
        return Err(error("Invalid migration journal; no profile was replaced."));
    }
    let key=format!("{}/webview2",journal.source);let current=Catalog::load(root)?;
    let existing=journal.profiles.iter().filter(|m|current.profiles.iter().any(|p|p.id==m.identity.id)).count();
    if existing!=0&&existing!=journal.profiles.len(){return Err(error("The migration catalog contains conflicting IDs."));}
    if existing==0{
        let source=local.join(&journal.source);validate_store(&source)?;
        let parent=root.join("Profiles");profiles::no_link(&parent)?;fs::create_dir_all(&parent).map_err(|_|error("Could not prepare migrated profiles."))?;
        let staging=root.join("MigrationStaging");profiles::no_link(&staging)?;
        let stage=staging.join(&journal.token);profiles::no_link(&stage)?;
        for mapping in &journal.profiles{
            let from=profiles::data_path(&source,&mapping.old)?;let to=parent.join(&mapping.identity.id);let temporary=stage.join(&mapping.identity.id);
            if to.exists(){verify_tree(&from,&to,mapping.old=="default",0)?;}else{copy_tree(&from,&temporary,mapping.old=="default",0)?;profiles::checked(root,&to)?;fs::rename(&temporary,&to).map_err(|_|error("Could not publish a migrated profile."))?;}
        }
        Catalog::edit(root,|catalog|{
            for mapping in &journal.profiles{if catalog.profiles.iter().any(|p|p.id==mapping.identity.id){return Err(error("A migrated profile ID is already in use."));}catalog.profiles.push(mapping.identity.clone());}Ok(())
        })?;
    }
    if !receipt.completed.contains(&key){receipt.completed.push(key);save_receipt(root,receipt)?;}
    fs::remove_file(journal_path).map_err(|_|error("Migration completed but its journal could not be cleared."))?;Ok(())
}
fn migrate_cef(source:&Path,root:&Path,receipt:&mut Receipt)->Result<(),String>{
    profiles::no_link(source.parent().ok_or("Invalid CEF source")?)?;profiles::no_link(source)?;
    if root.join("LegacyCef").exists()&&verify_tree(source,&root.join("LegacyCef"),false,0).is_ok(){
        receipt.completed.push("AirFlight Browser/CEF".into());return save_receipt(root,receipt);
    }
    let target=if !root.join("LegacyCef").exists(){root.join("LegacyCef")}else{root.join("RecoveredData").join("cef")};
    if let Some(parent)=target.parent(){profiles::no_link(parent)?;fs::create_dir_all(parent).map_err(|_|error("Could not prepare recovered CEF storage."))?;}
    let staging=root.join("MigrationStaging");profiles::no_link(&staging)?;let stage=staging.join("cef");
    if target.exists(){verify_tree(source,&target,false,0)?;}else{copy_tree(source,&stage,false,0)?;profiles::no_link(&target)?;fs::rename(&stage,&target).map_err(|_|error("Could not publish the recovered CEF store."))?;}
    receipt.completed.push("AirFlight Browser/CEF".into());save_receipt(root,receipt)
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn windows_reports_the_stride_application_identity(){
        #[link(name="shell32")]unsafe extern "system"{fn GetCurrentProcessExplicitAppUserModelID(id:*mut *mut u16)->i32;}
        #[link(name="ole32")]unsafe extern "system"{fn CoTaskMemFree(value:*mut std::ffi::c_void);}
        set_windows_identity().unwrap();let mut pointer=std::ptr::null_mut();
        assert_eq!(unsafe{GetCurrentProcessExplicitAppUserModelID(&mut pointer)},0);
        assert!(!pointer.is_null());let mut length=0;while unsafe{*pointer.add(length)}!=0{length+=1;}
        let actual=String::from_utf16(unsafe{std::slice::from_raw_parts(pointer,length)}).unwrap();
        unsafe{CoTaskMemFree(pointer.cast())};assert_eq!(actual,APP_ID);
    }
    fn fixture()->PathBuf{let root=std::env::current_dir().unwrap().join("build-tools").join(format!("identity-test-{}",crate::crypto::id().unwrap()));fs::create_dir_all(&root).unwrap();root}
    fn profile(path:&Path,title:&str){fs::create_dir_all(path.join("WebView2")).unwrap();let mut p=crate::profile::Profile::default();p.bookmarks.push(crate::profile::Entry{url:"https://synthetic.test/".into(),title:title.into(),time:1});p.save_at(&path.join("profile.json")).unwrap();fs::write(path.join("WebView2").join("synthetic-cookies"),b"opaque synthetic runtime store").unwrap();fs::write(path.join("vault-key.dpapi"),b"synthetic protected key bytes").unwrap();}
    #[test]fn fresh_launch_uses_stride_and_never_creates_retired_roots(){let local=fixture();for _ in 0..2{assert_eq!(prepare_with(&local,||Ok(())).unwrap(),local.join("Stride"));}for name in LEGACY{assert!(!local.join(name).exists());}}
    #[test]fn adopts_legacy_root_as_a_verified_copy_and_leaves_original_intact(){let local=fixture();let old=local.join("AirFlight");profile(&old,"Original");let bytes=fs::read(old.join("profile.json")).unwrap();let new=prepare_with(&local,||Ok(())).unwrap();assert_eq!(fs::read(new.join("profile.json")).unwrap(),bytes);assert_eq!(fs::read(old.join("profile.json")).unwrap(),bytes);assert_eq!(fs::read(new.join("vault-key.dpapi")).unwrap(),b"synthetic protected key bytes");assert!(load_receipt(&new).unwrap().completed.contains(&"AirFlight/webview2".into()));assert!(prepare_with(&local,||Err("should not migrate twice".into())).is_ok());}
    #[test]fn conflicting_roots_keep_the_current_profile_and_import_every_legacy_profile(){let local=fixture();let new=local.join("Stride");profile(&new,"Current");let original=fs::read(new.join("profile.json")).unwrap();let old=local.join("AirFlight");profile(&old,"Legacy");let id="0123456789abcdef0123456789abcdef";let mut catalog=Catalog::default();catalog.profiles.push(Identity{id:id.into(),name:"Other".into(),icon:"leaf".into()});profiles::atomic_write(&old.join("profiles.json"),&serde_json::to_vec(&catalog).unwrap()).unwrap();profile(&old.join("Profiles").join(id),"Other legacy");prepare_with(&local,||Ok(())).unwrap();let result=Catalog::load(&new).unwrap();assert_eq!(result.profiles.len(),3);assert_eq!(fs::read(new.join("profile.json")).unwrap(),original);for identity in result.profiles.iter().filter(|p|p.id!="default"){assert!(new.join("Profiles").join(&identity.id).join("profile.json").is_file());}prepare_with(&local,||Ok(())).unwrap();assert_eq!(Catalog::load(&new).unwrap().profiles.len(),3);}
    #[test]fn locked_source_is_not_published_and_retry_resumes_the_same_profile(){let local=fixture();let new=local.join("Stride");profile(&new,"Current");let old=local.join("AirFlight");profile(&old,"Old");let lock=OpenOptions::new().read(true).share_mode(0).open(old.join("WebView2").join("synthetic-cookies")).unwrap();assert!(prepare_with(&local,||Ok(())).is_err());assert_eq!(Catalog::load(&new).unwrap().profiles.len(),1);assert!(new.join(".profile-migration.pending.json").exists());drop(lock);prepare_with(&local,||Ok(())).unwrap();assert_eq!(Catalog::load(&new).unwrap().profiles.len(),2);assert!(!new.join(".profile-migration.pending.json").exists());}
    #[test]fn cef_remains_separate_and_cache_only_wry_becomes_a_profile(){let local=fixture();let root=local.join("Stride");profile(&root,"Current");let cef=local.join("AirFlight Browser").join("CEF");fs::create_dir_all(&cef).unwrap();fs::write(cef.join("Cookies"),b"synthetic CEF data").unwrap();let cache=local.join("AirFlight-Wry-Test").join("WebView2");fs::create_dir_all(&cache).unwrap();fs::write(cache.join("Cookies"),b"synthetic older WebView2 data").unwrap();prepare_with(&local,||Ok(())).unwrap();assert_eq!(fs::read(root.join("LegacyCef").join("Cookies")).unwrap(),b"synthetic CEF data");assert_eq!(fs::read(cef.join("Cookies")).unwrap(),b"synthetic CEF data");assert_eq!(fs::read(root.join("WebView2").join("synthetic-cookies")).unwrap(),b"opaque synthetic runtime store");assert_eq!(Catalog::load(&root).unwrap().profiles.len(),2);}
    #[test]fn active_browser_or_damaged_catalog_stops_migration_without_replacing_data(){let local=fixture();let old=local.join("AirFlight");profile(&old,"Old");assert!(prepare_with(&local,||Err("browser is open".into())).is_err());assert!(!local.join("Stride").exists());fs::write(old.join("profiles.json"),b"damaged synthetic catalog").unwrap();assert!(prepare_with(&local,||Ok(())).is_err());assert!(!local.join("Stride").exists());assert_eq!(fs::read(old.join("profiles.json")).unwrap(),b"damaged synthetic catalog");}
    #[test]fn retired_and_ambiguous_overrides_are_rejected(){let local=Path::new("C:\\Synthetic\\Local");assert!(!override_allowed(&local.join("AirFlight"),local));assert!(!override_allowed(&local.join("AirFlight Browser/CEF"),local));assert!(!override_allowed(&local.join("Stride/../AirFlight"),local));assert!(override_allowed(&local.join("Stride"),local));assert!(override_allowed(Path::new("C:\\Synthetic\\Documents\\isolated"),local));}
    #[test]fn unfinished_import_commit_is_recovered_without_duplicate_profiles(){let local=fixture();let root=local.join("Stride");profile(&root,"Current");let old=local.join("AirFlight");profile(&old,"Old");let identity=Identity{id:crate::crypto::id().unwrap(),name:"Recovered".into(),icon:"orbit".into()};let journal=Journal{version:1,source:"AirFlight".into(),token:crate::crypto::id().unwrap(),profiles:vec![Mapping{old:"default".into(),identity:identity.clone()}]};let target=root.join("Profiles").join(&identity.id);copy_tree(&old,&target,true,0).unwrap();profiles::atomic_write(&root.join(".profile-migration.pending.json"),&serde_json::to_vec(&journal).unwrap()).unwrap();prepare_with(&local,||Ok(())).unwrap();assert_eq!(Catalog::load(&root).unwrap().profiles.iter().filter(|p|p.id==identity.id).count(),1);}
}
