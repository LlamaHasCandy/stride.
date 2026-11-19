//! Network-free website for the real browser's synthetic native UI acceptance.
use std::path::Path;
pub fn map(view:&wry::WebView,root:&Path)->Result<(),String>{
    use windows::core::{Interface,HSTRING};
    use webview2_com::Microsoft::Web::WebView2::Win32::{ICoreWebView2_3,COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_DENY_CORS};
    use wry::WebViewExtWindows;
    let directory=root.join("SyntheticWebsite");crate::profiles::no_link(root)?;crate::profiles::no_link(&directory)?;
    std::fs::create_dir_all(&directory).map_err(|_|"Synthetic website directory is unavailable")?;
    let path=directory.join("site.html");crate::profiles::no_link(&path)?;
    const HTML:&[u8]=br#"<!doctype html><meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; connect-src 'none'"><title>Stride synthetic capture website</title><style>html,body,main{margin:0;width:100%;height:100%;overflow:hidden}main{display:grid;grid-template:1fr 1fr/1fr 1fr}div:nth-child(1){background:#b82020}div:nth-child(2){background:#208020}div:nth-child(3){background:#2040b0}div:nth-child(4){background:#d0b020}</style><main><div></div><div></div><div></div><div></div></main>"#;
    match std::fs::OpenOptions::new().write(true).create_new(true).open(&path){
        Ok(mut file)=>{use std::io::Write;file.write_all(HTML).map_err(|_|"Synthetic website could not be written")?;}
        Err(error) if error.kind()==std::io::ErrorKind::AlreadyExists=>{if std::fs::read(&path).map_err(|_|"Synthetic website cannot be checked")?!=HTML{return Err("Existing fixture differs and was preserved".into());}}
        Err(_)=>return Err("Synthetic website could not be created".into())
    }
    unsafe{view.webview().cast::<ICoreWebView2_3>().map_err(|_|"Synthetic virtual-host API unavailable")?.SetVirtualHostNameToFolderMapping(&HSTRING::from("stride-ui-fixture.test"),&HSTRING::from(directory.to_string_lossy().as_ref()),COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_DENY_CORS)}.map_err(|_|"Synthetic HTTPS website could not be mapped".into())
}
