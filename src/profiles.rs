//! Profile catalog and checked paths below Stride's canonical application-data root.
use serde::{Deserialize, Serialize};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::{
    fs::File,
    path::{Path, PathBuf},
    sync::OnceLock,
};
#[derive(Clone, Serialize, Deserialize)]
pub struct Identity {
    pub id: String,
    pub name: String,
    pub icon: String,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Catalog {
    pub selected: String,
    pub profiles: Vec<Identity>,
    pub show_picker: bool,
}
impl Default for Catalog {
    fn default() -> Self {
        Self {
            selected: "default".into(),
            show_picker: true,
            profiles: vec![Identity {
                id: "default".into(),
                name: "Personal".into(),
                icon: "orbit".into(),
            }],
        }
    }
}
pub struct Active {
    pub root: PathBuf,
    pub directory: PathBuf,
    pub identity: Identity,
}
static ACTIVE: OnceLock<Result<Active, String>> = OnceLock::new();
static ROOT: OnceLock<Result<PathBuf,String>> = OnceLock::new();
pub fn root_directory() -> Result<PathBuf, String> {
    ROOT.get_or_init(||{
        let local=PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA is unavailable.")?);
        if let Some(path)=std::env::var_os("STRIDE_PROFILE_DIR"){
            let path=PathBuf::from(path);no_link(&path)?;
            if !crate::storage_identity::override_allowed(&path,&local){return Err("STRIDE_PROFILE_DIR names a retired or ambiguous data path. Use an absolute Stride/test directory without '..'.".into());}
            return Ok(path);
        }
        crate::storage_identity::prepare(&local)
    }).as_ref().cloned().map_err(Clone::clone)
}
pub fn valid_id(id: &str) -> bool {
    id == "default"
        || (id.len() == 32
            && id
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()))
}
fn valid_icon(icon: &str) -> bool {
    matches!(
        icon,
        "orbit" | "mountain" | "leaf" | "wave" | "bolt" | "star"
    )
}
pub fn no_link(path: &Path) -> Result<(), String> {
    if let Ok(meta) = std::fs::symlink_metadata(path) {
        if meta.file_type().is_symlink() || meta.file_attributes() & 0x400 != 0 {
            return Err("Refusing to modify a redirected profile path.".into());
        }
    }
    Ok(())
}
pub fn checked(root: &Path, path: &Path) -> Result<PathBuf, String> {
    no_link(root)?;
    let base = root
        .canonicalize()
        .map_err(|_| "The application-data root is unavailable.")?;
    let absolute = if path.exists() {
        no_link(path)?;
        path.canonicalize()
            .map_err(|_| "The profile path cannot be resolved.")?
    } else {
        let parent = path.parent().ok_or("Invalid profile path")?;
        no_link(parent)?;
        parent
            .canonicalize()
            .map_err(|_| "The profile parent is unavailable.")?
            .join(path.file_name().ok_or("Invalid profile path")?)
    };
    if absolute == base || !absolute.starts_with(&base) {
        return Err("Refusing to modify a path outside this application's data directory.".into());
    }
    Ok(absolute)
}
pub fn data_path(root: &Path, id: &str) -> Result<PathBuf, String> {
    if !valid_id(id) {
        return Err("Invalid profile identifier.".into());
    }
    if id == "default" {
        return Ok(root.into());
    }
    let parent = root.join("Profiles");
    no_link(&parent)?;
    Ok(parent.join(id))
}
pub struct Lease {
    _file: File,
}
pub fn lease_path(root: &Path, id: &str) -> Result<PathBuf, String> {
    if !valid_id(id) {
        return Err("Invalid profile identifier.".into());
    }
    Ok(root.join(format!(".profile-{id}.lock")))
}
impl Lease {
    pub fn acquire(path: &Path) -> Result<Self, String> {
        Ok(Self{_file:std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).share_mode(0).open(path).map_err(|_|"This profile is already open, or its storage is not writable. Close its other Stride window first.")?})
    }
}
impl Catalog {
    pub fn load(root: &Path) -> Result<Self, String> {
        match std::fs::read(root.join("profiles.json")) {
            Ok(data) => {
                let catalog: Self = serde_json::from_slice(&data)
                    .map_err(|_| "The profile catalog is damaged. It was not overwritten.")?;
                if !catalog.profiles.iter().any(|p| p.id == "default")
                    || catalog
                        .profiles
                        .iter()
                        .map(|p| &p.id)
                        .collect::<std::collections::HashSet<_>>()
                        .len()
                        != catalog.profiles.len()
                    || !catalog.profiles.iter().any(|p| p.id == catalog.selected)
                    || catalog
                        .profiles
                        .iter()
                        .any(|p| !valid_id(&p.id) || !valid_icon(&p.icon))
                {
                    return Err("The profile catalog contains invalid entries.".into());
                }
                Ok(catalog)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(_) => Err("The profile catalog could not be read.".into()),
        }
    }
    fn save(&self, root: &Path) -> Result<(), String> {
        let bytes =
            serde_json::to_vec_pretty(self).map_err(|_| "Could not encode profile metadata.")?;
        atomic_write(&root.join("profiles.json"), &bytes)
    }
    pub fn edit(
        root: &Path,
        operation: impl FnOnce(&mut Self) -> Result<(), String>,
    ) -> Result<Self, String> {
        std::fs::create_dir_all(root).map_err(|_| "Application data is not writable.")?;
        let _lease = Lease::acquire(&root.join(".catalog.lock"))?;
        let mut catalog = Self::load(root)?;
        operation(&mut catalog)?;
        catalog.save(root)?;
        Ok(catalog)
    }
    pub fn create(root: &Path, name: &str, icon: &str) -> Result<Identity, String> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 48 || !valid_icon(icon) {
            return Err("Choose a profile name (1-48 characters) and a supported icon.".into());
        }
        let identity = Identity {
            id: crate::crypto::id()?,
            name: name.into(),
            icon: icon.into(),
        };
        let result = identity.clone();
        Self::edit(root, |c| {
            if c.profiles.len() >= 32 {
                return Err("Up to 32 profiles are supported.".into());
            }
            let parent = root.join("Profiles");
            no_link(&parent)?;
            std::fs::create_dir_all(&parent).map_err(|_| "Could not create profile storage.")?;
            let path = data_path(root, &identity.id)?;
            checked(root, &path)?;
            std::fs::create_dir(&path)
                .map_err(|_| "Could not create the new profile directory.")?;
            c.profiles.push(identity);
            Ok(())
        })?;
        Ok(result)
    }
    pub fn rename(root: &Path, id: &str, name: &str, icon: &str) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 48 || !valid_icon(icon) {
            return Err("Choose a valid profile name and icon.".into());
        }
        Self::edit(root, |c| {
            let p = c
                .profiles
                .iter_mut()
                .find(|p| p.id == id)
                .ok_or("Profile no longer exists.")?;
            p.name = name.into();
            p.icon = icon.into();
            Ok(())
        })
        .map(|_| ())
    }
    pub fn select(root: &Path, id: &str) -> Result<(), String> {
        Self::edit(root, |c| {
            if !c.profiles.iter().any(|p| p.id == id) {
                return Err("Profile no longer exists.".into());
            }
            c.selected = id.into();
            Ok(())
        })
        .map(|_| ())
    }
    pub fn delete(root: &Path, id: &str) -> Result<PathBuf, String> {
        if id == "default" {
            return Err("The default profile can be reset, but cannot be deleted.".into());
        }
        if !valid_id(id) {
            return Err("Invalid profile identifier.".into());
        }
        let _catalog_lease = Lease::acquire(&root.join(".catalog.lock"))?;
        let mut c = Self::load(root)?;
        if !c.profiles.iter().any(|p| p.id == id) {
            return Err("Profile no longer exists.".into());
        }
        let from = data_path(root, id)?;
        let _lease = Lease::acquire(&lease_path(root, id)?)?;
        let from = checked(root, &from)?;
        let trash = root.join("DeletedProfiles");
        no_link(&trash)?;
        std::fs::create_dir_all(&trash).map_err(|_| "Could not create recovery storage.")?;
        let destination = trash.join(format!("{id}-{}", crate::crypto::id()?));
        checked(root, &destination)?;
        std::fs::rename(&from, &destination)
            .map_err(|_| "Profile data is in use. Close its windows and retry.")?;
        c.profiles.retain(|p| p.id != id);
        if c.selected == id {
            c.selected = "default".into()
        }
        if let Err(error) = c.save(root) {
            let _ = std::fs::rename(&destination, &from);
            return Err(error);
        }
        Ok(destination)
    }
}
pub fn active() -> Result<&'static Active, String> {
    ACTIVE
        .get_or_init(|| {
            let root = root_directory()?;
            std::fs::create_dir_all(&root)
                .map_err(|_| "Stride's application-data directory is not writable.")?;
            let mut catalog = Catalog::load(&root)?;
            let requested =
                std::env::args().find_map(|s| s.strip_prefix("--profile=").map(str::to_owned));
            let id = requested.unwrap_or_else(|| catalog.selected.clone());
            let identity = catalog
                .profiles
                .iter()
                .find(|p| p.id == id)
                .cloned()
                .ok_or("The selected profile was not found.")?;
            if !root.join("profiles.json").exists() {
                catalog.selected = id;
                catalog.save(&root)?;
            }
            let directory = data_path(&root, &identity.id)?;
            std::fs::create_dir_all(&directory).map_err(|_| "Profile storage is not writable.")?;
            if identity.id != "default" {
                checked(&root, &directory)?;
            }
            Ok(Active {
                root,
                directory,
                identity,
            })
        })
        .as_ref()
        .map_err(Clone::clone)
}
pub fn atomic_write(path: &Path, data: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let temporary = path.with_extension(format!("tmp-{}", std::process::id()));
    let mut file = File::create(&temporary).map_err(|_| "Could not write profile metadata.")?;
    file.write_all(data)
        .and_then(|_| file.sync_all())
        .map_err(|_| "Could not flush profile metadata.")?;
    drop(file);
    std::fs::rename(&temporary, path)
        .map_err(|_| "Could not replace profile metadata atomically.".into())
}
#[derive(Serialize)]
pub struct ResetReport {
    pub root: PathBuf,
    pub backup: PathBuf,
    pub moved: Vec<String>,
    pub onboarding_complete: bool,
}
pub fn reset_application_default() -> Result<ResetReport, String> {
    let root = root_directory()?;
    let local =
        PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA is unavailable")?);
    let absolute = root
        .canonicalize()
        .map_err(|_| "Stride application data is unavailable")?;
    let allowed = [local.join("Stride")]
        .into_iter()
        .filter_map(|p| p.canonicalize().ok())
        .any(|p| p == absolute);
    if !allowed {
        return Err("Default reset is restricted to Stride's own LocalAppData directories.".into());
    }
    if other_stride_running()? {
        return Err(
            "Close every other Stride window/process before resetting the default profile.".into(),
        );
    }
    reset_default(&absolute)
}
pub(crate) fn other_stride_running() -> Result<bool, String> {
    use std::ffi::c_void;
    #[repr(C)]
    struct Entry {
        size: u32,
        usage: u32,
        pid: u32,
        heap: usize,
        module: u32,
        threads: u32,
        parent: u32,
        priority: i32,
        flags: u32,
        exe: [u16; 260],
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> *mut c_void;
        fn Process32FirstW(snapshot: *mut c_void, entry: *mut Entry) -> i32;
        fn Process32NextW(snapshot: *mut c_void, entry: *mut Entry) -> i32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }
    unsafe {
        let handle = CreateToolhelp32Snapshot(2, 0);
        if handle as isize == -1 {
            return Err("Could not verify that Stride is closed.".into());
        }
        let mut entry: Entry = std::mem::zeroed();
        entry.size = std::mem::size_of::<Entry>() as u32;
        let mut more = Process32FirstW(handle, &mut entry);
        if more == 0 {
            CloseHandle(handle);
            return Err("Could not inspect running Stride processes.".into());
        }
        while more != 0 {
            let len = entry.exe.iter().position(|c| *c == 0).unwrap_or(260);
            let name = String::from_utf16_lossy(&entry.exe[..len]).to_ascii_lowercase();
            if entry.pid != std::process::id()
                && matches!(name.as_str(), "stride.exe" | "stride-browser.exe" | "airflight browser.exe" | "airflight.exe" | "newsy-browser.exe" | "airflight_browser_helper.exe" | "stride_browser_helper.exe")
            {
                CloseHandle(handle);
                return Ok(true);
            }
            more = Process32NextW(handle, &mut entry);
        }
        CloseHandle(handle);
        Ok(false)
    }
}
pub fn reset_default(root: &Path) -> Result<ResetReport, String> {
    std::fs::create_dir_all(root).map_err(|_| "Application data is not writable.")?;
    no_link(root)?;
    let _lease = Lease::acquire(&lease_path(root, "default")?)?;
    let backups = root.join("Backups");
    no_link(&backups)?;
    std::fs::create_dir_all(&backups).map_err(|_| "Could not create a recoverable backup.")?;
    let backup = backups.join(format!("default-{}", crate::crypto::id()?));
    checked(root, &backup)?;
    std::fs::create_dir(&backup).map_err(|_| "Could not create backup storage.")?;
    let mut names: Vec<String> = [
        "profile.json",
        "profile.json.tmp",
        "WebView2",
        "UIWebView2",
        "NewTabAssets",
        "vault.sqlite3",
        "vault.sqlite3-journal",
        "vault.sqlite3-wal",
        "vault.sqlite3-shm",
        "vault-key.dpapi",
        "VaultBackups",
        "VaultMigrationBackups",
        "startup.log",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    // Legacy private folders belonged to the sole default profile. New marked
    // sessions are included only when they explicitly identify that profile.
    let private = root.join("Private");
    no_link(&private)?;
    if let Ok(entries) = std::fs::read_dir(&private) {
        for entry in entries.flatten() {
            let file = entry.file_name();
            let name = file.to_string_lossy();
            if let Some(token) = name.strip_suffix(".session.json") {
                if valid_id(token) && token != "default" {
                    let owned = std::fs::read(entry.path())
                        .ok()
                        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
                        .is_some_and(|v| {
                            v["stride_private_version"] == 1
                                && v["profile"] == "default"
                                && v["token"].as_str() == Some(token)
                        });
                    if owned {
                        names.push(format!("Private/{name}"));
                        names.push(format!("Private/{token}"));
                        if private.join(format!("{token}.lock")).is_file() {
                            names.push(format!("Private/{token}.lock"));
                        }
                    }
                }
                continue;
            }
            let legacy = name.split_once('-').is_some_and(|(pid, stamp)| {
                !pid.is_empty()
                    && !stamp.is_empty()
                    && pid.bytes().all(|b| b.is_ascii_digit())
                    && stamp.bytes().all(|b| b.is_ascii_digit())
            });
            let owned = std::fs::read(entry.path().join("session.json"))
                .ok()
                .and_then(|v| serde_json::from_slice::<serde_json::Value>(&v).ok())
                .is_some_and(|v| {
                    v["stride_private_version"] == 1
                        && v["profile"] == "default"
                        && v["token"].as_str() == Some(&name)
                });
            if legacy || owned {
                names.push(format!("Private/{}", name));
            }
        }
    }
    if names.iter().any(|n| n.starts_with("Private/")) {
        std::fs::create_dir(backup.join("Private"))
            .map_err(|_| "Could not back up default private-session leftovers")?;
    }
    for name in &names {
        let path = root.join(name);
        if path.exists() {
            checked(root, &path)?;
        }
    }
    let mut moved: Vec<String> = vec![];
    for name in &names {
        let from = root.join(name);
        if !from.exists() {
            continue;
        }
        checked(root, &from)?;
        let to = backup.join(name);
        checked(root, &to)?;
        if std::fs::rename(&from, &to).is_err() {
            for old in moved.iter().rev() {
                let _ = std::fs::rename(backup.join(old), root.join(old));
            }
            return Err(format!(
                "Reset stopped because profile data is in use. Close Stride and retry. Recoverable files: {}",
                backup.display()
            ));
        }
        moved.push(name.into());
    }
    let mut profile = crate::profile::Profile::default();
    profile.onboarding_complete = false;
    profile.favorites = Some(vec![]);
    if let Err(error) = profile.save_at(&root.join("profile.json")) {
        for old in moved.iter().rev() {
            let _ = std::fs::rename(backup.join(old), root.join(old));
        }
        return Err(error);
    }
    Catalog::select(root, "default")?;
    let report = ResetReport {
        root: root.into(),
        backup,
        moved,
        onboarding_complete: false,
    };
    atomic_write(
        &root.join("last-default-reset.json"),
        &serde_json::to_vec_pretty(&report).map_err(|_| "Could not encode reset report.")?,
    )?;
    Ok(report)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn root() -> PathBuf {
        let p = std::env::current_dir()
            .unwrap()
            .join("build-tools")
            .join(format!("profiles-test-{}", crate::crypto::id().unwrap()));
        std::fs::create_dir_all(&p).unwrap();
        p
    }
    #[test]
    fn profiles_have_independent_paths_and_recoverable_deletion() {
        let root = root();
        let a = Catalog::create(&root, "A", "orbit").unwrap();
        let b = Catalog::create(&root, "B", "leaf").unwrap();
        let pa = data_path(&root, &a.id).unwrap();
        let pb = data_path(&root, &b.id).unwrap();
        std::fs::write(pa.join("profile.json"), b"synthetic A").unwrap();
        assert!(!pb.join("profile.json").exists());
        let lease = Lease::acquire(&lease_path(&root, &a.id).unwrap()).unwrap();
        assert!(Catalog::delete(&root, &a.id).is_err());
        drop(lease);
        Catalog::rename(&root, &a.id, "Renamed", "star").unwrap();
        let deleted = Catalog::delete(&root, &a.id).unwrap();
        assert_eq!(
            std::fs::read(deleted.join("profile.json")).unwrap(),
            b"synthetic A"
        );
        assert!(pb.exists());
        assert!(
            Catalog::load(&root)
                .unwrap()
                .profiles
                .iter()
                .any(|p| p.id == b.id)
        );
        assert!(Catalog::delete(&root, "default").is_err());
        assert!(data_path(&root, "../other").is_err());
    }
    #[test]
    fn resetting_default_preserves_other_profiles_and_recoverable_original() {
        let root = root();
        let other = Catalog::create(&root, "Other", "leaf").unwrap();
        let path = data_path(&root, &other.id).unwrap();
        std::fs::write(path.join("profile.json"), b"synthetic other").unwrap();
        let private_other = crate::private_session::Session::create(&root, &other.id).unwrap();
        let private_default = crate::private_session::Session::create(&root, "default").unwrap();
        let private_default_path = private_default.directory.clone();
        drop(private_default);
        let old = b"{\"onboarding_complete\":true,\"theme\":\"dark\"}";
        std::fs::write(root.join("profile.json"), old).unwrap();
        std::fs::create_dir(root.join("WebView2")).unwrap();
        std::fs::write(
            root.join("WebView2").join("test-cookie"),
            b"synthetic cookie",
        )
        .unwrap();
        let report = reset_default(&root).unwrap();
        assert!(private_other.directory.is_dir());
        assert!(!private_default_path.exists());
        assert!(report.moved.iter().any(|n| n.starts_with("Private/")));
        assert_eq!(
            std::fs::read(report.backup.join("profile.json")).unwrap(),
            old
        );
        assert!(!root.join("WebView2").exists());
        assert_eq!(
            std::fs::read(path.join("profile.json")).unwrap(),
            b"synthetic other"
        );
        let fresh: crate::profile::Profile =
            serde_json::from_slice(&std::fs::read(root.join("profile.json")).unwrap()).unwrap();
        assert!(!fresh.onboarding_complete);
        assert!(fresh.history.is_empty());
        assert!(
            Catalog::load(&root)
                .unwrap()
                .profiles
                .iter()
                .any(|p| p.id == other.id)
        );
    }
    #[test]
    fn profile_preferences_history_vault_metadata_and_appearance_do_not_cross() {
        let root = root();
        let a = Catalog::create(&root, "A", "orbit").unwrap();
        let b = Catalog::create(&root, "B", "leaf").unwrap();
        let pa = data_path(&root, &a.id).unwrap();
        let pb = data_path(&root, &b.id).unwrap();
        let mut first = crate::profile::Profile::default();
        first.onboarding_complete = true;
        first.theme = "dark".into();
        first.preferences.search_engine = "bing".into();
        first.privacy.do_not_track = true;
        first.performance.inactive_minutes = 30;
        first.new_tab.color = "#abcdef".into();
        first.new_tab.kind = "solid".into();
        first.bookmarks.push(crate::profile::Entry {
            url: "https://synthetic.test".into(),
            title: "Synthetic".into(),
            time: 0,
        });
        first.history = first.bookmarks.clone();
        first.session = vec!["https://synthetic.test".into()];
        first.passwords = vec![crate::profile::Credential {
            site: "https://synthetic.test".into(),
            username: "synthetic".into(),
            encrypted: vec![1, 2, 3],
        }];
        first.save_at(&pa.join("profile.json")).unwrap();
        crate::profile::Profile::default()
            .save_at(&pb.join("profile.json"))
            .unwrap();
        let read = |p: &Path| -> crate::profile::Profile {
            serde_json::from_slice(&std::fs::read(p.join("profile.json")).unwrap()).unwrap()
        };
        let other = read(&pb);
        assert!(
            other.history.is_empty()
                && other.bookmarks.is_empty()
                && other.passwords.is_empty()
                && other.session.is_empty()
        );
        assert_eq!(other.theme, "system");
        assert!(!other.privacy.do_not_track);
        assert_eq!(other.performance.inactive_minutes, 15);
        assert_eq!(other.new_tab.kind, "default");
        assert_eq!(read(&pa).preferences.search_engine, "bing");
    }
}
