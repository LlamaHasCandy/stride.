use serde_json::{Value, json};
use std::result::Result;
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::core::{BOOL, HSTRING, Interface, PWSTR};
use wry::WebViewExtWindows;
type Pending = HashMap<
    u64,
    (
        ICoreWebView2PermissionRequestedEventArgs,
        ICoreWebView2Deferral,
    ),
>;
#[derive(Default, Clone)]
pub struct Native {
    pending: Rc<RefCell<Pending>>,
    next: Rc<Cell<u64>>,
    rules: Rc<RefCell<HashMap<String, String>>>,
    extensions: Rc<RefCell<HashMap<String, ICoreWebView2BrowserExtension>>>,
    downloads: Rc<RefCell<HashMap<String, ICoreWebView2DownloadOperation>>>,
}
impl Native {
    pub fn page_source(view:&wry::WebView,done:impl FnOnce(Result<String,String>)+'static)->Result<(),String>{
        let core=view.webview();let next=core.clone();
        let callback=Rc::new(RefCell::new(Some(done)));let completed=callback.clone();
        unsafe{core.CallDevToolsProtocolMethod(&HSTRING::from("Page.getFrameTree"),&HSTRING::from("{}"),&CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move|result,raw|{
            let parsed=if result.is_ok(){serde_json::from_str::<Value>(&raw).ok()}else{None};
            let frame=parsed.as_ref().and_then(|v|v.get("frameTree")).and_then(|v|v.get("frame"));
            let Some(frame)=frame else{if let Some(done)=completed.borrow_mut().take(){done(Err("Page source is unavailable for this document.".into()));}return Ok(())};
            let params=json!({"frameId":frame["id"],"url":frame["url"]}).to_string();let finished=completed.clone();
            let started=next.CallDevToolsProtocolMethod(&HSTRING::from("Page.getResourceContent"),&HSTRING::from(params),&CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move|result,raw|{
                let result=(||{if result.is_err(){return Err("The runtime could not read this page's source.".into());}let body:Value=serde_json::from_str(&raw).map_err(|_|"The page source response was invalid.")?;let text=body["content"].as_str().ok_or("Page source is unavailable.")?;
                    if text.len()>8_000_000{return Err("This page exceeds the 8 MB source viewer limit.".into());}
                    if body["base64Encoded"]==true{use base64::Engine;let bytes=base64::engine::general_purpose::STANDARD.decode(text).map_err(|_|"The page source could not be decoded.")?;Ok(String::from_utf8_lossy(&bytes).into_owned())}else{Ok(text.to_owned())}
                })();if let Some(done)=finished.borrow_mut().take(){done(result);}Ok(())
            })));
            if started.is_err(){if let Some(done)=completed.borrow_mut().take(){done(Err("The page source request could not start.".into()));}}Ok(())
        })))}.map_err(|e|e.to_string())
    }
    /// Read the current WebView2 favicon URI and watch subsequent favicon changes.
    /// The URI comes from Chromium's favicon service (including declared link rel icons).
    pub fn observe_favicon(view: &wry::WebView, changed: impl Fn(String) + 'static) -> Result<(), String> {
        use webview2_com::{FaviconChangedEventHandler, take_pwstr};
        let core = view.webview().cast::<ICoreWebView2_15>()
            .map_err(|e| format!("This WebView2 runtime does not expose favicon events: {e}"))?;
        let read_uri = |core: &ICoreWebView2_15| -> Result<String, String> {
            let mut uri = PWSTR::null();
            unsafe { core.FaviconUri(&mut uri) }.map_err(|e| e.to_string())?;
            Ok(take_pwstr(uri))
        };
        if let Ok(uri) = read_uri(&core) {
            if !uri.is_empty() { changed(uri); }
        }
        let core_for_event = core.clone();
        let mut token = 0;
        unsafe {
            core.add_FaviconChanged(
                &FaviconChangedEventHandler::create(Box::new(move |_, _| {
                    let mut uri = PWSTR::null();
                    core_for_event.FaviconUri(&mut uri)?;
                    let uri = take_pwstr(uri);
                    if !uri.is_empty() { changed(uri); }
                    Ok(())
                })),
                &mut token,
            )
        }
        .map_err(|e| e.to_string())
    }

    pub fn observe_source(view: &wry::WebView, changed: impl Fn() + 'static) -> Result<(), String> {
        let mut token = 0;
        unsafe {
            view.webview().add_SourceChanged(
                &SourceChangedEventHandler::create(Box::new(move |_, _| {
                    changed();
                    Ok(())
                })),
                &mut token,
            )
        }
        .map_err(|e| e.to_string())
    }
    pub fn attach_downloads(
        &self,
        view: &wry::WebView,
        updated: impl Fn(Value) + 'static,
    ) -> Result<(), String> {
        let storage = self.downloads.clone();
        let next = self.next.clone();
        let updated = Rc::new(updated);
        let mut token = 0;
        unsafe {
            view.webview().cast::<ICoreWebView2_4>().and_then(|v| {
                v.add_DownloadStarting(
                    &DownloadStartingEventHandler::create(Box::new(move |_, args| {
                        if let Some(args) = args {
                            let operation = args.DownloadOperation()?;
                            let id = (next.get() + 1).to_string();
                            next.set(next.get() + 1);
                            storage.borrow_mut().insert(id.clone(), operation.clone());
                            let emit = {
                                let updated = updated.clone();
                                let id = id.clone();
                                Rc::new(move |op: &ICoreWebView2DownloadOperation| {
                                    if let Ok(row) = download_snapshot(&id, op) {
                                        updated(row);
                                    }
                                })
                            };
                            let bytes = emit.clone();
                            let last = Rc::new(Cell::new(std::time::Instant::now()));
                            let mut event_token = 0;
                            operation.add_BytesReceivedChanged(
                                &BytesReceivedChangedEventHandler::create(Box::new(
                                    move |sender, _| {
                                        if last.get().elapsed()
                                            >= std::time::Duration::from_millis(150)
                                        {
                                            last.set(std::time::Instant::now());
                                            if let Some(sender) = sender {
                                                bytes(&sender);
                                            }
                                        }
                                        Ok(())
                                    },
                                )),
                                &mut event_token,
                            )?;
                            let state = emit.clone();
                            let weak = Rc::downgrade(&storage);
                            let finished_id = id.clone();
                            operation.add_StateChanged(
                                &StateChangedEventHandler::create(Box::new(move |sender, _| {
                                    if let Some(sender) = sender {
                                        state(&sender);
                                        let mut state_code = COREWEBVIEW2_DOWNLOAD_STATE::default();
                                        sender.State(&mut state_code)?;
                                        let terminal=download_snapshot(&finished_id,&sender).ok().is_some_and(|row|matches!(row["state"].as_str(),Some("completed"|"cancelled"|"failed")));
                                        if terminal {
                                            if let Some(storage) = weak.upgrade() {
                                                storage.borrow_mut().remove(&finished_id);
                                            }
                                        }
                                    }
                                    Ok(())
                                })),
                                &mut event_token,
                            )?;
                            emit(&operation);
                        }
                        Ok(())
                    })),
                    &mut token,
                )
            })
        }
        .map_err(|e| e.to_string())
    }
    pub fn control_download(&self, id: &str, action: &str) -> Result<(), String> {
        let op = self
            .downloads
            .borrow()
            .get(id)
            .cloned()
            .ok_or("Download is no longer active.")?;
        unsafe {
            match action {
                "pause" => op.Pause(),
                "resume" => op.Resume(),
                _ => op.Cancel(),
            }
        }
        .map_err(|e| e.to_string())
    }
    pub fn rules(&self, entries: &[crate::profile::SitePermission]) {
        *self.rules.borrow_mut() = entries
            .iter()
            .map(|p| (format!("{}|{}", p.origin, p.kind), p.decision.clone()))
            .collect();
    }
    pub fn attach(
        &self,
        view: &wry::WebView,
        permission: impl Fn(u64, String, String) + 'static,
        focus: impl Fn() + 'static,
        command: impl Fn(String) + 'static,
    ) -> Result<(), String> {
        let pending = self.pending.clone();
        let next = self.next.clone();
        let rules = self.rules.clone();
        let mut token = 0;
        unsafe {
            view.webview()
                .add_PermissionRequested(
                    &PermissionRequestedEventHandler::create(Box::new(move |_, args| {
                        if let Some(args) = args {
                            if let Ok(args3) =
                                args.cast::<ICoreWebView2PermissionRequestedEventArgs3>()
                            {
                                let _ = args3.SetSavesInProfile(false);
                            }
                            let mut uri = PWSTR::null();
                            args.Uri(&mut uri)?;
                            let uri = take_pwstr(uri);
                            let origin = url::Url::parse(&uri)
                                .map(|u| u.origin().ascii_serialization())
                                .unwrap_or_default();
                            let mut kind = COREWEBVIEW2_PERMISSION_KIND::default();
                            args.PermissionKind(&mut kind)?;
                            let label = match kind {
                                COREWEBVIEW2_PERMISSION_KIND_CAMERA => "Camera",
                                COREWEBVIEW2_PERMISSION_KIND_MICROPHONE => "Microphone",
                                COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION => "Location",
                                COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS => "Notifications",
                                COREWEBVIEW2_PERMISSION_KIND_CLIPBOARD_READ => "Clipboard",
                                COREWEBVIEW2_PERMISSION_KIND_AUTOPLAY => "Autoplay",
                                COREWEBVIEW2_PERMISSION_KIND_FILE_READ_WRITE => "File access",
                                COREWEBVIEW2_PERMISSION_KIND_LOCAL_FONTS => "Local fonts",
                                COREWEBVIEW2_PERMISSION_KIND_MIDI_SYSTEM_EXCLUSIVE_MESSAGES => {
                                    "MIDI devices"
                                }
                                COREWEBVIEW2_PERMISSION_KIND_MULTIPLE_AUTOMATIC_DOWNLOADS => {
                                    "Multiple downloads"
                                }
                                COREWEBVIEW2_PERMISSION_KIND_OTHER_SENSORS => "Motion sensors",
                                COREWEBVIEW2_PERMISSION_KIND_WINDOW_MANAGEMENT => {
                                    "Window placement"
                                }
                                _ => {
                                    args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)?;
                                    return Ok(());
                                }
                            }
                            .to_string();
                            if let Some(decision) = rules.borrow().get(&format!("{origin}|{label}"))
                            {
                                args.SetState(if decision == "allow" {
                                    COREWEBVIEW2_PERMISSION_STATE_ALLOW
                                } else {
                                    COREWEBVIEW2_PERMISSION_STATE_DENY
                                })?;
                            } else if origin.starts_with("https://")
                                || origin.starts_with("http://")
                            {
                                let id = next.get() + 1;
                                next.set(id);
                                let deferral = args.GetDeferral()?;
                                pending.borrow_mut().insert(id, (args, deferral));
                                permission(id, origin, label);
                            } else {
                                args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)?;
                            }
                        }
                        Ok(())
                    })),
                    &mut token,
                )
                .map_err(|e| e.to_string())?;
            view.controller()
                .add_GotFocus(
                    &FocusChangedEventHandler::create(Box::new(move |_, _| {
                        focus();
                        Ok(())
                    })),
                    &mut token,
                )
                .map_err(|e| e.to_string())?;
            view.controller()
                .add_AcceleratorKeyPressed(
                    &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
                        use windows::Win32::UI::Input::KeyboardAndMouse::{
                            GetKeyState, VK_CONTROL, VK_MENU, VK_SHIFT,
                        };
                        if let Some(args) = args {
                            let mut kind = COREWEBVIEW2_KEY_EVENT_KIND::default();
                            args.KeyEventKind(&mut kind)?;
                            if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                                && kind != COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN
                            {
                                return Ok(());
                            }
                            let mut key=0;args.VirtualKey(&mut key)?;
                            if key==123&&GetKeyState(VK_MENU.0 as i32)>=0{args.SetHandled(true)?;command("devtools".into());return Ok(());}
                            if GetKeyState(VK_CONTROL.0 as i32) >= 0
                                || GetKeyState(VK_MENU.0 as i32) < 0
                            {
                                return Ok(());
                            }
                            let shift = GetKeyState(VK_SHIFT.0 as i32) < 0;
                            let name = match key {
                                76 => "focus_address",
                                84 => {
                                    if shift {
                                        "reopen"
                                    } else {
                                        "new_tab"
                                    }
                                }
                                87 => "close_active",
                                72 => "history",
                                188 => "settings",
                                68 => "bookmark",
                                70 => "find",
                                80 => {
                                    if shift {
                                        "command"
                                    } else {
                                        "print"
                                    }
                                }
                                78 if shift => "private",
                                73 if shift => "devtools",
                                187 | 107 => "zoom_in",
                                189 | 109 => "zoom_out",
                                48 => "zoom_reset",
                                9 => {
                                    if shift {
                                        "previous_tab"
                                    } else {
                                        "next_tab"
                                    }
                                }
                                49 => "tab_1",
                                50 => "tab_2",
                                51 => "tab_3",
                                52 => "tab_4",
                                53 => "tab_5",
                                54 => "tab_6",
                                55 => "tab_7",
                                56 => "tab_8",
                                57 => "tab_9",
                                82 => "reload",
                                _ => "",
                            };
                            if !name.is_empty() {
                                args.SetHandled(true)?;
                                command(name.into());
                            }
                        }
                        Ok(())
                    })),
                    &mut token,
                )
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }
    pub fn permission(&self, id: u64, allow: bool) {
        if let Some((args, deferral)) = self.pending.borrow_mut().remove(&id) {
            unsafe {
                let _ = args.SetState(if allow {
                    COREWEBVIEW2_PERMISSION_STATE_ALLOW
                } else {
                    COREWEBVIEW2_PERMISSION_STATE_DENY
                });
                let _ = deferral.Complete();
            }
        }
    }
    pub fn cancel_permissions(&self) {
        let ids: Vec<_> = self.pending.borrow().keys().copied().collect();
        for id in ids {
            self.permission(id, false);
        }
    }
    pub fn downloads(view: &wry::WebView) -> Result<(), String> {
        unsafe {
            view.webview()
                .cast::<ICoreWebView2_9>()
                .and_then(|v| v.OpenDefaultDownloadDialog())
        }
        .map_err(|e| e.to_string())
    }
    pub fn extensions(
        &self,
        view: &wry::WebView,
        done: impl FnOnce(Result<Value, String>) + 'static,
    ) -> Result<(), String> {
        let storage = self.extensions.clone();
        let profile = unsafe {
            view.webview()
                .cast::<ICoreWebView2_13>()
                .and_then(|v| v.Profile())
                .and_then(|p| p.cast::<ICoreWebView2Profile7>())
        }
        .map_err(|e| format!("Extension management is unavailable: {e}"))?;
        unsafe{profile.GetBrowserExtensions(&ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move |result,list|{
            let result=(||{result?;let mut rows=vec![];storage.borrow_mut().clear();if let Some(list)=list{let mut count=0;list.Count(&mut count)?;for index in 0..count{let item=list.GetValueAtIndex(index)?;let mut id=PWSTR::null();let mut name=PWSTR::null();let mut enabled=BOOL::default();item.Id(&mut id)?;item.Name(&mut name)?;item.IsEnabled(&mut enabled)?;let id=take_pwstr(id);rows.push(json!({"id":id,"name":take_pwstr(name),"enabled":enabled.as_bool()}));storage.borrow_mut().insert(id,item);}}Ok::<_,windows::core::Error>(json!(rows))})();done(result.map_err(|e|e.to_string()));Ok(())
        })))}.map_err(|e|e.to_string())
    }
    pub fn install_extension(
        view: &wry::WebView,
        path: &str,
        done: impl FnOnce(Result<String, String>) + 'static,
    ) -> Result<(), String> {
        let path = std::path::Path::new(path)
            .canonicalize()
            .map_err(|e| e.to_string())?;
        if !path.join("manifest.json").is_file() {
            return Err("Choose an unpacked extension folder containing manifest.json.".into());
        }
        let profile = unsafe {
            view.webview()
                .cast::<ICoreWebView2_13>()
                .and_then(|v| v.Profile())
                .and_then(|p| p.cast::<ICoreWebView2Profile7>())
        }
        .map_err(|e| e.to_string())?;
        unsafe {
            profile.AddBrowserExtension(
                &HSTRING::from(path.to_string_lossy().as_ref()),
                &ProfileAddBrowserExtensionCompletedHandler::create(Box::new(move |result, extension| {
                    done((||{result.map_err(|e|e.to_string())?;let extension=extension.ok_or("The runtime did not return an installed extension.")?;let mut id=PWSTR::null();extension.Id(&mut id).map_err(|e|e.to_string())?;Ok(take_pwstr(id))})());
                    Ok(())
                })),
            )
        }
        .map_err(|e| e.to_string())
    }
    pub fn change_extension(
        &self,
        id: &str,
        action: &str,
        done: impl FnOnce(Result<(), String>) + 'static,
    ) -> Result<(), String> {
        let extension = self
            .extensions
            .borrow()
            .get(id)
            .cloned()
            .ok_or("Extension not found; refresh the list.")?;
        unsafe {
            if action == "remove" {
                extension.Remove(&BrowserExtensionRemoveCompletedHandler::create(Box::new(
                    move |r| {
                        done(r.map_err(|e| e.to_string()));
                        Ok(())
                    },
                )))
            } else {
                extension.Enable(
                    action == "enable",
                    &BrowserExtensionEnableCompletedHandler::create(Box::new(move |r| {
                        done(r.map_err(|e| e.to_string()));
                        Ok(())
                    })),
                )
            }
        }
        .map_err(|e| e.to_string())
    }
}
fn download_snapshot(
    id: &str,
    op: &ICoreWebView2DownloadOperation,
) -> windows::core::Result<Value> {
    unsafe {
        let mut url = PWSTR::null();
        let mut path = PWSTR::null();
        let mut total = 0;
        let mut received = 0;
        let mut state = COREWEBVIEW2_DOWNLOAD_STATE::default();
        let mut resume = BOOL::default();
        let mut reason=COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON::default();
        op.Uri(&mut url)?;
        op.ResultFilePath(&mut path)?;
        op.TotalBytesToReceive(&mut total)?;
        op.BytesReceived(&mut received)?;
        op.State(&mut state)?;
        op.CanResume(&mut resume)?;
        let _=op.InterruptReason(&mut reason);let paused=reason==COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_PAUSED;
        let lifecycle=crate::download_state::classify(state==COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED,paused,state==COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED,reason==COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_CANCELED,resume.as_bool());
        Ok(
            json!({"id":id,"url":take_pwstr(url),"path":take_pwstr(path),"total":total,"received":received,"state":lifecycle,"canResume":resume.as_bool()||paused}),
        )
    }
}
