//! Real MV3 content-script/storage/service-worker acceptance, including a second-process restart.
//! Local HTTPS fixtures only. This does not test Chrome Web Store or browser action popups.
#![allow(dead_code)]
#[path="../src/crypto.rs"] mod crypto;
#[path="../src/bridge.rs"] mod bridge;
#[path="../src/developer_tools.rs"] mod developer_tools;
use serde_json::{Value,json};
use std::result::Result;
use std::{collections::BTreeMap,path::PathBuf,time::{Duration,Instant},cell::RefCell,rc::Rc};
use windows::core::{Interface,HSTRING,PWSTR};
use webview2_com::{Microsoft::Web::WebView2::Win32::*,*};
use wry::{WebContext,WebView,WebViewBuilder,WebViewBuilderExtWindows,WebViewExtWindows};
use winit::{application::ApplicationHandler,event::{StartCause,WindowEvent},event_loop::{ActiveEventLoop,ControlFlow,EventLoop,EventLoopProxy},window::Window};
const HOST:&str="stride-extension-acceptance.test";
const URL:&str="https://stride-extension-acceptance.test/fixture.html";
enum Event { Loaded(usize,bool,i32), Installed(Result<ICoreWebView2BrowserExtension,String>), Enumerated(usize,Result<Vec<ICoreWebView2BrowserExtension>,String>), Query(usize,Result<Value,String>), Changed(&'static str,bool) }
struct Probe {
    root:PathBuf,restart:bool,proxy:EventLoopProxy<Event>,window:Option<Window>,contexts:Vec<WebContext>,views:Vec<WebView>,
    extension:Rc<RefCell<Option<ICoreWebView2BrowserExtension>>>,id:String,marker:String,navigated:Instant,stage:u8,ready:[bool;3],checks:BTreeMap<String,bool>,errors:Vec<String>,started:Instant,next_poll:Instant,
}
fn extension_id(item:&ICoreWebView2BrowserExtension)->Result<String,String>{let mut id=PWSTR::null();unsafe{item.Id(&mut id)}.map_err(|_|"Extension ID unavailable")?;Ok(take_pwstr(id))}
impl Probe {
    fn profile(&self,index:usize)->Result<ICoreWebView2Profile7,String>{unsafe{self.views[index].webview().cast::<ICoreWebView2_13>().and_then(|v|v.Profile()).and_then(|p|p.cast())}.map_err(|_|"WebView2 extension profile API unavailable".into())}
    fn enumerate(&self,index:usize)->Result<(),String>{let proxy=self.proxy.clone();unsafe{self.profile(index)?.GetBrowserExtensions(&ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move|result,list|{let value=(||{result.map_err(|_|"Runtime enumeration failed")?;let list=list.ok_or("Missing extension collection")?;let mut n=0;list.Count(&mut n).map_err(|_|"Collection count failed")?;(0..n).map(|i|list.GetValueAtIndex(i).map_err(|_|"Extension entry unavailable".to_owned())).collect::<Result<Vec<_>,String>>()})();let _=proxy.send_event(Event::Enumerated(index,value));Ok(())})))}.map_err(|_|"Enumeration could not start".into())}
    fn start(&mut self,el:&ActiveEventLoop)->Result<(),String>{
        let www=self.root.join("www");
        if !self.restart {
            std::fs::create_dir(&www).map_err(|_|"Cannot create fixture")?;
            std::fs::write(www.join("fixture.html"),"<!doctype html><meta http-equiv=Content-Security-Policy content=\"default-src 'none'\"><title>Stride synthetic extension fixture</title><h1>Harmless local extension acceptance</h1>").map_err(|_|"Cannot write fixture")?;
            let folder=self.root.join("Extension");std::fs::create_dir(&folder).map_err(|_|"Cannot create extension fixture")?;
            std::fs::write(folder.join("manifest.json"),r#"{"manifest_version":3,"name":"Stride harmless MV3 acceptance","version":"1.0","permissions":["storage"],"background":{"service_worker":"worker.js"},"content_scripts":[{"matches":["https://stride-extension-acceptance.test/*"],"js":["content.js"]}],"options_ui":{"page":"options.html","open_in_tab":true}}"#).map_err(|_|"Cannot write manifest")?;
            std::fs::write(folder.join("worker.js"),r#"chrome.runtime.onMessage.addListener((message,sender,reply)=>{if(message!=='stride-synthetic-probe'||!sender.url?.startsWith('https://stride-extension-acceptance.test/'))return;chrome.storage.local.get({count:0,marker:''},data=>{const count=data.count+1,marker=data.marker||crypto.randomUUID();chrome.storage.local.set({count,marker},()=>reply({count,marker,worker:true}));});return true;});"#).map_err(|_|"Cannot write worker")?;
            std::fs::write(folder.join("content.js"),r#"document.documentElement.dataset.strideContent='executed';chrome.runtime.sendMessage('stride-synthetic-probe',answer=>{document.documentElement.dataset.strideWorker=String(answer?.worker===true);document.documentElement.dataset.strideStorage=String(answer?.count||0);document.documentElement.dataset.strideMarker=answer?.marker||'';if(chrome.runtime.lastError)document.documentElement.dataset.strideFailure='runtime-message-failed';});"#).map_err(|_|"Cannot write content script")?;
            std::fs::write(folder.join("options.html"),"<!doctype html><title>Stride synthetic extension options</title><p id=result>Waiting for persisted extension storage</p><script src=options.js></script>").map_err(|_|"Cannot write options")?;
            std::fs::write(folder.join("options.js"),"chrome.storage.local.get({count:0,marker:''},data=>{document.documentElement.dataset.strideOptions=String(data.count);document.documentElement.dataset.strideRuntime=chrome.runtime.id;document.documentElement.dataset.strideMarker=data.marker;});").map_err(|_|"Cannot write options script")?;
        }
        let window=el.create_window(Window::default_attributes().with_title("Stride native MV3 acceptance (synthetic)").with_inner_size(winit::dpi::LogicalSize::new(1000.,720.)).with_visible(std::env::args().any(|a|a=="--visible"))).map_err(|_|"Cannot create test window")?;
        for (index,name) in ["A","B","Private"].into_iter().enumerate(){
            let mut context=WebContext::new(Some(self.root.join(name)));let view=WebViewBuilder::new_with_web_context(&mut context).with_browser_extensions_enabled(index!=2).with_incognito(index==2).with_bounds(wry::Rect{position:wry::dpi::LogicalPosition::new(0.,index as f64*220.).into(),size:wry::dpi::LogicalSize::new(1000.,210.).into()}).build_as_child(&window).map_err(|_|"Native extension renderer failed to start")?;
            unsafe{view.webview().cast::<ICoreWebView2_3>().map_err(|_|"Virtual host API unavailable")?.SetVirtualHostNameToFolderMapping(&HSTRING::from(HOST),&HSTRING::from(www.to_string_lossy().as_ref()),COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_DENY_CORS)}.map_err(|_|"Cannot map local fixture")?;
            let proxy=self.proxy.clone();bridge::observe_navigation(&view,move|ok,status|{let _=proxy.send_event(Event::Loaded(index,ok,status));})?;
            view.load_url(URL).map_err(|_|"Cannot navigate fixture")?;self.views.push(view);self.contexts.push(context);
        }
        self.window=Some(window);Ok(())
    }
    fn poll(&self,index:usize)->Result<(),String>{let proxy=self.proxy.clone();developer_tools::request(&self.views[index],"Runtime.evaluate",json!({"expression":"({...document.documentElement.dataset})","returnByValue":true}),move|result|{let _=proxy.send_event(Event::Query(index,result));})}
    fn change(&self,enabled:bool,label:&'static str)->Result<(),String>{let proxy=self.proxy.clone();unsafe{self.extension.borrow().as_ref().ok_or("Missing installed extension")?.Enable(enabled,&BrowserExtensionEnableCompletedHandler::create(Box::new(move|result|{let _=proxy.send_event(Event::Changed(label,result.is_ok()));Ok(())})))}.map_err(|_|"Enable/disable call failed".into())}
    fn navigate(&mut self,stage:u8,url:&str)->Result<(),String>{self.stage=stage;self.navigated=Instant::now();self.ready[0]=false;self.views[0].load_url(url).map_err(|_|"Fixture navigation failed".into())}
    fn handle(&mut self,el:&ActiveEventLoop,event:Event)->Result<(),String>{match event {
        Event::Loaded(index,ok,status)=>{
            if !ok{return Err(format!("Local native fixture failed to render (view {index}, stage {}, status {status})",self.stage));}self.ready[index]=true;
            if self.stage==0&&self.ready.iter().all(|v|*v){
                self.stage=1;
                if self.restart {self.enumerate(0)?;} else {let proxy=self.proxy.clone();unsafe{self.profile(0)?.AddBrowserExtension(&HSTRING::from(self.root.join("Extension").to_string_lossy().as_ref()),&ProfileAddBrowserExtensionCompletedHandler::create(Box::new(move|result,item|{let value=result.map_err(|_|"MV3 installation callback failed".into()).and_then(|_|item.ok_or("Runtime returned no installed extension".into()));let _=proxy.send_event(Event::Installed(value));Ok(())})))}.map_err(|_|"MV3 installation call failed")?;}
            } else if index==0&&matches!(self.stage,2|4|5|7|8|11){self.poll(0)?;}
        }
        Event::Installed(result)=>{let item=result?;self.id=extension_id(&item)?;*self.extension.borrow_mut()=Some(item);std::fs::write(self.root.join("installed-id.txt"),&self.id).map_err(|_|"Cannot save synthetic installation ID")?;self.checks.insert("native_mv3_installation".into(),true);self.enumerate(1)?;}
        Event::Enumerated(index,result)=>{
            let items=result?;let matches=items.into_iter().filter(|item|extension_id(item).ok().as_deref()==Some(&self.id)).collect::<Vec<_>>();
            if index==0&&self.stage==1 {if matches.len()!=1{return Err("Installed synthetic extension did not survive process restart".into());}*self.extension.borrow_mut()=matches.into_iter().next();self.checks.insert("installation_persisted_after_process_restart".into(),true);self.enumerate(1)?;}
            else if index==1 {self.checks.insert("profile_b_does_not_enumerate_profile_a_extension".into(),matches.is_empty());self.poll(1)?;self.poll(2)?;self.navigate(2,&format!("{URL}?run={}",if self.restart{"restart"}else{"install"}))?;}
            else if index==0&&self.stage==9 {self.checks.insert("removed_extension_absent_from_runtime".into(),matches.is_empty());el.exit();}
        }
        Event::Query(index,result)=>{
            let result=result?;if result.get("exceptionDetails").is_some(){return Err("Native fixture query failed".into());}let value=&result["result"]["value"];
            if index>0 {let key=if index==1{"profile_b_content_script_absent"}else{"private_content_script_absent"};self.checks.insert(key.into(),value.get("strideContent").is_none());return Ok(());}
            match self.stage {
                2=>{let count=value["strideStorage"].as_str().and_then(|v|v.parse::<u64>().ok()).unwrap_or(0);if count==0 {return Ok(());}
                    self.checks.insert("content_script_executed".into(),value["strideContent"]=="executed");self.checks.insert("service_worker_message_roundtrip".into(),value["strideWorker"]=="true");self.checks.insert("storage_local_roundtrip".into(),count>=1);if self.restart {self.checks.insert("storage_survived_process_restart".into(),!self.marker.is_empty()&&value["strideMarker"]==self.marker);}else{self.marker=value["strideMarker"].as_str().filter(|v|!v.is_empty()).ok_or("The background worker returned no stored marker")?.into();std::fs::write(self.root.join("stored-marker.txt"),&self.marker).map_err(|_|"Cannot save expected storage marker")?;}
                    self.navigate(4,&format!("chrome-extension://{}/options.html",self.id))?;
                }
                4=>{if value.get("strideOptions").is_none(){return Ok(());}self.checks.insert("extension_options_executes_in_own_origin".into(),value["strideRuntime"]==self.id&&value["strideMarker"]==self.marker&&value["strideOptions"].as_str().and_then(|v|v.parse::<u64>().ok()).is_some_and(|n|n>=1));if !self.restart {self.stage=10;}else{self.navigate(11,&format!("{URL}?before-disable"))?;}}
                // Leave the extension's own document before disabling it. The
                // runtime legitimately unloads that document on disable, which
                // must not be mistaken for a failed HTTPS fixture navigation.
                11=>{if value["strideWorker"]!="true"{return Ok(());}self.stage=6;self.change(false,"disabled")?;}
                5=>{if self.navigated.elapsed()<Duration::from_millis(600){return Ok(());}self.checks.insert("disabled_content_script_absent".into(),value.get("strideContent").is_none());self.stage=6;self.change(true,"enabled")?;}
                7=>{if value["strideWorker"]!="true"{return Ok(());}self.checks.insert("reenabled_content_script_and_worker_execute".into(),true);self.stage=6;let proxy=self.proxy.clone();unsafe{self.extension.borrow().as_ref().ok_or("Missing extension")?.Remove(&BrowserExtensionRemoveCompletedHandler::create(Box::new(move|result|{let _=proxy.send_event(Event::Changed("removed",result.is_ok()));Ok(())})))}.map_err(|_|"Removal call failed")?;}
                8=>{if self.navigated.elapsed()<Duration::from_millis(600){return Ok(());}self.checks.insert("removed_content_script_absent".into(),value.get("strideContent").is_none());self.stage=9;self.enumerate(0)?;}
                _=>{}
            }
        }
        Event::Changed(label,ok)=>{if !ok{return Err(format!("Native extension operation failed: {label}"));}match label{"disabled"=>self.navigate(5,&format!("{URL}?disabled"))?,"enabled"=>self.navigate(7,&format!("{URL}?enabled"))?,"removed"=>self.navigate(8,&format!("{URL}?removed"))?,_=>{}}}
    }Ok(())}
}
impl ApplicationHandler<Event> for Probe{
    fn resumed(&mut self,el:&ActiveEventLoop){if self.window.is_none(){if let Err(error)=self.start(el){self.errors.push(error);el.exit();}el.set_control_flow(ControlFlow::WaitUntil(Instant::now()+Duration::from_millis(250)));}}
    fn user_event(&mut self,el:&ActiveEventLoop,event:Event){if let Err(error)=self.handle(el,event){self.errors.push(error);el.exit();}if self.stage==10&&self.checks.len()==8{el.exit();}}
    fn new_events(&mut self,el:&ActiveEventLoop,cause:StartCause){if matches!(cause,StartCause::ResumeTimeReached{..}){if self.started.elapsed()>Duration::from_secs(35){self.errors.push("Native extension acceptance timed out; missing APIs are not treated as supported".into());el.exit();return;}if self.ready[0]&&matches!(self.stage,2|4|5|7|8|11)&&Instant::now()>=self.next_poll{self.next_poll=Instant::now()+Duration::from_millis(300);if let Err(error)=self.poll(0){self.errors.push(error);el.exit();}}el.set_control_flow(ControlFlow::WaitUntil(Instant::now()+Duration::from_millis(250)));}}
    fn window_event(&mut self,el:&ActiveEventLoop,_:winit::window::WindowId,event:WindowEvent){if matches!(event,WindowEvent::CloseRequested){self.errors.push("Acceptance window closed before completion".into());el.exit();}}
}
fn main(){
    let result=(||->Result<bool,String>{
        let root=std::env::args().find_map(|a|a.strip_prefix("--fixture=").map(PathBuf::from)).ok_or("Pass --fixture=<new workspace extension-acceptance-ID> (and --restart for phase two)")?;
        let base=std::env::current_dir().map_err(|_|"Workspace unavailable")?.join("build-tools").canonicalize().map_err(|_|"build-tools unavailable")?;
        let name=root.file_name().and_then(|n|n.to_str()).and_then(|n|n.strip_prefix("extension-acceptance-")).ok_or("Invalid synthetic fixture name")?;
        if name.len()!=32||!name.bytes().all(|c|c.is_ascii_hexdigit())||root.parent().and_then(|p|p.canonicalize().ok())!=Some(base){return Err("Fixture must be a new direct child of workspace build-tools".into());}
        let restart=std::env::args().any(|a|a=="--restart");
        let id=if restart {let meta=std::fs::symlink_metadata(&root).map_err(|_|"Install fixture does not exist")?;use std::os::windows::fs::MetadataExt;if !meta.is_dir()||meta.file_attributes()&0x400!=0{return Err("Redirected fixture rejected".into());}std::fs::read_to_string(root.join("installed-id.txt")).map_err(|_|"No synthetic installation identity")?}else{std::fs::create_dir(&root).map_err(|_|"Fixture must be new; no data overwritten")?;String::new()};
        let event_loop=EventLoop::<Event>::with_user_event().build().map_err(|_|"Cannot create native event loop")?;
        let marker=if restart{std::fs::read_to_string(root.join("stored-marker.txt")).map_err(|_|"Install phase recorded no storage marker")?}else{String::new()};
        let mut probe=Probe{root:root.clone(),restart,proxy:event_loop.create_proxy(),window:None,contexts:Vec::new(),views:Vec::new(),extension:Default::default(),id,marker,navigated:Instant::now(),stage:0,ready:[false;3],checks:BTreeMap::new(),errors:Vec::new(),started:Instant::now(),next_poll:Instant::now()};
        if event_loop.run_app(&mut probe).is_err(){probe.errors.push("Native event loop failed".into());}
        probe.extension.borrow_mut().take();probe.views.clear();probe.contexts.clear();probe.window.take();
        let expected=if restart{13}else{8};let passed=probe.errors.is_empty()&&probe.checks.len()==expected&&probe.checks.values().all(|value|*value);
        let report=json!({"passed":passed,"phase":if restart{"restart"}else{"install"},"checks":probe.checks,"errors":probe.errors,"scope":"Real WebView2 MV3 installation, scoped content script, runtime messaging, background worker, local storage and options page. Synthetic local HTTPS only; no browser-action UI or Chrome Web Store compatibility claim.","artifacts":root});
        std::fs::write(root.join(if restart{"restart-result.json"}else{"install-result.json"}),report.to_string()).map_err(|_|"Cannot save native report")?;println!("{report}");Ok(passed)
    })();
    match result{Ok(true)=>{},Ok(false)=>std::process::exit(1),Err(error)=>{eprintln!("{error}");std::process::exit(1);}}
}
