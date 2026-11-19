//! Read-only import of Browser bookmarks and history. Password migration is deliberately separate.
use crate::{database::Db, profile::Entry};
use serde_json::Value;
use std::path::{Path, PathBuf};
use serde::{Deserialize,Serialize};
use std::sync::{Arc,atomic::{AtomicBool,Ordering}};
#[derive(Clone,Serialize)]pub struct Source{pub id:String,pub name:String,pub browser:String,pub bookmarks:bool,pub history:bool,pub preferences:bool}
#[derive(Deserialize)]#[serde(deny_unknown_fields)]pub struct Request{pub profile:String,pub bookmarks:bool,pub history:bool,#[serde(default)]pub preferences:bool}
#[derive(Default)]pub struct ImportedPreferences{pub search_engine:Option<String>,pub do_not_track:Option<bool>}
pub struct Bookmark{pub entry:Entry,pub folders:Vec<String>}
fn read_preferences(source:&Path)->Result<ImportedPreferences,String>{
    let path=source.join("Preferences");crate::profiles::no_link(&path)?;
    if std::fs::metadata(&path).map_err(|_|"Chrome preferences are unavailable.")?.len()>16*1024*1024{return Err("Chrome preferences exceed the 16 MB import limit.".into());}
    let data:Value=serde_json::from_slice(&std::fs::read(path).map_err(|_|"Chrome preferences cannot be read.")?).map_err(|_|"Chrome preferences are damaged or unsupported.")?;
    let template=data.pointer("/default_search_provider_data/template_url_data/url").or(data.pointer("/default_search_provider/search_url")).and_then(Value::as_str);
    let search_engine=template.and_then(|text|url::Url::parse(text).ok()).filter(|u|u.scheme()=="https"&&u.username().is_empty()&&u.password().is_none()).and_then(|u|match u.host_str()?{"google.com"|"www.google.com"=>Some("google"),"bing.com"|"www.bing.com"=>Some("bing"),"duckduckgo.com"|"www.duckduckgo.com"=>Some("duckduckgo"),_=>None}).map(str::to_owned);
    let do_not_track=data.get("enable_do_not_track").and_then(Value::as_bool);
    if search_engine.is_none()&&do_not_track.is_none(){return Err("No supported search provider or Do Not Track preference was found. Existing Stride preferences were kept.".into());}
    Ok(ImportedPreferences{search_engine,do_not_track})
}
#[derive(Default)]pub struct Batch{pub bookmarks:Vec<Bookmark>,pub history:Vec<Entry>,pub errors:Vec<String>,pub preferences:Option<ImportedPreferences>}
pub fn sources()->Vec<Source>{
    located_sources().into_iter().map(|source|source.info).collect()
}
enum Kind{Chromium,Firefox}
struct Located{info:Source,path:PathBuf,kind:Kind}
fn safe_source(path:&Path)->Result<(),String>{for part in path.ancestors(){crate::profiles::no_link(part)?;}Ok(())}
fn located_sources()->Vec<Located>{
    let Some(local)=std::env::var_os("LOCALAPPDATA").map(PathBuf::from)else{return vec![]};let roaming=std::env::var_os("APPDATA").map(PathBuf::from);located_at(&local,roaming.as_deref())
}
fn located_at(local:&Path,roaming:Option<&Path>)->Vec<Located>{
    #[derive(Deserialize,Default)]struct State{#[serde(default)]profile:Info}
    #[derive(Deserialize,Default)]struct Info{#[serde(default)]info_cache:std::collections::HashMap<String,Name>}
    #[derive(Deserialize)]struct Name{#[serde(default)]name:String}
    let mut out=Vec::new();
    let mut roots=vec![("chrome","Google Chrome",local.join("Google/Chrome/User Data")),("edge","Microsoft Edge",local.join("Microsoft/Edge/User Data")),("brave","Brave",local.join("BraveSoftware/Brave-Browser/User Data")),("vivaldi","Vivaldi",local.join("Vivaldi/User Data"))];
    if let Some(base)=&roaming{roots.push(("opera","Opera",base.join("Opera Software/Opera Stable")));roots.push(("opera-gx","Opera GX",base.join("Opera Software/Opera GX Stable")));}
    for(code,browser,root)in roots{
    if safe_source(&root).is_err(){continue;}let mut profiles=std::fs::read_dir(&root).ok().into_iter().flatten().flatten().map(|entry|entry.path()).filter(|path|path.file_name().and_then(|n|n.to_str()).is_some_and(valid_profile)&&safe_source(path).is_ok()).collect::<Vec<_>>();if root.join("Bookmarks").is_file()||root.join("History").is_file(){profiles.push(root.clone());}profiles.sort();
    let names=(||{
        let path=root.join("Local State");crate::profiles::no_link(&path).ok()?;
        if std::fs::metadata(&path).ok()?.len()>2*1024*1024{return None;}
        serde_json::from_slice::<State>(&std::fs::read(path).ok()?).ok()
    })().unwrap_or_default().profile.info_cache;
    for path in profiles{let id=if path==root{"root".into()}else{path.file_name().unwrap_or_default().to_string_lossy().into_owned()};let profile_name=names.get(&id).map(|n|n.name.trim().chars().take(80).collect::<String>()).filter(|n|!n.is_empty()).unwrap_or_else(||if id=="root"{"Default".into()}else{id.clone()});let info=Source{id:format!("{code}/{id}"),name:format!("{browser} · {profile_name}"),browser:browser.into(),bookmarks:path.join("Bookmarks").is_file(),history:path.join("History").is_file(),preferences:path.join("Preferences").is_file()};if info.bookmarks||info.history||info.preferences{out.push(Located{info,path,kind:Kind::Chromium});}}
    }
    if let Some(base)=roaming{let root=base.join("Mozilla/Firefox");if safe_source(&root).is_ok(){for(name,path)in firefox_profiles(&root){if safe_source(&path).is_err()||!path.join("places.sqlite").is_file(){continue;}use std::hash::{Hash,Hasher};let mut hash=std::collections::hash_map::DefaultHasher::new();path.to_string_lossy().hash(&mut hash);out.push(Located{info:Source{id:format!("firefox/{:016x}",hash.finish()),name:format!("Firefox · {name}"),browser:"Mozilla Firefox".into(),bookmarks:true,history:true,preferences:false},path,kind:Kind::Firefox});}}}
    out
}
fn firefox_profiles(root:&Path)->Vec<(String,PathBuf)>{
    let ini=root.join("profiles.ini");if safe_source(&ini).is_err()||std::fs::metadata(&ini).ok().is_none_or(|m|m.len()>128*1024){return vec![];}let Ok(text)=std::fs::read_to_string(ini)else{return vec![]};
    let mut sections=Vec::new();let mut current=std::collections::HashMap::new();for line in text.lines(){let line=line.trim();if line.starts_with('['){if !current.is_empty(){sections.push(std::mem::take(&mut current));}}else if let Some((key,value))=line.split_once('='){current.insert(key.trim().to_owned(),value.trim().to_owned());}}sections.push(current);
    sections.into_iter().filter_map(|section|{let path=section.get("Path")?;let path=PathBuf::from(path);let full=if section.get("IsRelative").is_none_or(|v|v=="1"){if path.is_absolute()||path.components().any(|p|!matches!(p,std::path::Component::Normal(_))){return None;}root.join(path)}else{if !path.is_absolute(){return None;}path};Some((section.get("Name").unwrap_or(&"Firefox profile".into()).chars().take(80).collect(),full))}).collect()
}
fn valid_profile(id:&str)->bool{id=="Default"||id.strip_prefix("Profile ").is_some_and(|suffix|!suffix.is_empty()&&suffix.len()<10&&suffix.bytes().all(|b|b.is_ascii_digit()))}
pub fn run(request:Request,scratch:&Path,cancel:&Arc<AtomicBool>,progress:impl Fn(&str))->Result<Batch,String>{
    if !request.bookmarks&&!request.history&&!request.preferences{return Err("Choose a browser profile and at least one data type.".into());}
    let id=if valid_profile(&request.profile){format!("chrome/{}",request.profile)}else{request.profile.clone()};let source=located_sources().into_iter().find(|s|s.info.id==id).ok_or("The selected browser profile is unavailable. Refresh the list and retry.")?;safe_source(&source.path)?;
    match source.kind{Kind::Chromium=>run_from(request,&source.path,scratch,cancel,progress).map(|mut batch|{if source.info.browser!="Google Chrome"{for bookmark in &mut batch.bookmarks{if let Some(root)=bookmark.folders.first_mut(){*root=format!("From {}",source.info.browser);}}}batch}),Kind::Firefox=>firefox_from(request,&source.path,scratch,cancel,progress)}
}
fn firefox_from(request:Request,source:&Path,scratch:&Path,cancel:&Arc<AtomicBool>,progress:impl Fn(&str))->Result<Batch,String>{
    if cancel.load(Ordering::Acquire){return Err("Import cancelled. No data was added.".into());}safe_source(source)?;safe_source(&source.join("places.sqlite"))?;progress("Creating a consistent Firefox snapshot…");std::fs::create_dir_all(scratch).map_err(|_|"Import snapshot storage is unavailable.")?;let path=scratch.join(format!("firefox-{}.sqlite3",crate::crypto::id()?));struct Snapshot(PathBuf);impl Drop for Snapshot{fn drop(&mut self){let _=std::fs::remove_file(&self.0);}}let _snapshot=Snapshot(path.clone());let original=Db::open(&source.join("places.sqlite"),true).map_err(|_|"Firefox data cannot be read. Close Firefox and retry.")?;original.backup(&path).map_err(|_|"Firefox data is busy. Close Firefox and retry.")?;drop(original);let db=Db::open(&path,true)?;let mut batch=Batch::default();
    if request.preferences{batch.errors.push("Firefox preferences are not imported; Stride preferences were kept.".into());}
    if request.bookmarks{progress("Reading Firefox bookmarks and folders…");let result=(||->Result<Vec<Bookmark>,String>{let mut folders=std::collections::HashMap::new();let mut query=db.prepare("SELECT id,parent,COALESCE(title,''),COALESCE(guid,'') FROM moz_bookmarks WHERE type=2 LIMIT 10000")?;while query.step()?{let mut title=query.text(2)?;if title.is_empty(){title=match query.text(3)?.as_str(){"toolbar_____"=>"Bookmarks toolbar","menu________"=>"Bookmarks menu","unfiled_____"=>"Other bookmarks",_=>""}.into();}folders.insert(query.integer(0),(query.integer(1),title));}let mut query=db.prepare("SELECT b.parent,COALESCE(b.title,p.title,''),p.url FROM moz_bookmarks b JOIN moz_places p ON p.id=b.fk WHERE b.type=1 LIMIT 5000")?;let mut rows=Vec::new();while query.step()?{if let Some(url)=safe_url(&query.text(2)?){let mut parent=query.integer(0);let mut path=Vec::new();let mut seen=std::collections::HashSet::new();while parent>0&&path.len()<32&&seen.insert(parent){let Some((next,title))=folders.get(&parent)else{break};if !title.is_empty(){path.push(title.chars().take(60).collect());}parent=*next;}path.reverse();path.insert(0,"From Firefox".into());rows.push(Bookmark{entry:Entry{url,title:query.text(1)?.chars().take(200).collect(),time:0},folders:path});}}Ok(rows)})();match result{Ok(rows)=>batch.bookmarks=rows,Err(_)=>batch.errors.push("Firefox bookmark schema is unsupported or damaged.".into())}}
    if request.history{progress("Reading Firefox history…");let result=(||->Result<Vec<Entry>,String>{let mut query=db.prepare("SELECT url,COALESCE(title,''),last_visit_date FROM moz_places WHERE last_visit_date>0 ORDER BY last_visit_date DESC LIMIT 5000")?;let mut rows=Vec::new();while query.step()?{if let Some(url)=safe_url(&query.text(0)?){rows.push(Entry{url,title:query.text(1)?.chars().take(200).collect(),time:(query.integer(2).max(0)/1_000_000)as u64});}}Ok(rows)})();match result{Ok(rows)=>batch.history=rows,Err(_)=>batch.errors.push("Firefox history schema is unsupported or damaged.".into())}}
    if cancel.load(Ordering::Acquire){return Err("Import cancelled. No data was added.".into());}Ok(batch)
}
fn run_from(request:Request,source:&Path,scratch:&Path,cancel:&Arc<AtomicBool>,progress:impl Fn(&str))->Result<Batch,String>{
    if cancel.load(Ordering::Acquire){return Err("Import cancelled. No data was added.".into());}
    crate::profiles::no_link(&source)?;
    let mut batch=Batch::default();
    if request.preferences{progress("Reading supported search and privacy preferences…");match read_preferences(source){Ok(value)=>batch.preferences=Some(value),Err(error)=>batch.errors.push(error)}}
    if request.bookmarks{progress("Reading bookmarks and folders…");match bookmark_tree(source){Ok(rows)=>batch.bookmarks=rows,Err(e)=>batch.errors.push(e)}}
    if cancel.load(Ordering::Acquire){return Err("Import cancelled. No data was added.".into());}
    if request.history{
        progress("Creating a consistent history snapshot…");
        let result=(||{
            crate::profiles::no_link(&source.join("History"))?;
            std::fs::create_dir_all(scratch).map_err(|_|"Could not prepare the import snapshot.")?;
            let path=scratch.join(format!("history-{}.sqlite3",crate::crypto::id()?));
            struct Snapshot(PathBuf);impl Drop for Snapshot{fn drop(&mut self){let _=std::fs::remove_file(&self.0);}}
            let _cleanup=Snapshot(path.clone());
            let original=Db::open(&source.join("History"),true).map_err(|_|"Browser history is unavailable. Close the source browser and retry.")?;
            original.backup(&path).map_err(|_|"Browser history was busy. Close the source browser and retry; bookmarks can still import.")?;drop(original);
            history_file(&path).map_err(|_|"The Browser history snapshot has an unsupported or damaged schema.".into())
        })();match result{Ok(rows)=>batch.history=rows,Err(e)=>batch.errors.push(e)}
    }
    if cancel.load(Ordering::Acquire){return Err("Import cancelled. No data was added.".into());}
    Ok(batch)
}
pub fn bookmark_tree(path:&Path)->Result<Vec<Bookmark>,String>{
    let file=path.join("Bookmarks");crate::profiles::no_link(&file)?;
    if std::fs::metadata(&file).map_err(|_|"Browser bookmarks are unavailable.")?.len()>32*1024*1024{return Err("Browser bookmarks exceed the 32 MB import limit.".into());}
    let bytes=std::fs::read(file).map_err(|_|"Browser bookmarks could not be read.")?;
    let root:Value=serde_json::from_slice(&bytes).map_err(|_|"Browser bookmarks are damaged or unsupported.")?;
    fn walk(node:&Value,path:&[String],out:&mut Vec<Bookmark>,depth:usize){
        if depth>32||out.len()>=5000{return;}
        if let Some(children)=node.get("children").and_then(Value::as_array){for row in children{
            if out.len()>=5000{break;}
            let title=row.get("name").and_then(Value::as_str).unwrap_or("Untitled").chars().take(60).collect::<String>();
            match row.get("type").and_then(Value::as_str){Some("folder")=>{let mut nested=path.to_vec();nested.push(title);walk(row,&nested,out,depth+1)},Some("url")=>{if let Some(url)=row.get("url").and_then(Value::as_str).and_then(safe_url){out.push(Bookmark{entry:Entry{url,title,time:0},folders:path.to_vec()});}},_=>{}}
        }}
    }
    let mut out=Vec::new();for (key,name) in [("bookmark_bar","Bookmarks bar"),("other","Other bookmarks"),("synced","Mobile bookmarks")]{if let Some(root)=root.get("roots").and_then(|r|r.get(key)){walk(root,&["From Chrome".into(),name.into()],&mut out,0);}}
    Ok(out)
}
#[derive(Serialize)]pub struct Report{pub bookmarks:usize,pub history:usize,pub duplicates:usize,pub limited:usize,pub errors:Vec<String>,pub preferences:usize}
pub fn merge(profile:&mut crate::profile::Profile,batch:Batch)->Report{
    use std::collections::HashSet;
    let mut report=Report{bookmarks:0,history:0,duplicates:0,limited:0,errors:batch.errors,preferences:0};
    if let Some(settings)=batch.preferences{if let Some(engine)=settings.search_engine{profile.preferences.search_engine=engine;report.preferences+=1;}if let Some(dnt)=settings.do_not_track{profile.privacy.do_not_track=dnt;report.preferences+=1;}}
    let mut urls=profile.bookmarks.iter().map(|b|b.url.clone()).collect::<HashSet<_>>();let mut next=profile.folders.iter().map(|f|f.id).max().unwrap_or(0)+1;
    for bookmark in batch.bookmarks{
        if urls.contains(&bookmark.entry.url){report.duplicates+=1;continue;}
        if profile.bookmarks.len()>=10000{report.limited+=1;continue;}
        let mut parent=None;for name in bookmark.folders{let found=profile.folders.iter().find(|f|f.parent==parent&&f.name==name).map(|f|f.id);let folder=if let Some(id)=found{id}else{let id=next;next+=1;profile.folders.push(crate::profile::Folder{id,name,parent});id};parent=Some(folder);}
        if let Some(folder)=parent{profile.bookmark_folders.push(crate::profile::BookmarkFolder{url:bookmark.entry.url.clone(),folder});}
        urls.insert(bookmark.entry.url.clone());profile.bookmarks.push(bookmark.entry);report.bookmarks+=1;
    }
    let mut urls=profile.history.iter().map(|h|h.url.clone()).collect::<HashSet<_>>();
    for entry in batch.history{if urls.contains(&entry.url){report.duplicates+=1;continue;}if profile.history.len()>=5000{report.limited+=1;continue;}urls.insert(entry.url.clone());profile.history.push(entry);report.history+=1;}
    profile.history.sort_by_key(|e|std::cmp::Reverse(e.time));report
}

