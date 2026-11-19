//! Native acceptance on synthetic about:blank documents and disposable extension stores.
#![allow(dead_code)]
#[path="../src/crypto.rs"]mod crypto;
#[path="../src/bridge.rs"]mod bridge;
#[path="../src/developer_tools.rs"]mod developer_tools;
#[path="../src/capture.rs"]mod capture;
use std::{cell::RefCell,rc::Rc,path::PathBuf,time::{Instant,Duration},collections::BTreeMap};
use serde_json::{Value,json};use windows::core::{Interface,HSTRING,BOOL};
use webview2_com::{Microsoft::Web::WebView2::Win32::*,*};
use winit::{application::ApplicationHandler,event::StartCause,event_loop::{EventLoop,ActiveEventLoop,EventLoopProxy,ControlFlow},window::Window};
use wry::{WebContext,WebView,WebViewBuilder,WebViewBuilderExtWindows,WebViewExtWindows};
use std::result::Result;
enum Event{Ready(usize),Navigation(usize,bool,i32),Query(String,Result<Value,String>),Installed(bool),Enabled(bool),Removed(bool),Count(String,Result<Vec<String>,String>)}
struct Probe{ready:[bool;2],begun:bool,root:PathBuf,proxy:EventLoopProxy<Event>,window:Option<Window>,contexts:Vec<WebContext>,views:Vec<WebView>,subscription:Option<developer_tools::Subscription>,extension:Rc<RefCell<Option<ICoreWebView2BrowserExtension>>>,checks:BTreeMap<String,bool>,failures:BTreeMap<String,String>,capture_method:String,enumeration:BTreeMap<String,Value>,error:String,started:Instant}
impl Probe{
    fn start(&mut self,event_loop:&ActiveEventLoop)->Result<(),String>{
        let window=event_loop.create_window(Window::default_attributes().with_title("Stride synthetic native API test").with_inner_size(winit::dpi::LogicalSize::new(1280.,720.)).with_visible(std::env::args().any(|arg|arg=="--visible"))).map_err(|e|e.to_string())?;
        for (index,name) in["A","B"].into_iter().enumerate(){let proxy=self.proxy.clone();let mut context=WebContext::new(Some(self.root.join(name)));let view=WebViewBuilder::new_with_web_context(&mut context).with_browser_extensions_enabled(true).with_on_page_load_handler(move|event,_|{if matches!(event,wry::PageLoadEvent::Finished){let _=proxy.send_event(Event::Ready(index));}}).with_bounds(wry::Rect{position:wry::dpi::LogicalPosition::new(index as f64*640.,0.).into(),size:wry::dpi::LogicalSize::new(640.,680.).into()}).with_html("<!doctype html><title>Stride synthetic native fixture</title><body><h1>Native capture fixture</h1><p>No websites or personal data.</p></body>").build_as_child(&window).map_err(|e|e.to_string())?;let navigation=self.proxy.clone();bridge::observe_navigation(&view,move|ok,status|{let _=navigation.send_event(Event::Navigation(index,ok,status));})?;self.views.push(view);self.contexts.push(context);}
        self.window=Some(window);Ok(())
    }
    fn exercise(&mut self)->Result<(),String>{let view=&self.views[0];match developer_tools::watch(view,|_,_|{}){Ok(subscription)=>{self.subscription=Some(subscription);self.checks.insert("live_events".into(),true);},Err(_)=>{self.checks.insert("live_events".into(),false);}}
        for(action,input)in[("console","1+1"),("elements",""),("performance","")]{let proxy=self.proxy.clone();let key=action.to_owned();if developer_tools::query(view,action,input,move|result|{let _=proxy.send_event(Event::Query(key,result));}).is_err(){self.checks.insert(action.into(),false);}}
        let proxy=self.proxy.clone();if capture::request(view,json!({"format":"png","fromSurface":true,"captureBeyondViewport":false}),true,move|result|{let _=proxy.send_event(Event::Query("capture".into(),result));}).is_err(){self.checks.insert("capture".into(),false);}
        let folder=self.root.join("Extension");std::fs::create_dir(&folder).map_err(|e|e.to_string())?;std::fs::write(folder.join("manifest.json"),br#"{"manifest_version":3,"name":"Stride synthetic acceptance","version":"1.0","permissions":["storage"]}"#).map_err(|e|e.to_string())?;
        let profile=unsafe{view.webview().cast::<ICoreWebView2_13>().and_then(|view|view.Profile()).and_then(|profile|profile.cast::<ICoreWebView2Profile7>())}.map_err(|e|e.to_string())?;let extension=self.extension.clone();let proxy=self.proxy.clone();
        unsafe{profile.AddBrowserExtension(&HSTRING::from(folder.to_string_lossy().as_ref()),&ProfileAddBrowserExtensionCompletedHandler::create(Box::new(move|result,item|{let ok=result.is_ok()&&item.is_some();*extension.borrow_mut()=item;let _=proxy.send_event(Event::Installed(ok));Ok(())})))}.map_err(|e|e.to_string())?;Ok(())
    }
    fn count(&self,index:usize,label:&str){
        let key=label.to_owned();let proxy=self.proxy.clone();let result=(||->Result<(),String>{
            let profile=unsafe{self.views[index].webview().cast::<ICoreWebView2_13>().and_then(|v|v.Profile()).and_then(|p|p.cast::<ICoreWebView2Profile7>())}.map_err(|e|e.to_string())?;
            let key=key.clone();let callback=proxy.clone();unsafe{profile.GetBrowserExtensions(&ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move|result,list|{
                let rows=(||->Result<Vec<String>,String>{result.map_err(|e|e.to_string())?;let list=list.ok_or("The runtime returned no extension collection")?;let mut count=0;list.Count(&mut count).map_err(|e|e.to_string())?;let mut ids=Vec::new();for index in 0..count{let item=list.GetValueAtIndex(index).map_err(|e|e.to_string())?;let mut id=windows::core::PWSTR::null();item.Id(&mut id).map_err(|e|e.to_string())?;ids.push(webview2_com::take_pwstr(id));}Ok(ids)})();let _=callback.send_event(Event::Count(key,rows));Ok(())
            })))}.map_err(|e|e.to_string())?;Ok(())})();if let Err(error)=result{let _=proxy.send_event(Event::Count(key,Err(error)));}
    }
    fn change_enabled(&mut self,enabled:bool){let proxy=self.proxy.clone();if let Some(extension)=self.extension.borrow().as_ref(){if unsafe{extension.Enable(enabled,&BrowserExtensionEnableCompletedHandler::create(Box::new(move|result|{let _=proxy.send_event(Event::Enabled(result.is_ok()));Ok(())})))}.is_err(){self.checks.insert("extension_disable".into(),false);}}}

}
impl ApplicationHandler<Event> for Probe{
    fn resumed(&mut self,event_loop:&ActiveEventLoop){if self.window.is_none(){if let Err(error)=self.start(event_loop){self.error=error;event_loop.exit();}if self.checks.len()>=11{event_loop.exit();}event_loop.set_control_flow(ControlFlow::WaitUntil(Instant::now()+Duration::from_secs(25)));}}
    fn user_event(&mut self,event_loop:&ActiveEventLoop,event:Event){match event{
        Event::Navigation(index,ok,status)=>{if !ok{self.failures.insert(format!("navigation_{index}"),format!("Synthetic fixture failed to render: runtime navigation status {status}. API and provider behavior cannot be accepted from this run."));}}
        Event::Ready(index)=>{self.ready[index]=true;if self.ready.iter().all(|ready|*ready)&&!self.begun{self.begun=true;if let Err(error)=self.exercise(){self.error=error;for key in["extension_install","extension_present","profile_isolation","extension_disable","extension_remove","extension_removed"]{self.checks.insert(key.into(),false);}}}}
        Event::Query(key,result)=>{if let Err(error)=&result{self.failures.insert(key.clone(),error.clone());}if key=="capture"{if let Ok(value)=&result{self.capture_method=value["captureMethod"].as_str().unwrap_or("CDP").into();}}let ok=result.is_ok_and(|v|match key.as_str(){"console"=>v["result"]["value"]==2,"elements"=>v["root"]["nodeName"]=="#document","performance"=>v["metrics"].as_array().is_some_and(|a|!a.is_empty()),"capture"=>v["data"].as_str().is_some_and(|s|s.starts_with("iVBOR")),_=>false});self.checks.insert(key,ok);}
        Event::Installed(ok)=>{self.checks.insert("extension_install".into(),ok);if ok{self.count(0,"extension_present");}}
        Event::Enabled(ok)=>{let mut enabled=BOOL(1);let disabled=ok&&self.extension.borrow().as_ref().is_some_and(|extension|unsafe{extension.IsEnabled(&mut enabled)}.is_ok())&&!enabled.as_bool();self.checks.insert("extension_disable".into(),disabled);let p=self.proxy.clone();if let Some(extension)=self.extension.borrow().as_ref(){if unsafe{extension.Remove(&BrowserExtensionRemoveCompletedHandler::create(Box::new(move|result|{let _=p.send_event(Event::Removed(result.is_ok()));Ok(())})))}.is_err(){self.checks.insert("extension_remove".into(),false);}}}
        Event::Removed(ok)=>{self.checks.insert("extension_remove".into(),ok);self.count(0,"extension_removed");}
        Event::Count(key,result)=>{
            let mut pointer=windows::core::PWSTR::null();let id=self.extension.borrow().as_ref().and_then(|extension|unsafe{extension.Id(&mut pointer)}.ok().map(|_|webview2_com::take_pwstr(pointer)));
            let present=result.as_ref().is_ok_and(|ids|id.as_ref().is_some_and(|id|ids.contains(id)));let ok=result.is_ok()&&id.is_some()&&if key=="extension_present"{present}else{!present};
            self.enumeration.insert(key.clone(),match &result{Ok(ids)=>json!({"ids":ids,"expectedSyntheticId":id,"syntheticPresent":present}),Err(error)=>json!({"error":error})});
            self.checks.insert(key.clone(),ok);if key=="extension_present"{self.count(1,"profile_isolation");}else if key=="profile_isolation"{self.change_enabled(false);}
        }

    }if self.checks.len()>=11{event_loop.exit();}}
    fn new_events(&mut self,event_loop:&ActiveEventLoop,cause:StartCause){if matches!(cause,StartCause::ResumeTimeReached{..})&&self.started.elapsed()>Duration::from_secs(24){self.error="Native feature probe timed out.".into();event_loop.exit();}}
    fn window_event(&mut self,_:&ActiveEventLoop,_:winit::window::WindowId,_:winit::event::WindowEvent){}
}
fn main(){let workspace=std::env::current_dir().unwrap();let root=workspace.join("build-tools").join(format!("native-features-{}",crypto::id().unwrap()));std::fs::create_dir(&root).unwrap();let event_loop=EventLoop::<Event>::with_user_event().build().unwrap();let mut probe=Probe{ready:[false;2],begun:false,root:root.clone(),proxy:event_loop.create_proxy(),window:None,contexts:vec![],views:vec![],subscription:None,extension:Default::default(),checks:BTreeMap::new(),failures:BTreeMap::new(),capture_method:String::new(),enumeration:BTreeMap::new(),error:String::new(),started:Instant::now()};if let Err(error)=event_loop.run_app(&mut probe){probe.error=error.to_string();}probe.subscription.take();probe.extension.borrow_mut().take();probe.views.clear();probe.contexts.clear();probe.window.take();let passed=probe.failures.is_empty()&&probe.error.is_empty()&&probe.checks.len()==11&&probe.checks.values().all(|ok|*ok);let result=json!({"passed":passed,"checks":probe.checks,"failures":probe.failures,"captureMethod":probe.capture_method,"extensionEnumeration":probe.enumeration,"error":probe.error,"scope":"Native WebView2 API on synthetic local HTML documents and disposable unpacked extension, not a full browser UI or live website test","artifacts":root});std::fs::write(root.join("result.json"),result.to_string()).unwrap();println!("{}",result);if !passed{std::process::exit(1);}}
