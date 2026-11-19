//! Review a fixed profile-owned copy, not a live folder that can change after consent.
use std::{path::{Path,PathBuf},collections::BTreeMap};
use serde::{Serialize,Deserialize};use serde_json::{Value,json};
#[derive(Clone,Default,Serialize,Deserialize)]#[serde(default)]pub struct Metadata{pub token:String,pub name:String,pub version:String,pub permissions:Vec<String>,pub optional:Vec<String>,pub options:Option<String>,pub icon:Option<String>,pub author:String,pub description:String,pub manifest_version:u64,pub popup:Option<String>,pub service_worker:bool,pub content_scripts:usize,pub update_url:bool}
#[derive(Clone)]pub struct Candidate{pub folder:PathBuf,pub metadata:Metadata}
impl Candidate{pub fn public(&self)->Value{json!(self.metadata)}}
fn clean_relative(text:&str)->bool{let path=Path::new(text);!text.is_empty()&&!text.contains([':', '\\'])&&!path.is_absolute()&&path.components().all(|p|matches!(p,std::path::Component::Normal(_)))}
fn safe_path(path:&Path)->Result<(),String>{for part in path.ancestors(){crate::profiles::no_link(part)?;}Ok(())}
fn copy(source:&Path,target:&Path,count:&mut usize,bytes:&mut u64,depth:usize)->Result<(),String>{
    if depth>20{return Err("Extension folders exceed the depth limit.".into());}safe_path(source)?;safe_path(target)?;
    std::fs::create_dir_all(target).map_err(|_|"Could not create extension review storage.")?;
    for entry in std::fs::read_dir(source).map_err(|_|"The extension folder is unreadable.")?{
        let entry=entry.map_err(|_|"An extension entry cannot be read.")?;let from=entry.path();safe_path(&from)?;let to=target.join(entry.file_name());
        let meta=std::fs::symlink_metadata(&from).map_err(|_|"Extension metadata is unavailable.")?;
        if meta.is_dir(){copy(&from,&to,count,bytes,depth+1)?}else if meta.is_file(){*count+=1;*bytes+=meta.len();if *count>5000||*bytes>64*1024*1024{return Err("Choose an unpacked extension smaller than 64 MB and 5,000 files.".into());}
            use std::{io::Write,os::windows::fs::OpenOptionsExt};let mut input=std::fs::OpenOptions::new().read(true).share_mode(1).open(&from).map_err(|_|"The extension is changing or unreadable. Close its editor and retry.")?;
            let mut output=std::fs::OpenOptions::new().write(true).create_new(true).open(to).map_err(|_|"Could not copy extension files safely.")?;std::io::copy(&mut input,&mut output).map_err(|_|"Could not copy the extension.")?;output.flush().map_err(|_|"Could not finish the extension copy.")?;
        }else{return Err("Unsupported extension filesystem entry.".into());}
    }Ok(())
}
fn parse(folder:&Path,token:String)->Result<Metadata,String>{
    let path=folder.join("manifest.json");safe_path(&path)?;
    if std::fs::metadata(&path).map_err(|_|"Choose a folder containing manifest.json.")?.len()>1024*1024{return Err("The extension manifest exceeds 1 MB.".into());}
    let data:Value=serde_json::from_slice(&std::fs::read(path).map_err(|_|"The manifest cannot be read.")?).map_err(|_|"The extension manifest is invalid JSON.")?;
    if !matches!(data["manifest_version"].as_u64(),Some(2|3)){return Err("Only Chromium manifest versions 2 and 3 can be reviewed. Runtime compatibility is checked on installation.".into());}
    let name=data["name"].as_str().filter(|s|!s.trim().is_empty()).ok_or("The extension has no name.")?.chars().take(120).collect();
    let version=data["version"].as_str().ok_or("The extension has no version.")?.chars().take(60).collect();
    let strings=|key:&str|->Result<Vec<String>,String>{if data[key].is_null(){return Ok(vec![]);}let array=data[key].as_array().ok_or("Unsupported manifest permission declaration.")?;if array.len()>200||array.iter().any(|v|v.as_str().is_none_or(|s|s.len()>4096)){return Err("The extension permissions cannot be completely reviewed within the safety limits.".into());}Ok(array.iter().map(|v|v.as_str().unwrap().to_owned()).collect())};
    let mut permissions=strings("permissions")?;permissions.extend(strings("host_permissions")?);
    if let Some(scripts)=data["content_scripts"].as_array(){if scripts.len()>100{return Err("Too many content scripts to review.".into());}for script in scripts{if let Some(matches)=script["matches"].as_array(){if matches.len()>200||matches.iter().any(|v|v.as_str().is_none_or(|s|s.len()>4096)){return Err("Unsupported content-script match declarations.".into());}permissions.extend(matches.iter().map(|v|v.as_str().unwrap().to_owned()));}}}
    permissions.sort();permissions.dedup();if permissions.len()>300{return Err("The extension requests too many distinct permissions to review safely.".into());}
    let mut optional=strings("optional_permissions")?;optional.extend(strings("optional_host_permissions")?);optional.sort();optional.dedup();
    let options=data["options_ui"]["page"].as_str().or(data["options_page"].as_str()).filter(|s|clean_relative(s)).map(str::to_owned);
    use base64::Engine;let icon=data["icons"].as_object().and_then(|icons|{
        let mut rows=icons.iter().filter_map(|(size,path)|Some((size.parse::<u32>().ok()?,path.as_str()?))).collect::<Vec<_>>();rows.sort_by_key(|(size,_)|*size);
        rows.into_iter().rev().find_map(|(_,path)|{if !clean_relative(path){return None;}let file=folder.join(path);safe_path(&file).ok()?;if std::fs::metadata(&file).ok()?.len()>256*1024{return None;}let bytes=std::fs::read(file).ok()?;let mime=if bytes.starts_with(b"\x89PNG\r\n\x1a\n"){"image/png"}else if bytes.starts_with(b"\xff\xd8\xff"){"image/jpeg"}else{return None};Some(format!("data:{mime};base64,{}",base64::engine::general_purpose::STANDARD.encode(bytes)))})});
    for permission in permissions.iter().chain(&optional){if matches!(permission.as_str(),"nativeMessaging"|"debugger"){return Err("This extension requests native messaging or debugger access. Stride does not support those permissions because they cross its reviewed extension boundary.".into());}}
    let popup=data["action"]["default_popup"].as_str().or(data["browser_action"]["default_popup"].as_str()).filter(|path|clean_relative(path)).map(str::to_owned);
    let author=data["author"].as_str().unwrap_or_default().chars().take(120).collect();let description=data["description"].as_str().unwrap_or_default().chars().take(500).collect();
    Ok(Metadata{token,name,version,permissions,optional,options,icon,author,description,manifest_version:data["manifest_version"].as_u64().unwrap_or(0),popup,service_worker:data["background"]["service_worker"].is_string(),content_scripts:data["content_scripts"].as_array().map_or(0,Vec::len),update_url:data["update_url"].is_string()})
}
pub fn prepare(root:&Path,source:&str)->Result<Candidate,String>{
    let source=Path::new(source);if !source.is_absolute(){return Err("Use an absolute extension folder path.".into());}safe_path(source)?;
    let parent=root.join("Extensions").join("Packages");safe_path(&parent)?;std::fs::create_dir_all(&parent).map_err(|_|"Could not prepare profile extension storage.")?;
    let token=crate::crypto::id()?;let folder=parent.canonicalize().map_err(|_|"Extension storage cannot be resolved.")?.join(&token);if folder.starts_with(source.canonicalize().map_err(|_|"The source folder cannot be resolved.")?){return Err("Choose an extension folder outside Stride extension storage.".into());}copy(source,&folder,&mut 0,&mut 0,0)?;let metadata=parse(&folder,token)?;Ok(Candidate{folder,metadata})
}
fn index(root:&Path)->Result<BTreeMap<String,Metadata>,String>{let path=root.join("Extensions").join("index.json");safe_path(&path)?;if !path.exists(){return Ok(BTreeMap::new());}serde_json::from_slice(&std::fs::read(path).map_err(|_|"Extension metadata is unreadable.")?).map_err(|_|"Extension metadata is damaged; it was not overwritten.".into())}
pub fn record(root:&Path,id:&str,metadata:Metadata)->Result<(),String>{let mut rows=index(root)?;rows.insert(id.into(),metadata);crate::profiles::atomic_write(&root.join("Extensions").join("index.json"),&serde_json::to_vec_pretty(&rows).map_err(|_|"Could not encode extension metadata.")?)}
pub fn decorate(root:&Path,rows:&mut Value){if let (Ok(metadata),Some(rows))=(index(root),rows.as_array_mut()){for row in rows{let managed=row["id"].as_str().is_some_and(|id|metadata.contains_key(id));row["managed"]=json!(managed);if let Some(info)=row["id"].as_str().and_then(|id|metadata.get(id)){row["details"]=json!(info);}}}}
pub fn options_url(root:&Path,id:&str)->Result<String,String>{
    if id.len()!=32||!id.bytes().all(|b|(b'a'..=b'p').contains(&b)){return Err("Invalid extension ID.".into());}
    let rows=index(root)?;let info=rows.get(id).ok_or("Options are available for extensions installed through Stride's review flow.")?;let path=info.options.as_ref().filter(|p|clean_relative(p)).ok_or("This extension does not declare an options page.")?;
    let mut url=url::Url::parse(&format!("chrome-extension://{id}/")).map_err(|_|"Invalid extension URL")?;url.set_path(path);Ok(url.into())
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn review_copies_fixed_manifest_and_never_install_live_source(){let root=std::env::current_dir().unwrap().join("build-tools").join(format!("extension-review-{}",crate::crypto::id().unwrap()));let source=root.join("source");std::fs::create_dir_all(&source).unwrap();std::fs::write(source.join("manifest.json"),br#"{"manifest_version":3,"name":"Synthetic","version":"1.0","permissions":["storage"],"host_permissions":["https://example.test/*"],"options_page":"options.html"}"#).unwrap();let candidate=prepare(&root.join("profile"),source.to_str().unwrap()).unwrap();assert_eq!(candidate.metadata.permissions,vec!["https://example.test/*","storage"]);std::fs::write(source.join("manifest.json"),b"changed").unwrap();assert_eq!(parse(&candidate.folder,candidate.metadata.token.clone()).unwrap().name,"Synthetic");let id="abcdefghijklmnopabcdefghijklmnop";record(&root.join("profile"),id,candidate.metadata).unwrap();assert_eq!(options_url(&root.join("profile"),id).unwrap(),format!("chrome-extension://{id}/options.html"));}
    #[test]fn runtime_entries_are_distinguished_from_reviewed_packages(){let root=std::env::current_dir().unwrap().join("build-tools").join(format!("extension-metadata-{}",crate::crypto::id().unwrap()));std::fs::create_dir_all(root.join("Extensions")).unwrap();let id="abcdefghijklmnopabcdefghijklmnop";record(&root,id,Metadata{name:"Synthetic reviewed".into(),..Default::default()}).unwrap();let mut rows=json!([{"id":id},{"id":"runtime-synthetic"}]);decorate(&root,&mut rows);assert_eq!(rows[0]["managed"],true);assert_eq!(rows[1]["managed"],false);assert!(rows[1].get("details").is_none());}
    #[test]fn options_paths_cannot_escape_package(){for path in ["../secret","C:/secret","https://evil.test/","/secret","a\\secret"]{assert!(!clean_relative(path));}assert!(clean_relative("ui/options.html"));}
    #[test]fn metadata_exposes_declared_compatibility_without_granting_native_or_debugger_access(){let root=std::env::current_dir().unwrap().join("build-tools").join(format!("extension-policy-{}",crate::crypto::id().unwrap()));std::fs::create_dir_all(&root).unwrap();let path=root.join("manifest.json");std::fs::write(&path,br#"{"manifest_version":3,"name":"Synthetic compatibility","version":"1.0","author":"Synthetic author","action":{"default_popup":"popup.html"},"background":{"service_worker":"worker.js"},"content_scripts":[{"matches":["https://synthetic.test/*"],"js":["content.js"]}]}"#).unwrap();let info=parse(&root,"synthetic".into()).unwrap();assert_eq!(info.author,"Synthetic author");assert_eq!(info.manifest_version,3);assert_eq!(info.popup.as_deref(),Some("popup.html"));assert!(info.service_worker);assert_eq!(info.content_scripts,1);for permission in["nativeMessaging","debugger"]{std::fs::write(&path,serde_json::json!({"manifest_version":3,"name":"Synthetic","version":"1.0","optional_permissions":[permission]}).to_string()).unwrap();assert!(parse(&root,"synthetic".into()).is_err());}}
}