#[allow(dead_code)]
pub fn chrome_profiles() -> Vec<PathBuf> {
    let Some(local) = std::env::var_os("LOCALAPPDATA") else { return Vec::new() };
    let root = PathBuf::from(local).join("Google/Chrome/User Data");
    let Ok(entries) = std::fs::read_dir(&root) else { return Vec::new() };
    let mut profiles = entries.flatten().filter_map(|e| {
        let path = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        let meta = std::fs::symlink_metadata(&path).ok()?;
        if !meta.is_dir() || meta.file_type().is_symlink() || !matches!(name.as_str(), "Default" | "Guest Profile" | "System Profile") && !name.starts_with("Profile ") { return None; }
        (path.join("Bookmarks").is_file() || path.join("History").is_file() || path.join("Preferences").is_file()).then_some(path)
    }).collect::<Vec<_>>();
    profiles.sort(); profiles
}

#[cfg(test)]
pub fn bookmarks(path: &Path) -> Result<Vec<Entry>, String> {
    let raw = std::fs::read(path.join("Bookmarks")).map_err(|_| "Browser bookmarks could not be read. Close the source browser and retry if its profile is locked.")?;
    if raw.len() > 32 * 1024 * 1024 { return Err("Browser bookmarks file exceeds the import size limit.".into()); }
    let root: Value = serde_json::from_slice(&raw).map_err(|_| "Browser bookmarks file is damaged or unsupported.")?;
    let mut found = Vec::new();
    fn walk(node: &Value, out: &mut Vec<Entry>) {
        let Some(rows) = node.get("children").and_then(Value::as_array) else { return };
        for row in rows {
            match row.get("type").and_then(Value::as_str) {
                Some("url") => {
                    let Some(url) = row.get("url").and_then(Value::as_str).and_then(safe_url) else { continue };
                    let title = row.get("name").and_then(Value::as_str).unwrap_or("").chars().take(200).collect();
                    out.push(Entry { url, title, time: 0 });
                }
                Some("folder") => walk(row, out),
                _ => {}
            }
        }
    }
    if let Some(roots) = root.get("roots") {
        for key in ["bookmark_bar", "other", "synced"] { if let Some(value) = roots.get(key) { walk(value, &mut found); } }
    }
    found.sort_by(|a,b| a.url.cmp(&b.url)); found.dedup_by(|a,b| a.url == b.url);
    Ok(found)
}

