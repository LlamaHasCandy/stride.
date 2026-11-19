//! Real WebView2 privacy, suspension, and activity APIs. Unsupported calls fail explicitly.
use serde::{Deserialize, Serialize};
use std::result::Result;
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    rc::Rc,
};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::core::{BOOL, HSTRING, Interface, PWSTR};
use wry::WebViewExtWindows;
#[derive(Clone, Default, Serialize)]
pub struct Capabilities {
    pub tracking: bool,
    pub cookies: bool,
    pub suspension: bool,
    pub memory_target: bool,
    pub clear_data: bool,
}
#[derive(Default)]
struct Activity {
    ready: bool,
    observed: bool,
    requests: HashSet<String>,
    sockets: HashSet<String>,
}
#[derive(Default, Clone)]
pub struct Policy {
    activity: Rc<RefCell<HashMap<u64, Activity>>>,
}
#[derive(Deserialize)]
struct NetworkId {
    #[serde(rename = "requestId")]
    request: Option<String>,
    #[serde(rename = "transportId")]
    transport: Option<String>,
}
impl Policy {
    pub fn watch(&self, view: &wry::WebView, id: u64) -> Result<(), String> {
        self.activity.borrow_mut().insert(id, Activity::default());
        for (event, group, add) in [
            ("Network.requestWillBeSent", 0, true),
            ("Network.loadingFinished", 0, false),
            ("Network.loadingFailed", 0, false),
            ("Network.webSocketCreated", 1, true),
            ("Network.webSocketClosed", 1, false),
            ("Network.webTransportCreated", 1, true),
            ("Network.webTransportClosed", 1, false),
        ] {
            let state = self.activity.clone();
            let receiver = unsafe {
                view.webview()
                    .GetDevToolsProtocolEventReceiver(&HSTRING::from(event))
            }
            .map_err(|_| "Background activity observation is unavailable.")?;
            let mut token = 0;
            unsafe {
                receiver.add_DevToolsProtocolEventReceived(
                    &DevToolsProtocolEventReceivedEventHandler::create(Box::new(move |_, args| {
                        if let Some(args) = args {
                            let mut raw = PWSTR::null();
                            args.ParameterObjectAsJson(&mut raw)?;
                            let body = crate::bridge::take_sensitive(raw);
                            let parsed = serde_json::from_str::<NetworkId>(&body.0);
                            if let Ok(parsed) = parsed {
                                if let Some(activity) = state.borrow_mut().get_mut(&id) {
                                    let set = if group == 0 {
                                        &mut activity.requests
                                    } else {
                                        &mut activity.sockets
                                    };
                                    if let Some(key) = parsed.request.or(parsed.transport) {
                                        if add {
                                            set.insert(key);
                                        } else {
                                            set.remove(&key);
                                        }
                                        if set.len() > 10000 {
                                            set.clear();
                                            activity.ready = false;
                                        }
                                    }
                                }
                            }
                        }
                        Ok(())
                    })),
                    &mut token,
                )
            }
            .map_err(|_| "Background activity observation is unavailable.")?;
        }
        if let Some(activity) = self.activity.borrow_mut().get_mut(&id) {
            activity.observed = true;
        }
        Ok(())
    }
    pub fn network_busy(&self, id: u64) -> Option<bool> {
        self.activity.borrow().get(&id).and_then(|a| {
            a.ready
                .then_some(!a.requests.is_empty() || !a.sockets.is_empty())
        })
    }
    pub fn remove(&self, id: u64) {
        self.activity.borrow_mut().remove(&id);
    }
    pub fn configure(
        &self,
        view: &wry::WebView,
        id: u64,
        privacy: &crate::preferences::Privacy,
        done: impl FnOnce(Result<Capabilities, String>) + 'static,
    ) -> Result<(), String> {
        disable_password_store(view)?;
        let core = view.webview();
        let mut caps = Capabilities::default();
        caps.suspension = core.cast::<ICoreWebView2_3>().is_ok();
        caps.memory_target = core.cast::<ICoreWebView2_19>().is_ok();
        let profile = unsafe { core.cast::<ICoreWebView2_13>().and_then(|v| v.Profile()) };
        if let Ok(profile) = profile {
            caps.clear_data = profile.cast::<ICoreWebView2Profile2>().is_ok();
            if let Ok(p) = profile.cast::<ICoreWebView2Profile3>() {
                let level = match privacy.tracking.as_str() {
                    "off" => COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_NONE,
                    "basic" => COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_BASIC,
                    "strict" => COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_STRICT,
                    _ => COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_BALANCED,
                };
                caps.tracking = unsafe { p.SetPreferredTrackingPreventionLevel(level) }.is_ok();
            }
        }
        if !caps.tracking && privacy.tracking != "balanced" {
            done(Err("This WebView2 runtime cannot apply the selected tracking mode. Choose the engine default before browsing.".into()));
            return Ok(());
        }
        let core = core.clone();
        let state = self.activity.clone();
        let block = privacy.third_party_cookies == "block";
        let dnt = privacy.do_not_track;
        let done = Rc::new(RefCell::new(Some(
            Box::new(done) as Box<dyn FnOnce(Result<Capabilities, String>)>
        )));
        let finished = done.clone();
        call(&core.clone(), "Network.enable", "{}", move |result| {
            if let Some(activity) = state.borrow_mut().get_mut(&id) {
                activity.ready = result.is_ok() && activity.observed;
            }
            if result.is_err() {
                finish(
                    &finished,
                    if block || dnt {
                        Err("The runtime could not apply the requested network privacy controls. No page was loaded.".into())
                    } else {
                        Ok(caps)
                    },
                );
                return;
            }
            let next = core.clone();
            let finished2 = finished.clone();
            let params = serde_json::json!({"enableThirdPartyCookieRestriction":block}).to_string();
            call(
                &core,
                "Network.setCookieControls",
                &params,
                move |cookie_result| {
                    caps.cookies = cookie_result.is_ok();
                    if block && !caps.cookies {
                        finish(&finished2,Err("Third-party cookie blocking is unsupported by this runtime. No page was loaded under an ineffective preference.".into()));
                        return;
                    }
                    let finished3 = finished2.clone();
                    let headers=serde_json::json!({"headers":if dnt{serde_json::json!({"DNT":"1"})}else{serde_json::json!({})}}).to_string();
                    call(&next, "Network.setExtraHTTPHeaders", &headers, move |r| {
                        finish(
                            &finished3,
                            if r.is_err() && dnt {
                                Err("Do Not Track could not be applied by this runtime.".into())
                            } else {
                                Ok(caps)
                            },
                        );
                    });
                },
            );
        });
        Ok(())
    }
}
type Done = Rc<RefCell<Option<Box<dyn FnOnce(Result<Capabilities, String>)>>>>;
fn finish(done: &Done, result: Result<Capabilities, String>) {
    if let Some(callback) = done.borrow_mut().take() {
        callback(result)
    }
}
fn call(
    core: &ICoreWebView2,
    method: &str,
    params: &str,
    callback: impl FnOnce(Result<(), String>) + 'static,
) {
    let callback = Rc::new(RefCell::new(Some(
        Box::new(callback) as Box<dyn FnOnce(Result<(), String>)>
    )));
    let completed = callback.clone();
    let result = unsafe {
        core.CallDevToolsProtocolMethod(
            &HSTRING::from(method),
            &HSTRING::from(params),
            &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |result, _| {
                if let Some(callback) = completed.borrow_mut().take() {
                    callback(
                        result.map_err(|_| "The requested runtime method is unavailable.".into()),
                    );
                }
                Ok(())
            })),
        )
    };
    if result.is_err() {
        if let Some(callback) = callback.borrow_mut().take() {
            callback(Err("The runtime method could not be started.".into()));
        }
    }
}
pub fn disable_password_store(view: &wry::WebView) -> Result<(), String> {
    unsafe {
        let s = view
            .webview()
            .Settings()
            .map_err(|_| "WebView2 settings are unavailable.")?
            .cast::<ICoreWebView2Settings4>()
            .map_err(
                |_| "This runtime cannot disable its parallel password store. Update WebView2.",
            )?;
        s.SetIsPasswordAutosaveEnabled(false)
            .and_then(|_| s.SetIsGeneralAutofillEnabled(false))
            .map_err(|_| "The parallel WebView2 password store could not be disabled.".into())
    }
}
pub fn audio(view: &wry::WebView) -> Option<bool> {
    let v = view.webview().cast::<ICoreWebView2_8>().ok()?;
    let mut value = BOOL(0);
    unsafe { v.IsDocumentPlayingAudio(&mut value) }.ok()?;
    Some(value.as_bool())
}
pub fn suspend(view: &wry::WebView, done: impl FnOnce(bool) + 'static) -> Result<(), String> {
    let v = view
        .webview()
        .cast::<ICoreWebView2_3>()
        .map_err(|_| "Sleeping tabs are unavailable in this runtime.")?;
    unsafe {
        v.TrySuspend(&TrySuspendCompletedHandler::create(Box::new(
            move |result, success| {
                done(result.is_ok() && success);
                Ok(())
            },
        )))
    }
    .map_err(|_| "The tab could not be suspended.".into())
}
pub fn resume(view: &wry::WebView) {
    unsafe {
        if let Ok(v) = view.webview().cast::<ICoreWebView2_3>() {
            let _ = v.Resume();
        }
        if let Ok(v) = view.webview().cast::<ICoreWebView2_19>() {
            let _ = v.SetMemoryUsageTargetLevel(COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL);
        }
    }
}
pub fn low_memory(view: &wry::WebView) {
    unsafe {
        if let Ok(v) = view.webview().cast::<ICoreWebView2_19>() {
            let _ = v.SetMemoryUsageTargetLevel(COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW);
        }
    }
}
pub fn check_sleep(view: &wry::WebView, done: impl FnOnce(bool) + 'static) -> Result<(), String> {
    // Conservatively protect all tabs if this environment has any worker target.
    // This avoids wrapping website Worker APIs or guessing whether background work matters.
    let core = view.webview();
    let next = core.clone();
    unsafe {core.CallDevToolsProtocolMethod(&HSTRING::from("Target.getTargets"),&HSTRING::from("{}"),&CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |result,mut raw|{
        #[derive(Deserialize)]struct Targets{#[serde(rename="targetInfos")]items:Vec<Target>}
        #[derive(Deserialize)]struct Target{#[serde(rename="type")]kind:String}
        let idle=result.is_ok()&&serde_json::from_str::<Targets>(&raw).ok().is_some_and(|targets|!targets.items.iter().any(|t|t.kind.contains("worker")));
        crate::crypto::wipe_string(&mut raw);
        if !idle{done(false);return Ok(())}
        let params=serde_json::json!({"expression":SAFE_TO_SLEEP,"awaitPromise":true,"returnByValue":true,"timeout":1500}).to_string();
        let done=Rc::new(RefCell::new(Some(done)));let completed=done.clone();
        let started=next.CallDevToolsProtocolMethod(&HSTRING::from("Runtime.evaluate"),&HSTRING::from(params),&CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |result,raw| {
            let safe=result.is_ok()&&serde_json::from_str::<serde_json::Value>(&raw).ok().is_some_and(|v|v.get("exceptionDetails").is_none()&&v["result"]["value"]==true);
            if let Some(done)=completed.borrow_mut().take(){done(safe)}Ok(())
        })));
        if started.is_err(){if let Some(done)=done.borrow_mut().take(){done(false)}}Ok(())
    })))}.map_err(|_|"The tab activity check is unavailable.".into())
}
pub fn clear(
    view: &wry::WebView,
    history: bool,
    site: bool,
    cache: bool,
    done: impl FnOnce(Result<(), String>) + 'static,
) -> Result<(), String> {
    let p = unsafe {
        view.webview()
            .cast::<ICoreWebView2_13>()
            .and_then(|v| v.Profile())
            .and_then(|p| p.cast::<ICoreWebView2Profile2>())
    }
    .map_err(|_| "This runtime cannot clear profile browsing data.")?;
    let mut kinds = COREWEBVIEW2_BROWSING_DATA_KINDS(0);
    if history {
        kinds |= COREWEBVIEW2_BROWSING_DATA_KINDS_BROWSING_HISTORY;
    }
    if site {
        kinds |= COREWEBVIEW2_BROWSING_DATA_KINDS_COOKIES
            | COREWEBVIEW2_BROWSING_DATA_KINDS_ALL_DOM_STORAGE
            | COREWEBVIEW2_BROWSING_DATA_KINDS_SERVICE_WORKERS;
    }
    if cache {
        kinds |= COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE
            | COREWEBVIEW2_BROWSING_DATA_KINDS_CACHE_STORAGE;
    }
    unsafe {
        p.ClearBrowsingData(
            kinds,
            &ClearBrowsingDataCompletedHandler::create(Box::new(move |r| {
                done(r.map_err(|_| "WebView2 did not finish clearing the selected data.".into()));
                Ok(())
            })),
        )
    }
    .map_err(|_| "The browsing-data operation could not be started.".into())
}
/// Protection is conservative: frames, service workers, live media, and edited forms are never auto-slept.
pub const SAFE_TO_SLEEP: &str = r#"(async()=>{try{if(document.readyState!=='complete'||document.querySelector('iframe,frame,[contenteditable=true]')||navigator.serviceWorker?.controller||!navigator.locks?.query)return false;const locks=await navigator.locks.query();if(locks.held.length||locks.pending.length)return false;for(const e of document.querySelectorAll('audio,video'))if(!e.paused&&!e.ended)return false;for(const e of document.querySelectorAll('input,textarea,select')){if(e===document.activeElement||('defaultValue'in e&&e.value!==e.defaultValue)||('defaultChecked'in e&&e.checked!==e.defaultChecked))return false;if(e.tagName==='SELECT'&&[...e.options].some(o=>o.selected!==o.defaultSelected))return false;}return true;}catch{return false;}})()"#;
