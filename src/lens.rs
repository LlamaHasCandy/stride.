//! Captures are memory-only until an explicit Save dialog. No automatic uploads.
use base64::Engine;use windows::{core::{PCWSTR,PWSTR},Win32::{Foundation::HWND,UI::Controls::Dialogs::*}};
use serde::{Serialize,Deserialize};
#[derive(Clone,Serialize,Deserialize)]#[serde(default)]pub struct Preferences{pub provider:String,pub review_before_sending:bool,pub question:String,pub capture_mode:String}
impl Default for Preferences{fn default()->Self{Self{provider:"google".into(),capture_mode:"region".into(),review_before_sending:false,question:"What is shown in this image?".into()}}}
impl Preferences{pub fn valid(&self)->bool{start_url(&self.provider).is_some()&&matches!(self.capture_mode.as_str(),"region"|"page")&&self.question.len()<=2000&&!self.question.trim().is_empty()}}
pub fn start_url(provider:&str)->Option<&'static str>{match provider{"google"=>Some("https://www.google.com/imghp?hl=en"),"bing"=>Some("https://www.bing.com/images?FORM=Z9LH"),"chatgpt"=>Some("https://chatgpt.com/"),"claude"=>Some("https://claude.ai/new"),"grok"=>Some("https://grok.com/"),"gemini"=>Some("https://gemini.google.com/app"),_=>None}}
pub fn hosts(provider:&str)->Vec<&'static str>{match provider{"google"=>vec!["www.google.com","google.com","lens.google.com"],"bing"=>vec!["www.bing.com"],"chatgpt"=>vec!["chatgpt.com"],"claude"=>vec!["claude.ai"],"grok"=>vec!["grok.com"],"gemini"=>vec!["gemini.google.com"],_=>vec![]}}
pub fn error_height(status:&str)->f64{let status=status.to_ascii_lowercase();if ["could not","unavailable","did not","failed","couldn't","existing draft"].iter().any(|word|status.contains(word)){150.}else{0.}}
pub fn allowed(provider:&str,url:&str)->bool{
    let Ok(url)=url::Url::parse(url)else{return false};
    if url.scheme()!="https"||url.port_or_known_default()!=Some(443)||!url.username().is_empty()||url.password().is_some()||!hosts(provider).contains(&url.host_str().unwrap_or_default()){return false;}
    let path=url.path();match provider{
        "chatgpt"=>path=="/"||path.starts_with("/c/"),
        "claude"=>path=="/new"||path.starts_with("/chat/"),
        "grok"=>path=="/"||path.starts_with("/c/"),
        "gemini"=>path=="/app"||path.starts_with("/app/"),
        "google"=>matches!(path,"/"|"/imghp"|"/search"|"/upload"|"/v3/upload"),
        "bing"=>path=="/images"||path.starts_with("/images/"),_=>false
    }
}
pub fn results_url(provider:&str,url:&str)->bool{if !allowed(provider,url){return false;}let Ok(url)=url::Url::parse(url)else{return false};match provider{"google"=>url.path().starts_with("/search")&&url.query_pairs().any(|(key,_)|matches!(key.as_ref(),"p"|"vsrid"|"vsint")),"bing"=>url.path().starts_with("/images/search")&&url.query_pairs().any(|(key,value)|matches!(key.as_ref(),"iss"|"sbi"|"cbir"|"imgurl")||key=="view"&&value=="detailv2"),_=>false}}
pub struct Capture{pub token:String,pub source:u64,pub epoch:u64,pub url:String,pub geometry:serde_json::Value,pub started:std::time::Instant}
impl Capture{pub fn accepts(&self,token:&str,source:u64,url:&str,geometry:&serde_json::Value,epoch:u64)->bool{self.epoch==epoch&&self.token==token&&self.source==source&&self.url==url&&self.geometry==*geometry&&self.started.elapsed()<std::time::Duration::from_secs(20)}}
pub struct Upload{pub token:String,pub target:u64,pub provider:String,pub question:String,pub image:crate::crypto::Secret,pub dispatched:bool,pub terminal:bool,pub started:std::time::Instant}
impl Upload{pub fn expression(&self)->String{let settings=serde_json::json!({"token":self.token,"provider":self.provider,"hosts":hosts(&self.provider),"question":self.question,"image":self.image.0});include_str!("lens-upload.js").replace("/*LENS_UPLOAD_SETTINGS*/",&settings.to_string())}}
pub fn validate_png(bytes:&[u8])->Result<(),String>{
    if bytes.len()<33||bytes.len()>24*1024*1024||!bytes.starts_with(b"\x89PNG\r\n\x1a\n")||&bytes[12..16]!=b"IHDR"{return Err("The capture is not a supported PNG image.".into());}
    let w=u32::from_be_bytes(bytes[16..20].try_into().unwrap());let h=u32::from_be_bytes(bytes[20..24].try_into().unwrap());
    if w==0||h==0||w>8192||h>8192||u64::from(w)*u64::from(h)>16_777_216{return Err("The capture exceeds Stride's 16-megapixel limit.".into());}Ok(())
}
pub fn save(owner:isize,encoded:&str)->Result<bool,String>{
    if encoded.len()>32*1024*1024{return Err("The capture is too large.".into());}
    let bytes=base64::engine::general_purpose::STANDARD.decode(encoded).map_err(|_|"The capture data is invalid.")?;validate_png(&bytes)?;
    let title="Save Stride Lens capture".encode_utf16().chain(Some(0)).collect::<Vec<_>>();
    let filter="PNG image\0*.png\0\0".encode_utf16().collect::<Vec<_>>();let extension="png\0".encode_utf16().collect::<Vec<_>>();
    let mut name=vec![0u16;32768];let initial="Stride Lens capture.png".encode_utf16().collect::<Vec<_>>();name[..initial.len()].copy_from_slice(&initial);
    let mut dialog=OPENFILENAMEW{lStructSize:std::mem::size_of::<OPENFILENAMEW>() as u32,hwndOwner:HWND(owner as *mut _),lpstrFilter:PCWSTR(filter.as_ptr()),lpstrFile:PWSTR(name.as_mut_ptr()),nMaxFile:name.len() as u32,lpstrTitle:PCWSTR(title.as_ptr()),lpstrDefExt:PCWSTR(extension.as_ptr()),Flags:OFN_OVERWRITEPROMPT|OFN_PATHMUSTEXIST|OFN_NOCHANGEDIR,..Default::default()};
    if !unsafe{GetSaveFileNameW(&mut dialog)}.as_bool(){let code=unsafe{CommDlgExtendedError()};return if code.0==0{Ok(false)}else{Err("Windows could not open the capture Save dialog.".into())};}
    let length=name.iter().position(|c|*c==0).ok_or("Invalid capture filename")?;let path=std::path::PathBuf::from(String::from_utf16(&name[..length]).map_err(|_|"Invalid capture filename")?);
    if path.extension().is_none_or(|e|!e.eq_ignore_ascii_case("png")){return Err("Choose a .png filename for this capture.".into());}
    for part in path.ancestors(){crate::profiles::no_link(part)?;}
    std::fs::write(path,bytes).map_err(|_|"The capture could not be saved. Check the selected location.")?;Ok(true)
}
#[cfg(test)]mod tests{use super::*;
#[test]fn automatic_capture_is_opt_in_and_old_profile_preferences_keep_region_mode(){let old:Preferences=serde_json::from_str(r#"{"provider":"google","review_before_sending":true}"#).unwrap();assert_eq!(old.capture_mode,"region");assert!(old.valid());let mut prefs=old;prefs.capture_mode="page".into();assert!(prefs.valid());let saved:Preferences=serde_json::from_str(&serde_json::to_string(&prefs).unwrap()).unwrap();assert_eq!(saved.capture_mode,"page");assert!(saved.review_before_sending);prefs.capture_mode="desktop".into();assert!(!prefs.valid());}
#[test]fn capture_callback_requires_the_same_request_tab_url_and_viewport(){
    let geometry=serde_json::json!({"left":48,"top":44,"width":620,"height":560});let capture=Capture{token:"new-request".into(),source:2,epoch:42,url:"https://synthetic.test".into(),geometry:geometry.clone(),started:std::time::Instant::now()};
    assert!(capture.accepts("new-request",2,"https://synthetic.test",&geometry,42));assert!(!capture.accepts("old-request",2,"https://synthetic.test",&geometry,42));assert!(!capture.accepts("new-request",3,"https://synthetic.test",&geometry,42));assert!(!capture.accepts("new-request",2,"https://different.test",&geometry,42));assert!(!capture.accepts("new-request",2,"https://synthetic.test",&geometry,43));let mut resized=geometry;resized["width"]=serde_json::json!(800);assert!(!capture.accepts("new-request",2,"https://synthetic.test",&resized,42));
}
#[test]fn png_limits_reject_non_images_and_huge_dimensions(){assert!(validate_png(b"not an image").is_err());let mut png=vec![0u8;33];png[..8].copy_from_slice(b"\x89PNG\r\n\x1a\n");png[12..16].copy_from_slice(b"IHDR");png[16..20].copy_from_slice(&20000u32.to_be_bytes());png[20..24].copy_from_slice(&1000u32.to_be_bytes());assert!(validate_png(&png).is_err());}
#[test]fn provider_routes_reject_authentication_settings_and_custom_ports(){for provider in ["google","bing","chatgpt","claude","grok","gemini"]{assert!(Preferences{provider:provider.into(),..Default::default()}.valid());assert!(allowed(provider,start_url(provider).unwrap()));let host=hosts(provider)[0];for suffix in["/auth/login","/login","/settings","/account"]{assert!(!allowed(provider,&format!("https://{host}{suffix}")));}assert!(!allowed(provider,&format!("https://{host}:444/")));}assert_eq!(Preferences::default().provider,"google");assert!(!Preferences{provider:"unknown".into(),..Default::default()}.valid());}#[test]fn upload_origins_and_result_urls_are_provider_scoped(){assert!(allowed("google","https://www.google.com/imghp"));assert!(!allowed("google","https://www.google.com.evil.test/imghp"));assert!(!allowed("bing","http://www.bing.com/images"));assert!(!allowed("google","https://www.bing.com/images"));assert!(results_url("google","https://lens.google.com/search?p=synthetic"));assert!(!results_url("google","https://www.google.com/imghp"));assert!(results_url("bing","https://www.bing.com/images/search?view=detailv2&iss=sbi"));}}
