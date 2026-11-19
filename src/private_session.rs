//! Private runtimes are profile-scoped, ephemeral, leased, and removed only after release.
use crate::profiles::{self, Lease};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
#[derive(Serialize, Deserialize)]
struct Marker {
    stride_private_version: u32,
    token: String,
    profile: String,
}
pub struct Session {
    pub directory: PathBuf,
    pub token: String,
    lease: Option<Lease>,
}
impl Session {
    pub fn create(root: &Path, profile: &str) -> Result<Self, String> {
        let parent = root.join("Private");
        profiles::no_link(&parent)?;
        std::fs::create_dir_all(&parent).map_err(|_| "Could not create private storage.")?;
        let token = crate::crypto::id()?;
        let directory = parent.join(&token);
        profiles::checked(root, &directory)?;
        std::fs::create_dir(&directory).map_err(|_| "Could not create a private session.")?;
        let lease = Some(Lease::acquire(&parent.join(format!("{token}.lock")))?);
        let marker = Marker {
            stride_private_version: 1,
            token: token.clone(),
            profile: profile.into(),
        };
        profiles::atomic_write(
            &parent.join(format!("{token}.session.json")),
            &serde_json::to_vec(&marker).map_err(|_| "Could not encode the private marker.")?,
        )?;
        Ok(Self {
            directory,
            token,
            lease,
        })
    }
    pub fn release(&mut self) {
        self.lease.take();
    }
}
pub fn cleanup(root: &Path, token: &str) -> Result<(), String> {
    if token.len() != 32
        || !token
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    {
        return Err("Invalid private session identifier.".into());
    }
    let parent = root.join("Private");
    profiles::no_link(&parent)?;
    let directory = parent.join(token);
    let ownership = parent.join(format!("{token}.session.json"));
    if !directory.exists() && !ownership.exists() {
        return Ok(());
    }
    profiles::checked(root, &ownership)?;
    profiles::no_link(&ownership)?;
    let marker_bytes = std::fs::read(&ownership)
        .or_else(|_| std::fs::read(directory.join("session.json")))
        .map_err(|_| "Private ownership marker is unavailable.")?;
    let marker: Marker =
        serde_json::from_slice(&marker_bytes).map_err(|_| "Invalid private ownership marker.")?;
    if marker.stride_private_version != 1
        || marker.token != token
        || !profiles::valid_id(&marker.profile)
    {
        return Err("Refusing to clean an unrecognized private directory.".into());
    }
    let lock = parent.join(format!("{token}.lock"));
    let lease = Lease::acquire(&lock)?;
    if !directory.exists() {
        std::fs::remove_file(&ownership)
            .map_err(|_| "Private ownership metadata is still in use.")?;
        drop(lease);
        let _ = std::fs::remove_file(lock);
        return Ok(());
    }
    let resolved = profiles::checked(root, &directory)?;
    // Keep authorization outside the tree: remove_dir_all may partially succeed
    // before a runtime file lock causes failure. Retrying must retain ownership.
    if !ownership.exists() {
        profiles::atomic_write(&ownership, &marker_bytes)?;
    }
    // Inspect the entire tree before recursive deletion; reparse points are refused.
    fn inspect(path: &Path) -> Result<(), String> {
        profiles::no_link(path)?;
        if path.is_dir() {
            for e in std::fs::read_dir(path).map_err(|_| "Private storage cannot be inspected.")? {
                inspect(
                    &e.map_err(|_| "Private storage cannot be inspected.")?
                        .path(),
                )?;
            }
        }
        Ok(())
    }
    inspect(&resolved)?;
    std::fs::remove_dir_all(&resolved).map_err(|_| "Private WebView2 files are still in use.")?;
    drop(lease);
    let _ = std::fs::remove_file(ownership);
    let _ = std::fs::remove_file(lock);
    Ok(())
}
pub fn cleanup_retry(root: &Path, token: &str) -> Result<(), String> {
    let mut last = String::new();
    for _ in 0..30 {
        match cleanup(root, token) {
            Ok(()) => return Ok(()),
            Err(e) => last = e,
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    Err(last)
}
pub fn scavenge(root: &Path) {
    let parent = root.join("Private");
    if profiles::no_link(&parent).is_err() {
        return;
    }
    if let Ok(entries) = std::fs::read_dir(parent) {
        for entry in entries.flatten() {
            if let Some(name) = entry.file_name().to_str() {
                if let Some(token) = name.strip_suffix(".session.json") {
                    let _ = cleanup(root, token);
                }
            }
            if entry.path().join("session.json").is_file() {
                if let Some(token) = entry.file_name().to_str() {
                    let _ = cleanup(root, token);
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cleanup_only_released_owned_sessions() {
        let root = std::env::current_dir()
            .unwrap()
            .join("build-tools")
            .join(format!("private-test-{}", crate::crypto::id().unwrap()));
        std::fs::create_dir_all(&root).unwrap();
        let mut a = Session::create(&root, "default").unwrap();
        let b = Session::create(&root, "default").unwrap();
        std::fs::write(a.directory.join("synthetic-cookie"), b"private only").unwrap();
        assert!(cleanup(&root, &a.token).is_err());
        a.release();
        cleanup(&root, &a.token).unwrap();
        assert!(!a.directory.exists());
        assert!(b.directory.exists());
        assert!(cleanup(&root, "../profile.json").is_err());
        assert!(!root.join("profile.json").exists());
    }
    #[test]
    fn locked_file_cleanup_preserves_ownership_for_a_successful_retry() {
        use std::os::windows::fs::OpenOptionsExt;
        let root = std::env::current_dir()
            .unwrap()
            .join("build-tools")
            .join(format!("private-locked-{}", crate::crypto::id().unwrap()));
        std::fs::create_dir_all(&root).unwrap();
        let mut session = Session::create(&root, "default").unwrap();
        std::fs::write(session.directory.join("a-disposable"), b"synthetic").unwrap();
        let path = session.directory.join("locked");
        std::fs::write(&path, b"synthetic locked data").unwrap();
        let locked = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&path)
            .unwrap();
        session.release();
        assert!(cleanup(&root, &session.token).is_err());
        assert!(
            root.join("Private")
                .join(format!("{}.session.json", session.token))
                .is_file()
        );
        drop(locked);
        cleanup(&root, &session.token).unwrap();
        assert!(!session.directory.exists());
    }
}
