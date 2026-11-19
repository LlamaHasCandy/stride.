//! Use WebView2's built-in message transport without a synchronous document-script
//! registration inside WebViewBuilder. Script installation is asynchronous and
//! navigation starts only once its completion is reported to the app event loop.
#[cfg(windows)]
pub fn attach(
    view: &wry::WebView,
    callback: impl Fn(String, crate::crypto::Secret) + 'static,
) -> Result<(), String> {
    use webview2_com::{WebMessageReceivedEventHandler, take_pwstr};
    use windows::core::PWSTR;
    use wry::WebViewExtWindows;
    let mut token = 0;
    unsafe {
        view.webview()
            .add_WebMessageReceived(
                &WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                    if let Some(args) = args {
                        let mut source = PWSTR::null();
                        args.Source(&mut source)?;
                        let source = take_pwstr(source);
                        let mut body = PWSTR::null();
                        args.TryGetWebMessageAsString(&mut body)?;
                        callback(source, take_sensitive(body));
                    }
                    Ok(())
                })),
                &mut token,
            )
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Copy the message once, then wipe the native UTF-16 allocation before freeing it.
pub unsafe fn take_sensitive(raw: windows::core::PWSTR) -> crate::crypto::Secret {
    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoTaskMemFree(memory: *mut std::ffi::c_void);
    }
    if raw.is_null() {
        return crate::crypto::Secret::default();
    }
    let length = unsafe { raw.len() };
    let text = unsafe { raw.to_string() }.unwrap_or_default();
    for i in 0..length {
        unsafe {
            std::ptr::write_volatile(raw.0.add(i), 0);
        }
    }
    unsafe {
        CoTaskMemFree(raw.0.cast());
    }
    crate::crypto::Secret(text)
}

#[cfg(windows)]
#[allow(dead_code)] // Used by the standalone native regression probe only.
pub fn initialize(
    view: &wry::WebView,
    script: &str,
    completed: impl FnOnce(Result<(), String>) + 'static,
) -> Result<(), String> {
    use webview2_com::AddScriptToExecuteOnDocumentCreatedCompletedHandler;
    use windows::core::HSTRING;
    use wry::WebViewExtWindows;
    let handler =
        AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(move |result, _| {
            completed(result.map_err(|e| e.to_string()));
            Ok(())
        }));
    unsafe {
        view.webview()
            .AddScriptToExecuteOnDocumentCreated(&HSTRING::from(script), &handler)
    }
    .map_err(|e| e.to_string())
}

#[cfg(windows)]
pub fn observe_navigation(
    view: &wry::WebView,
    callback: impl Fn(bool, i32) + 'static,
) -> Result<(), String> {
    use webview2_com::{
        Microsoft::Web::WebView2::Win32::COREWEBVIEW2_WEB_ERROR_STATUS,
        NavigationCompletedEventHandler,
    };
    use windows::core::BOOL;
    use wry::WebViewExtWindows;
    let mut token = 0;
    unsafe {
        view.webview().add_NavigationCompleted(
            &NavigationCompletedEventHandler::create(Box::new(move |_, args| {
                if let Some(args) = args {
                    let mut success = BOOL::default();
                    let mut status = COREWEBVIEW2_WEB_ERROR_STATUS::default();
                    args.IsSuccess(&mut success)?;
                    args.WebErrorStatus(&mut status)?;
                    callback(success.as_bool(), status.0);
                }
                Ok(())
            })),
            &mut token,
        )
    }
    .map_err(|e| e.to_string())
}

#[cfg(not(windows))]
pub fn attach(_: &wry::WebView, _: impl Fn(String, String) + 'static) -> Result<(), String> {
    Err("This build requires Windows WebView2".into())
}
#[cfg(not(windows))]
pub fn initialize(
    _: &wry::WebView,
    _: &str,
    _: impl FnOnce(Result<(), String>) + 'static,
) -> Result<(), String> {
    Err("This build requires Windows WebView2".into())
}
#[cfg(not(windows))]
pub fn observe_navigation(_: &wry::WebView, _: impl Fn(bool, i32) + 'static) -> Result<(), String> {
    Err("This build requires Windows WebView2".into())
}