#[cfg(test)]
pub fn history(path: &Path) -> Result<Vec<Entry>, String> {
    history_file(&path.join("History"))
}
fn history_file(path:&Path)->Result<Vec<Entry>,String>{
    let db = Db::open(path, true).map_err(|_| "Browser history database could not be opened. Close the source browser and retry; Stride will not modify it.")?;
    let mut q = db.prepare("SELECT url,title,last_visit_time FROM urls WHERE url LIKE 'http%' ORDER BY last_visit_time DESC LIMIT 5000")?;
    let mut rows = Vec::new();
    while q.step()? {
        let raw_url = q.text(0)?;
        let Some(url) = safe_url(&raw_url) else { continue };
        let title = q.text(1)?.chars().take(200).collect();
        let chrome_time = q.integer(2).max(0) as u64;
        let time = chrome_time.saturating_div(1_000_000).saturating_sub(11_644_473_600);
        rows.push(Entry { url, title, time });
    }
    Ok(rows)
}

fn safe_url(value: &str) -> Option<String> {
    let url = url::Url::parse(value).ok()?;
    if !matches!(url.scheme(), "http" | "https") || !url.username().is_empty() || url.password().is_some() { return None; }
    Some(url.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]fn discovers_chromium_families_and_registered_firefox_without_ambiguous_ids(){
        let root=std::env::current_dir().unwrap().join("build-tools").join(format!("browser-sources-{}",crate::crypto::id().unwrap()));let local=root.join("Local");let roaming=root.join("Roaming");for path in[local.join("Google/Chrome/User Data/Default"),local.join("Microsoft/Edge/User Data/Default"),local.join("BraveSoftware/Brave-Browser/User Data/Default"),local.join("Vivaldi/User Data/Default"),roaming.join("Opera Software/Opera Stable"),roaming.join("Opera Software/Opera GX Stable")]{std::fs::create_dir_all(&path).unwrap();std::fs::write(path.join("Bookmarks"),b"{}").unwrap();}
        let firefox=roaming.join("Mozilla/Firefox");std::fs::create_dir_all(firefox.join("Profiles/synthetic.default")).unwrap();std::fs::write(firefox.join("profiles.ini"),b"[Profile0]\nName=Synthetic Firefox\nIsRelative=1\nPath=Profiles/synthetic.default\n").unwrap();std::fs::write(firefox.join("Profiles/synthetic.default/places.sqlite"),b"fixture").unwrap();let rows=located_at(&local,Some(&roaming));assert_eq!(rows.len(),7);assert_eq!(rows.iter().map(|r|&r.info.id).collect::<std::collections::HashSet<_>>().len(),7);assert!(rows.iter().any(|row|row.info.browser=="Mozilla Firefox"&&!row.info.preferences));
    }
    #[test]fn firefox_places_snapshot_preserves_folders_history_and_source_bytes(){
        let root=std::env::current_dir().unwrap().join("build-tools").join(format!("firefox-import-{}",crate::crypto::id().unwrap()));std::fs::create_dir_all(&root).unwrap();let path=root.join("places.sqlite");{let db=Db::open(&path,false).unwrap();for statement in ["CREATE TABLE moz_places(id INTEGER,url TEXT,title TEXT,last_visit_date INTEGER)","CREATE TABLE moz_bookmarks(id INTEGER,parent INTEGER,type INTEGER,title TEXT,fk INTEGER,guid TEXT)","INSERT INTO moz_places VALUES(1,'https://synthetic.test/docs','Synthetic page',1700000000000000)","INSERT INTO moz_bookmarks VALUES(2,0,2,'',NULL,'toolbar_____')","INSERT INTO moz_bookmarks VALUES(3,2,2,'Research',NULL,'folder')","INSERT INTO moz_bookmarks VALUES(4,3,1,'Saved page',1,'bookmark')"]{db.exec(statement).unwrap();}}let before=std::fs::read(&path).unwrap();let cancel=Arc::new(AtomicBool::new(false));let batch=firefox_from(Request{profile:"firefox/fixture".into(),bookmarks:true,history:true,preferences:false},&root,&root.join("Snapshots"),&cancel,|_|{}).unwrap();assert!(batch.errors.is_empty());assert_eq!(batch.bookmarks[0].folders,vec!["From Firefox","Bookmarks toolbar","Research"]);assert_eq!(batch.history[0].time,1700000000);assert_eq!(std::fs::read(path).unwrap(),before);assert!(root.join("Snapshots").read_dir().unwrap().next().is_none());
    }
    #[test]fn explicit_preferences_import_changes_only_supported_selected_settings(){
        let root=std::env::current_dir().unwrap().join("build-tools").join(format!("chrome-prefs-{}",crate::crypto::id().unwrap()));std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("Preferences"),br#"{"enable_do_not_track":true,"default_search_provider_data":{"template_url_data":{"url":"https://www.bing.com/search?q={searchTerms}"}},"theme":{"ignored":"synthetic"}}"#).unwrap();
        let settings=read_preferences(&root).unwrap();let mut profile=crate::profile::Profile::default();profile.theme="dark".into();let report=merge(&mut profile,Batch{preferences:Some(settings),..Default::default()});assert_eq!(report.preferences,2);assert_eq!(profile.preferences.search_engine,"bing");assert!(profile.privacy.do_not_track);assert_eq!(profile.theme,"dark");
        std::fs::write(root.join("Preferences"),br#"{"default_search_provider_data":{"template_url_data":{"url":"https://user:synthetic@google.com/search"}}}"#).unwrap();assert!(read_preferences(&root).is_err());
    }
    #[test]
    fn nested_folder_merge_preserves_existing_entries_and_is_idempotent(){
        let mut profile=crate::profile::Profile::default();profile.bookmarks.push(Entry{url:"https://existing.test/".into(),title:"Keep this title".into(),time:0});
        let make=||Batch{preferences:None,bookmarks:vec![Bookmark{entry:Entry{url:"https://existing.test/".into(),title:"Replacement".into(),time:0},folders:vec!["From Chrome".into()]},Bookmark{entry:Entry{url:"https://nested.test/".into(),title:"Nested".into(),time:0},folders:vec!["From Chrome".into(),"Bookmarks bar".into(),"Research".into()]}],history:vec![],errors:vec!["History busy".into()]};
        let report=merge(&mut profile,make());assert_eq!((report.bookmarks,report.duplicates),(1,1));assert_eq!(report.errors.len(),1);assert_eq!(profile.bookmarks[0].title,"Keep this title");
        let folder=profile.folders.iter().find(|f|f.name=="Research").unwrap();let parent=profile.folders.iter().find(|f|Some(f.id)==folder.parent).unwrap();assert_eq!(parent.name,"Bookmarks bar");assert_eq!(profile.bookmark_folders[0].folder,folder.id);
        let snapshot=serde_json::to_vec(&profile).unwrap();let restored:crate::profile::Profile=serde_json::from_slice(&snapshot).unwrap();assert_eq!(restored.folders.len(),3);assert!(restored.folders[2].parent.is_some());
        let report=merge(&mut profile,make());assert_eq!(report.bookmarks,0);assert_eq!(profile.folders.len(),3);assert_eq!(profile.bookmarks.len(),2);
    }
    #[test]
    fn failed_history_keeps_bookmarks_and_cancelled_import_never_creates_snapshot(){
        let root=std::env::current_dir().unwrap().join("build-tools").join(format!("import-snapshot-{}",crate::crypto::id().unwrap()));std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("Bookmarks"),r#"{"roots":{"bookmark_bar":{"children":[{"type":"url","name":"Safe","url":"https://safe.test/"}]}}}"#).unwrap();
        std::fs::write(root.join("History"),b"damaged synthetic history").unwrap();let scratch=root.join("scratch");let cancelled=Arc::new(AtomicBool::new(true));let make=||Request{profile:"Default".into(),bookmarks:true,history:true,preferences:false};
        assert!(run_from(make(),&root,&scratch,&cancelled,|_|{}).is_err());assert!(!scratch.exists());
        cancelled.store(false,Ordering::Release);let batch=run_from(make(),&root,&scratch,&cancelled,|_|{}).unwrap();assert_eq!(batch.bookmarks.len(),1);assert_eq!(batch.errors.len(),1);assert!(scratch.read_dir().unwrap().next().is_none());assert_eq!(std::fs::read(root.join("History")).unwrap(),b"damaged synthetic history");
        assert!(run(Request{profile:"../other".into(),bookmarks:true,history:false,preferences:false},&scratch,&cancelled,|_|{}).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn consistent_history_snapshot_does_not_modify_the_chrome_database(){
        let root=std::env::current_dir().unwrap().join("build-tools").join(format!("import-history-snapshot-{}",crate::crypto::id().unwrap()));std::fs::create_dir_all(&root).unwrap();
        {let db=Db::open(&root.join("History"),false).unwrap();db.exec("CREATE TABLE urls(url TEXT,title TEXT,last_visit_time INTEGER)").unwrap();db.exec("INSERT INTO urls VALUES('https://snapshot.test/','Synthetic',13444736000000000)").unwrap();}
        let before=std::fs::read(root.join("History")).unwrap();let scratch=root.join("scratch");let cancel=Arc::new(AtomicBool::new(false));let batch=run_from(Request{profile:"Default".into(),bookmarks:false,history:true,preferences:false},&root,&scratch,&cancel,|_|{}).unwrap();assert!(batch.errors.is_empty());assert_eq!(batch.history.len(),1);assert_eq!(std::fs::read(root.join("History")).unwrap(),before);assert!(scratch.read_dir().unwrap().next().is_none());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn history_limit_never_discards_existing_records(){
        let mut profile=crate::profile::Profile::default();profile.history=(0..5000).map(|n|Entry{url:format!("https://synthetic.test/{n}"),title:String::new(),time:n}).collect();
        let report=merge(&mut profile,Batch{history:vec![Entry{url:"https://new.test/".into(),title:String::new(),time:9000}],..Default::default()});assert_eq!(report.limited,1);assert_eq!(profile.history.len(),5000);assert!(!profile.history.iter().any(|e|e.url=="https://new.test/"));
    }
    #[test]
    fn imports_only_safe_http_bookmarks_and_deduplicates() {
        let root = std::env::current_dir().unwrap().join("build-tools").join(format!("chrome-import-{}", crate::crypto::id().unwrap()));
        std::fs::create_dir_all(&root).unwrap();
        let fixture = r#"{"roots":{"bookmark_bar":{"children":[{"type":"url","name":"Example","url":"https://example.test/"},{"type":"url","name":"Duplicate","url":"https://example.test/"},{"type":"url","name":"Unsafe","url":"file:///secret"},{"type":"folder","children":[{"type":"url","name":"Nested","url":"http://nested.test/"}]}]},"other":{"children":[]}}}"#;
        std::fs::write(root.join("Bookmarks"), fixture).unwrap();
        let rows = bookmarks(&root).unwrap();
        assert_eq!(rows.len(), 2);
        assert!(rows.iter().any(|r| r.url == "https://example.test/"));
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn rejects_credential_bearing_and_non_web_urls() {
        assert!(safe_url("file:///C:/secret").is_none());
        assert!(safe_url("https://user:pass@example.test/").is_none());
        assert!(safe_url("https://example.test/").is_some());
    }
    #[test]
    fn imports_recent_chrome_history_read_only_and_converts_timestamps() {
        let root=std::env::current_dir().unwrap().join("build-tools").join(format!("chrome-history-{}",crate::crypto::id().unwrap()));
        std::fs::create_dir_all(&root).unwrap();
        {
            let db=Db::open(&root.join("History"),false).unwrap();
            db.exec("CREATE TABLE urls(url TEXT,title TEXT,last_visit_time INTEGER)").unwrap();
            for (url,title,time) in [("https://recent.test/","Recent",13_444_736_000_000_000i64),("file:///private","Unsafe",13_444_736_000_000_001i64)] {
                let mut insert=db.prepare("INSERT INTO urls VALUES(?1,?2,?3)").unwrap();insert.bind_text(1,url).unwrap();insert.bind_text(2,title).unwrap();insert.bind_int(3,time).unwrap();insert.step().unwrap();
            }
        }
        let entries=history(&root).unwrap();
        assert_eq!(entries.len(),1);assert_eq!(entries[0].url,"https://recent.test/");assert_eq!(entries[0].title,"Recent");assert_eq!(entries[0].time,1_800_262_400);
        std::fs::remove_dir_all(root).unwrap();
    }
}
