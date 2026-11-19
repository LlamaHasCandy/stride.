//! Native isolated-world acceptance on mapped local HTTPS fixtures. No vault or personal profiles.
#![allow(dead_code)]
#[path="../src/crypto.rs"]mod crypto;
#[path="../src/bridge.rs"]mod bridge;
#[path="../src/credentials.rs"]mod credentials;
#[path="../src/credential_session.rs"]mod credential_session;
#[path="../src/developer_tools.rs"]mod developer_tools;
use std::{collections::BTreeMap,path::PathBuf,time::{Duration,Instant}};
use serde_json::{Value,json};use std::result::Result;
use winit::{application::ApplicationHandler,event::StartCause,event_loop::{ActiveEventLoop,EventLoop,EventLoopProxy,ControlFlow},window::Window};
use wry::{WebView,WebContext,WebViewBuilder,WebViewExtWindows,WebViewBuilderExtWindows};
use windows::core::{HSTRING,Interface};use webview2_com::Microsoft::Web::WebView2::Win32::*;
const URL:&str="https://stride-credential-probe.test/login.html";
const OTHER:&str="https://other-credential-probe.test/login.html";
enum Event{Loaded(bool,i32),Notice(String,crypto::Secret),Query(String,Result<Value,String>)}
struct Probe{root:PathBuf,proxy:EventLoopProxy<Event>,window:Option<Window>,context:Option<WebContext>,view:Option<WebView>,session:Option<credential_session::Session>,checks:BTreeMap<String,bool>,errors:Vec<String>,stage:u8,started:Instant}
impl Probe{
 fn query(&self,label:&str,expression:String)->Result<(),String>{let proxy=self.proxy.clone();let label=label.to_owned();developer_tools::request(self.view.as_ref().ok_or("Missing fixture")?,"Runtime.evaluate",json!({"expression":expression,"returnByValue":true}),move|result|{let _=proxy.send_event(Event::Query(label,result));})}
 fn start(&mut self,event_loop:&ActiveEventLoop)->Result<(),String>{
  let www=self.root.join("www");std::fs::create_dir(&www).map_err(|_|"Could not create local fixture")?;
  std::fs::write(www.join("login.html"),r#"<!doctype html><meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; form-action 'none'; connect-src 'none'"><title>Stride synthetic credential test</title><style>body{margin:24px;font:16px system-ui;background:#101722;color:white}input{display:block;width:260px;height:36px;margin-bottom:12px}</style><form id="form"><input id="user" autocomplete="username"><input id="password" type="password" autocomplete="current-password"><button>Sign in</button></form><script>form.onsubmit=event=>{event.preventDefault();form.hidden=true;document.body.dataset.submitted='true'}</script>"#).map_err(|_|"Could not write local fixture")?;
  let window=event_loop.create_window(Window::default_attributes().with_title("Stride synthetic credential acceptance").with_inner_size(winit::dpi::LogicalSize::new(700.,500.)).with_visible(std::env::args().any(|arg|arg=="--visible"))).map_err(|_|"Could not create test window")?;
  let mut context=WebContext::new(Some(self.root.join("WebView2")));let view=WebViewBuilder::new_with_web_context(&mut context).with_browser_extensions_enabled(false).with_bounds(wry::Rect{position:wry::dpi::LogicalPosition::new(0.,0.).into(),size:wry::dpi::LogicalSize::new(700.,500.).into()}).build_as_child(&window).map_err(|_|"Native fixture renderer could not start")?;
  let core=view.webview().cast::<ICoreWebView2_3>().map_err(|_|"The runtime has no virtual-host mapping API")?;for host in["stride-credential-probe.test","other-credential-probe.test"]{unsafe{core.SetVirtualHostNameToFolderMapping(&HSTRING::from(host),&HSTRING::from(www.to_string_lossy().as_ref()),COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_DENY_CORS)}.map_err(|_|"The local HTTPS fixture could not be mapped")?;}
  let proxy=self.proxy.clone();bridge::observe_navigation(&view,move|ok,status|{let _=proxy.send_event(Event::Loaded(ok,status));})?;view.load_url(URL).map_err(|_|"The fixture could not navigate")?;self.view=Some(view);self.context=Some(context);self.window=Some(window);Ok(())
 }
 fn handle(&mut self,event_loop:&ActiveEventLoop,event:Event)->Result<(),String>{match event{
  Event::Loaded(ok,status)=>{if !ok{return Err(format!("Synthetic HTTPS fixture failed to render: runtime navigation status {status}. No native credential success can be inferred."));}let view=self.view.as_ref().ok_or("Missing fixture")?;let url=view.url().map_err(|_|"Missing fixture URL")?;
   if self.stage==0&&url==URL{self.stage=1;let proxy=self.proxy.clone();self.session=Some(credential_session::Session::start(view,URL,true,true,move|epoch,notice|{let _=proxy.send_event(Event::Notice(epoch,notice));})?);}
   else if self.stage==4&&url==OTHER{self.checks.insert("old_session_refuses_different_origin".into(),!self.session.as_ref().is_some_and(|session|session.current(view)));event_loop.exit();}
  }
  Event::Notice(epoch,payload)=>{let notice:credentials::Notice=serde_json::from_str(&payload.0).map_err(|_|"Invalid synthetic notice")?;let Some(session)=&self.session else{return Err("Notice without a session".into());};if epoch!=session.epoch||notice.origin!="https://stride-credential-probe.test"{return Err("A native notice crossed its assigned document boundary".into());}
   match notice.kind.as_str(){
    "ready" if self.stage==1=>{self.checks.insert("secure_top_level_agent_ready".into(),session.current(self.view.as_ref().unwrap()));let binding=json!(format!("__stride_credentials_{}",session.epoch));self.query("isolation",format!("({{agentHidden:typeof globalThis.__strideCredentialAgent==='undefined',bindingHidden:typeof globalThis[{binding}]==='undefined',secure:isSecureContext}})"))?;}
    "focus" if self.stage==2=>{self.stage=3;self.checks.insert("trusted_focus_metadata_has_no_password".into(),notice.password.0.is_empty()&&notice.username.is_empty());let proxy=self.proxy.clone();session.fill(&notice.form,"Synthetic account","Stride-synthetic-credential-only",move|result|{let _=proxy.send_event(Event::Query("fill".into(),result));})?;}
    "submitted" if self.stage==3=>{self.checks.insert("explicit_submission_captured_synthetic_only".into(),notice.username=="Synthetic account"&&notice.password.0=="Stride-synthetic-credential-only");}
    "form-gone" if self.stage==3=>{self.checks.insert("submitted_form_disappearance_observed".into(),true);self.stage=4;self.view.as_ref().unwrap().load_url(OTHER).map_err(|_|"Origin-change test could not navigate")?;}
    _=>{}
   }
  }
  Event::Query(label,result)=>{let result=result?;if result.get("exceptionDetails").is_some(){return Err(format!("Synthetic native {label} expression failed"));}let value=&result["result"]["value"];match label.as_str(){
   "isolation"=>{for(name,field)in[("isolated_agent_hidden_from_page","agentHidden"),("isolated_binding_hidden_from_page","bindingHidden"),("mapped_fixture_is_secure_context","secure")]{self.checks.insert(name.into(),value[field]==true);}self.stage=2;let proxy=self.proxy.clone();developer_tools::request(self.view.as_ref().unwrap(),"Input.dispatchMouseEvent",json!({"type":"mousePressed","button":"left","clickCount":1,"x":60,"y":40}),move|result|{let _=proxy.send_event(Event::Query("pressed".into(),result));})?;}
   "pressed"=>{developer_tools::request(self.view.as_ref().unwrap(),"Input.dispatchMouseEvent",json!({"type":"mouseReleased","button":"left","clickCount":1,"x":60,"y":40}),|_|{})?;}
   "fill"=>{self.checks.insert("native_isolated_fill_acknowledged".into(),*value==true);self.query("fields","({username:user.value==='Synthetic account',password:password.value==='Stride-synthetic-credential-only',notSubmitted:document.body.dataset.submitted!=='true'})".into())?;}
   "fields"=>{for(name,field)in[("username_field_filled","username"),("password_field_filled","password"),("autofill_never_submitted_form","notSubmitted")]{self.checks.insert(name.into(),value[field]==true);}self.query("submit","form.requestSubmit();true".into())?;}
   _=>{}
  }}}Ok(())}
}
impl ApplicationHandler<Event> for Probe{
 fn resumed(&mut self,event_loop:&ActiveEventLoop){if self.window.is_none(){if let Err(error)=self.start(event_loop){self.errors.push(error);event_loop.exit();}event_loop.set_control_flow(ControlFlow::WaitUntil(self.started+Duration::from_secs(30)));}}
 fn user_event(&mut self,event_loop:&ActiveEventLoop,event:Event){if let Err(error)=self.handle(event_loop,event){self.errors.push(error);event_loop.exit();}}
 fn new_events(&mut self,event_loop:&ActiveEventLoop,cause:StartCause){if matches!(cause,StartCause::ResumeTimeReached{..}){self.errors.push("Native credential fixture timed out; no pass inferred.".into());event_loop.exit();}}
 fn window_event(&mut self,event_loop:&ActiveEventLoop,_:winit::window::WindowId,event:winit::event::WindowEvent){if matches!(event,winit::event::WindowEvent::CloseRequested){self.errors.push("Test window closed before acceptance completed.".into());event_loop.exit();}}
}
fn main(){let root=std::env::current_dir().unwrap().join("build-tools").join(format!("native-credentials-{}",crypto::id().unwrap()));std::fs::create_dir(&root).unwrap();let event_loop=EventLoop::<Event>::with_user_event().build().unwrap();let mut probe=Probe{root:root.clone(),proxy:event_loop.create_proxy(),window:None,context:None,view:None,session:None,checks:BTreeMap::new(),errors:Vec::new(),stage:0,started:Instant::now()};if event_loop.run_app(&mut probe).is_err(){probe.errors.push("Native event loop failed".into());}probe.session.take();probe.view.take();probe.context.take();probe.window.take();let passed=probe.stage==4&&probe.errors.is_empty()&&probe.checks.len()==12&&probe.checks.values().all(|ok|*ok);let report=json!({"passed":passed,"checks":probe.checks,"errors":probe.errors,"authenticationPromptTested":false,"scope":"Real WebView2/CDP isolated-world and local mapped HTTPS form test with synthetic credentials only. Does not test vault integration or Windows verification.","artifacts":root});std::fs::write(root.join("result.json"),report.to_string()).unwrap();println!("{report}");if !passed{std::process::exit(1);}}
