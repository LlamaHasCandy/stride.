use std::{io::Write, path::PathBuf, sync::OnceLock};

static LOG_PATH: OnceLock<Option<PathBuf>> = OnceLock::new();
static ENABLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn set_enabled(enabled: bool) {
    ENABLED.store(enabled, std::sync::atomic::Ordering::Relaxed);
}

pub fn record(message: &str) {
    if !ENABLED.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    let path = LOG_PATH.get_or_init(|| {
        std::env::var_os("STRIDE_STARTUP_LOG")
            .map(PathBuf::from)
            .filter(|path|std::env::var_os("LOCALAPPDATA").is_some_and(|local|crate::storage_identity::override_allowed(path,&PathBuf::from(local))))
            .or_else(|| {
                crate::profile::directory()
                    .ok()
                    .map(|p| p.join("startup.log"))
            })
    });
    if let Some(path) = path {
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
        {
            let _ = writeln!(file, "{:?} {message}", std::time::SystemTime::now());
        }
    }
}
