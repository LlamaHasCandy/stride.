//! A local CDP inspection panel. No remote-debugging port or third-party frontend.
use serde_json::{Value,json};use wry::WebViewExtWindows;
use std::result::Result;
use windows::core::{HSTRING,PWSTR};use webview2_com::{Microsoft::Web::WebView2::Win32::*,*};
pub fn request(view:&wry::WebView,method:&str,params:Value,done:impl FnOnce(Result<Value,String>)+'static)->Result<(),String>{
    let limit=if method=="Page.captureScreenshot"{32*1024*1024}else{2*1024*1024};
    unsafe{view.webview().CallDevToolsProtocolMethod(&HSTRING::from(method),&HSTRING::from(params.to_string()),&CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move|result,raw|{
        let result=(||{result.map_err(|error|format!("Chromium rejected the native request ({:#010X}).",error.code().0))?;let text=raw.to_string();if text.len()>limit{return Err("The Chromium result exceeds the size limit.".into());}serde_json::from_str(&text).map_err(|_|"Chromium returned invalid inspection JSON.".into())})();done(result);Ok(())
    })))}.map_err(|error|format!("The runtime could not start the native request ({:#010X}).",error.code().0))
}
pub fn query(view:&wry::WebView,action:&str,input:&str,done:impl FnOnce(Result<Value,String>)+'static)->Result<(),String>{
    let (method,params)=match action{
        "elements"=>("DOM.getDocument",json!({"depth":3,"pierce":false})),
        "console" if input.len()<=8192=>("Runtime.evaluate",json!({"expression":input,"returnByValue":true,"generatePreview":false,"timeout":1500,"userGesture":true})),
        "performance"=>("Performance.getMetrics",json!({})),
        _=>return Err("Unsupported developer-tools request.".into()),
    };request(view,method,params,done)
}
pub struct Subscription(Vec<(ICoreWebView2DevToolsProtocolEventReceiver,i64)>);
impl Drop for Subscription{fn drop(&mut self){for(receiver,token)in self.0.drain(..){let _=unsafe{receiver.remove_DevToolsProtocolEventReceived(token)};}}}
pub fn watch(view:&wry::WebView,done:impl Fn(&str,Value)+'static)->Result<Subscription,String>{
    let callback=std::rc::Rc::new(done);let mut subscriptions=Subscription(Vec::new());
    for event in ["Network.responseReceived","Runtime.consoleAPICalled","Runtime.exceptionThrown"]{
        let receiver=unsafe{view.webview().GetDevToolsProtocolEventReceiver(&HSTRING::from(event))}.map_err(|_|"Live inspection events are unavailable.")?;
        let copy=callback.clone();let mut token=0;
        unsafe{receiver.add_DevToolsProtocolEventReceived(&DevToolsProtocolEventReceivedEventHandler::create(Box::new(move|_,args|{
            if let Some(args)=args{let mut pointer=PWSTR::null();args.ParameterObjectAsJson(&mut pointer)?;let body=crate::bridge::take_sensitive(pointer);if body.0.len()<=512*1024{if let Ok(value)=serde_json::from_str::<Value>(&body.0){
                let trimmed=if event=="Network.responseReceived"{json!({"url":value["response"]["url"],"status":value["response"]["status"],"mime":value["response"]["mimeType"],"type":value["type"]})}else if event=="Runtime.consoleAPICalled"{json!({"type":value["type"],"args":value["args"].as_array().map(|args|args.iter().take(10).map(|arg|arg.get("value").unwrap_or(&arg["description"]).to_string().chars().take(2048).collect::<String>()).collect::<Vec<_>>())})}else{json!({"exception":value["exceptionDetails"]["text"]})};copy(event,trimmed);
            }}}Ok(())
        })),&mut token)}.map_err(|_|"Could not attach live inspection events.")?;subscriptions.0.push((receiver,token));
    }
    request(view,"Runtime.enable",json!({}),|_|{})?;request(view,"Performance.enable",json!({}),|_|{})?;Ok(subscriptions)
}
pub fn dock_size(width:f64,height:f64,right:bool)->(f64,f64){if right{((width*0.42).min(420.).max(0.),0.)}else{(0.,(height*0.45).min(300.).max(0.))}}
#[cfg(test)]mod tests{use super::*;#[test]fn docking_preserves_space_at_small_and_large_sizes(){for(w,h)in[(640.,450.),(1280.,850.),(360.,300.)]{let(x,y)=dock_size(w,h,true);assert!(x<w/2.&&y==0.);let(x,y)=dock_size(w,h,false);assert!(y<h/2.&&x==0.);}}}
