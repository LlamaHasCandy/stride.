//! Screenshot only: CDP first; native CapturePreview fallback for a website viewport.
use std::{cell::RefCell,rc::Rc,ffi::c_void};
use std::result::Result;
use windows::{core::Interface,Win32::System::Com::{IStream,STREAM_SEEK_SET}};
use wry::WebViewExtWindows;
use webview2_com::{Microsoft::Web::WebView2::Win32::*,CapturePreviewCompletedHandler};
use serde_json::{Value,json};
#[link(name="shlwapi")]
unsafe extern "system"{fn SHCreateMemStream(initial:*const u8,size:u32)->*mut c_void;}
type Completion=Rc<RefCell<Option<Box<dyn FnOnce(Result<Value,String>)>>>>;
fn finish(done:&Completion,result:Result<Value,String>){if let Some(callback)=done.borrow_mut().take(){callback(result);}}
fn preview(core:&ICoreWebView2,done:Completion)->Result<(),String>{
    let raw=unsafe{SHCreateMemStream(std::ptr::null(),0)};if raw.is_null(){return Err("The capture buffer could not be created.".into());}
    let stream=unsafe{IStream::from_raw(raw)};let output=stream.clone();let callback=done.clone();
    unsafe{core.CapturePreview(COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,&stream,&CapturePreviewCompletedHandler::create(Box::new(move|result|{
        let result=(||{result.map_err(|error|format!("Native screenshot failed ({:#010X}).",error.code().0))?;output.Seek(0,STREAM_SEEK_SET,None).map_err(|_|"The screenshot could not be read.")?;
            let mut bytes=Vec::new();loop{let mut block=[0u8;16384];let mut read=0;output.Read(block.as_mut_ptr().cast(),block.len() as u32,Some(&mut read)).ok().map_err(|_|"The screenshot buffer was incomplete.")?;if read==0{break;}if bytes.len()+read as usize>24*1024*1024{return Err("The screenshot exceeds 24 MB.".into());}bytes.extend_from_slice(&block[..read as usize]);}
            use base64::Engine;Ok(json!({"data":base64::engine::general_purpose::STANDARD.encode(bytes),"captureMethod":"native-preview"}))})();finish(&callback,result);Ok(())
    })))}.map_err(|error|format!("Native screenshot could not start ({:#010X}).",error.code().0))
}
pub fn request(view:&wry::WebView,params:Value,website:bool,done:impl FnOnce(Result<Value,String>)+'static)->Result<(),String>{
    let done:Completion=Rc::new(RefCell::new(Some(Box::new(done))));let callback=done.clone();let core=view.webview();
    let result=crate::developer_tools::request(view,"Page.captureScreenshot",params,move|result|{
        if result.as_ref().is_ok_and(|v|v["data"].is_string())||!website{finish(&callback,result);}else if let Err(error)=preview(&core,callback.clone()){finish(&callback,Err(error));}
    });
    if let Err(error)=result{if website{preview(&view.webview(),done)}else{Err(error)}}else{Ok(())}
}
