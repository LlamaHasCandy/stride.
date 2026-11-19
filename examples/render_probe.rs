#[path = "../src/crypto.rs"]
mod crypto;
// Minimal native rendering probe. STRIDE_PROBE_DIR must point at a writable
// disposable directory. Pass --ipc to also check the JavaScript bridge.
use std::path::PathBuf;
use winit::{application::ApplicationHandler, event::WindowEvent, event_loop::{ActiveEventLoop, EventLoop}, window::{Window, WindowId}};
use wry::{PageLoadEvent, WebContext, WebView, WebViewBuilder};
#[path = "../src/bridge.rs"] mod bridge;

struct Probe { view: Option<WebView>, context: Option<WebContext>, window: Option<Window>, ipc: bool }
fn log(text: &str) {
    use std::io::Write;
    let path = PathBuf::from(std::env::var_os("STRIDE_PROBE_DIR").unwrap()).join("probe.log");
    let mut file = std::fs::OpenOptions::new().create(true).append(true).open(path).unwrap();
    writeln!(file,"{text}").unwrap();
}
impl ApplicationHandler<bool> for Probe {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() { return; }
        let window = event_loop.create_window(Window::default_attributes().with_title("Stride rendering probe")).unwrap();
        log("window created");
        let mut context = WebContext::new(Some(PathBuf::from(std::env::var_os("STRIDE_PROBE_DIR").unwrap()).join("WebView2")));
        let builder = WebViewBuilder::new_with_web_context(&mut context)
            .with_html("<!doctype html><title>Stride probe loaded</title><body style='background:#5369da;color:white;font:30px sans-serif'><h1 id='result'>Stride renders</h1><script>if(window.ipc)window.ipc.postMessage('ready')</script></body>")
            .with_on_page_load_handler(|event,_| { if matches!(event,PageLoadEvent::Finished) {log("document loaded");} });
        let builder = if self.ipc {builder.with_ipc_handler(|r|log(&format!("IPC: {}",r.body())))} else {builder};
        log("building WebView");
        self.view = Some(builder.build_as_child(&window).unwrap());
        bridge::observe_navigation(self.view.as_ref().unwrap(), |success,status| log(&format!("navigation success={success} status={status}"))).unwrap();
        bridge::attach(self.view.as_ref().unwrap(), |_source,_body| log("native IPC received")).unwrap();
        bridge::initialize(self.view.as_ref().unwrap(), "window.STRIDE_PROBE=true", |result|log(&format!("async script ready: {result:?}"))).unwrap();
        self.view.as_ref().unwrap().load_html("<!doctype html><title>Stride probe loaded</title><h1>Stride renders</h1><script>window.chrome.webview.postMessage('native ready')</script>").unwrap();
        log("WebView built");
        self.context = Some(context);
        self.window = Some(window);
    }
    fn window_event(&mut self,event_loop:&ActiveEventLoop,_:WindowId,event:WindowEvent) {if matches!(event,WindowEvent::CloseRequested){event_loop.exit();}}
}
fn main() {
    let event_loop = EventLoop::<bool>::with_user_event().build().unwrap();
    event_loop.run_app(&mut Probe {view:None,context:None,window:None,ipc:std::env::args().any(|a|a=="--ipc")}).unwrap();
}
