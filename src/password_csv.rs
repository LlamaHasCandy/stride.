//! User-selected exports only. Plaintext stays in Rust and is never staged or logged.
use crate::{crypto::Secret,vault::Record};use std::{path::Path,io::Read,os::windows::fs::OpenOptionsExt};
pub struct Parsed{pub records:Vec<Record>,pub skipped:usize}
pub struct Pending{pub token:String,pub parsed:Parsed,pub expires:std::time::Instant}
impl Pending{
    pub fn new(parsed:Parsed)->Result<Self,String>{Ok(Self{token:crate::crypto::id()?,parsed,expires:std::time::Instant::now()+std::time::Duration::from_secs(180)})}
    pub fn preview(&self)->serde_json::Value{serde_json::json!({"stage":"preview","token":self.token,"total":self.parsed.records.len(),"skipped":self.parsed.skipped,"items":self.parsed.records.iter().take(50).map(|row|serde_json::json!({"site":row.site,"username":row.username,"hasNotes":!row.notes.is_empty()})).collect::<Vec<_>>()})}
    pub fn take(self,token:&str)->Result<Parsed,String>{if self.token!=token||std::time::Instant::now()>=self.expires{Err("This password preview expired. Choose the CSV again; no logins were changed.".into())}else{Ok(self.parsed)}}
}
struct Field{start:usize,end:usize,quoted:bool}
fn rows(text:&str)->Result<Vec<Vec<Field>>,String>{
    let bytes=text.as_bytes();let mut out=Vec::new();let mut i=0;
    while i<bytes.len(){let mut row=Vec::new();loop{
        let quoted=bytes.get(i)==Some(&b'"');let start;if quoted{i+=1;start=i;loop{if i>=bytes.len(){return Err("CSV has an unterminated quoted field.".into());}if bytes[i]==b'"'{if bytes.get(i+1)==Some(&b'"'){i+=2;continue;}break;}i+=1;}row.push(Field{start,end:i,quoted});i+=1;if i<bytes.len()&&!matches!(bytes[i],b','|b'\r'|b'\n'){return Err("CSV has unexpected text after a quoted field.".into());}}
        else{start=i;while i<bytes.len()&&!matches!(bytes[i],b','|b'\r'|b'\n'){if bytes[i]==b'"'{return Err("CSV has an unexpected quote.".into());}i+=1;}row.push(Field{start,end:i,quoted});}
        if row.len()>40{return Err("CSV has too many columns.".into());}if bytes.get(i)==Some(&b','){i+=1;if i==bytes.len(){row.push(Field{start:i,end:i,quoted:false});break;}continue;}if bytes.get(i)==Some(&b'\r'){i+=1;}if bytes.get(i)==Some(&b'\n'){i+=1;}break;
    }if row.iter().any(|field|field.end>field.start){out.push(row);}if out.len()>5001{return Err("Import at most 5,000 logins at once.".into());}}Ok(out)
}
fn value(text:&str,field:&Field)->Secret{let part=&text[field.start..field.end];let mut out=String::with_capacity(part.len());if field.quoted{let mut chars=part.chars();while let Some(ch)=chars.next(){out.push(ch);if ch=='"'{let _=chars.next();}}}else{out.push_str(part);}Secret(out)}
pub(crate) fn cells(text:&str)->Result<Vec<Vec<Secret>>,String>{let text=text.strip_prefix('\u{feff}').unwrap_or(text);rows(text).map(|rows|rows.iter().map(|row|row.iter().map(|field|value(text,field)).collect()).collect())}
pub fn parse(text:&str)->Result<Parsed,String>{
    let text=text.strip_prefix('\u{feff}').unwrap_or(text);let rows=rows(text)?;let header=rows.first().ok_or("The selected CSV is empty.")?;
    let headers=header.iter().map(|field|value(text,field).0.trim().to_ascii_lowercase()).collect::<Vec<_>>();
    let column=|names:&[&str]|->Result<Option<usize>,String>{let matches=headers.iter().enumerate().filter(|(_,name)|names.contains(&name.as_str())).map(|(i,_)|i).collect::<Vec<_>>();if matches.len()>1{return Err("CSV has ambiguous duplicate credential columns.".into());}Ok(matches.first().copied())};
    let site=column(&["url","hostname","origin"] )?.ok_or("CSV must contain a url column.")?;let password=column(&["password"] )?.ok_or("CSV must contain a password column.")?;let username=column(&["username","user_name","login"])?;let notes=column(&["note","notes"])?;
    let mut parsed=Parsed{records:Vec::new(),skipped:0};for row in rows.iter().skip(1){if row.len()!=header.len(){return Err("CSV row column counts do not match the header. No passwords were imported.".into());}
        let address=value(text,&row[site]);let secret=value(text,&row[password]);let user=username.map(|i|value(text,&row[i])).unwrap_or_default();let note=notes.map(|i|value(text,&row[i])).unwrap_or_default();
        if secret.0.is_empty(){parsed.skipped+=1;continue;}let Ok(url)=url::Url::parse(&address.0)else{parsed.skipped+=1;continue};if !matches!(url.scheme(),"http"|"https")||url.host_str().is_none()||!url.username().is_empty()||url.password().is_some(){parsed.skipped+=1;continue;}
        if secret.0.len()>4096||user.0.len()>512||note.0.len()>4096{return Err("A CSV credential exceeds the supported field limits. No passwords were imported.".into());}
        parsed.records.push(Record{site:url.origin().ascii_serialization(),username:user.0.trim().to_owned(),password:secret,folder:"Imported logins".into(),notes:note.0.clone()});
    }if parsed.records.is_empty(){return Err("No supported web passwords were found in this CSV. Existing logins were kept.".into());}Ok(parsed)
}
pub fn read(path:&Path)->Result<Parsed,String>{
    for part in path.ancestors(){crate::profiles::no_link(part)?;}let file=std::fs::OpenOptions::new().read(true).share_mode(1).open(path).map_err(|_|"The selected CSV is busy or cannot be read.")?;
    let size=file.metadata().map_err(|_|"CSV metadata is unavailable.")?.len();if size>8*1024*1024{return Err("Choose a CSV smaller than 8 MB.".into());}let mut text=Secret(String::with_capacity(size as usize));file.take(8*1024*1024+1).read_to_string(&mut text.0).map_err(|_|"CSV must use UTF-8 text encoding.")?;if text.0.len()>8*1024*1024{return Err("CSV exceeds 8 MB.".into());}parse(&text.0)
}
pub fn open_chrome_export()->Result<(),String>{
    let mut candidates=Vec::new();for variable in["PROGRAMFILES","PROGRAMFILES(X86)","LOCALAPPDATA"]{if let Some(root)=std::env::var_os(variable){candidates.push(std::path::PathBuf::from(root).join("Google/Chrome/Application/chrome.exe"));}}
    let chrome=candidates.into_iter().find(|path|path.is_file()).ok_or("Chrome was not found. Open Chrome's Password Manager settings, export a CSV, then select that file in Stride.")?;
    std::process::Command::new(chrome).arg("chrome://password-manager/settings").spawn().map_err(|_|"Chrome's password export settings could not be opened.")?;Ok(())
}
#[cfg(test)]mod tests{use super::*;
    #[test]fn preview_contains_metadata_only_and_stale_approval_cannot_take_passwords(){let pending=Pending::new(parse("url,username,password,notes\nhttps://synthetic.test/,user,synthetic-secret-only,synthetic-private-note\n").unwrap()).unwrap();let json=pending.preview().to_string();assert!(!json.contains("synthetic-secret-only"));assert!(!json.contains("synthetic-private-note"));assert!(pending.take("wrong-request").is_err());let mut expired=Pending::new(parse("url,password\nhttps://synthetic.test/,synthetic\n").unwrap()).unwrap();let token=expired.token.clone();expired.expires=std::time::Instant::now();assert!(expired.take(&token).is_err());}
    #[test]fn chrome_csv_supports_bom_quotes_commas_and_multiline_notes(){let p=parse("\u{feff}name,url,username,password,note\r\nExample,https://example.test/path,user,\"synthetic,\"\"quoted\"\"\",\"line one\nline two\"\r\n").unwrap();assert_eq!(p.records.len(),1);assert_eq!(p.records[0].password.0,"synthetic,\"quoted\"");assert_eq!(p.records[0].notes,"line one\nline two");assert_eq!(p.records[0].site,"https://example.test");}
    #[test]fn firefox_export_headers_and_unsupported_origins_are_handled(){let p=parse("url,username,password,httpRealm\nhttps://firefox.test,user,synthetic,\nandroid://app,user,synthetic,\n").unwrap();assert_eq!(p.records.len(),1);assert_eq!(p.skipped,1);}
    #[test]fn malformed_or_ambiguous_csv_fails_without_returning_records(){for text in["url,password,password\nhttps://a.test,x,y","url,password\nhttps://a.test,\"unfinished","url,password\nhttps://a.test,\"quoted\"junk","url,password\nhttps://a.test,x,extra"]{assert!(parse(text).is_err());}}
}
