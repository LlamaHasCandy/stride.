#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod bridge;
mod acceptance_fixture;
mod benchmark;
mod chrome_import;
mod clipboard;
mod context_menu;
mod crypto;
mod credentials;
mod credential_session;
mod credential_acceptance;
mod import_acceptance;
mod capture;
mod database;
mod diagnostics;
mod developer_tools;
mod download_state;
mod downloads;
mod extensions;
mod file_dialog;
mod isolation_probe;
mod history_export;
mod lens;
mod model;
mod native;
mod new_tab;
mod themes;
mod navigation_epoch;
mod persistence;
mod password_csv;
mod preferences;
mod private_session;
mod profile;
mod profile_windows;
mod profile_startup;
mod profile_chooser;
mod profiles;
mod reset_startup;
mod resources;
mod security_readiness;
mod sidebar_overlay;
mod spaces;
mod storage_identity;
mod vault;
mod vault_worker;
mod user_verification;
mod web_policy;
mod window_frame;
mod window_requests;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    path::PathBuf,
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalSize, PhysicalSize},
    event::{ElementState, StartCause, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
    keyboard::{KeyCode, ModifiersState, PhysicalKey},
    window::{Window, WindowId},
};
use wry::{
    PageLoadEvent, Rect, WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows,
    WebViewExtWindows,
    dpi::{LogicalPosition, LogicalSize as ViewSize},
};
const SHELL_URL: &str = "http://stride-ui.shell/index.html";
fn trusted_shell_source(source: &str) -> bool {
    source == SHELL_URL
}
#[derive(Default, Deserialize)]
#[serde(default)]
struct Message {
    #[serde(rename = "type")]
    kind: String,
    name: String,
    value: String,
    text: String,
    id: u64,
    other: u64,
    flag: bool,
    username: String,
    password: crypto::Secret,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VaultMetadata {
    site: String,
    username: String,
    #[serde(default)]
    folder: String,
    #[serde(default)]
    notes: Option<String>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct ClearOptions {
    history: bool,
    site: bool,
    cache: bool,
    downloads: bool,
}
enum Event {
    Vault(vault_worker::Reply),
    CredentialMessage(u64,String,crypto::Secret),
    CredentialFilled(String,Result<Value,String>),
    CredentialChecked(String,String,Result<Value,String>),
    Configured(u64, bool, Result<web_policy::Capabilities, String>),
    SleepGuard(u64, bool),
    Suspended(u64, bool),
    Cleared(Result<(), String>),
    NewTabSaved(Result<new_tab::Appearance, String>),
    Persisted(Result<(), String>),
    DownloadProgress(Value),
    Ui(Message),
    PageCommand(u64, Message),
    ShellNavigation(bool, i32),
    ShellLoaded,
    Loading(u64, bool, String),
    Title(u64, String),
    Location(u64),
    Favicon(u64, String),
    PageContext(u64, Value),
    Focus(u64),
    Open(String),
    Download(String, String, bool),
    Permission(u64, String, String, u64),
    Extensions(Result<Value, String>),
    ExtensionReviewed(Result<extensions::Candidate,String>),
    ExtensionInstalled(extensions::Candidate,Result<String,String>),
    ToolResult(u64,u64,String,Result<Value,String>),
    ToolEvent(u64,u64,String,Value),
    LensCaptured(String,u64,Result<Value,String>),
    LensUploaded(String,Result<Value,String>),
    LensNavigation(u64,u64,bool,i32),
    Popup(u64,u64,String),
    BenchmarkNavigation(u64,bool,i32),
    NativeDone(Result<(), String>),
    UiTest(String),
    ImportSources(Vec<chrome_import::Source>),
    ImportProgress(u64,String),
    ImportDone(u64,Result<chrome_import::Batch,String>),
    PageSource(u64,Result<String,String>),
}
struct Page {
    view: WebView,
    zoom: f64,
    last_used: Instant,
    sleeping: bool,
    checking_sleep: bool,
    policy_ready: bool,
    configured_at: Instant,
    navigation_gate: std::rc::Rc<std::cell::Cell<bool>>,
    clip_geometry: (f64, f64, f64),
    clip_top:f64,
    credential_session:Option<credential_session::Session>,
    navigation:std::rc::Rc<std::cell::RefCell<navigation_epoch::Tracker>>,
}
#[derive(Clone, Serialize)]
struct PermissionPrompt {
    id: u64,
    tab: u64,
    origin: String,
    kind: String,
}
struct App {
    proxy: EventLoopProxy<Event>,
    window: Option<Window>,
    frame: Option<window_frame::Frame>,
    context: Option<WebContext>,
    ui_context: Option<WebContext>,
    chrome: Option<WebView>,
    manager: Option<WebView>,
    pages: HashMap<u64, Page>,
    browser: model::Browser,
    profile: profile::Profile,
    private: bool,
    private_dir: Option<PathBuf>,
    writer: Option<persistence::Writer>,
    ready: bool,
    started: Instant,
    modifiers: ModifiersState,
    overlay: bool,
    sidebar_width: f64,
    status: String,
    context_menu: Value,
    context_native: context_menu::Menus,
    source_pages: HashMap<u64,Value>,
    import_state: Value,
    chrome_sources: Vec<chrome_import::Source>,
    import_generation: u64,
    import_cancel: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    native: native::Native,
    prompts: Vec<PermissionPrompt>,
    extensions: Value,
    extension_review: Option<extensions::Candidate>,
    extension_busy: bool,
    developer_tools: Value,
    tool_subscription: Option<developer_tools::Subscription>,
    tool_epoch: u64,
    lens: Value,
    lens_request: Option<lens::Capture>,
    lens_upload: Option<lens::Upload>,
    lens_result:Value,
    benchmark: Option<benchmark::Session>,
    request_poll: Instant,
    active_downloads: Vec<Value>,
    self_test: bool,
    find_open: bool,
    new_tab_busy: bool,
    profile_lease: Option<profiles::Lease>,
    private_session: Option<private_session::Session>,
    vault: Option<vault_worker::Worker>,
    vault_rows: Value,
    vault_error: String,
    vault_open: bool,
    password_import_busy:bool,
    password_import:Value,
    credential_request:Option<credentials::Request>,
    credential_candidate:Option<credentials::Candidate>,
    credential_ui:Value,
    vault_reveal: Option<(i64, u64, u64)>,
    policy: web_policy::Policy,
    capabilities: web_policy::Capabilities,
    hardware_acceleration: bool,
    clearing: usize,
    clearing_error: String,
    closing: bool,
    clear_started: Option<Instant>,
}
impl App {
    fn startup_failure(&mut self, event_loop: &ActiveEventLoop, error: &str) {
        diagnostics::record(error);
        if let Some(benchmark)=&self.benchmark{benchmark.failure(error);}else if self.self_test {
            if let Ok(path) = profile::directory() {
                let _ = std::fs::write(
                    path.join("ui-test-result.json"),
                    json!({"passed":false,"stage":"native startup","error":error}).to_string(),
                );
            }
        } else {
            show_error(error);
        }
        event_loop.exit();
    }
    fn new(proxy: EventLoopProxy<Event>) -> Result<Self, String> {
        let benchmark=benchmark::Session::start()?;
        let private = std::env::args().any(|a| a == "--private");
        let self_test =
            std::env::args().any(|a| a == "--ui-self-test" || a == "--ui-self-test-restart");
        if self_test
            && std::env::var_os("STRIDE_PROFILE_DIR")
                .is_none()
        {
            return Err("UI self-tests require an isolated STRIDE_PROFILE_DIR.".into());
        }
        let mut profile = profile::Profile::load()?;
        let active = profiles::active()?;
        let stale_root = active.root.clone();
        std::thread::spawn(move || private_session::scavenge(&stale_root));
        let profile_lease = if private {
            None
        } else {
            Some(profiles::Lease::acquire(&profiles::lease_path(
                &active.root,
                &active.identity.id,
            )?)?)
        };
        diagnostics::set_enabled(self_test || benchmark.is_some() || (!private && profile.privacy.local_diagnostics));
        if !profile.privacy.validate() {
            profile.privacy = Default::default();
        }
        if !profile.performance.validate() {
            profile.performance = Default::default();
        }
        profile.migrate();
        if !model::valid_color(&profile.preferences.accent) {
            profile.preferences.accent = "#4c6ef5".into();
        }
        if !matches!(
            profile.preferences.layout.as_str(),
            "horizontal" | "vertical"
        ) {
            profile.preferences.layout = "horizontal".into();
        }
        if !matches!(profile.theme.as_str(), "system" | "light" | "dark") {
            profile.theme = "system".into();
        }
        if profile.spaces.is_empty() {
            profile.spaces = profile::Profile::default().spaces;
        }
        let session = if private || !profile.restore || !profile.onboarding_complete {
            model::Session::default()
        } else {
            profile
                .workspace_session
                .clone()
                .unwrap_or_else(|| model::Session {
                    tabs: profile
                        .session
                        .iter()
                        .enumerate()
                        .map(|(i, url)| model::Tab {
                            id: i as u64 + 1,
                            url: url.clone(),
                            ..model::Tab::default()
                        })
                        .collect(),
                    ..model::Session::default()
                })
        };
        if private {
            profile.history.clear();
            profile.downloads.clear();
            profile.passwords.clear();
            profile.session.clear();
            profile.workspace_session = None;
            profile.permissions.clear();
        }
        let mut browser = model::Browser::new(session, &profile.spaces);
        if let Some(url)=std::env::args().find_map(|a|a.strip_prefix("--url=").and_then(window_requests::safe_url)){browser.add(url);}
        if profile.performance.startup_new_tab
            && !private
            && browser
                .tab(browser.session.active)
                .is_some_and(|t| !t.internal())
        {
            browser.add(model::NEW_TAB.into());
        }
        let hardware_acceleration = profile.performance.hardware_acceleration;
        let native = native::Native::default();
        native.rules(&profile.permissions);
        let writer = if private {
            None
        } else {
            let saved = proxy.clone();
            Some(persistence::Writer::new(
                profile::directory()?.join("profile.json"),
                move |result| {
                    if let Err(error) = &result {
                        diagnostics::record(&format!("profile: save failed: {error}"));
                    }
                    let _ = saved.send_event(Event::Persisted(result));
                },
            )?)
        };
        Ok(Self {
            proxy,
            window: None,
            frame: None,
            context: None,
            ui_context: None,
            chrome: None,
            manager: None,
            pages: HashMap::new(),
            browser,
            profile,
            private,
            private_dir: None,
            writer,
            ready: false,
            started: Instant::now(),
            modifiers: ModifiersState::empty(),
            overlay: false,
            sidebar_width: 48.,
            status: String::new(),
            context_menu: Value::Null,
            context_native: Default::default(),
            source_pages: HashMap::new(),
            import_state: json!({"busy":false}),
            chrome_sources: Vec::new(),
            import_generation: 0,
            import_cancel: None,
            native,
            prompts: vec![],
            extensions: json!([]),
            extension_review: None,
            extension_busy: false,
            developer_tools: json!({"dock":null,"target":0,"results":{},"network":[],"console":[]}),
            tool_subscription: None,
            tool_epoch: 0,
            lens: Value::Null,
            lens_request: None,
            lens_upload:None,
            lens_result:Value::Null,
            benchmark,
            request_poll: Instant::now()-Duration::from_secs(10),
            active_downloads: vec![],
            self_test,
            find_open: false,
            new_tab_busy: false,
            profile_lease,
            private_session: None,
            vault: None,
            vault_rows: json!([]),
            vault_error: String::new(),
            vault_open: false,
            password_import_busy:false,
            password_import:Value::Null,
            credential_request:None,credential_candidate:None,credential_ui:Value::Null,
            vault_reveal: None,
            policy: Default::default(),
            capabilities: Default::default(),
            hardware_acceleration,
            clearing: 0,
            clearing_error: String::new(),
            closing: false,
            clear_started: None,
        })
    }
    fn save(&mut self) {
        if self.private {
            return;
        }
        self.profile.workspace_session = Some(self.browser.snapshot());
        self.profile.session = self.browser.user_tabs()
            .map(|t| t.url.clone())
            .collect();
        if let Some(writer) = &self.writer {
            if let Err(error) = writer.queue(self.profile.clone()) {
                self.status = format!("Could not save changes: {error}");
            }
        }
    }
    fn start(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        diagnostics::record("startup: creating native window");
        event_loop.set_control_flow(ControlFlow::WaitUntil(
            self.started + Duration::from_secs(30),
        ));
        let result = (|| -> Result<(), String> {
            let window = event_loop
                .create_window(
                    window_frame::attributes()
                        .with_theme(window_frame::theme(self.profile.browser_theme.mode(&self.profile.theme)))
                        .with_title(if self.private {
                            "Stride â€” Private"
                        } else {
                            "Stride"
                        })
                        .with_inner_size(LogicalSize::new(1280., 850.))
                        .with_min_inner_size(LogicalSize::new(640., 420.))
                        .with_window_icon(
                            winit::window::Icon::from_rgba(
                                include_bytes!("../assets/stride-icon.rgba").to_vec(),
                                48,
                                48,
                            )
                            .ok(),
                        ),
                )
                .map_err(|e| e.to_string())?;
            self.frame = Some(window_frame::Frame::new(&window, self.profile.browser_theme.mode(&self.profile.theme))?);
            if !self.private {
                let active = profiles::active()?;
                profile_windows::register(
                    self.frame.as_ref().unwrap().raw_window(),
                    &active.root,
                    &active.identity.id,
                );
            }
            let root = profile::directory()?;
            let data = if self.private {
                let session = private_session::Session::create(
                    &profiles::active()?.root,
                    &profiles::active()?.identity.id,
                )?;
                let p = session.directory.clone();
                self.private_session = Some(session);
                self.private_dir = Some(p.clone());
                p
            } else {
                root.join("WebView2")
            };
            let ui_data = if self.private {
                data.join("UI")
            } else {
                root.join("UIWebView2")
            };
            let content_data = if self.private {
                data.join("Content")
            } else {
                data
            };
            let mut context = WebContext::new(Some(ui_data));
            let document = include_str!("shell.html")
                .replace("<html data-theme=\"system\">",&themes::startup(&self.profile.browser_theme,&self.profile.theme))
                .replace("/*CHROME_STYLE*/", &format!("{}\n{}",include_str!("chrome.css"),include_str!("themes.css")))
                .replace("/*NEWTAB_STYLE*/", include_str!("newtab.css"))
                .replace("/*PRODUCT_STYLE*/", include_str!("product.css"))
                .replace("</style>",&format!("{}\n</style>",include_str!("developer-tools.css")))
                .replace("</style>",&format!("{}\n{}\n</style>",include_str!("lens.css"),include_str!("customization.css")))
                .replace("</style>",&format!("{}\n</style>",include_str!("settings.css")))
                .replace(
                    "/*APP_SCRIPT*/",
                    &[
                        include_str!("../assets/stride-icon.js"),
                        include_str!("../assets/lens-icons.js"),
                        include_str!("icons.js"),
                        include_str!("settings-ui.js"),
                        include_str!("themes-ui.js"),
                        include_str!("newtab.js"),
                        include_str!("import-ui.js"),
                        include_str!("address.js"),
                        include_str!("product-ui.js"),
                        include_str!("vault-ui.js"),
                        include_str!("downloads-ui.js"),
                        include_str!("password-import-ui.js"),
                        include_str!("credentials-ui.js"),
                        include_str!("extensions-ui.js"),
                        include_str!("developer-tools.js"),
                        include_str!("lens-ui.js"),
                        include_str!("shell.js")
                    ].join("\n"),
                );
            let inherited_assets = root.join("NewTabAssets");
            let assets = self
                .private_dir
                .as_ref()
                .unwrap_or(&root)
                .join("NewTabAssets");
            let proxy_load = self.proxy.clone();
            let chrome = WebViewBuilder::new_with_web_context(&mut context)
                .with_additional_browser_args(self.browser_args(true))
                .with_browser_extensions_enabled(false)
                .with_default_context_menus(false)
                .with_incognito(self.private)
                .with_custom_protocol("stride-ui".into(), move |_, request| {
                    let path = request.uri().path();
                    let image = path
                        .strip_prefix("/background/")
                        .and_then(|name| new_tab::read_asset(&assets, &inherited_assets, name));
                    let (status, mime, bytes) = if path == "/index.html" {
                        (
                            200,
                            "text/html; charset=utf-8",
                            document.as_bytes().to_vec(),
                        )
                    } else if path == "/default-wallpaper.png" {
                        (200,"image/png",include_bytes!("../wfwefewfwef V2.png").to_vec())
                    } else if path == "/password-check.html" {
                        (
                            200,
                            "text/html; charset=utf-8",
                            include_str!("password-check.html")
                                .replace(
                                    "/*ZXCVBN*/",
                                    include_str!("../assets/vendor/zxcvbn-4.4.2.js"),
                                )
                                .into_bytes(),
                        )
                    } else if let Some((bytes, mime)) = image {
                        (200, mime, bytes)
                    } else {
                        (404, "text/plain", b"Not found".to_vec())
                    };
                    wry::http::Response::builder()
                        .status(status)
                        .header("Content-Type", mime)
                        .header("X-Content-Type-Options", "nosniff")
                        .header("Cache-Control", "no-store")
                        .body(std::borrow::Cow::Owned(bytes))
                        .unwrap()
                })
                .with_navigation_handler(|url| trusted_shell_source(&url))
                .with_on_page_load_handler(move |event, _| {
                    if matches!(event, PageLoadEvent::Finished) {
                        let _ = proxy_load.send_event(Event::ShellLoaded);
                    }
                })
                .with_bounds(full_bounds(
                    window.inner_size(),
                    window.scale_factor(),
                    window.is_maximized(),
                ))
                .build_as_child(&window)
                .map_err(|e| e.to_string())?;
            web_policy::disable_password_store(&chrome)?;
            let proxy = self.proxy.clone();
            bridge::attach(&chrome, move |source, body| {
                if trusted_shell_source(&source) {
                    if let Ok(message) = serde_json::from_str::<Message>(&body) {
                        let _ = proxy.send_event(Event::Ui(message));
                    }
                }
            })?;
            let proxy = self.proxy.clone();
            bridge::observe_navigation(&chrome, move |success, status| {
                let _ = proxy.send_event(Event::ShellNavigation(success, status));
            })?;
            chrome.load_url(SHELL_URL).map_err(|e| e.to_string())?;
            self.window = Some(window);
            self.ui_context = Some(context);
            self.context = Some(WebContext::new(Some(content_data)));
            self.chrome = Some(chrome);
            Ok(())
        })();
        if let Err(error) = result {
            self.startup_failure(event_loop, &error);
        }
    }
    fn create_page(&mut self, id: u64) -> Result<(), String> {
        if self.pages.contains_key(&id) {
            return Ok(());
        }
        let Some(tab) = self.browser.tab(id) else {
            return Ok(());
        };
        if tab.internal() {
            return Ok(());
        }

        let window = self.window.as_ref().ok_or("Window not ready")?;
        let context = self.context.as_mut().ok_or("Context not ready")?;
        let p_title = self.proxy.clone();
        let p_load = self.proxy.clone();
        let navigation=std::rc::Rc::new(std::cell::RefCell::new(navigation_epoch::Tracker::seeded(u64::from_le_bytes(crypto::random::<8>()?))));let popup_navigation=navigation.clone();
        let p_open = self.proxy.clone();
        let p_nav = self.proxy.clone();
        let p_download = self.proxy.clone();
        let navigation_gate = std::rc::Rc::new(std::cell::Cell::new(false));
        let gate = navigation_gate.clone();
        let environment = self
            .pages
            .values()
            .next()
            .map(|p| p.view.environment())
            .or_else(|| self.manager.as_ref().map(|v| v.environment()));
        let builder = WebViewBuilder::new_with_web_context(context)
            .with_additional_browser_args(if self.hardware_acceleration {
                "--disable-features=msWebOOUI,msPdfOOUI --disable-background-mode"
            } else {
                "--disable-features=msWebOOUI,msPdfOOUI --disable-background-mode --disable-gpu"
            })
            .with_browser_extensions_enabled(!self.private)
            .with_incognito(self.private)
            .with_visible(false)
            .with_hotkeys_zoom(false)
            .with_default_context_menus(true)
            .with_bounds(full_bounds(
                window.inner_size(),
                window.scale_factor(),
                window.is_maximized(),
            ))
            .with_document_title_changed_handler(move |title| {
                let _ = p_title.send_event(Event::Title(id, title));
            })
            .with_on_page_load_handler(move |event, url| {
                let _ = p_load.send_event(Event::Loading(
                    id,
                    matches!(event, PageLoadEvent::Started),
                    url,
                ));
            })
            .with_navigation_handler(move |url| {
                if let Some(route)=credentials::manager_route(&url){let _=p_nav.send_event(Event::Open(route.into()));return false;}
                if model::is_internal(&url) {
                    let _ = p_nav.send_event(Event::Open(url));
                    false
                } else {
                    gate.get() && (url.starts_with("https://") || url.starts_with("http://") || url.starts_with("chrome-extension://"))
                        || url == "about:blank"
                }
            })
            .with_new_window_req_handler(move |url, _| {
                let _ = p_open.send_event(Event::Popup(id,popup_navigation.borrow().document(),credentials::manager_route(&url).unwrap_or(&url).into()));
                wry::NewWindowResponse::Deny
            })
            .with_download_completed_handler(move |url, path, ok| {
                let _ = p_download.send_event(Event::Download(
                    url,
                    path.map(|p| p.display().to_string()).unwrap_or_default(),
                    ok,
                ));
            });
        let builder = if let Some(environment) = environment {
            builder.with_environment(environment)
        } else {
            builder
        };
        let view = builder.build_as_child(window).map_err(|e| e.to_string())?;
        if self.self_test{acceptance_fixture::map(&view,&profile::directory()?)?;}
        let navigation_proxy=self.proxy.clone();navigation_epoch::observe(&view,navigation.clone(),move|epoch,ok,status|{let _=navigation_proxy.send_event(Event::LensNavigation(id,epoch,ok,status));})?;
        if self.benchmark.is_some(){let proxy=self.proxy.clone();bridge::observe_navigation(&view,move|ok,status|{let _=proxy.send_event(Event::BenchmarkNavigation(id,ok,status));})?;}
        let favicon_proxy = self.proxy.clone();
        if let Err(error) = native::Native::observe_favicon(&view, move |uri| {
            let _ = favicon_proxy.send_event(Event::Favicon(id, uri));
        }) {
            diagnostics::record(&format!("favicon observer unavailable: {error}"));
        }
        let p = self.proxy.clone();
        native::Native::observe_source(&view, move || {
            let _ = p.send_event(Event::Location(id));
        })?;
        let p = self.proxy.clone();
        let f = self.proxy.clone();
        let keys = self.proxy.clone();
        self.native.attach(
            &view,
            move |request, origin, kind| {
                let _ = p.send_event(Event::Permission(request, origin, kind, id));
            },
            move || {
                let _ = f.send_event(Event::Focus(id));
            },
            move |name| {
                let _ = keys.send_event(Event::PageCommand(
                    id,
                    Message {
                        name,
                        ..Message::default()
                    },
                ));
            },
        )?;
        let context_proxy=self.proxy.clone();
        self.context_native.attach(&view,move|data|{let _=context_proxy.send_event(Event::PageContext(id,data));})?;
        let progress = self.proxy.clone();
        self.native.attach_downloads(&view, move |row| {
            let _ = progress.send_event(Event::DownloadProgress(row));
        })?;
        let _ = self.policy.watch(&view, id);
        let proxy = self.proxy.clone();
        self.policy
            .configure(&view, id, &self.profile.privacy, move |result| {
                let _ = proxy.send_event(Event::Configured(id, true, result));
            })?;
        self.pages.insert(
            id,
            Page {
                view,
                zoom: 1.,
                last_used: Instant::now(),
                sleeping: false,
                checking_sleep: false,
                policy_ready: false,
                configured_at: Instant::now(),
                navigation_gate,
                clip_geometry: (0., 0., 0.),
                clip_top:0.,
                credential_session:None,
                navigation,
            },
        );
        Ok(())
    }
    fn sync_views(&mut self) {
        if !self.ready {
            return;
        }
        if !self.private && !self.profile.onboarding_complete {
            return;
        }
        let orphaned=self.pages.keys().copied().filter(|id|self.browser.tab(*id).is_none()).collect::<Vec<_>>();
        for id in orphaned{self.deny_tab_prompts(id);self.pages.remove(&id);self.policy.remove(id);}
        if let(Some(source),Some(target))=(self.lens_result["source"].as_u64(),self.lens_result["target"].as_u64()){if self.browser.tab(source).is_none()||self.browser.tab(target).is_none(){self.lens_result=Value::Null;self.lens_upload=None;}}
        let lens_pair=if self.lens_result["panel"].as_bool()==Some(true){self.lens_result["source"].as_u64().zip(self.lens_result["target"].as_u64()).filter(|(source,target)|self.browser.session.active==*source||self.browser.session.active==*target)}else{None};
        let visible=if let Some((source,target))=lens_pair{vec![source,target].into_iter().filter(|id|self.browser.tab(*id).is_some_and(|tab|!tab.internal())).collect()}else{self.browser.visible_pages()};
        for id in &visible {
            if let Err(error) = self.create_page(*id) {
                self.status = error;
            }
        }
        let Some(window) = &self.window else { return };
        let prefs = &self.profile.preferences;
        let header = if prefs.layout == "vertical" { 44. } else { 84. }
            + if self.find_open { 36. } else { 0. };
        let sidebar = if prefs.layout == "vertical" || prefs.sidebar_open {
            48.
        } else {
            0.
        };
        let mut logical = window.inner_size().to_logical::<f64>(window.scale_factor());
        let inset = window_frame::inset(window.is_maximized());
        logical.width -= inset * 2.;
        logical.height -= inset * 2.;
        let split = visible.len() == 2&&lens_pair.is_none();
        let top = header + if split { 26. } else { 0. };
        let dock=self.developer_tools["dock"].as_str();
        let (tool_width,tool_height)=if let Some(dock)=dock{developer_tools::dock_size(logical.width,logical.height,dock=="right")}else{(0.,0.)};
        let width = (logical.width - sidebar-tool_width).max(1.);
        let height = (logical.height - top-tool_height).max(1.);
        let result_width=if lens_pair.is_some(){(width*0.42).min(460.)}else{0.};
        let result_error_height=lens::error_height(self.lens_result["status"].as_str().unwrap_or_default());
        if self.lens_result.is_object(){self.lens_result["width"]=json!(result_width);self.lens_result["visible"]=json!(lens_pair.is_some());}
        if let Some(chrome) = &self.chrome {
            let _ = chrome.set_bounds(full_bounds(
                window.inner_size(),
                window.scale_factor(),
                window.is_maximized(),
            ));
        }
        for (id, page) in &mut self.pages {
            let index = visible.iter().position(|v| v == id);
            let show = index.is_some() && !self.overlay && self.prompts.is_empty()&&self.lens.is_null();
            if index.is_some() {
                page.last_used = Instant::now();
                page.checking_sleep = false;
                if page.sleeping {
                    web_policy::resume(&page.view);
                    page.sleeping = false;
                }
            }
            let _ = page.view.set_visible(show);
            if let Some(index) = index {
                let result_pane=lens_pair.is_some_and(|(_,target)|*id==target);
                let pane_width=if lens_pair.is_some(){if result_pane{result_width}else{(width-result_width-4.).max(1.)}}else if split{(width-4.)/2.}else{width};
                let x=inset+sidebar+if result_pane{width-result_width}else if split&&index==1{pane_width+4.}else{0.};
                let result_header=if result_pane{38.+result_error_height}else{0.};
                let pane_top=top+result_header;let pane_height=(height-result_header).max(1.);
                page.clip_geometry = (x, pane_width, pane_height);
                page.clip_top=pane_top;
                let _ = page.view.set_bounds(Rect {
                    position: LogicalPosition::new(x, pane_top + inset).into(),
                    size: ViewSize::new(pane_width, pane_height).into(),
                });
                let expanded = self.sidebar_width.clamp(48., 230.);
                let cut = if sidebar > 0. {
                    (inset + expanded - x).max(0.)
                } else {
                    0.
                };
                let scale=window.scale_factor();
                let popup=if self.context_menu.is_object(){&self.context_menu}else{&self.credential_ui};let menu_hole=if popup.is_object(){
                    popup.get("bounds").and_then(Value::as_array).filter(|v|v.len()==4).map(|v|{
                        let shell_x=v[0].as_f64().unwrap_or(0.);let shell_y=v[1].as_f64().unwrap_or(0.);let w=v[2].as_f64().unwrap_or(0.);let h=v[3].as_f64().unwrap_or(0.);
                        (((shell_x+inset-x)*scale).round() as i32,((shell_y-pane_top)*scale).round() as i32,(w*scale).round() as i32,(h*scale).round() as i32)
                    })
                }else{None};
                if let Err(error) = sidebar_overlay::apply_with_hole(
                    page.view.hwnd().0 as isize,
                    (cut * window.scale_factor()).round() as i32,
                    (pane_width * window.scale_factor()).round() as i32,
                    (pane_height * window.scale_factor()).round() as i32,
                    menu_hole,
                ) {
                    self.status = error;
                }
            }
        }
    }
    fn sync_tools(&mut self){
        let enabled=self.developer_tools["dock"].as_str().is_some();
        let target=if enabled&&self.browser.tab(self.browser.session.active).is_some_and(|t|!t.internal()){self.browser.session.active}else{0};
        let page_url=self.browser.tab(target).map(|t|t.url.clone()).unwrap_or_default();
        if self.developer_tools["target"].as_u64()==Some(target)&&self.developer_tools["page"].as_str()==Some(page_url.as_str()){return;}
        self.tool_epoch=self.tool_epoch.wrapping_add(1);self.developer_tools["page"]=json!(page_url);let epoch=self.tool_epoch;
        self.tool_subscription.take();self.developer_tools["target"]=json!(target);self.developer_tools["results"]=json!({});self.developer_tools["network"]=json!([]);self.developer_tools["console"]=json!([]);
        if let Some(page)=self.pages.get(&target){let proxy=self.proxy.clone();match developer_tools::watch(&page.view,move|kind,row|{let _=proxy.send_event(Event::ToolEvent(target,epoch,kind.into(),row));}){Ok(subscription)=>self.tool_subscription=Some(subscription),Err(error)=>self.status=error}}
    }
    fn lens_geometry(&self,target:u64)->Option<Value>{
        let window=self.window.as_ref()?;let inset=window_frame::inset(window.is_maximized());
        if let Some(page)=self.pages.get(&target){let(left,width,height)=page.clip_geometry;return Some(json!({"left":left-inset,"top":page.clip_top,"width":width,"height":height}));}
        if self.browser.tab(target)?.url!=model::NEW_TAB{return None;}
        let size=window.inner_size().to_logical::<f64>(window.scale_factor());let left=if self.profile.preferences.layout=="vertical"||self.profile.preferences.sidebar_open{48.}else{0.};let top=if self.profile.preferences.layout=="vertical"{44.}else{84.}+if self.find_open{36.}else{0.};let dock=self.developer_tools["dock"].as_str();let(dx,dy)=if let Some(dock)=dock{developer_tools::dock_size(size.width-inset*2.,size.height-inset*2.,dock=="right")}else{(0.,0.)};let lens_width=self.lens_result["width"].as_f64().unwrap_or(0.);
        Some(json!({"left":left,"top":top,"width":(size.width-inset*2.-left-dx-lens_width).max(1.),"height":(size.height-inset*2.-top-dy).max(1.)}))
    }
    fn capture_lens(&mut self){
        self.cancel_lens_upload();self.lens=Value::Null;self.lens_request=None;
        let selected=self.browser.session.active;let target=if self.lens_result["target"].as_u64()==Some(selected){self.lens_result["source"].as_u64().unwrap_or(selected)}else{selected};self.browser.activate(target);
        // A previous selection hid the source view; selecting the source tab may
        // also change split/sidebar bounds. Apply both before freezing geometry
        // and requesting Chromium's screenshot, not afterward in publish().
        self.sync_views();
        let Some(geometry)=self.lens_geometry(target)else{self.status="Stride Lens is available on websites and the new-tab page.".into();return;};
        let internal=self.browser.tab(target).is_some_and(|tab|tab.internal());if !internal&&!self.pages.get(&target).is_some_and(|page|page.navigation.borrow().ready()){diagnostics::record(&format!("lens: capture-blocked-document source={target}"));self.status="Wait for the page to finish loading, then capture again.".into();return;}let view=if internal{self.chrome.as_ref()}else{self.pages.get(&target).map(|page|&page.view)};let Some(view)=view else{return;};
        let mut params=json!({"format":"png","fromSurface":true,"captureBeyondViewport":false});if internal{params["clip"]=json!({"x":geometry["left"],"y":geometry["top"],"width":geometry["width"],"height":geometry["height"],"scale":1});}
        diagnostics::record(&format!("lens: capture-request source={target} internal={internal} geometry={geometry}"));
        match crypto::id(){Err(error)=>self.status=error,Ok(token)=>{let proxy=self.proxy.clone();let copy=token.clone();match capture::request(view,params,!internal,move|result|{let _=proxy.send_event(Event::LensCaptured(copy,target,result));}){Ok(())=>{self.lens_request=Some(lens::Capture{token,source:target,epoch:self.pages.get(&target).map_or(0,|page|page.navigation.borrow().current()),url:self.browser.tab(target).map(|t|t.url.clone()).unwrap_or_default(),geometry,started:Instant::now()});self.status="Capturing the selected pageâ€¦".into();},Err(error)=>self.status=error}}}
    }
    fn start_lens_upload(&mut self,token:&str,image:&str)->Result<(),String>{
        if self.lens["token"].as_str()!=Some(token){return Err("That Lens selection is no longer active.".into());}if image.len()>32*1024*1024{return Err("The selected image is too large.".into());}use base64::Engine;let bytes=base64::engine::general_purpose::STANDARD.decode(image).map_err(|_|"The selected image is invalid.")?;lens::validate_png(&bytes)?;
        let source=self.lens["tab"].as_u64().ok_or("The source tab is no longer available.")?;let provider=self.profile.lens.provider.clone();let url=lens::start_url(&provider).ok_or("Choose a supported visual search provider.")?;
        self.cancel_lens_upload();
        let wide=self.window.as_ref().is_some_and(|window|window.inner_size().to_logical::<f64>(window.scale_factor()).width>=800.);
        let previous=self.lens_result["target"].as_u64().filter(|id|*id!=source&&self.browser.tab(*id).is_some());
        let target=if let Some(target)=previous{let preserve=!matches!(provider.as_str(),"google"|"bing")&&self.lens_result["provider"]==provider&&self.pages.get(&target).is_some_and(|page|{let ready=page.navigation.borrow().ready();ready&&page.view.url().ok().is_some_and(|url|lens::allowed(&provider,&url))});if !preserve{if let Some(tab)=self.browser.tab_mut(target){tab.url=url.into();tab.loading=true;}if let Some(page)=self.pages.get(&target){page.navigation.borrow_mut().invalidate();page.view.load_url(url).map_err(|_|"The Lens provider could not be reopened.")?;}}target}else{self.browser.add(url.into())};if wide{self.browser.attach_auxiliary(target,source);}else{self.browser.detach_auxiliary(target);self.browser.activate(target);}
        diagnostics::record(&format!("lens: provider-open provider={provider} source={source} target={target} sidebar={wide}"));
        self.lens_result=json!({"source":source,"target":target,"provider":provider,"panel":wide,"status":"Opening image searchâ€¦","stage":"loading","canRetry":false,"width":0});if wide{self.browser.activate(source);}
        self.lens_upload=Some(lens::Upload{token:token.into(),target,provider,question:self.profile.lens.question.clone(),image:crypto::Secret(image.into()),dispatched:false,terminal:false,started:Instant::now()});self.lens=Value::Null;self.lens_request=None;Ok(())
    }
    fn cancel_lens_upload(&mut self){
        if self.lens_result.is_object(){self.lens_result["canRetry"]=json!(false);}if let Some(upload)=self.lens_upload.take(){if let Some(page)=self.pages.get(&upload.target){let _=page.view.evaluate_script(&format!("if(globalThis.__strideLensActive==={})globalThis.__strideLensActive=null",json!(upload.token)));}}
    }
    fn fail_lens_upload(&mut self,message:&str){diagnostics::record("lens: upload-failed");if let Some(upload)=&mut self.lens_upload{upload.terminal=true;}self.lens_result["stage"]=json!("failed");self.lens_result["status"]=json!(message);self.lens_result["canRetry"]=json!(self.lens_upload.is_some());}
    fn retry_lens_upload(&mut self){
        let Some(upload)=self.lens_upload.as_mut()else{return;};if !upload.terminal||upload.image.0.is_empty(){return;}if let Ok(token)=crypto::id(){upload.token=token;upload.dispatched=false;upload.terminal=false;upload.started=Instant::now();self.lens_result["stage"]=json!("loading");self.lens_result["canRetry"]=json!(false);self.lens_result["status"]=json!("Retrying the selected image. Existing provider drafts will be preserved.");}
    }
    fn drive_lens_upload(&mut self){
        let Some(upload)=&self.lens_upload else{return;};
        if upload.started.elapsed()>Duration::from_secs(120){self.cancel_lens_upload();self.lens_result["canRetry"]=json!(false);self.lens_result["status"]=json!("The temporary image expired. Select another region to retry.");return;}
        if upload.terminal{return;}
        let Some(page)=self.pages.get(&upload.target)else{return;};let Ok(url)=page.view.url()else{return;};
        if upload.dispatched&&lens::results_url(&upload.provider,&url){diagnostics::record("lens: results-loaded");self.lens_upload=None;self.lens_result["stage"]=json!("complete");self.lens_result["canRetry"]=json!(false);self.lens_result["status"]=json!("Image-search results loaded");return;}
        if upload.started.elapsed()>Duration::from_secs(45){self.fail_lens_upload("The provider did not confirm the image. You can retry this image or select another region.");return;}
        if upload.dispatched||!page.navigation.borrow().ready()||!lens::allowed(&upload.provider,&url)||self.browser.tab(upload.target).is_some_and(|t|t.loading){return;}
        let expression=upload.expression();let token=upload.token.clone();let proxy=self.proxy.clone();let result=developer_tools::request(&page.view,"Runtime.evaluate",json!({"expression":expression,"awaitPromise":true,"returnByValue":true,"userGesture":true,"timeout":35000}),move|result|{let _=proxy.send_event(Event::LensUploaded(token,result));});
        match result{Ok(())=>{if let Some(upload)=&mut self.lens_upload{upload.dispatched=true;}self.lens_result["stage"]=json!("uploading");self.lens_result["status"]=json!("Waiting for the provider to confirm the attachmentâ€¦");},Err(_)=>self.fail_lens_upload("The image transfer could not start. Check the provider page, then retry.")}
    }
    fn sync_credentials(&mut self){
        let allowed=!self.private&&self.vault_open&&self.profile.credentials.enabled;
        let active=self.browser.session.active;for(id,page)in &mut self.pages{if !allowed||*id!=active{page.credential_session.take();}}
        if self.credential_request.as_ref().is_some_and(|request|!allowed||request.tab!=active){self.credential_request=None;self.credential_ui=Value::Null;}
        if self.credential_candidate.as_ref().is_some_and(|c|!allowed||c.expires<=Instant::now()||self.browser.tab(c.request.tab).is_none()||self.browser.tab(c.request.tab).is_some_and(|t|credentials::origin(&t.url).as_ref()!=Some(&c.request.origin))){self.credential_candidate=None;self.credential_ui=Value::Null;}
        if !allowed{return;}let Some(tab)=self.browser.tab(active)else{return;};if tab.loading||credentials::origin(&tab.url).is_none(){return;}
        let Some(page)=self.pages.get_mut(&active)else{return;};if page.credential_session.is_none(){let proxy=self.proxy.clone();match credential_session::Session::start(&page.view,&tab.url,self.profile.credentials.offer_save&&!self.profile.credentials.never.contains(&credentials::origin(&tab.url).unwrap_or_default()),self.profile.credentials.offer_fill,move|epoch,payload|{let _=proxy.send_event(Event::CredentialMessage(active,epoch,payload));}){Ok(session)=>page.credential_session=Some(session),Err(error)=>self.status=error}}
    }
    fn check_credential_navigation(&mut self){
        let Some(candidate)=self.credential_candidate.as_mut()else{return;};if candidate.request.tab!=self.browser.session.active||candidate.expires<=Instant::now(){return;}
        let Some(page)=self.pages.get(&candidate.request.tab)else{return;};let Some(session)=&page.credential_session else{return;};
        if session.origin!=candidate.request.origin||!session.current(&page.view)||session.epoch==candidate.request.epoch||candidate.checked.as_ref()==Some(&session.epoch){return;}
        candidate.checked=Some(session.epoch.clone());let token=candidate.request.token.clone();let epoch=session.epoch.clone();let proxy=self.proxy.clone();let _=session.absent(move|result|{let _=proxy.send_event(Event::CredentialChecked(token,epoch,result));});
    }
    fn credential_valid(&self,request:&credentials::Request)->bool{
        !self.private&&self.profile.credentials.enabled&&self.browser.session.active==request.tab&&self.pages.get(&request.tab).and_then(|p|p.credential_session.as_ref().map(|s|(p,s))).is_some_and(|(page,session)|session.epoch==request.epoch&&session.origin==request.origin&&session.current(&page.view))
    }
    fn poll_window_requests(&mut self)->bool{
        if self.private||!self.ready||!self.profile.onboarding_complete||self.request_poll.elapsed()<Duration::from_secs(2){return false;}
        self.request_poll=Instant::now();let urls=profile::directory().map(|directory|window_requests::take(&directory)).unwrap_or_default();if urls.is_empty(){return false;}
        for url in urls{self.browser.add(url);}self.save();true
    }
    fn publish(&mut self) {
        self.poll_window_requests();
        if self.lens_request.as_ref().is_some_and(|request|request.source!=self.browser.session.active){self.lens_request=None;}
        if self.lens["tab"].as_u64().is_some_and(|id|id!=self.browser.session.active){self.lens=Value::Null;self.lens_request=None;}
        self.source_pages.retain(|id,_|self.browser.tab(*id).is_some());
        if let (Some(frame), Some(window)) = (&self.frame, &self.window) {
            frame.update(window, self.profile.browser_theme.mode(&self.profile.theme));
        }
        self.sync_views();
        self.drive_lens_upload();
        if self.benchmark.is_some(){
            let ids=self.browser.session.tabs.iter().map(|tab|tab.id).collect::<Vec<_>>();let mut environments=self.chrome.iter().map(|view|view.environment()).collect::<Vec<_>>();environments.extend(self.pages.values().map(|page|page.view.environment()));if let Some(view)=&self.manager{environments.push(view.environment());}let resources=resources::measure(environments);
            if let Some(next)=self.benchmark.as_mut().and_then(|bench|bench.tick(self.ready,&ids,self.browser.session.active,&resources,self.pages.len(),self.pages.values().filter(|p|p.sleeping).count())){self.browser.activate(next);self.sync_views();}
        }
        self.sync_tools();
        self.sync_credentials();self.check_credential_navigation();
        let Some(chrome) = &self.chrome else { return };
        if !self.ready {
            return;
        }
        let tab = self.browser.tab(self.browser.session.active);
        let page = self.pages.get(&self.browser.session.active);
        let history_len = if tab.is_some_and(|t| t.url == "stride://history") {
            self.profile.history.len()
        } else {
            self.profile.history.len().min(100)
        };
        let history = &self.profile.history[..history_len];
        let state = json!({"nativeViews":self.pages.len(),"tabs":self.browser.user_tabs().collect::<Vec<_>>(),"active":self.browser.session.active,"space":self.browser.session.space,"split":self.browser.split,"panes":self.browser.visible_pages(),"closed":self.browser.session.closed,"internal":tab.filter(|t|t.internal()).map(|t|t.url.as_str()),"url":tab.map(|t|t.url.as_str()).unwrap_or(model::NEW_TAB),"title":tab.map(|t|t.title.as_str()).unwrap_or("Stride"),"loading":tab.is_some_and(|t|t.loading),"canBack":page.and_then(|p|p.view.can_go_back().ok()).unwrap_or(false),"canForward":page.and_then(|p|p.view.can_go_forward().ok()).unwrap_or(false),"theme":self.profile.theme,"preferences":self.profile.preferences,"spaces":self.profile.spaces,"groups":self.profile.groups,"history":history,"bookmarks":self.profile.bookmarks,"folders":self.profile.folders,"bookmarkFolders":self.profile.bookmark_folders,"downloads":self.profile.downloads,"permissions":self.profile.permissions,"prompts":self.prompts,"extensions":self.extensions,"private":self.private,"restore":self.profile.restore,"status":self.status,"passwords":self.profile.passwords.iter().map(|p|json!({"site":p.site,"username":p.username})).collect::<Vec<_>>()});
        let mut state = state;
        state["findOpen"] = json!(self.find_open);
        state["activeDownloads"] = json!(self.active_downloads);
        state["appVersion"]=json!(env!("CARGO_PKG_VERSION"));state["browserTheme"]=json!(self.profile.browser_theme);state["themePresets"]=json!(themes::presets());state["recentNewTab"]=json!(self.profile.recent_backgrounds);
        state["newTab"] = json!(self.profile.new_tab);
        state["favorites"] = json!(self.profile.favorites.as_deref().unwrap_or(&[]));
        state["newTabBusy"] = json!(self.new_tab_busy);
        state["maximized"] = json!(self.window.as_ref().is_some_and(|w| w.is_maximized()));
        state["privacy"] = json!(self.profile.privacy);
        state["performance"] = json!(self.profile.performance);
        state["profilePicker"] = json!(profiles::root_directory().and_then(|p|profiles::Catalog::load(&p)).map(|c|c.show_picker).unwrap_or(true));
        state["extensionReview"]=self.extension_review.as_ref().map(|c|c.public()).unwrap_or(Value::Null);
        state["extensionBusy"]=json!(self.extension_busy);state["extensionPins"]=json!(if self.private{Vec::new()}else{self.profile.extension_pins.clone()});
        state["developerTools"]=self.developer_tools.clone();
        state["lens"]=self.lens.clone();
        state["lensPreferences"]=json!(self.profile.lens);
        state["lensResult"]=self.lens_result.clone();if self.lens_result["visible"].as_bool()==Some(true){state["split"]=Value::Null;}
        state["hardwareAccelerationEffective"] = json!(self.hardware_acceleration);
        state["capabilities"] = json!(self.capabilities);
        state["onboardingComplete"] = json!(self.private || self.profile.onboarding_complete);
        state["vaultStatus"] = json!(if self.private {
            "private"
        } else if self.vault_open {
            "ready"
        } else if !self.vault_error.is_empty() {
            "locked"
        } else if self.vault.is_some() {
            "opening"
        } else {
            "closed"
        });
        state["vaultError"] = json!(self.vault_error);
        state["vaultBackups"] = json!(profile::directory().map(|root|vault::Vault::backup_ids(&root)).unwrap_or_default());
        state["contextMenu"] = self.context_menu.clone();
        state["importState"] = self.import_state.clone();
        state["htmlImport"]=self.import_state["html"].clone();
        state["source"] = self.source_pages.get(&self.browser.session.active).cloned().unwrap_or(Value::Null);
        state["chromeProfiles"] = json!(self.chrome_sources);
        state["legacyVaultRecords"] = json!(self.profile.passwords.len());
        state["passwords"] = self.vault_rows.clone();
        state["lensCapturePending"]=json!(self.lens_request.is_some());state["passwordImportBusy"]=json!(self.password_import_busy);state["passwordImport"]=self.password_import.clone();state["credentialPreferences"]=json!(self.profile.credentials);state["credentialUI"]=self.credential_ui.clone();if let Some(map)=state["credentialUI"].as_object_mut(){map.remove("bounds");}
        state["sleepingTabs"] = json!(
            self.pages
                .iter()
                .filter_map(|(id, p)| p.sleeping.then_some(*id))
                .collect::<Vec<_>>()
        );
        if let Ok(active) = profiles::active() {
            state["currentProfile"] = json!(active.identity);
            if let Ok(catalog) = profiles::Catalog::load(&active.root) {
                if let Some(identity) = catalog.profiles.iter().find(|p| p.id == active.identity.id)
                {
                    state["currentProfile"] = json!(identity);
                }
                state["profiles"] = json!(catalog.profiles);
            }
        }
        let mut environments = vec![chrome.environment()];
        if let Some(view) = self.content_view() {
            environments.push(view.environment());
        }
        if tab.is_some_and(|t| t.url.starts_with("stride://settings/performance")) {
            state["resources"] = json!(resources::measure(environments));
        }
        let _ = chrome.evaluate_script(&format!("window.updateState({state})"));
        if let Some(window) = &self.window {
            window.set_title(&format!(
                "{} â€” Stride{}",
                tab.map(|t| t.title.as_str()).unwrap_or("New tab"),
                if self.private { " Â· Private" } else { "" }
            ));
        }
    }
    fn deny_tab_prompts(&mut self, id: u64) {
        let requests: Vec<_> = self
            .prompts
            .iter()
            .filter(|p| p.tab == id)
            .map(|p| p.id)
            .collect();
        for request in requests {
            self.native.permission(request, false);
        }
        self.prompts.retain(|p| p.tab != id);
    }
    fn navigate(&mut self, input: &str) {
        self.lens=Value::Null;self.lens_request=None;
        if !self.private && !self.profile.onboarding_complete {
            self.status = "Finish Stride setup before browsing.".into();
            return;
        }
        self.vault_reveal = None;
        self.deny_tab_prompts(self.browser.session.active);
        match model::address(input, &self.profile.preferences.search_engine) {
            Err(error) => self.status = error,
            Ok(url) => {
                let id = self.browser.session.active;
                self.browser.split = None;
                if let Some(tab) = self.browser.tab_mut(id) {
                    tab.url = url.clone();
                    tab.loading = !tab.internal();
                    if !tab.internal() { tab.favicon = None; }
                    if tab.internal() {
                        tab.title = internal_title(&url);
                    } else {
                        tab.title = url.clone();
                    }
                }
                if model::is_internal(&url) {
                    self.pages.remove(&id);
                    self.policy.remove(id);
                } else if let Some(page) = self.pages.get_mut(&id) {
                    if !page.policy_ready {
                        self.status =
                            "This tab is waiting for its runtime privacy configuration.".into();
                        return;
                    }
                    if let Err(error) = page.view.load_url(&url) {
                        self.status = error.to_string();
                    }
                }
            }
        }
    }
    fn active_view(&self) -> Option<&WebView> {
        self.pages
            .get(&self.browser.session.active)
            .map(|p| &p.view)
    }
    fn script(&mut self, script: &str) {
        if let Some(view) = self.active_view() {
            let p = self.proxy.clone();
            if let Err(error) = view.evaluate_script_with_callback(script, move |result| {
                if let Ok(Value::String(text)) = serde_json::from_str::<Value>(&result) {
                    if !text.is_empty() {
                        let _ = p.send_event(Event::NativeDone(Err(text)));
                    }
                }
            }) {
                self.status = error.to_string();
            }
        } else {
            self.status = "Open a website first.".into();
        }
    }
    fn ensure_manager(&mut self) -> Result<(), String> {
        if self.pages.is_empty() && self.manager.is_none() {
            let args = self.browser_args(false);
            let window = self.window.as_ref().ok_or("Window not ready")?;
            let context = self.context.as_mut().ok_or("Profile not ready")?;
            self.manager = Some(
                WebViewBuilder::new_with_web_context(context)
                    .with_browser_extensions_enabled(!self.private)
                    .with_incognito(self.private)
                    .with_additional_browser_args(args)
                    .with_visible(false)
                    .with_bounds(Rect {
                        position: LogicalPosition::new(0., 0.).into(),
                        size: ViewSize::new(1., 1.).into(),
                    })
                    .build_as_child(window)
                    .map_err(|e| e.to_string())?,
            );
            if let Some(manager) = &self.manager {
                web_policy::disable_password_store(manager)?;
            }
        }
        Ok(())
    }
    fn content_view(&self) -> Option<&WebView> {
        self.active_view()
            .or_else(|| self.pages.values().next().map(|p| &p.view))
            .or(self.manager.as_ref())
    }
    fn refresh_extensions(&mut self) {
        if self.private {
            self.status = "Extensions are disabled in private windows.".into();
            return;
        }
        if let Err(error) = self.ensure_manager() {
            self.status = error;
            return;
        }
        if let Some(view) = self.content_view() {
            let p = self.proxy.clone();
            if let Err(error) = self.native.extensions(view, move |r| {
                let _ = p.send_event(Event::Extensions(r));
            }) {
                self.status = error;
            }
        }
    }
    fn browser_args(&self, shell: bool) -> String {
        let mut args=if shell{"--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --disable-background-mode"}else{"--disable-features=msWebOOUI,msPdfOOUI --disable-background-mode"}.to_string();
        if !self.hardware_acceleration {
            args.push_str(" --disable-gpu");
        }
        args
    }
    fn post_secret(&self, kind: &str, id: i64, token: u64, secret: &crypto::Secret) {
        #[derive(Serialize)]
        struct Payload<'a> {
            #[serde(rename = "type")]
            kind: &'a str,
            id: i64,
            token: u64,
            value: &'a str,
        }
        if let Some(chrome) = &self.chrome {
            let mut bytes = Vec::with_capacity(65536);
            if serde_json::to_writer(
                &mut bytes,
                &Payload {
                    kind,
                    id,
                    token,
                    value: &secret.0,
                },
            )
            .is_ok()
            {
                if let Ok(text) = std::str::from_utf8(&bytes) {
                    let mut wide = Vec::with_capacity(bytes.len() + 1);
                    wide.extend(text.encode_utf16());
                    wide.push(0);
                    let _ = unsafe {
                        chrome
                            .webview()
                            .PostWebMessageAsJson(windows::core::PCWSTR(wide.as_ptr()))
                    };
                    for value in &mut wide {
                        unsafe {
                            std::ptr::write_volatile(value, 0);
                        }
                    }
                }
            }
            crypto::wipe(&mut bytes);
        }
    }
    fn vault_job(&mut self, job: vault_worker::Job) -> Result<(), String> {
        if self.private {
            return Err("Saved passwords are unavailable in private windows.".into());
        }
        if self.vault.is_none() {
            let proxy = self.proxy.clone();
            self.vault = Some(vault_worker::Worker::new(
                profile::directory()?,
                self.profile.passwords.clone(),
                self.frame.as_ref().map(|f| f.raw_window()).unwrap_or(0),
                move |reply| {
                    let _ = proxy.send_event(Event::Vault(reply));
                },
            )?);
        }
        self.vault_error.clear();
        self.vault.as_ref().unwrap().submit(job)
    }
    fn clear_data(&mut self, options: ClearOptions) -> Result<(), String> {
        if self.clearing > 0 {
            return Err("A browsing-data operation is already in progress.".into());
        }
        if !options.history && !options.site && !options.cache && !options.downloads {
            return Err("Choose the data to clear.".into());
        }
        if options.history {
            self.profile.history.clear();
        }
        if options.downloads {
            self.profile.downloads.clear();
        }
        if options.site {
            self.native.cancel_permissions();
            self.prompts.clear();
            self.profile.permissions.clear();
            self.native.rules(&[]);
        }
        self.save();
        if options.history || options.site || options.cache {
            self.ensure_manager()?;
            self.clearing =
                usize::from(self.content_view().is_some()) + usize::from(self.chrome.is_some());
            self.clearing_error.clear();
            self.clear_started = Some(Instant::now());
            for view in [self.content_view(), self.chrome.as_ref()]
                .into_iter()
                .flatten()
            {
                let proxy = self.proxy.clone();
                if let Err(e) = web_policy::clear(
                    view,
                    options.history,
                    options.site,
                    options.cache,
                    move |result| {
                        let _ = proxy.send_event(Event::Cleared(result));
                    },
                ) {
                    let _ = self.proxy.send_event(Event::Cleared(Err(e)));
                }
            }
        }
        self.status =
            "Clearing selected browsing dataâ€¦ Downloaded files and saved logins are kept.".into();
        Ok(())
    }
    fn request_close(&mut self, event_loop: &ActiveEventLoop) {
        if self.closing {
            return;
        }
        if self.private
            || (!self.profile.privacy.clear_history_on_exit
                && !self.profile.privacy.clear_site_data_on_exit)
        {
            event_loop.exit();
            return;
        }
        self.closing = true;
        let result = self.clear_data(ClearOptions {
            history: self.profile.privacy.clear_history_on_exit,
            site: self.profile.privacy.clear_site_data_on_exit,
            cache: self.profile.privacy.clear_site_data_on_exit,
            downloads: false,
        });
        if let Err(error) = result {
            show_error(&format!("Automatic clearing did not complete: {error}"));
            event_loop.exit();
        } else if self.clearing == 0 {
            event_loop.exit();
        }
    }
    fn sleep_eligible(&self, id: u64) -> bool {
        let Some(tab) = self.browser.tab(id) else {
            return false;
        };
        let Some(page) = self.pages.get(&id) else {
            return false;
        };
        let origin = url::Url::parse(&tab.url)
            .ok()
            .map(|u| u.origin().ascii_serialization())
            .unwrap_or_default();
        let permission = self
            .profile
            .permissions
            .iter()
            .any(|p| p.origin == origin && p.decision == "allow")
            || !self.prompts.is_empty();
        (self.profile.performance.memory_saver || self.profile.performance.energy_saver)
            && page.policy_ready
            && preferences::may_sleep(
                self.browser.visible_pages().contains(&id),
                tab.pinned,
                tab.keep_awake,
                tab.loading,
                self.active_downloads
                    .iter()
                    .any(download_state::active),
                permission,
                web_policy::audio(&page.view),
                self.policy.network_busy(id),
            )
    }
    fn maintenance(&mut self) {
        if !self.ready {
            return;
        }
        let wake: Vec<_> = self
            .pages
            .iter()
            .filter_map(|(id, page)| (page.sleeping && !self.sleep_eligible(*id)).then_some(*id))
            .collect();
        for id in wake {
            if let Some(page) = self.pages.get_mut(&id) {
                web_policy::resume(&page.view);
                page.sleeping = false;
                page.last_used = Instant::now();
            }
        }
        let visible = self.browser.visible_pages();
        let downloads = self
            .active_downloads
            .iter()
            .any(download_state::active);
        let enabled =
            self.profile.performance.memory_saver || self.profile.performance.energy_saver;
        for (id, page) in &mut self.pages {
            if !page.policy_ready && page.configured_at.elapsed() > Duration::from_secs(12) {
                if let Some(tab) = self.browser.tab_mut(*id) {
                    tab.loading = false;
                }
                self.status="The runtime did not confirm this tab's privacy configuration. Navigation is blocked; try reloading or update WebView2.".into();
                continue;
            }
            if page.sleeping
                || page.checking_sleep
                || !page.policy_ready
                || !enabled
                || page.last_used.elapsed().as_secs() < self.profile.performance.timeout_seconds()
            {
                continue;
            }
            let Some(tab) = self.browser.tab(*id) else {
                continue;
            };
            let origin = url::Url::parse(&tab.url)
                .ok()
                .map(|u| u.origin().ascii_serialization())
                .unwrap_or_default();
            let protected = self.profile.permissions.iter().any(|p| {
                p.origin == origin
                    && p.decision == "allow"
                    && matches!(
                        p.kind.as_str(),
                        "Camera" | "Microphone" | "Notifications" | "File access" | "MIDI devices"
                    )
            });
            if !preferences::may_sleep(
                visible.contains(id),
                tab.pinned,
                tab.keep_awake,
                tab.loading,
                downloads,
                protected || !self.prompts.is_empty(),
                web_policy::audio(&page.view),
                self.policy.network_busy(*id),
            ) {
                continue;
            }
            page.checking_sleep = true;
            let id = *id;
            let proxy = self.proxy.clone();
            if web_policy::check_sleep(&page.view, move |safe| {
                let _ = proxy.send_event(Event::SleepGuard(id, safe));
            })
            .is_err()
            {
                page.checking_sleep = false;
            }
        }
    }
    fn action(&mut self, m: Message, event_loop: &ActiveEventLoop) {
        if self.context_menu.is_object() && !matches!(m.name.as_str(),"context_bounds"|"context_close"|"context_action"|"context_native_command"|"sidebar_overlay") {
            self.context_native.cancel();self.context_menu=Value::Null;
        }
        if m.name == "sidebar_overlay" {
            self.sidebar_width = (m.id as f64).clamp(48., 230.);
            if self.context_menu.is_object()||self.credential_ui.is_object(){self.sync_views();return;}
            if let Some(window) = &self.window {
                let enabled = self.profile.preferences.layout == "vertical"
                    || self.profile.preferences.sidebar_open;
                let expanded = self.sidebar_width;
                let scale = window.scale_factor();
                let edge = window_frame::inset(window.is_maximized()) + expanded;
                for page in self.pages.values() {
                    let (x, width, height) = page.clip_geometry;
                    let cut = if enabled { (edge - x).max(0.) } else { 0. };
                    if let Err(e) = sidebar_overlay::apply(
                        page.view.hwnd().0 as isize,
                        (cut * scale).round() as i32,
                        (width * scale).round() as i32,
                        (height * scale).round() as i32,
                    ) {
                        self.status = e;
                    }
                }
            }
            return;
        }
        let name = m.name.as_str();
        if !matches!(name, "overlay" | "ready") {
            self.status.clear();
        }
        let value = m.value.as_str();
        let id = if m.id == 0 {
            self.browser.session.active
        } else {
            m.id
        };
        let mut save = false;
        match name {
            "password_csv_import"=>{
                if !self.private&&m.flag&&!self.password_import_busy{match file_dialog::password_csv(self.frame.as_ref().map(|f|f.raw_window()).unwrap_or(0)){Ok(Some(path))=>match self.vault_job(vault_worker::Job::ImportCsv(path)){Ok(())=>{self.password_import_busy=true;self.password_import=json!({"stage":"reading"});self.status="Reading the selected CSV for review. No passwords have been imported.".into();},Err(error)=>self.status=error},Ok(None)=>{self.password_import=json!({"stage":"cancelled","message":"No file selected. Existing logins were kept."});},Err(error)=>self.status=error}}
            }
            "password_import_approve"=>{if !self.private&&m.flag&&self.password_import["token"].as_str()==Some(value)&&self.password_import["stage"]=="preview"{match self.vault_job(vault_worker::Job::CommitCsv(value.into())){Ok(())=>{self.password_import_busy=true;self.password_import["stage"]=json!("importing");},Err(error)=>self.status=error}}}
            "password_import_cancel"=>{if let Some(worker)=&self.vault{worker.cancel_import();let _=worker.submit(vault_worker::Job::CancelCsv(value.into()));}self.password_import=json!({"stage":"cancelling","message":"Cancelling the pending importâ€¦"});}
            "credential_bounds"=>{if self.credential_ui.is_object(){if let Ok(bounds)=serde_json::from_str::<Vec<f64>>(value){if bounds.len()==4&&bounds.iter().all(|n|n.is_finite()&&*n>=0.&&*n<=32000.){self.credential_ui["bounds"]=json!(bounds);self.sync_views();}}}return;}
            "credential_preferences"=>{if !self.private{if let Ok(prefs)=serde_json::from_str::<credentials::Preferences>(value){if prefs.never.len()<=500&&prefs.never.iter().all(|site|credentials::origin(site).as_ref()==Some(site)){self.profile.credentials=prefs;self.credential_candidate=None;self.credential_request=None;self.credential_ui=Value::Null;for page in self.pages.values_mut(){page.credential_session.take();}if self.profile.credentials.enabled{if let Err(error)=self.vault_job(vault_worker::Job::Open){self.status=error;}}save=true;}}}}
            "credential_dismiss"=>{if let Some(candidate)=self.credential_candidate.take(){if m.flag&&!self.private&&!self.profile.credentials.never.contains(&candidate.request.origin){self.profile.credentials.never.push(candidate.request.origin);save=true;}}self.credential_request=None;self.credential_ui=Value::Null;}
            "credential_save"=>{if let Some(candidate)=self.credential_candidate.take(){if candidate.request.token==value&&candidate.expires>Instant::now()&&self.credential_valid(&candidate.request){let _=self.vault_job(vault_worker::Job::CaptureSave(candidate.request.origin,candidate.username,candidate.password));}self.credential_ui=Value::Null;}}
            "credential_fill"=>{if let Some(request)=self.credential_request.clone(){if request.token==value&&self.credential_valid(&request){if let Err(error)=self.vault_job(vault_worker::Job::Fill(request,m.id as i64)){self.status=error;}self.credential_ui=Value::Null;}}}
            "password_export_chrome"=>{if !self.private&&m.flag{if let Err(error)=password_csv::open_chrome_export(){self.status=error;}}}
            "vault_notes"=>{if !self.private{self.vault_reveal=Some((m.id as i64,m.other,self.browser.session.active));if let Err(error)=self.vault_job(vault_worker::Job::Notes(m.id as i64,m.other)){self.status=error;}}}
            "vault_open" => {
                if let Err(e) = self.vault_job(vault_worker::Job::Open) {
                    self.vault_error = e;
                }
            }
            "save_password" => match serde_json::from_str::<VaultMetadata>(value) {
                Ok(meta) => {
                    let record = vault::Record {
                        site: meta.site,
                        username: meta.username,
                        password: m.password,
                        folder: meta.folder,
                        notes: String::new(),
                    };
                    if let Err(e) = self.vault_job(vault_worker::Job::Save(m.id as i64, record,meta.notes)) {
                        self.status = e;
                    }
                }
                Err(_) => self.status = "Check the login fields.".into(),
            },
            "delete_password" | "reveal_password" | "copy_password" => {
                if m.flag {
                    let job = match name {
                        "delete_password" => vault_worker::Job::Delete(m.id as i64),
                        "copy_password" => vault_worker::Job::Copy(m.id as i64),
                        _ => {
                            self.vault_reveal =
                                Some((m.id as i64, m.other, self.browser.session.active));
                            vault_worker::Job::Reveal(m.id as i64, m.other)
                        }
                    };
                    if let Err(e) = self.vault_job(job) {
                        self.status = e;
                    }
                } else {
                    self.status = "Confirm this password action first.".into();
                }
            }
            "generate_password" => {
                if let Err(e) = self.vault_job(vault_worker::Job::Generate(m.other, m.id as usize))
                {
                    self.status = e;
                }
            }
            "vault_backup" => {
                if m.flag {
                    if let Err(e) = self.vault_job(vault_worker::Job::Backup) {
                        self.status = e;
                    }
                }
            }
            "restore_vault_backup" => {
                if m.flag {
                    if self.private { self.status="Vault recovery is unavailable in private windows.".into(); }
                    else if let Err(e)=self.vault_job(vault_worker::Job::Restore(value.to_owned())){self.status=e;}
                }
            }
            "privacy_save" => match serde_json::from_str::<preferences::Privacy>(value) {
                Ok(p) if p.validate() => {
                    self.profile.privacy = p;
                    diagnostics::set_enabled(
                        self.self_test || (!self.private && self.profile.privacy.local_diagnostics),
                    );
                    save = true;
                    for (id, page) in &mut self.pages {
                        page.policy_ready = false;
                        page.navigation_gate.set(false);
                        page.configured_at = Instant::now();
                        let id = *id;
                        let proxy = self.proxy.clone();
                        let result = self.policy.configure(
                            &page.view,
                            id,
                            &self.profile.privacy,
                            move |result| {
                                let _ = proxy.send_event(Event::Configured(id, false, result));
                            },
                        );
                        if let Err(e) = result {
                            self.status = e;
                        }
                    }
                    if self.status.is_empty() {
                        self.status =
                            "Privacy preferences saved. Reload open pages to apply cookie changes."
                                .into();
                    }
                }
                _ => self.status = "Invalid privacy preferences.".into(),
            },
            "performance_save" => match serde_json::from_str::<preferences::Performance>(value) {
                Ok(mut p) if p.validate() => {
                    if self.private {
                        p.hardware_acceleration = self.hardware_acceleration;
                    }
                    self.profile.performance = p;
                    save = true;
                    self.status=if self.profile.performance.hardware_acceleration!=self.hardware_acceleration{"Saved. Close this profile's window and reopen it to change hardware acceleration."}else{"Performance preferences saved."}.into();
                }
                _ => self.status = "Choose a valid inactive-tab timeout.".into(),
            },
            "keep_awake" => {
                if let Some(tab) = self.browser.tab_mut(id) {
                    tab.keep_awake = m.flag;
                    save = true;
                }
            }
            "wake" | "wake_tab" => {
                if let Some(page) = self.pages.get_mut(&id) {
                    web_policy::resume(&page.view);
                    page.sleeping = false;
                    page.last_used = Instant::now();
                }
                self.browser.activate(id);
            }
            "clear_browsing_data" => {
                if m.flag {
                    match serde_json::from_str::<ClearOptions>(value) {
                        Ok(options) => {
                            if let Err(e) = self.clear_data(options) {
                                self.status = e;
                            }
                        }
                        Err(_) => self.status = "Invalid browsing-data selection.".into(),
                    }
                }
            }
            "profile_create" | "profile_rename" => {
                #[derive(Deserialize)]
                struct Edit {
                    #[serde(default)]
                    id: String,
                    name: String,
                    icon: String,
                }
                if !self.private {
                    match serde_json::from_str::<Edit>(value) {
                        Ok(p) => {
                            if let Ok(active) = profiles::active() {
                                let result = if name == "profile_create" {
                                    profiles::Catalog::create(&active.root, &p.name, &p.icon)
                                        .map(|_| ())
                                } else {
                                    profiles::Catalog::rename(&active.root, &p.id, &p.name, &p.icon)
                                };
                                if let Err(e) = result {
                                    self.status = e;
                                }
                            }
                        }
                        Err(_) => self.status = "Check the profile name and icon.".into(),
                    }
                }
            }
            "profile_picker_setting"=>{
                if !self.private{if let Err(error)=profiles::root_directory().and_then(|root|profiles::Catalog::edit(&root,|catalog|{catalog.show_picker=m.flag;Ok(())})){self.status=error;}}
            }
            "profile_open" => {
                if let Ok(active) = profiles::active() {
                    if profiles::Catalog::load(&active.root)
                        .is_ok_and(|c| c.profiles.iter().any(|p| p.id == value))
                    {
                        if profile_windows::focus(&active.root, value) {
                            let _ = profiles::Catalog::select(&active.root, value);
                            return;
                        }
                        let _ = profiles::Catalog::select(&active.root, value);
                        match std::env::current_exe().and_then(|exe| {
                            std::process::Command::new(exe)
                                .arg(format!("--profile={value}"))
                                .spawn()
                        }) {
                            Ok(_) => {}
                            Err(_) => self.status = "Could not open this profile's window.".into(),
                        }
                    }
                }
            }
            "profile_delete" => {
                if !self.private && m.flag {
                    if let Ok(active) = profiles::active() {
                        match profiles::Catalog::delete(&active.root, value) {
                            Ok(path) => {
                                self.status =
                                    format!("Profile removed. Recoverable data: {}", path.display())
                            }
                            Err(e) => self.status = e,
                        }
                    }
                }
            }
            "import_bookmarks" => {
                let entries = serde_json::from_str::<Vec<profile::Entry>>(value);
                match entries {
                    Ok(entries) if entries.len() <= 5000 => {
                        let mut count = 0;
                        let parsed=entries.len();let mut duplicates=0;let mut skipped=0;
                        for entry in entries {
                            if let Ok(url) = url::Url::parse(&entry.url) {
                                if self.profile.bookmarks.iter().any(|b|b.url==url.as_str()){duplicates+=1;continue;}
                                if self.profile.bookmarks.len()>=10000{skipped+=1;continue;}
                                if matches!(url.scheme(), "http" | "https")
                                    && url.username().is_empty()
                                    && url.password().is_none()
                                    && url.host_str().is_some()
                                    && !self.profile.bookmarks.iter().any(|b| b.url == url.as_str())
                                {
                                    self.profile.bookmarks.push(profile::Entry {
                                        url: url.to_string(),
                                        title: entry.title.chars().take(200).collect(),
                                        time: 0,
                                    });
                                    count += 1;
                                    continue;
                                }
                            }
                            skipped+=1;
                        }
                        self.import_state["html"]=json!({"token":m.other,"added":count,"duplicates":duplicates,"skipped":skipped,"parsed":parsed});
                        self.status = format!("Added {count} bookmarks; {duplicates} duplicates kept; {skipped} entries skipped.");
                        save = true;
                    }
                    _ => {
                        self.status =
                            "Choose a bookmarks HTML file containing up to 5,000 bookmarks.".into()
                    }
                }
            }
            "setup_finish" => {
                if !self.private {
                    #[derive(Deserialize)]struct Identity{name:String,icon:String}
                    if let Ok(identity)=serde_json::from_str::<Identity>(value){
                        if let Ok(active)=profiles::active(){if let Err(error)=profiles::Catalog::rename(&active.root,&active.identity.id,&identity.name,&identity.icon){self.status=error;return;}}
                    }else if !value.is_empty(){self.status="Check the profile name and icon.".into();return;}
                    self.profile.onboarding_complete = true;
                    self.status="Welcome to Stride.".into();
                    save = true;
                }
            }
            "window_minimize" => {
                if let Some(window) = &self.window {
                    window.set_minimized(true);
                }
                return;
            }
            "window_maximize" => {
                if let Some(window) = &self.window {
                    window.set_maximized(!window.is_maximized());
                }
            }
            "window_close" => {
                self.save();
                self.request_close(event_loop);
                return;
            }
            "window_drag" => {
                if let Some(window) = &self.window {
                    let _ = window.drag_window();
                }
                return;
            }
            "window_menu" => {
                if let (Some(window), Ok(point)) =
                    (&self.window, serde_json::from_str::<[f64; 2]>(value))
                {
                    let inset = window_frame::inset(window.is_maximized());
                    if point.iter().all(|p| p.is_finite()) {
                        window.show_window_menu(LogicalPosition::new(
                            point[0] + inset,
                            point[1] + inset,
                        ));
                    }
                }
                return;
            }
            "favorite_save" => {
                match serde_json::from_str::<new_tab::Favorite>(value)
                    .map_err(|e| e.to_string())
                    .and_then(|f| self.profile.favorite_save(f))
                {
                    Ok(()) => save = true,
                    Err(error) => self.status = error,
                }
            }
            "favorite_remove" => {
                self.profile.favorite_remove(m.id);
                save = true;
            }
            "favorite_move" => {
                self.profile.favorite_move(m.id, m.other);
                save = true;
            }
            "newtab_reset" => {
                if m.flag && !self.new_tab_busy {
                    self.profile.new_tab = Default::default();
                    self.profile.favorites = Some(vec![]);
                    save = true;
                    self.status = "New tab reset for this profile.".into();
                }
            }
            "newtab_apply" => {
                if !self.new_tab_busy {
                    match serde_json::from_str::<new_tab::Update>(value) {
                        Ok(update) => {
                            if let Ok(root) = profile::directory() {
                                let inherited = root.join("NewTabAssets");
                                let assets = self
                                    .private_dir
                                    .as_ref()
                                    .unwrap_or(&root)
                                    .join("NewTabAssets");
                                let proxy = self.proxy.clone();
                                self.new_tab_busy = true;
                                std::thread::spawn(move || {
                                    let _ = proxy.send_event(Event::NewTabSaved(new_tab::apply(
                                        update, &assets, &inherited,
                                    )));
                                });
                            }
                        }
                        Err(_) => self.status = "Could not read the new-tab preferences.".into(),
                    }
                }
            }
            "ready" => {
                self.ready = true;
                if !self.private&&self.profile.credentials.enabled{let _=self.vault_job(vault_worker::Job::Open);}
                event_loop.set_control_flow(ControlFlow::WaitUntil(
                    Instant::now() + Duration::from_secs(5),
                ));
                diagnostics::record("shell: ready");
                if self.self_test {
                    if let Some(chrome) = &self.chrome {
                        let phase = if std::env::args().any(|a| a == "--ui-self-test-restart") {
                            "restart"
                        } else {
                            "initial"
                        };
                        let _ = chrome.evaluate_script(&format!(
                            "window.STRIDE_TEST_PHASE='{phase}';{}",
                            include_str!("ui-self-test.js")
                        ));
                    }
                }
            }
            "ui_test" => {
                let _ = self.proxy.send_event(Event::UiTest(m.value));
                return;
            }
            "overlay" => self.overlay = m.flag,
            "open" | "navigate" => self.navigate(value),
            "new_tab" => {
                self.browser.add(model::NEW_TAB.into());
                save = true;
            }
            "select_tab" => self.browser.activate(id),
            "close_tab" | "close_active" => {
                let closes_window = self.browser.user_tabs().count() == 1;
                self.deny_tab_prompts(id);
                self.pages.remove(&id);
                self.policy.remove(id);
                self.browser.close(id);
                save = true;
                if closes_window {
                    self.save();
                    self.request_close(event_loop);
                    return;
                }
            }
            "reopen" => {
                self.browser.reopen();
                save = true;
            }
            "restore_closed" => {
                self.browser.restore_closed(id);
                save = true;
            }
            "reorder" => {
                self.browser.reorder(id, m.other);
                save = true;
            }
            "pin" => {
                if let Some(tab) = self.browser.tab_mut(id) {
                    tab.pinned = !tab.pinned;
                    tab.group = None;
                }
                save = true;
            }
            "discard" => {
                self.deny_tab_prompts(id);
                self.pages.remove(&id);
                self.policy.remove(id);
                self.status = "Tab unloaded; it will reload when selected.".into();
            }
            "split" => {
                if m.other == 0 {
                    self.browser.split = None;
                } else if !self.browser.set_split(m.other) {
                    self.status = "Choose another website tab in this Space.".into();
                }
            }
            "tab_group" => {
                if let Some(tab) = self.browser.tab_mut(id) {
                    tab.group = if m.other == 0 { None } else { Some(m.other) };
                }
                save = true;
            }
            "move_space" => {
                if self.profile.spaces.iter().any(|s| s.id == m.other) {
                    if let Some(tab) = self.browser.tab_mut(id) {
                        tab.space = m.other;
                        tab.group = None;
                    }
                    self.browser.switch_space(m.other);
                    save = true;
                }
            }
            "space" => {
                if self.profile.spaces.iter().any(|s| s.id == id) {
                    self.browser.switch_space(id);
                    save = true;
                }
            }
            "new_space" => {
                let title = value.trim();
                if !title.is_empty() {
                    let id = self.profile.spaces.iter().map(|s| s.id).max().unwrap_or(0) + 1;
                    self.profile.spaces.push(model::Space {
                        id,
                        name: title.chars().take(40).collect(),
                        color: self.profile.preferences.accent.clone(),
                    });
                    self.browser.switch_space(id);
                    save = true;
                }
            }
            "edit_space" => {
                #[derive(Deserialize)]struct Edit{name:String,color:String}
                match serde_json::from_str::<Edit>(value){Ok(edit)=>match spaces::edit(&mut self.profile,id,&edit.name,&edit.color){Ok(())=>save=true,Err(e)=>self.status=e},Err(_)=>self.status="Check the Space name and color.".into()}
            }
            "delete_space" => {
                if m.flag{match spaces::remove(&mut self.profile,&mut self.browser,id,m.other){Ok(())=>{save=true;self.status="Space removed. Its tabs and groups were moved to the selected Space.".into();},Err(e)=>self.status=e}}
            }
            "new_group" => {
                if !value.trim().is_empty() {
                    let group = self.profile.groups.iter().map(|g| g.id).max().unwrap_or(0) + 1;
                    self.profile.groups.push(model::Group {
                        id: group,
                        space: self.browser.session.space,
                        name: value.chars().take(40).collect(),
                        color: self.profile.preferences.accent.clone(),
                        collapsed: false,
                    });
                    if let Some(tab) = self.browser.tab_mut(id) {
                        tab.group = Some(group);
                    }
                    save = true;
                }
            }
            "group_toggle" => {
                if let Some(g) = self.profile.groups.iter_mut().find(|g| g.id == id) {
                    g.collapsed = !g.collapsed;
                }
                save = true;
            }
            "group_color" => {
                if model::valid_color(value) {
                    if let Some(g) = self.profile.groups.iter_mut().find(|g| g.id == id) {
                        g.color = value.into();
                    }
                    save = true;
                }
            }
            "layout" => {
                if matches!(value, "horizontal" | "vertical") {
                    self.profile.preferences.layout = value.into();
                    save = true;
                }
            }
            "sidebar" => {
                self.profile.preferences.sidebar_open = !self.profile.preferences.sidebar_open;
                save = true;
            }
            "collapse_sidebar" => {
                self.profile.preferences.sidebar_keep_expanded =
                    !self.profile.preferences.sidebar_keep_expanded;
                save = true;
            }
            "keep_sidebar_expanded" => {
                self.profile.preferences.sidebar_keep_expanded = m.flag;
                save = true;
            }
            "browser_theme"=>{match serde_json::from_str::<themes::Settings>(value).map_err(|_|"The theme settings are invalid.".to_owned()).and_then(|theme|{theme.validate()?;Ok(theme)}){Ok(theme)=>{self.profile.browser_theme=theme;if let Some(window)=&self.window{window.set_theme(window_frame::theme(self.profile.browser_theme.mode(&self.profile.theme)));}self.status="Browser theme saved. Your wallpaper and accent were preserved.".into();save=true;},Err(error)=>self.status=error}}
            "theme" => {
                if matches!(value, "light" | "dark" | "system") {
                    self.profile.theme = value.into();
                    if let Some(window) = &self.window {
                        window.set_theme(window_frame::theme(value));
                    }
                    save = true;
                }
            }
            "accent" => {
                if model::valid_color(value) {
                    self.profile.preferences.accent = value.into();
                    save = true;
                }
            }
            "search_engine" => {
                if matches!(value, "google" | "bing" | "duckduckgo") {
                    self.profile.preferences.search_engine = value.into();
                    save = true;
                }
            }
            "suggestions" => {
                self.profile.preferences.suggestions = m.flag;
                save = true;
            }
            "restore" => {
                self.profile.restore = m.flag;
                save = true;
            }
            "private" => {
                let profile_id = profiles::active()
                    .map(|p| p.identity.id.clone())
                    .unwrap_or_else(|_| "default".into());
                match std::env::current_exe().and_then(|exe| {
                    std::process::Command::new(exe)
                        .arg("--private")
                        .arg(format!("--profile={profile_id}"))
                        .spawn()
                }) {
                    Ok(_) => {}
                    Err(error) => self.status = error.to_string(),
                }
            }
            "history" | "settings" | "bookmarks" | "downloads" | "passwords" | "permissions"
            | "extensions" => {
                self.navigate(&format!("stride://{name}"));
                if name == "extensions" {
                    self.refresh_extensions();
                }
            }
            "focus_address" | "command" | "find" => {
                self.overlay = name == "command";
                if name == "find" {
                    self.find_open = true;
                }
                if let Some(chrome) = &self.chrome {
                    let _ = chrome.focus();
                    let _ =
                        chrome.evaluate_script(&format!("window.browserAction({})", json!(name)));
                }
            }
            "find_close" => self.find_open = false,
            "find_text" => {
                if !value.is_empty() {
                    self.script(&format!(
                        "window.find({},false,{},true,false,false,false);''",
                        json!(value),
                        !m.flag
                    ));
                }
            }
            "tab_1" | "tab_2" | "tab_3" | "tab_4" | "tab_5" | "tab_6" | "tab_7" | "tab_8"
            | "tab_9" => {
                self.browser.shortcut_tab(name[4..].parse().unwrap_or(0));
            }
            "next_tab" | "previous_tab" => {
                let ids: Vec<_> = self.browser.user_tabs()
                    .filter(|t| t.space == self.browser.session.space)
                    .map(|t| t.id)
                    .collect();
                if let Some(index) = ids.iter().position(|i| *i == self.browser.session.active) {
                    self.browser.activate(
                        ids[(index
                            + if name == "previous_tab" {
                                ids.len() - 1
                            } else {
                                1
                            })
                            % ids.len()],
                    );
                }
            }
            "back" => {
                if let Some(view) = self.active_view() {
                    let _ = view.go_back();
                }
            }
            "forward" => {
                if let Some(view) = self.active_view() {
                    let _ = view.go_forward();
                }
            }
            "reload" => {
                if let Some(view) = self.active_view() {
                    let _ = view.reload();
                }
            }
            "stop" => {
                if let Some(view) = self.active_view() {
                    let _ = view.evaluate_script("window.stop()");
                }
            }
            "zoom_in" | "zoom_out" | "zoom_reset" => {
                if let Some(page) = self.pages.get_mut(&id) {
                    page.zoom = if name == "zoom_reset" {
                        1.
                    } else {
                        (page.zoom + if name == "zoom_in" { 0.1 } else { -0.1 }).clamp(0.25, 3.)
                    };
                    let _ = page.view.zoom(page.zoom);
                }
            }
            "print" => {
                if let Some(view) = self.active_view() {
                    let _ = view.print();
                }
            }
            "reader" => self.script(include_str!("reader.js")),
            "pip" => self.script(include_str!("pip.js")),
            "active_downloads" => {
                if let Some(view) = self.content_view() {
                    if let Err(error) = native::Native::downloads(view) {
                        self.status = error;
                    }
                } else {
                    self.status = "There are no active website downloads in this window.".into();
                }
            }
            "download_dismiss"=>{self.active_downloads.retain(|row|row["id"].as_str()!=Some(value)||!matches!(row["state"].as_str(),Some("completed"|"cancelled"|"failed")));}
            "download_file"=>{let path=self.active_downloads.iter().find(|row|row["id"].as_str()==Some(value)&&row["state"]=="completed").and_then(|row|row["path"].as_str()).map(PathBuf::from);if let Some(path)=path{if let Err(error)=downloads::open(&path,m.flag){self.status=error;}}else{self.status="Choose a completed download from this window.".into();}}
            "download_pause" | "download_resume" | "download_cancel" => {
                if let Err(error) = self
                    .native
                    .control_download(value, name.trim_start_matches("download_"))
                {
                    self.status = error;
                }
            }
            "bookmark" => {
                if let Some(tab) = self.browser.tab(id) {
                    let url = tab.url.clone();

                    let title = tab.title.clone();
                    if let Some(index) =
                        self.profile.bookmarks.iter().position(|b| b.url == tab.url)
                    {
                        self.profile.bookmarks.remove(index);
                    } else {
                        self.profile.bookmarks.push(profile::Entry {
                            url,
                            title,
                            time: 0,
                        });
                    }
                    save = true;
                }
            }
            "delete_bookmark" => {
                self.profile.bookmarks.retain(|b| b.url != value);
                self.profile.bookmark_folders.retain(|b| b.url != value);
                save = true;
            }
            "new_folder" => {
                if !value.trim().is_empty() {
                    let id = self.profile.folders.iter().map(|f| f.id).max().unwrap_or(0) + 1;
                    self.profile.folders.push(profile::Folder {
                        id,
                        name: value.chars().take(60).collect(),
                        parent: None,
                    });
                    save = true;
                }
            }
            "bookmark_folder" => {
                self.profile.bookmark_folders.retain(|b| b.url != value);
                if m.other != 0 {
                    self.profile.bookmark_folders.push(profile::BookmarkFolder {
                        url: value.into(),
                        folder: m.other,
                    });
                }
                save = true;
            }
            "clear_history" => {
                if let Err(error) = self.clear_data(ClearOptions {
                    history: true,
                    ..Default::default()
                }) {
                    self.status = error;
                }
            }
            "context_close" => { self.context_native.cancel();self.context_menu = Value::Null; }
            "context_bounds" => {
                if let Ok(bounds)=serde_json::from_str::<[f64;4]>(value){
                    let valid=bounds.iter().all(|v|v.is_finite()&&*v>=0.)&&bounds[2]<=320.&&bounds[3]<=440.;
                    if valid&&self.context_menu.is_object(){self.context_menu["bounds"]=json!(bounds);}
                }
            }
            "context_native_command" => {
                self.context_menu=Value::Null;
                if let Err(error)=self.context_native.execute(m.other,m.id as i32){self.status=error;}
            }
            "context_action" => {
                let menu = self.context_menu.clone();self.context_native.cancel();
                self.context_menu = Value::Null;
                let text = menu.get("selection").and_then(Value::as_str).unwrap_or("").to_owned();
                let link = menu.get("link").and_then(Value::as_str).unwrap_or("").to_owned();
                let image = menu.get("image").and_then(Value::as_str).unwrap_or("").to_owned();
                match value {
                    "inspect"=>{self.developer_tools["dock"]=json!("bottom");}
                    "print"=>{if let Some(view)=self.active_view(){if let Err(e)=view.print(){self.status=e.to_string();}}}
                    "source"=>{
                        let target=self.browser.session.active;let source_id=self.browser.add("stride://source".into());
                        self.source_pages.insert(source_id,json!({"loading":true}));
                        if let Some(page)=self.pages.get(&target){let proxy=self.proxy.clone();if let Err(e)=native::Native::page_source(&page.view,move|result|{let _=proxy.send_event(Event::PageSource(source_id,result));}){self.source_pages.insert(source_id,json!({"error":e}));}}
                    }
                    "back" => { if let Some(page)=self.pages.get(&self.browser.session.active){let _=page.view.evaluate_script("history.back()");} }
                    "forward" => { if let Some(page)=self.pages.get(&self.browser.session.active){let _=page.view.evaluate_script("history.forward()");} }
                    "reload" => { if let Some(page)=self.pages.get(&self.browser.session.active){let _=page.view.reload();} }
                    "copy_text" => { if !text.is_empty(){if let Some(w)=&self.frame{if let Err(e)=clipboard::copy_text(&text,w.raw_window()){self.status=e}else{self.status="Selected text copied.".into()}}} }
                    "copy_link" => { let target=if link.is_empty(){&image}else{&link}; if !target.is_empty(){if let Some(w)=&self.frame{if let Err(e)=clipboard::copy_text(target,w.raw_window()){self.status=e}else{self.status="Address copied.".into()}}} }
                    "open_link" | "open_image" => {
                        let target=if value=="open_link"{&link}else{&image};
                        if model::address(target,&self.profile.preferences.search_engine).is_ok_and(|u|u.starts_with("https://")||u.starts_with("http://")) { self.browser.add(target.clone()); save=true; }
                    }
                    "search_text" => { if !text.is_empty(){self.browser.add(model::search(&text,&self.profile.preferences.search_engine));save=true;} }
                    _ => {}
                }
            }
            "history_file_import"=>{if !self.private&&m.flag{match file_dialog::history(self.frame.as_ref().map(|frame|frame.raw_window()).unwrap_or(0)){Ok(Some(path))=>{if let Some(cancel)=self.import_cancel.take(){cancel.store(true,std::sync::atomic::Ordering::Release);}self.import_generation=self.import_generation.wrapping_add(1);let generation=self.import_generation;let cancel=std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));self.import_cancel=Some(cancel.clone());self.import_state=json!({"busy":true,"stage":"Reading selected history exportâ€¦"});let proxy=self.proxy.clone();std::thread::spawn(move||{let result=history_export::read(&path).and_then(|history|{if cancel.load(std::sync::atomic::Ordering::Acquire){Err("Import cancelled.".into())}else{Ok(chrome_import::Batch{history,..Default::default()})}});let _=proxy.send_event(Event::ImportDone(generation,result));});},Ok(None)=>{},Err(error)=>self.status=error}}}
            "chrome_import_scan" => {
                // Synthetic UI acceptance skips importing; never discover the
                // interactive account's real browser profiles during that test.
                if self.private||self.self_test{return;}
                let proxy=self.proxy.clone();self.import_state["scanning"]=json!(true);
                std::thread::spawn(move||{let _=proxy.send_event(Event::ImportSources(chrome_import::sources()));});
            }
            "chrome_import_start" => {
                if self.private||!m.flag||self.import_cancel.is_some(){return;}
                match serde_json::from_str::<chrome_import::Request>(value){
                    Ok(request)=>{
                        let Ok(root)=profile::directory() else{return;};
                        self.import_generation+=1;let generation=self.import_generation;
                        let cancel=std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));self.import_cancel=Some(cancel.clone());
                        self.import_state=json!({"busy":true,"stage":"Preparing importâ€¦"});let proxy=self.proxy.clone();
                        std::thread::spawn(move||{let result=chrome_import::run(request,&root.join("ImportSnapshots"),&cancel,|phase|{let _=proxy.send_event(Event::ImportProgress(generation,phase.into()));});let _=proxy.send_event(Event::ImportDone(generation,result));});
                    }
                    Err(_)=>self.import_state=json!({"busy":false,"error":"Choose a browser profile and data types."}),
                }
            }
            "chrome_import_cancel" => {
                if let Some(cancel)=self.import_cancel.take(){cancel.store(true,std::sync::atomic::Ordering::Release);self.import_generation+=1;}
                self.import_state=json!({"busy":false,"stage":"Import cancelled. No data was added."});
            }
            "permission_reply" => {
                if let Some(index) = self.prompts.iter().position(|p| p.id == id) {
                    let prompt = self.prompts.remove(index);
                    self.native.permission(id, m.flag);
                    self.profile
                        .permissions
                        .retain(|p| p.origin != prompt.origin || p.kind != prompt.kind);
                    self.profile.permissions.push(profile::SitePermission {
                        origin: prompt.origin,
                        kind: prompt.kind,
                        decision: if m.flag { "allow" } else { "block" }.into(),
                    });
                    self.native.rules(&self.profile.permissions);
                    save = true;
                }
            }
            "reset_permission" => {
                let parts: Vec<_> = value.split('\n').collect();
                if parts.len() == 2 {
                    self.profile
                        .permissions
                        .retain(|p| p.origin != parts[0] || p.kind != parts[1]);
                    self.native.rules(&self.profile.permissions);
                    save = true;
                }
            }
            "extensions_refresh" => self.refresh_extensions(),
            "lens_capture"=>self.capture_lens(),
            "lens_upload_retry"=>self.retry_lens_upload(),
            "lens_cancel_upload"=>{self.cancel_lens_upload();self.lens_result["stage"]=json!("cancelled");self.lens_result["status"]=json!("Image transfer cancelled. A transfer already received by the provider cannot be recalled.");self.lens_result["canRetry"]=json!(false);}
            "lens_preferences"=>{match serde_json::from_str::<lens::Preferences>(value){Ok(preferences)if preferences.valid()=>{self.profile.lens=preferences;save=true;},_=>self.status="Choose one of the supported visual search providers.".into()}}
            "lens_close"=>{self.lens=Value::Null;self.lens_request=None;}
            "lens_save"=>{if m.flag&&self.lens["token"].as_str()==Some(value){match lens::save(self.frame.as_ref().map(|f|f.raw_window()).unwrap_or(0),&m.text){Ok(true)=>self.status="Capture saved to your chosen location.".into(),Ok(false)=>{},Err(error)=>self.status=error}}}
            "lens_search"=>{if m.flag{if let Err(error)=self.start_lens_upload(value,&m.text){self.lens["error"]=json!(error);self.status=error;}}}
            "lens_retry"=>{if let Some(source)=self.lens_result["source"].as_u64(){self.browser.activate(source);self.capture_lens();}}
            "lens_results_close"=>{self.cancel_lens_upload();if let(Some(source),Some(target))=(self.lens_result["source"].as_u64(),self.lens_result["target"].as_u64()){self.browser.close(target);self.deny_tab_prompts(target);self.pages.remove(&target);self.policy.remove(target);self.browser.activate(source);}self.lens_result=Value::Null;}
            "devtools"|"devtools_dock"=>{self.developer_tools["dock"]=json!(if name=="devtools_dock"&&value=="right"{"right"}else{"bottom"});}
            "devtools_close"=>{self.tool_epoch=self.tool_epoch.wrapping_add(1);self.developer_tools["dock"]=Value::Null;self.tool_subscription.take();self.developer_tools["target"]=json!(0);self.developer_tools["results"]=json!({});self.developer_tools["network"]=json!([]);self.developer_tools["console"]=json!([]);}
            "devtools_detach"=>{if let Some(view)=self.active_view(){let _=unsafe{view.webview().OpenDevToolsWindow()};}}
            "devtools_query"=>{
                let target=self.browser.session.active;
                if self.developer_tools["dock"].as_str().is_some()&&self.developer_tools["target"].as_u64()==Some(target){
                    if let Some(page)=self.pages.get(&target){let p=self.proxy.clone();let epoch=self.tool_epoch;let kind=value.to_owned();
                        let result=if value=="source"{native::Native::page_source(&page.view,move|result|{let _=p.send_event(Event::ToolResult(target,epoch,kind,result.map(|text|json!({"source":text.chars().take(65536).collect::<String>()}))));})}else{developer_tools::query(&page.view,value,&m.text,move|result|{let _=p.send_event(Event::ToolResult(target,epoch,kind,result));})};
                        if let Err(error)=result{self.status=error;}
                    }
                }
            }
            "extension_install" => {
                if !self.private&&!self.extension_busy{
                    match profile::directory(){Err(error)=>self.status=error,Ok(root)=>{self.extension_busy=true;self.extension_review=None;let source=value.to_owned();let proxy=self.proxy.clone();std::thread::spawn(move||{let _=proxy.send_event(Event::ExtensionReviewed(extensions::prepare(&root,&source)));});}}
                }
            }
            "extension_cancel"=>{if !self.extension_busy{self.extension_review=None;}}
            "extension_approve"=>{
                if !self.private&&!self.extension_busy&&m.flag&&self.extension_review.as_ref().is_some_and(|c|c.metadata.token==value){
                    if let Err(error)=self.ensure_manager(){self.status=error;}else if let (Some(candidate),Some(view))=(self.extension_review.clone(),self.content_view()){
                        let p=self.proxy.clone();let copy=candidate.clone();let result=native::Native::install_extension(view,&candidate.folder.to_string_lossy(),move|result|{let _=p.send_event(Event::ExtensionInstalled(copy,result));});
                        match result{Ok(())=>{self.extension_busy=true;self.extension_review=None;},Err(error)=>self.status=error}
                    }
                }
            }
            "extension_pin"=>{if !self.private&&value.len()==32&&value.bytes().all(|b|(b'a'..=b'p').contains(&b))&&self.extensions.as_array().is_some_and(|rows|rows.iter().any(|row|row["id"].as_str()==Some(value)&&row["managed"]==true)){self.profile.extension_pins.retain(|id|id!=value);if m.flag&&self.profile.extension_pins.len()<16{self.profile.extension_pins.push(value.into());}save=true;}}
            "extension_options"=>{if !self.private&&self.extensions.as_array().is_some_and(|rows|rows.iter().any(|row|row["id"].as_str()==Some(value)&&row["enabled"]==true)){match profile::directory().and_then(|root|extensions::options_url(&root,value)){Ok(url)=>{self.browser.add(url);},Err(error)=>self.status=error}}}
            "extension_enable" | "extension_disable" | "extension_remove" => {
                if !self.private&& !self.extensions.as_array().is_some_and(|rows|rows.iter().any(|row|row["id"].as_str()==Some(value)&&row["managed"]==true)){self.status="Stride leaves runtime and unrecognized extension components unchanged. Use the unpacked review flow for packages you own and trust.".into();}
                else if !self.private {
                    let p = self.proxy.clone();
                    if let Err(error) = self.native.change_extension(
                        value,
                        if name == "extension_enable" {
                            "enable"
                        } else if name == "extension_disable" {
                            "disable"
                        } else {
                            "remove"
                        },
                        move |r| {
                            let _ = p.send_event(Event::NativeDone(r));
                        },
                    ) {
                        self.status = error;
                    }
                }
            }
            _ => {}
        }
        if matches!(name, "keep_awake" | "pin" | "performance_save") {
            for page in self.pages.values_mut() {
                if page.sleeping {
                    web_policy::resume(&page.view);
                    page.sleeping = false;
                    page.last_used = Instant::now();
                }
            }
        }
        if save {
            self.save();
        }
        self.publish();
    }
}
impl ApplicationHandler<Event> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.start(event_loop);
    }
    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
        if matches!(cause, StartCause::ResumeTimeReached { .. }) && !self.ready {
            self.startup_failure(
                event_loop,
                "Stride's interface did not become ready. See startup.log in your browser profile folder.",
            );
        }
        if matches!(cause, StartCause::ResumeTimeReached { .. }) && self.ready {
            let old_status = self.status.clone();
            let incoming=self.poll_window_requests();
            self.maintenance();
            if self.lens_request.as_ref().is_some_and(|r|r.started.elapsed()>Duration::from_secs(20)){self.lens_request=None;self.status="Page capture timed out. Wait for the page to load, then retry.".into();}
            if incoming||self.lens_request.is_some()||self.credential_candidate.is_some()||self.benchmark.is_some()||self.lens_upload.is_some()||self.status != old_status
                || self
                    .browser
                    .tab(self.browser.session.active)
                    .is_some_and(|t| t.url.starts_with("stride://settings/performance"))
            {
                self.publish();
            }
            if self
                .clear_started
                .is_some_and(|t| t.elapsed() > Duration::from_secs(20))
            {
                self.clear_started = None;
                self.clearing = 0;
                self.clearing_error="The runtime did not confirm data clearing within 20 seconds. Clearing is unverified.".into();
                self.status = self.clearing_error.clone();
                if self.closing {
                    show_error(&self.clearing_error);
                    event_loop.exit();
                } else {
                    self.publish();
                }
            }
            event_loop.set_control_flow(ControlFlow::WaitUntil(
                Instant::now() + Duration::from_secs(5),
            ));
        }
    }
    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: Event) {
        match event {
            Event::CredentialMessage(tab,epoch,payload)=>{
                let Ok(notice)=serde_json::from_str::<credentials::Notice>(&payload.0)else{return;};if notice.form.len()>64||notice.username.len()>512||notice.password.0.len()>4096{return;}
                let request=credentials::Request{tab,epoch,form:notice.form,origin:notice.origin,token:crypto::id().unwrap_or_default()};if request.token.is_empty()||!self.credential_valid(&request){return;}
                match notice.kind.as_str(){
                    "focus" if self.profile.credentials.offer_fill=>{self.credential_request=Some(request.clone());let _=self.vault_job(vault_worker::Job::Accounts(request));}
                    "submitted" if self.profile.credentials.offer_save&&!self.profile.credentials.never.contains(&request.origin)&&!notice.password.0.is_empty()=>{self.credential_candidate=Some(credentials::Candidate{request,username:notice.username,password:notice.password,expires:Instant::now()+Duration::from_secs(90),checked:None});}
                    "form-gone"=>{if let Some(candidate)=&self.credential_candidate{if candidate.request.tab==tab&&candidate.request.form==request.form&&candidate.request.epoch==request.epoch{self.credential_ui=json!({"stage":"save","token":candidate.request.token,"origin":candidate.request.origin,"username":candidate.username,"update":self.vault_rows.as_array().is_some_and(|rows|rows.iter().any(|row|row["site"]==candidate.request.origin&&row["username"].as_str()==Some(candidate.username.trim())))});}}}
                    _=>{}
                }
            }
            Event::CredentialChecked(token,epoch,result)=>{if result.is_ok_and(|value|value["result"]["value"]==true){if let Some(candidate)=&mut self.credential_candidate{if !self.private&&self.profile.credentials.enabled&&candidate.request.tab==self.browser.session.active&&candidate.request.token==token&&candidate.expires>Instant::now()&&self.pages.get(&candidate.request.tab).and_then(|p|p.credential_session.as_ref().map(|s|(p,s))).is_some_and(|(p,s)|s.epoch==epoch&&s.origin==candidate.request.origin&&s.current(&p.view)){candidate.request.epoch=epoch;self.credential_ui=json!({"stage":"save","token":candidate.request.token,"origin":candidate.request.origin,"username":candidate.username,"update":self.vault_rows.as_array().is_some_and(|rows|rows.iter().any(|row|row["site"]==candidate.request.origin&&row["username"].as_str()==Some(candidate.username.trim())))});}}}}
            Event::CredentialFilled(token,result)=>{if self.credential_request.as_ref().is_some_and(|r|r.token==token&&self.credential_valid(r)){self.status=if result.is_ok_and(|value|value["result"]["value"]==true){"Sign-in fields filled. Stride did not submit the form.".into()}else{"The form changed or could not be filled. No form was submitted.".into()};}if let Some(request)=&self.credential_request{if let Some(page)=self.pages.get(&request.tab){let _=page.view.focus();}}self.credential_request=None;}
            Event::ImportSources(sources)=>{self.chrome_sources=sources;self.import_state["scanning"]=json!(false);}
            Event::PageSource(id,result)=>{if self.browser.tab(id).is_none(){return;}self.source_pages.insert(id,match result{Ok(content)=>json!({"text":content}),Err(error)=>json!({"error":error})});}
            Event::ImportProgress(generation,phase)=>{if generation!=self.import_generation||self.import_cancel.is_none(){return;}self.import_state["stage"]=json!(phase);}
            Event::ImportDone(generation,result)=>{
                if generation!=self.import_generation||self.import_cancel.is_none(){return;}
                self.import_cancel=None;
                match result{Ok(batch)=>{let preferences=batch.preferences.is_some();let report=chrome_import::merge(&mut self.profile,batch);let status=format!("Imported {} bookmarks and {} history entries; {} duplicates skipped; {} preferences applied.",report.bookmarks,report.history,report.duplicates,report.preferences);self.import_state=json!({"busy":false,"stage":"Import complete","report":report});self.save();if preferences{self.action(Message{name:"privacy_save".into(),value:serde_json::to_string(&self.profile.privacy).unwrap_or_default(),..Default::default()},event_loop);}self.status=status;},Err(error)=>self.import_state=json!({"busy":false,"error":error})}
            }
            Event::Vault(reply)=>{
                match reply{
                    vault_worker::Reply::Ready{rows,migrated,message}=>{self.vault_rows=json!(rows);self.vault_open=true;self.vault_error.clear();if migrated{self.profile.passwords.clear();self.save();}if !message.is_empty(){self.status=message;}}
                    vault_worker::Reply::Error(error)=>{if !self.vault_open{self.vault_error=error.clone();}self.status=error;}
                    vault_worker::Reply::Locked(error)=>{self.vault_open=false;self.vault_rows=json!([]);self.vault_reveal=None;self.vault_error=error.clone();self.status=error;}
                    vault_worker::Reply::Reveal(id,token,secret)=>{
                        let allowed=self.vault_reveal.take()==Some((id,token,self.browser.session.active))&&self.browser.tab(self.browser.session.active).is_some_and(|t|t.url=="stride://passwords");
                        if allowed{self.post_secret("vault_reveal",id,token,&secret);}
                    }
                    vault_worker::Reply::Accounts(request,rows)=>{if self.credential_request.as_ref().is_some_and(|r|r.token==request.token)&&self.credential_valid(&request)&&!rows.is_empty(){self.credential_ui=json!({"stage":"accounts","token":request.token,"origin":request.origin,"items":rows});}}
                    vault_worker::Reply::Fill(request,username,password)=>{if self.credential_valid(&request)&&self.credential_request.as_ref().is_some_and(|r|r.token==request.token){if let Some(session)=self.pages.get(&request.tab).and_then(|p|p.credential_session.as_ref()){let proxy=self.proxy.clone();let token=request.token.clone();if let Err(error)=session.fill(&request.form,&username,&password.0,move|result|{let _=proxy.send_event(Event::CredentialFilled(token,result));}){self.status=error;}}}}
                    vault_worker::Reply::Notes(id,token,secret)=>{let allowed=self.vault_reveal.take()==Some((id,token,self.browser.session.active))&&self.browser.tab(self.browser.session.active).is_some_and(|tab|tab.url=="stride://passwords");if allowed{self.post_secret("vault_notes",id,token,&secret);}}
                    vault_worker::Reply::Generated(token,secret)=>{if self.browser.tab(self.browser.session.active).is_some_and(|t|t.url=="stride://passwords"){self.post_secret("vault_generated",0,token,&secret);}}
                    vault_worker::Reply::CsvPreview(preview)=>{self.password_import_busy=false;self.password_import=preview;}
                    vault_worker::Reply::CsvCancelled=>{self.password_import_busy=false;self.password_import=json!({"stage":"cancelled","message":"Password import cancelled. Existing logins were kept."});}
                    vault_worker::Reply::CsvError(error)=>{self.password_import_busy=false;self.password_import=json!({"stage":"error","message":error});}
                    vault_worker::Reply::CsvImported{rows,added,duplicates,skipped}=>{self.password_import_busy=false;self.password_import=json!({"stage":"complete","added":added,"duplicates":duplicates,"skipped":skipped});self.vault_rows=json!(rows);self.vault_open=true;self.vault_error.clear();self.status=format!("Imported {added} logins; {duplicates} duplicates kept unchanged; {skipped} unsupported rows skipped. A verified encrypted backup was created. The original CSV was left unchanged.");},
                    vault_worker::Reply::Copied=>self.status="Password copied. Stride clears it after 15 seconds if the clipboard is unchanged.".into(),
                    vault_worker::Reply::Backup(path)=>self.status=format!("Encrypted vault backup verified: {}",path.display()),
                }
            }
            Event::Configured(id,initial,result)=>{
                if let Some(page)=self.pages.get_mut(&id){match result{Ok(caps)=>{self.capabilities=caps;page.policy_ready=true;page.navigation_gate.set(true);if initial{if let Some(tab)=self.browser.tab(id){if let Err(e)=page.view.load_url(&tab.url){self.status=e.to_string();}}}},Err(e)=>{page.policy_ready=false;page.navigation_gate.set(false);let _=unsafe{page.view.webview().Stop()};self.status=e;if let Some(tab)=self.browser.tab_mut(id){tab.loading=false;}}}}
            }
            Event::SleepGuard(id,safe)=>{let eligible=safe&&self.sleep_eligible(id);if let Some(page)=self.pages.get_mut(&id){page.checking_sleep=false;if eligible{let proxy=self.proxy.clone();let _=web_policy::suspend(&page.view,move|success|{let _=proxy.send_event(Event::Suspended(id,success));});}}}
            Event::Suspended(id,success)=>{let eligible=self.sleep_eligible(id);if let Some(page)=self.pages.get_mut(&id){if !eligible{web_policy::resume(&page.view);page.sleeping=false;}else if success{page.sleeping=true;web_policy::low_memory(&page.view);}}}
            Event::Cleared(result)=>{if let Err(e)=result{self.clearing_error=e;}self.clearing=self.clearing.saturating_sub(1);if self.clearing==0{self.clear_started=None;self.status=if self.clearing_error.is_empty(){"Selected browsing data cleared. Downloaded files and saved logins were kept.".into()}else{self.clearing_error.clone()};if self.closing{if !self.clearing_error.is_empty(){show_error(&self.clearing_error);}event_loop.exit();}}}
            Event::NewTabSaved(result) => {
                self.new_tab_busy = false;
                match result {
                    Ok(appearance) => {
                        let previous=self.profile.new_tab.clone();if previous!=appearance&&previous.validate().is_ok(){self.profile.recent_backgrounds.retain(|a|a!=&previous);self.profile.recent_backgrounds.insert(0,previous);self.profile.recent_backgrounds.truncate(8);}
                        self.profile.new_tab = appearance;
                        self.status = if self.private {
                            "Appearance applied for this private window."
                        } else {
                            "New-tab appearance saved."
                        }
                        .into();
                        self.save();
                    }
                    Err(error) => self.status = error,
                }
            }
            Event::Persisted(result) => {
                if let Err(error) = result {
                    self.status = format!("Could not save changes: {error}");
                } else {
                    return;
                }
            }
            Event::DownloadProgress(row) => {
                if download_state::active(&row){for page in self.pages.values_mut(){if page.sleeping{web_policy::resume(&page.view);page.sleeping=false;page.last_used=Instant::now();}}}
                if let Some(index) = self
                    .active_downloads
                    .iter()
                    .position(|r| r["id"] == row["id"])
                {
                    self.active_downloads[index] = row;
                } else {
                    self.active_downloads.insert(0, row);
                    self.active_downloads.truncate(100);
                }
                if !self
                    .browser
                    .tab(self.browser.session.active)
                    .is_some_and(|t| t.url == "stride://downloads")
                {
                    return;
                }
            }
            Event::Ui(m) => {
                if m.name=="sidebar_overlay"||m.name=="credential_bounds"{
                    let previous_error=self.status.clone();self.action(m,event_loop);
                    if self.status!=previous_error{self.publish();}
                    return; // Animation only changes native regions, never viewport bounds/state publishing.
                }
                self.action(m,event_loop)
            }
            Event::PageCommand(id, m) => {
                if self.browser.tab(id).is_some() {
                    self.browser.activate(id);
                    self.action(m, event_loop);
                }
            }
            Event::ShellNavigation(ok, status) => {
                diagnostics::record(&format!("shell: navigation success={ok} status={status}"));
                if !ok && !self.ready {
                    self.startup_failure(event_loop,&format!("Stride could not load its local interface (WebView2 status {status}). See startup.log in your browser profile folder."));
                }
            }
            Event::ShellLoaded => {}
            Event::Title(id, title) => {
                if let Some(tab) = self.browser.tab_mut(id) {
                    if !tab.internal() && !title.is_empty() {
                        tab.title = title;
                    }
                }
            }
            Event::Loading(id, loading, url) => {
                if loading{if let Some(page)=self.pages.get_mut(&id){page.credential_session.take();}if self.credential_request.as_ref().is_some_and(|r|r.tab==id){self.credential_request=None;self.credential_ui=Value::Null;}}

                if loading&&(self.lens["tab"].as_u64()==Some(id)||self.lens_request.as_ref().is_some_and(|request|request.source==id)){self.lens=Value::Null;self.lens_request=None;}
                if let Some(tab) = self.browser.tab_mut(id) {
                    tab.loading = loading;
                    if !tab.internal() && !url.is_empty() {
                        if loading && tab.url != url { tab.favicon = None; }
                        tab.url = url.clone();
                        if !loading && !self.private {
                            self.profile.visit(url, tab.title.clone());
                            self.save();
                        }
                    }
                }
            }
            Event::Location(id) => {
                if let Some(page) = self.pages.get(&id) {
                    if let Ok(url) = page.view.url() {
                        if let Some(tab) = self.browser.tab_mut(id) {
                            if !tab.internal() {
                                tab.url = url;
                            }
                        }
                    }
                }
            }
            Event::Favicon(id, uri) => {
                if let Some(tab) = self.browser.tab_mut(id) {
                    let safe = uri.len()<=4096&&url::Url::parse(&uri).ok().is_some_and(|u| matches!(u.scheme(), "http" | "https" | "data"));
                    if safe && tab.favicon.as_deref() != Some(uri.as_str()) {
                        tab.favicon = Some(uri);
                        self.save();
                    }
                }
            }
            Event::PageContext(id,mut data)=>{
                if id!=self.browser.session.active{self.context_native.cancel();return;}
                let page=self.pages.get(&id).map(|p|p.clip_geometry).unwrap_or((0.,0.,0.));
                let inset=self.window.as_ref().map(|w|window_frame::inset(w.is_maximized())).unwrap_or(0.);
                let scale=self.window.as_ref().map(|w|w.scale_factor()).unwrap_or(1.);
                let header=self.pages.get(&id).map(|page|page.clip_top).unwrap_or(0.);
                data["x"]=json!(page.0-inset+(data["x"].as_f64().unwrap_or(0.)/scale).clamp(0.,page.1));
                data["y"]=json!(header+(data["y"].as_f64().unwrap_or(0.)/scale).clamp(0.,page.2));
                self.context_menu=data;
            }
            Event::Focus(id) => {
                if self.context_menu.is_object(){self.context_native.cancel();self.context_menu=Value::Null;}
                if self.browser.split == Some(id) {
                    self.browser.activate(id);
                }
            }
            Event::Popup(parent,epoch,url)=>{
                if !self.pages.get(&parent).is_some_and(|page|page.navigation.borrow().accepts(epoch)){return;}
                let provider=self.lens_result["provider"].as_str().unwrap_or_default();
                if self.lens_result["target"].as_u64()==Some(parent)&&self.lens_upload.as_ref().is_some_and(|upload|upload.target==parent&&!upload.terminal)&&(lens::allowed(provider,&url)||url=="about:blank"){
                    if url!="about:blank"{if let Some(tab)=self.browser.tab_mut(parent){tab.url=url.clone();}if let Some(page)=self.pages.get(&parent){let _=page.view.load_url(&url);}}
                }else if let Ok(url)=model::address(&url,&self.profile.preferences.search_engine){self.browser.add(url);self.save();}
            }
            Event::Open(url) => {
                if let Ok(url) = model::address(&url, &self.profile.preferences.search_engine) {
                    self.browser.add(url);
                    self.save();
                }
            }
            Event::Download(url, path, ok) => {
                self.profile.downloads.insert(
                    0,
                    profile::Entry {
                        url,
                        title: format!("{}: {path}", if ok { "Saved" } else { "Failed" }),
                        time: std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_secs(),
                    },
                );
                self.profile.downloads.truncate(1000);
                self.save();
            }
            Event::Permission(id, origin, kind, tab) => self.prompts.push(PermissionPrompt {
                id,
                origin,
                kind,
                tab,
            }),
            Event::ExtensionReviewed(result)=>{self.extension_busy=false;match result{Ok(candidate)=>self.extension_review=Some(candidate),Err(error)=>self.status=error}}
            Event::ExtensionInstalled(candidate,result)=>{self.extension_busy=false;match result{Ok(id)=>{if let Err(error)=profile::directory().and_then(|root|extensions::record(&root,&id,candidate.metadata)){self.status=format!("Extension installed, but its Stride details could not be saved: {error}");}else{self.status="Extension installed in this profile.".into();}self.refresh_extensions();},Err(error)=>self.status=format!("Extension installation failed: {error}")}}
            Event::ToolResult(target,epoch,kind,result)=>{if epoch!=self.tool_epoch||self.developer_tools["dock"].as_str().is_none()||self.developer_tools["target"].as_u64()!=Some(target){return;}self.developer_tools["results"][&kind]=match result{Ok(value)=>value,Err(error)=>json!({"error":error})};}
            Event::LensCaptured(token,target,result)=>{
                let Some(request)=self.lens_request.as_ref()else{return;};
                let geometry=self.lens_geometry(target).unwrap_or(Value::Null);let url=self.browser.tab(target).map(|t|t.url.as_str()).unwrap_or_default();
                if request.token!=token||request.source!=target{return;}if !request.accepts(&token,target,url,&geometry,self.pages.get(&target).map_or(0,|page|page.navigation.borrow().current()))||self.browser.session.active!=target{self.lens_request=None;self.status="The tab or window changed during capture. Select the region again.".into();return;}
                self.lens_request=None;
                let validated=result.and_then(|value|{let encoded=value["data"].as_str().ok_or("Chromium returned no capture.")?;use base64::Engine;let bytes=base64::engine::general_purpose::STANDARD.decode(encoded).map_err(|_|"Chromium returned invalid capture data.")?;lens::validate_png(&bytes)?;Ok(encoded.to_owned())});
                match validated{Ok(image)=>{diagnostics::record(&format!("lens: capture-ready source={target}"));self.lens=json!({"token":token,"tab":target,"image":image,"geometry":geometry});self.status="Capture ready. Select a region; no image has left this device.".into();if self.profile.lens.capture_mode=="page"&&!self.profile.lens.review_before_sending{match self.start_lens_upload(&token,&image){Ok(())=>self.status="Visible page captured. Opening your selected visual search provider.".into(),Err(error)=>self.status=error}}},Err(error)=>{diagnostics::record("lens: capture-failed");self.status=format!("The page capture failed: {error}. Wait for the page to load, then retry.")}}

            }
            Event::LensUploaded(token,result)=>{
                let diagnostic=result.as_ref().ok().and_then(|value|value["result"]["value"]["status"].as_str()).filter(|status|matches!(*status,"dispatched"|"already-dispatched"|"question-sent"|"draft-present"|"cancelled"|"attachment-not-confirmed"|"wrong-origin"|"sign-in-or-upload-required"|"upload-control-unavailable"|"send-control-unavailable")).unwrap_or("provider-error");
                diagnostics::record(&format!("lens: upload-status={diagnostic}"));
                if !self.lens_upload.as_ref().is_some_and(|upload|upload.token==token&&!upload.terminal){return;}
                match result{
                    Err(_)=>self.fail_lens_upload("The provider did not confirm an attachment. Check its page, then retry this image."),
                    Ok(value)=>match value["result"]["value"]["status"].as_str().unwrap_or("provider-error"){
                        "dispatched"|"already-dispatched"=>{self.lens_result["stage"]=json!("awaiting");self.lens_result["status"]=json!("Image handed to the provider; waiting for search results.");},
                        "question-sent"=>{self.lens_result["stage"]=json!("complete");self.lens_result["status"]=json!("Attachment confirmed on the provider page; question submitted. Check its response below.");self.lens_result["canRetry"]=json!(false);self.lens_upload=None;},
                        "wrong-origin"=>self.fail_lens_upload("The provider left its supported image-search page. Return to the search or conversation page, then retry."),
                        "sign-in-or-upload-required"=>self.fail_lens_upload("The provider needs sign-in or an available image-upload control. Check its page, then retry."),
                        "upload-control-unavailable"=>self.fail_lens_upload("The provider's image-upload control was unavailable. Open its upload panel, then retry."),
                        "send-control-unavailable"=>self.fail_lens_upload("The image appeared in the provider's composer, but Stride could not submit the question. Review and send it there."),
                        "draft-present"=>self.fail_lens_upload("The provider has an existing draft or attachment. Stride preserved it. Clear it or start a new conversation, then retry this image."),
                        "cancelled"=>{self.cancel_lens_upload();self.lens_result["stage"]=json!("cancelled");},
                        "attachment-not-confirmed"=>self.fail_lens_upload("The provider did not confirm the image attachment. Sign in or check its upload controls, then retry this image."),
                        _=>self.fail_lens_upload("The provider could not accept the image or submit the question. Check its page and upload controls, then retry.")
                    }
                }
            }
            Event::LensNavigation(target,epoch,ok,status)=>{if !self.pages.get(&target).is_some_and(|page|page.navigation.borrow().accepts(epoch)){return;}if self.lens_result["target"].as_u64()==Some(target){if !ok{self.fail_lens_upload(&format!("The provider could not load (runtime status {status}). Check your connection and retry."));}else if let(Some(upload),Some(tab))=(&self.lens_upload,self.browser.tab(target)){if upload.dispatched&&lens::results_url(&upload.provider,&tab.url){self.lens_upload=None;self.lens_result["stage"]=json!("complete");self.lens_result["status"]=json!("Image-search results loaded");self.lens_result["canRetry"]=json!(false);}}}}
            Event::BenchmarkNavigation(id,ok,status)=>{if let Some(bench)=&mut self.benchmark{bench.navigation(id,ok,status);}}
            Event::ToolEvent(target,epoch,kind,row)=>{if epoch!=self.tool_epoch||self.developer_tools["dock"].as_str().is_none()||self.developer_tools["target"].as_u64()!=Some(target){return;}let key=if kind=="Network.responseReceived"{"network"}else{"console"};if let Some(rows)=self.developer_tools[key].as_array_mut(){rows.push(row);if rows.len()>200{rows.remove(0);}}}
            Event::Extensions(result) => match result {
                Ok(mut rows) => {if let Ok(root)=profile::directory(){extensions::decorate(&root,&mut rows);}self.extensions = rows;},
                Err(error) => self.status = error,
            },
            Event::NativeDone(result) => match result {
                Ok(()) => {
                    self.status = "Done.".into();
                    self.refresh_extensions();
                }
                Err(error) => self.status = error,
            },
            Event::UiTest(report) => {
                if self.self_test {
                    let _ = std::fs::write(
                        profile::directory().unwrap().join("ui-test-result.json"),
                        report,
                    );
                    event_loop.exit();
                }
            }
        }
        self.publish();
    }
    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => self.request_close(event_loop),
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                self.lens_request=None;self.lens=Value::Null;self.publish();
            }
            WindowEvent::ThemeChanged(_) => self.publish(),
            WindowEvent::ModifiersChanged(modifiers) => self.modifiers = modifiers.state(),
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == ElementState::Pressed && (self.modifiers.control_key()||event.physical_key==PhysicalKey::Code(KeyCode::F12)) {
                    let name = match event.physical_key {
                        PhysicalKey::Code(KeyCode::F12)=>"devtools",
                        PhysicalKey::Code(KeyCode::KeyL) => "focus_address",
                        PhysicalKey::Code(KeyCode::KeyT) => {
                            if self.modifiers.shift_key() {
                                "reopen"
                            } else {
                                "new_tab"
                            }
                        }
                        PhysicalKey::Code(KeyCode::KeyW) => "close_active",
                        PhysicalKey::Code(KeyCode::KeyH) => "history",
                        PhysicalKey::Code(KeyCode::Comma) => "settings",
                        PhysicalKey::Code(KeyCode::KeyD) => "bookmark",
                        PhysicalKey::Code(KeyCode::KeyF) => "find",
                        PhysicalKey::Code(KeyCode::KeyP) => {
                            if self.modifiers.shift_key() {
                                "command"
                            } else {
                                "print"
                            }
                        }
                        PhysicalKey::Code(KeyCode::KeyN) if self.modifiers.shift_key() => "private",
                        PhysicalKey::Code(KeyCode::KeyI) if self.modifiers.shift_key()=>"devtools",
                        PhysicalKey::Code(KeyCode::Equal) => "zoom_in",
                        PhysicalKey::Code(KeyCode::Minus) => "zoom_out",
                        PhysicalKey::Code(KeyCode::Digit0) => "zoom_reset",
                        PhysicalKey::Code(KeyCode::Tab) => {
                            if self.modifiers.shift_key() {
                                "previous_tab"
                            } else {
                                "next_tab"
                            }
                        }
                        PhysicalKey::Code(KeyCode::Digit1) => "tab_1",
                        PhysicalKey::Code(KeyCode::Digit2) => "tab_2",
                        PhysicalKey::Code(KeyCode::Digit3) => "tab_3",
                        PhysicalKey::Code(KeyCode::Digit4) => "tab_4",
                        PhysicalKey::Code(KeyCode::Digit5) => "tab_5",
                        PhysicalKey::Code(KeyCode::Digit6) => "tab_6",
                        PhysicalKey::Code(KeyCode::Digit7) => "tab_7",
                        PhysicalKey::Code(KeyCode::Digit8) => "tab_8",
                        PhysicalKey::Code(KeyCode::Digit9) => "tab_9",
                        _ => "",
                    };
                    if !name.is_empty() {
                        self.action(
                            Message {
                                name: name.into(),
                                ..Message::default()
                            },
                            event_loop,
                        );
                    }
                }
            }
            _ => {}
        }
    }
}
impl Drop for App {
    fn drop(&mut self) {
        if !self.private {
            if let (Some(frame), Ok(active)) = (&self.frame, profiles::active()) {
                profile_windows::unregister(frame.raw_window(), &active.root, &active.identity.id);
            }
        }
        self.save();
        if let Some(cancel)=self.import_cancel.take(){cancel.store(true,std::sync::atomic::Ordering::Release);}
        self.context_native.cancel();
        self.vault.take();
        self.native.cancel_permissions();
        self.pages.clear();
        self.manager.take();
        self.chrome.take();
        self.ui_context.take();
        self.context.take();
        self.frame.take();
        self.window.take();
        self.writer.take();
        self.profile_lease.take();
        if let Some(mut session) = self.private_session.take() {
            session.release();
            if let Ok(root) = profiles::root_directory() {
                if private_session::cleanup(&root, &session.token).is_err() {
                    use std::os::windows::process::CommandExt;
                    if let Ok(exe) = std::env::current_exe() {
                        let _ = std::process::Command::new(exe)
                            .arg(format!("--cleanup-private={}", session.token))
                            .creation_flags(0x08000000)
                            .spawn();
                    }
                }
            }
        }
    }
}
fn full_bounds(size: PhysicalSize<u32>, scale: f64, maximized: bool) -> Rect {
    let size = size.to_logical::<f64>(scale);
    let inset = window_frame::inset(maximized);
    Rect {
        position: LogicalPosition::new(inset, inset).into(),
        size: ViewSize::new(
            (size.width - inset * 2.).max(1.),
            (size.height - inset * 2.).max(1.),
        )
        .into(),
    }
}
fn internal_title(url: &str) -> String {
    let page = url.trim_start_matches("stride://");
    if page == "newtab" {
        "New tab".into()
    } else {
        format!("Stride Â· {page}")
    }
}
#[cfg(windows)]
fn show_error(message: &str) {
    use std::os::windows::ffi::OsStrExt;
    let text: Vec<_> = std::ffi::OsStr::new(message)
        .encode_wide()
        .chain(Some(0))
        .collect();
    let title: Vec<_> = std::ffi::OsStr::new("Stride")
        .encode_wide()
        .chain(Some(0))
        .collect();
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(
            hwnd: *mut std::ffi::c_void,
            text: *const u16,
            title: *const u16,
            kind: u32,
        ) -> i32;
    }
    unsafe {
        MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), 0x40);
    }
}
fn main() {
    // Acceptance modes branch before any application-data/profile initialization.
    for (prefix,run) in [("--import-acceptance=",import_acceptance::run as fn(PathBuf)->Result<(),String>),("--credential-acceptance=",credential_acceptance::run as fn(PathBuf)->Result<(),String>)] {
        if let Some(path)=std::env::args().find_map(|arg|arg.strip_prefix(prefix).map(PathBuf::from)){if let Err(error)=run(path){eprintln!("{error}");std::process::exit(1);}return;}
    }
    if let Err(error)=storage_identity::set_windows_identity(){show_error(&error);return;}
    if std::env::args().any(|arg|arg=="--profile-chooser"){std::process::exit(match profile_chooser::run(){Ok(true)=>0,Ok(false)=>2,Err(_)=>1});}
    if let Some(path)=std::env::args().find_map(|a|a.strip_prefix("--security-readiness=").map(PathBuf::from)){if security_readiness::run(path).is_err(){std::process::exit(1);}return;}
    if std::env::args().any(|arg|arg=="--migrate-storage"){
        match profiles::root_directory(){Ok(root)=>println!("{}",json!({"root":root,"applicationId":storage_identity::APP_ID})),Err(error)=>{eprintln!("{error}");std::process::exit(1);}}
        return;
    }
    if let Some(path) =
        std::env::args().find_map(|s| s.strip_prefix("--isolation-probe=").map(PathBuf::from))
    {
        if isolation_probe::run(path).is_err() {
            std::process::exit(1)
        }
        return;
    }
    if let Some(token) =
        std::env::args().find_map(|arg| arg.strip_prefix("--cleanup-private=").map(str::to_owned))
    {
        let result = profiles::root_directory()
            .and_then(|root| private_session::cleanup_retry(&root, &token));
        if result.is_err() {
            std::process::exit(1);
        }
        return;
    }
    if std::env::args().any(|arg| arg == "--reset-default-profile") {
        match profiles::reset_application_default() {
            Ok(report) => println!("{}", serde_json::to_string_pretty(&report).unwrap()),
            Err(error) => {
                eprintln!("Default profile reset was not completed: {error}");
                std::process::exit(1);
            }
        }
        return;
    }
    if let Err(error) = reset_startup::pending() {
        show_error(&format!(
            "Stride's requested first-run reset could not finish: {error}\nYour existing profile and any recovery backup were preserved. Close other Stride processes and run this build from your normal Windows session."
        ));
        return;
    }
    match profile_startup::choose(){Ok(true)=>{},Ok(false)=>return,Err(error)=>{show_error(&error);return;}}
    match window_requests::handoff(){Ok(true)=>return,Ok(false)=>{},Err(error)=>{show_error(&error);return;}}
    let event_loop = EventLoop::<Event>::with_user_event()
        .build()
        .expect("Create event loop");
    match App::new(event_loop.create_proxy()) {
        Ok(mut app) => {
            if let Err(error) = event_loop.run_app(&mut app) {
                show_error(&error.to_string());
            }
        }
        Err(error) => show_error(&error),
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn trusted_shell_source_is_exact() {
        assert!(super::trusted_shell_source(super::SHELL_URL));
        for value in [
            "about:blank",
            "data:text/html,test",
            "http://stride-ui.shell.evil/index.html",
        ] {
            assert!(!super::trusted_shell_source(value));
        }
    }
}
