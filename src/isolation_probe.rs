//! Native API acceptance uses synthetic cookies only, under an explicit disposable workspace root.
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};
use webview2_com::{GetCookiesCompletedHandler, Microsoft::Web::WebView2::Win32::*};
use windows::core::{BOOL, HSTRING, Interface};
use winit::{
    application::ApplicationHandler,
    event::StartCause,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
    window::Window,
};
use wry::{WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows};
enum Event {
    Cookies(usize, bool),
}
struct Probe {
    root: PathBuf,
    proxy: EventLoopProxy<Event>,
    window: Option<Window>,
    views: Vec<WebView>,
    contexts: Vec<WebContext>,
    private: Option<crate::private_session::Session>,
    checks: Vec<bool>,
    sidebar_clips: usize,
    error: String,
    started: Instant,
}
impl Probe {
    fn begin(&mut self, event_loop: &ActiveEventLoop) -> Result<(), String> {
        let window = event_loop
            .create_window(
                Window::default_attributes()
                    .with_title("Stride isolated storage test")
                    .with_visible(false),
            )
            .map_err(|_| "Probe window failed")?;
        let private = crate::private_session::Session::create(&self.root, "default")?;
        let private_path = private.directory.join("Content");
        self.private = Some(private);
        for (index, path) in [
            self.root.join("A").join("WebView2"),
            self.root.join("B").join("WebView2"),
            private_path,
        ]
        .into_iter()
        .enumerate()
        {
            let mut context = WebContext::new(Some(path));
            let view = WebViewBuilder::new_with_web_context(&mut context)
                .with_incognito(index == 2)
                .with_browser_extensions_enabled(false)
                .with_visible(false)
                .build_as_child(&window)
                .map_err(|_| "Probe WebView2 construction failed")?;
            #[repr(C)]
            #[derive(Default, PartialEq)]
            struct R {
                left: i32,
                top: i32,
                right: i32,
                bottom: i32,
            }
            #[link(name = "user32")]
            unsafe extern "system" {
                fn GetWindowRect(hwnd: *mut std::ffi::c_void, rect: *mut R) -> i32;
                fn GetWindowRgn(hwnd: *mut std::ffi::c_void, region: *mut std::ffi::c_void) -> i32;
            }
            #[link(name = "gdi32")]
            unsafe extern "system" {
                fn CreateRectRgn(a: i32, b: i32, c: i32, d: i32) -> *mut std::ffi::c_void;
                fn PtInRegion(region: *mut std::ffi::c_void, x: i32, y: i32) -> i32;
                fn DeleteObject(region: *mut std::ffi::c_void) -> i32;
            }
            let hwnd = view.hwnd().0;
            let mut before = R::default();
            unsafe {
                GetWindowRect(hwnd, &mut before);
            }
            for cut in [1, 48, 120, 182] {
                crate::sidebar_overlay::apply(hwnd as isize, cut, 800, 600)?;
                let mut after = R::default();
                unsafe {
                    GetWindowRect(hwnd, &mut after);
                    let r = CreateRectRgn(0, 0, 0, 0);
                    let success = GetWindowRgn(hwnd, r) != 0
                        && PtInRegion(r, 0, 20) == 0
                        && PtInRegion(r, cut + 1, 20) != 0;
                    DeleteObject(r);
                    if !success || before != after {
                        return Err(
                            "Native website overlay changed geometry or failed to clip".into()
                        );
                    }
                }
            }
            crate::sidebar_overlay::apply(hwnd as isize, 0, 800, 600)?;
            self.sidebar_clips += 1;
            crate::web_policy::disable_password_store(&view)?;
            let profile = unsafe {
                view.webview()
                    .cast::<ICoreWebView2_13>()
                    .and_then(|v| v.Profile())
            }
            .map_err(|e| {
                format!(
                    "Profile API unavailable: HRESULT 0x{:08X}",
                    e.code().0 as u32
                )
            })?;
            let mut flag = BOOL(0);
            unsafe { profile.IsInPrivateModeEnabled(&mut flag) }
                .map_err(|_| "Private-mode getter unavailable")?;
            if flag.as_bool() != (index == 2) {
                return Err("Native InPrivate state did not match requested mode".into());
            }
            let cookies = unsafe {
                profile
                    .cast::<ICoreWebView2Profile5>()
                    .and_then(|p| p.CookieManager())
            }
            .map_err(|_| "Cookie manager unavailable")?;
            let name = format!("stride_synthetic_{index}");
            unsafe {
                let cookie = cookies
                    .CreateCookie(
                        &HSTRING::from(&name),
                        &HSTRING::from("synthetic-only"),
                        &HSTRING::from("stride-isolation.test"),
                        &HSTRING::from("/"),
                    )
                    .map_err(|_| "Synthetic cookie creation failed")?;
                cookies
                    .AddOrUpdateCookie(&cookie)
                    .map_err(|_| "Synthetic cookie write failed")?;
            }
            self.contexts.push(context);
            self.views.push(view);
        }
        self.window = Some(window);
        for (index, view) in self.views.iter().enumerate() {
            let profile = unsafe {
                view.webview()
                    .cast::<ICoreWebView2_13>()
                    .and_then(|v| v.Profile())
            }
            .map_err(|e| {
                format!(
                    "Profile API unavailable: HRESULT 0x{:08X}",
                    e.code().0 as u32
                )
            })?;
            let cookies = unsafe {
                profile
                    .cast::<ICoreWebView2Profile5>()
                    .and_then(|p| p.CookieManager())
            }
            .map_err(|_| "Cookie manager unavailable")?;
            let proxy = self.proxy.clone();
            unsafe {
                cookies
                    .GetCookies(
                        &HSTRING::from("https://stride-isolation.test/"),
                        &GetCookiesCompletedHandler::create(Box::new(move |r, list| {
                            let good = r.is_ok()
                                && list.is_some_and(|list| {
                                    let mut count = 0;
                                    list.Count(&mut count).is_ok() && count == 1
                                });
                            let _ = proxy.send_event(Event::Cookies(index, good));
                            Ok(())
                        })),
                    )
                    .map_err(|_| "Cookie inspection failed")?;
            }
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(
            Instant::now() + Duration::from_secs(20),
        ));
        Ok(())
    }
}
impl ApplicationHandler<Event> for Probe {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if let Err(e) = self.begin(event_loop) {
            self.error = e;
            event_loop.exit();
        }
    }
    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
        if matches!(cause, StartCause::ResumeTimeReached { .. })
            || self.started.elapsed() > Duration::from_secs(25)
        {
            self.error = "Native cookie callbacks timed out".into();
            event_loop.exit();
        }
    }
    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: Event) {
        let Event::Cookies(index, good) = event;
        self.checks[index] = good;
        if self.checks.iter().all(|v| *v) {
            event_loop.exit();
        } else if !good {
            self.error = "Cookie stores were shared or the native inspection failed".into();
            event_loop.exit();
        }
    }
    fn window_event(
        &mut self,
        _: &ActiveEventLoop,
        _: winit::window::WindowId,
        _: winit::event::WindowEvent,
    ) {
    }
}
pub fn run(root: PathBuf) -> Result<(), String> {
    let workspace = std::env::current_dir()
        .map_err(|_| "Workspace unavailable")?
        .join("build-tools")
        .canonicalize()
        .map_err(|_| "Probe requires build-tools directory")?;
    let parent = root
        .parent()
        .ok_or("Probe path requires a parent")?
        .canonicalize()
        .map_err(|_| "Probe parent unavailable")?;
    if parent != workspace {
        return Err("Probe directory must be inside build-tools".into());
    }
    crate::profiles::no_link(&root)?;
    std::fs::create_dir_all(&root).map_err(|_| "Probe directory unavailable")?;
    let root = root
        .canonicalize()
        .map_err(|_| "Probe directory cannot be resolved")?;
    if !root.starts_with(workspace)
        || root
            .file_name()
            .is_none_or(|s| !s.to_string_lossy().starts_with("isolation-"))
    {
        return Err("Probe requires a disposable build-tools/isolation-* directory".into());
    }
    let event_loop = EventLoop::<Event>::with_user_event()
        .build()
        .map_err(|_| "Probe event loop failed")?;
    let mut probe = Probe {
        root: root.clone(),
        proxy: event_loop.create_proxy(),
        window: None,
        views: vec![],
        contexts: vec![],
        private: None,
        checks: vec![false; 3],
        sidebar_clips: 0,
        error: String::new(),
        started: Instant::now(),
    };
    event_loop
        .run_app(&mut probe)
        .map_err(|_| "Probe event loop failed")?;
    let private_runtime_created = probe.views.len() == 3;
    probe.views.clear();
    probe.contexts.clear();
    probe.window.take();
    let mut cleanup = false;
    if let Some(mut session) = probe.private.take() {
        session.release();
        cleanup = crate::private_session::cleanup_retry(&root, &session.token).is_ok()
            && !session.directory.exists();
    }
    let passed = probe.checks.iter().all(|v| *v) && cleanup && probe.error.is_empty();
    let report = serde_json::json!({"passed":passed,"native_sidebar_views_verified":probe.sidebar_clips,"independent_cookie_stores":probe.checks,"native_inprivate_flags_checked":private_runtime_created,"private_runtime_created":private_runtime_created,"owned_private_directory_cleanup":cleanup,"native_private_storage_cleanup_verified":cleanup&&private_runtime_created,"error":probe.error,"scope":"Synthetic native CookieManager API, not website rendering or page storage"});
    std::fs::write(root.join("result.json"), report.to_string())
        .map_err(|_| "Probe report write failed")?;
    if passed {
        Ok(())
    } else {
        Err("Native isolation probe failed; inspect result.json".into())
    }
}
