//! Interactive, synthetic vault -> Windows verification -> isolated-world form acceptance.
//! The test intentionally requests two real prompts: cancel the first, approve the second.
use crate::{crypto, credentials, credential_session, developer_tools, vault_worker::{Job, Reply, Worker}};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::PathBuf, time::{Duration, Instant}};
use windows::core::{HSTRING, Interface};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use winit::{application::ApplicationHandler, event::{StartCause, WindowEvent}, event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy}, raw_window_handle::{HasWindowHandle, RawWindowHandle}, window::Window};
use wry::{WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows};
const ORIGIN: &str = "https://stride-vault-acceptance.test";
const URL: &str = "https://stride-vault-acceptance.test/login.html";
const OTHER: &str = "https://other-vault-acceptance.test/login.html";
const USER: &str = "Synthetic account";
const PASSWORD: &str = "Stride-synthetic-integration-only";
enum Event { Loaded(bool,i32), Notice(String,crypto::Secret), Worker(Reply), Query(String,Result<Value,String>) }
struct Probe {
    root:PathBuf, proxy:EventLoopProxy<Event>, window:Option<Window>, context:Option<WebContext>, view:Option<WebView>,
    session:Option<credential_session::Session>, worker:Option<Worker>, request:Option<credentials::Request>,
    checks:BTreeMap<String,bool>, errors:Vec<String>, stage:u8, id:i64, started:Instant,
}
impl Probe {
    fn query(&self,label:&str,expression:&str)->Result<(),String> {
        let proxy=self.proxy.clone();let label=label.to_owned();
        developer_tools::request(self.view.as_ref().ok_or("No fixture WebView")?,"Runtime.evaluate",json!({"expression":expression,"returnByValue":true}),move|result|{let _=proxy.send_event(Event::Query(label,result));})
    }
    fn start(&mut self,el:&ActiveEventLoop)->Result<(),String> {
        let www=self.root.join("www");std::fs::create_dir(&www).map_err(|_|"Could not create synthetic fixture")?;
        std::fs::write(www.join("login.html"),r#"<!doctype html><meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; form-action 'none'; connect-src 'none'"><title>Stride synthetic Windows verification test</title><style>body{margin:24px;background:#101722;color:#edf5ff;font:16px system-ui}input{display:block;width:260px;height:36px;margin-bottom:12px}button{height:32px}p{max-width:600px}</style><form id="form"><input id="user" autocomplete="username" aria-label="Synthetic username"><input id="password" type="password" autocomplete="current-password" aria-label="Synthetic password"><button>Sign in (synthetic only)</button></form><p>This uses a fresh synthetic profile. Cancel the FIRST Windows verification prompt. Approve the SECOND prompt using your normal Windows Hello/PIN. Stride never receives your PIN.</p><script>form.onsubmit=e=>{e.preventDefault();form.hidden=true;document.body.dataset.submitted='true'}</script>"#).map_err(|_|"Could not write synthetic fixture")?;
        let window=el.create_window(Window::default_attributes().with_title("Stride acceptance: CANCEL first verification; APPROVE second").with_inner_size(winit::dpi::LogicalSize::new(720.,500.))).map_err(|_|"Could not open acceptance window")?;
        let owner=match window.window_handle().map_err(|_|"Window handle unavailable")?.as_raw(){RawWindowHandle::Win32(handle)=>handle.hwnd.get(),_=>return Err("Windows HWND is required".into())};
        let proxy=self.proxy.clone();self.worker=Some(Worker::new(self.root.join("Profile"),Vec::new(),owner,move|reply|{let _=proxy.send_event(Event::Worker(reply));})?);
        let mut context=WebContext::new(Some(self.root.join("WebView2")));
        let view=WebViewBuilder::new_with_web_context(&mut context).with_browser_extensions_enabled(false).with_bounds(wry::Rect{position:wry::dpi::LogicalPosition::new(0.,0.).into(),size:wry::dpi::LogicalSize::new(720.,500.).into()}).build_as_child(&window).map_err(|_|"Native fixture renderer could not start")?;
        crate::web_policy::disable_password_store(&view)?;
        let core=view.webview().cast::<ICoreWebView2_3>().map_err(|_|"Virtual-host mapping API unavailable")?;
        for host in ["stride-vault-acceptance.test","other-vault-acceptance.test"] { unsafe{core.SetVirtualHostNameToFolderMapping(&HSTRING::from(host),&HSTRING::from(www.to_string_lossy().as_ref()),COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_DENY_CORS)}.map_err(|_|"Could not map synthetic HTTPS fixture")?; }
        let proxy=self.proxy.clone();crate::bridge::observe_navigation(&view,move|ok,status|{let _=proxy.send_event(Event::Loaded(ok,status));})?;
        view.load_url(URL).map_err(|_|"Could not navigate synthetic fixture")?;self.window=Some(window);self.view=Some(view);self.context=Some(context);Ok(())
    }
    fn submit(&self,job:Job)->Result<(),String>{self.worker.as_ref().ok_or("Missing synthetic worker")?.submit(job)}
    fn next_origin(&mut self)->Result<(),String>{self.stage=8;self.view.as_ref().unwrap().load_url(OTHER).map_err(|_|"Could not test origin change".into())}
    fn handle(&mut self,el:&ActiveEventLoop,event:Event)->Result<(),String> {
        match event {
            Event::Loaded(ok,status)=>{
                if !ok {return Err(format!("Synthetic HTTPS rendering failed (runtime status {status}); authentication was not accepted"));}
                if self.stage==0 {
                    self.stage=1;let proxy=self.proxy.clone();self.session=Some(credential_session::Session::start(self.view.as_ref().unwrap(),URL,true,true,move|epoch,notice|{let _=proxy.send_event(Event::Notice(epoch,notice));})?);
                } else if self.stage==8 {
                    self.checks.insert("filled_session_rejects_different_origin".into(),!self.session.as_ref().is_some_and(|s|s.current(self.view.as_ref().unwrap())));el.exit();
                }
            }
            Event::Notice(epoch,payload)=>{
                let notice:credentials::Notice=serde_json::from_str(&payload.0).map_err(|_|"Invalid synthetic form notice")?;
                let session=self.session.as_ref().ok_or("Notice without a session")?;
                if session.epoch!=epoch||notice.origin!=ORIGIN {return Err("Synthetic form notice crossed its document boundary".into());}
                match notice.kind.as_str() {
                    "ready" if self.stage==1=>{self.stage=2;self.submit(Job::CaptureSave(ORIGIN.into(),USER.into(),crypto::Secret(PASSWORD.into())))?;}
                    "focus" if self.stage==3=>{
                        self.checks.insert("focus_notice_contains_no_password".into(),notice.password.0.is_empty());
                        let request=credentials::Request{tab:1,epoch,form:notice.form,origin:ORIGIN.into(),token:crypto::id()?};self.request=Some(request.clone());self.stage=4;
                        self.submit(Job::Fill(request,self.id))?;
                    }
                    "submitted" if self.stage==7=>{
                        self.checks.insert("explicit_submission_captured_expected_synthetic_only".into(),notice.username==USER&&notice.password.0==PASSWORD);
                        self.submit(Job::CaptureSave(notice.origin,notice.username,notice.password))?;
                    }
                    "form-gone" if self.stage==7=>{self.checks.insert("submitted_form_disappearance_observed".into(),true);if self.checks.get("submitted_capture_saved_by_production_worker")==Some(&true){self.next_origin()?;}}
                    _=>{}
                }
            }
            Event::Worker(reply)=>match reply {
                Reply::Ready{rows,message,..} if !message.is_empty()&&self.stage==2=>{
                    if rows.len()!=1||rows[0].site!=ORIGIN{return Err("Synthetic capture save failed".into());}
                    self.id=rows[0].id;self.checks.insert("production_worker_saved_profile_credential".into(),true);self.stage=3;
                    let proxy=self.proxy.clone();developer_tools::request(self.view.as_ref().unwrap(),"Input.dispatchMouseEvent",json!({"type":"mousePressed","button":"left","clickCount":1,"x":60,"y":40}),move|result|{let _=proxy.send_event(Event::Query("pressed".into(),result));})?;
                }
                Reply::Error(_) if self.stage==4=>{
                    self.checks.insert("first_verification_withheld_password".into(),true);self.query("cancelled","user.value===''&&password.value===''&&document.body.dataset.submitted!=='true'")?;
                }
                Reply::Fill(request,username,password) if self.stage==5=>{
                    let pending=self.request.as_ref().ok_or("Missing fill request")?;let session=self.session.as_ref().ok_or("Missing form session")?;
                    if request.token!=pending.token||request.epoch!=session.epoch||request.origin!=ORIGIN||!session.current(self.view.as_ref().unwrap())||username!=USER||password.0!=PASSWORD{return Err("Verified disclosure did not match the current exact-origin request".into());}
                    self.checks.insert("second_verification_released_expected_synthetic_only".into(),true);self.stage=6;let proxy=self.proxy.clone();session.fill(&request.form,&username,&password.0,move|result|{let _=proxy.send_event(Event::Query("fill".into(),result));})?;
                }
                Reply::Fill(..) if self.stage==4=>return Err("The FIRST verification was approved; cancel it to test the denial path".into()),
                Reply::Error(_)|Reply::Locked(_)=>return Err("Native verification/vault operation failed; no password or verification details were logged".into()),
                Reply::Ready{message,..} if self.stage==7&&!message.is_empty()=>{
                    self.checks.insert("submitted_capture_saved_by_production_worker".into(),true);if self.checks.get("submitted_form_disappearance_observed")==Some(&true){self.next_origin()?;}
                }
                _=>{}
            },
            Event::Query(label,result)=>{
                let result=result?;if result.get("exceptionDetails").is_some(){return Err("Synthetic expression failed".into());}let value=&result["result"]["value"];
                match label.as_str(){
                    "pressed"=>{developer_tools::request(self.view.as_ref().unwrap(),"Input.dispatchMouseEvent",json!({"type":"mouseReleased","button":"left","clickCount":1,"x":60,"y":40}),|_|{})?;}
                    "cancelled"=>{if *value!=true{return Err("Denied verification modified the login form".into());}self.checks.insert("denied_verification_leaves_form_empty".into(),true);self.stage=5;self.window.as_ref().unwrap().set_title("Stride acceptance: APPROVE this verification");self.submit(Job::Fill(self.request.as_ref().unwrap().clone(),self.id))?;}
                    "fill"=>{self.checks.insert("isolated_world_acknowledged_verified_fill".into(),*value==true);self.query("fields","({user:user.value==='Synthetic account',password:password.value==='Stride-synthetic-integration-only',notSubmitted:document.body.dataset.submitted!=='true',hidden:typeof globalThis.__strideCredentialAgent==='undefined'})")?;}
                    "fields"=>{
                        for (name,key) in [("verified_username_filled","user"),("verified_password_filled","password"),("autofill_did_not_submit","notSubmitted"),("isolated_agent_hidden_from_page","hidden")] {self.checks.insert(name.into(),value[key]==true);}
                        self.stage=7;self.query("submit-position","(()=>{const r=form.querySelector('button').getBoundingClientRect();return {x:r.x+r.width/2,y:r.y+r.height/2}})()")?;
                    }
                    "submit-position"=>{for kind in ["mousePressed","mouseReleased"]{developer_tools::request(self.view.as_ref().unwrap(),"Input.dispatchMouseEvent",json!({"type":kind,"button":"left","clickCount":1,"x":value["x"],"y":value["y"]}),|_|{})?;}}
                    _=>{}
                }
            }
        } Ok(())
    }
}
impl ApplicationHandler<Event> for Probe {
    fn resumed(&mut self,el:&ActiveEventLoop){if self.window.is_none(){if let Err(error)=self.start(el){self.errors.push(error);el.exit();}el.set_control_flow(ControlFlow::WaitUntil(self.started+Duration::from_secs(240)));}}
    fn user_event(&mut self,el:&ActiveEventLoop,event:Event){if let Err(error)=self.handle(el,event){self.errors.push(error);el.exit();}}
    fn new_events(&mut self,el:&ActiveEventLoop,cause:StartCause){if matches!(cause,StartCause::ResumeTimeReached{..}){self.errors.push("Interactive acceptance timed out; no pass inferred".into());el.exit();}}
    fn window_event(&mut self,el:&ActiveEventLoop,_:winit::window::WindowId,event:WindowEvent){if matches!(event,WindowEvent::CloseRequested){self.errors.push("Acceptance window closed before completion".into());el.exit();}}
}
pub fn run(root:PathBuf)->Result<(),String> {
    crate::import_acceptance::new_fixture(&root,"credential-acceptance-")?;
    let event_loop=EventLoop::<Event>::with_user_event().build().map_err(|_|"Could not start native acceptance event loop")?;
    let mut probe=Probe{root:root.clone(),proxy:event_loop.create_proxy(),window:None,context:None,view:None,session:None,worker:None,request:None,checks:BTreeMap::new(),errors:Vec::new(),stage:0,id:0,started:Instant::now()};
    if event_loop.run_app(&mut probe).is_err(){probe.errors.push("Native event loop failed".into());}
    probe.session.take();probe.worker.take();probe.view.take();probe.context.take();probe.window.take();
    if probe.stage==8 {let persisted=crate::vault::Vault::open(&root.join("Profile")).and_then(|v|v.get(probe.id)).is_ok_and(|r|r.site==ORIGIN&&r.username==USER&&r.password.0==PASSWORD);probe.checks.insert("saved_credential_survives_worker_restart".into(),persisted);}
    let passed=probe.stage==8&&probe.errors.is_empty()&&probe.checks.len()==15&&probe.checks.values().all(|value|*value);
    let report=json!({"passed":passed,"checks":probe.checks,"errors":probe.errors,"authenticationPromptTested":probe.checks.get("second_verification_released_expected_synthetic_only")==Some(&true),"scope":"Interactive production vault worker and actual Windows verification (first denied, second approved), isolated-world HTTPS fill and submission capture, synthetic data only. Does not test the complete browser save/account-selection UI or arbitrary live login forms.","artifacts":root});
    std::fs::write(root.join("result.json"),report.to_string()).map_err(|_|"Could not save interactive acceptance report")?;println!("{report}");if passed{Ok(())}else{Err("Interactive credential acceptance failed".into())}
}
