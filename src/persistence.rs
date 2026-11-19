//! One background writer, one replaceable pending snapshot and a bounded wakeup
//! channel. Dragging tabs never waits for disk flush; shutdown drains the latest
//! state before joining the writer.
use crate::profile::Profile;
use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex,
        mpsc::{self, SyncSender, TrySendError},
    },
    thread::JoinHandle,
};
pub struct Writer {
    latest: Arc<Mutex<Option<Profile>>>,
    wake: Option<SyncSender<()>>,
    thread: Option<JoinHandle<()>>,
}
impl Writer {
    pub fn new(
        path: PathBuf,
        completed: impl Fn(Result<(), String>) + Send + 'static,
    ) -> Result<Self, String> {
        let latest = Arc::new(Mutex::new(None::<Profile>));
        let pending = latest.clone();
        let (wake, receive) = mpsc::sync_channel(1);
        let thread = std::thread::Builder::new()
            .name("stride-profile-writer".into())
            .spawn(move || {
                while receive.recv().is_ok() {
                    let snapshot = pending.lock().ok().and_then(|mut p| p.take());
                    if let Some(profile) = snapshot {
                        completed(profile.save_at(&path));
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            latest,
            wake: Some(wake),
            thread: Some(thread),
        })
    }
    pub fn queue(&self, profile: Profile) -> Result<(), String> {
        *self
            .latest
            .lock()
            .map_err(|_| "Profile writer lock failed")? = Some(profile);
        match self
            .wake
            .as_ref()
            .ok_or("Profile writer closed")?
            .try_send(())
        {
            Ok(()) | Err(TrySendError::Full(())) => Ok(()),
            Err(TrySendError::Disconnected(())) => Err("Profile writer stopped".into()),
        }
    }
}
impl Drop for Writer {
    fn drop(&mut self) {
        self.wake.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn shutdown_flushes_the_newest_snapshot_to_disk() {
        let workspace = std::env::current_dir().unwrap().canonicalize().unwrap();
        let root = workspace.join("build-tools").join(format!(
            "writer-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("profile.json");
        let errors = std::sync::Arc::new(std::sync::Mutex::new(vec![]));
        let capture = errors.clone();
        {
            let writer = super::Writer::new(path.clone(), move |result| {
                if let Err(error) = result {
                    capture.lock().unwrap().push(error);
                }
            })
            .unwrap();
            for index in 0..100 {
                let mut profile = crate::profile::Profile::default();
                profile.session = vec![format!("https://example.com/{index}")];
                writer.queue(profile).unwrap();
            }
        }
        let profile: crate::profile::Profile =
            serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        assert_eq!(profile.session, vec!["https://example.com/99"]);
        assert!(errors.lock().unwrap().is_empty());
        assert!(
            root.canonicalize()
                .unwrap()
                .starts_with(workspace.join("build-tools"))
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}
