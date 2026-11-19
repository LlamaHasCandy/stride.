use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Default, Serialize, Deserialize, Clone)]
pub struct Entry {
    pub url: String,
    pub title: String,
    pub time: u64,
}
#[derive(Default, Serialize, Deserialize, Clone)]
pub struct Folder {
    pub id: u64,
    pub name: String,
    #[serde(default)]
    pub parent: Option<u64>,
}
#[derive(Default, Serialize, Deserialize, Clone)]
pub struct BookmarkFolder {
    pub url: String,
    pub folder: u64,
}
#[derive(Default, Serialize, Deserialize, Clone)]
pub struct SitePermission {
    pub origin: String,
    pub kind: String,
    pub decision: String,
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Credential {
    pub site: String,
    pub username: String,
    pub encrypted: Vec<u8>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub onboarding_complete: bool,
    pub privacy: crate::preferences::Privacy,
    pub performance: crate::preferences::Performance,
    pub new_tab: crate::new_tab::Appearance,
    pub lens:crate::lens::Preferences,
    pub credentials:crate::credentials::Preferences,
    pub favorites: Option<Vec<crate::new_tab::Favorite>>,
    pub theme: String,
    pub browser_theme:crate::themes::Settings,
    pub recent_backgrounds:Vec<crate::new_tab::Appearance>,
    pub extension_pins:Vec<String>,
    pub history: Vec<Entry>,
    pub bookmarks: Vec<Entry>,
    pub session: Vec<String>,
    pub restore: bool,
    pub passwords: Vec<Credential>,
    pub downloads: Vec<Entry>,
    pub preferences: crate::model::Preferences,
    pub spaces: Vec<crate::model::Space>,
    pub groups: Vec<crate::model::Group>,
    pub workspace_session: Option<crate::model::Session>,
    pub folders: Vec<Folder>,
    pub bookmark_folders: Vec<BookmarkFolder>,
    pub permissions: Vec<SitePermission>,
}
impl Default for Profile {
    fn default() -> Self {
        Self {
            onboarding_complete: false,
            privacy: Default::default(),
            performance: Default::default(),
            new_tab: crate::new_tab::Appearance::default(),
            lens:Default::default(),
            credentials:Default::default(),
            favorites: None,
            theme: "system".into(),
            browser_theme:Default::default(),recent_backgrounds:Vec::new(),extension_pins:Vec::new(),
            history: vec![],
            bookmarks: vec![],
            session: vec![],
            restore: true,
            passwords: vec![],
            downloads: vec![],
            preferences: crate::model::Preferences::default(),
            spaces: vec![crate::model::Space {
                id: 1,
                name: "Personal".into(),
                color: "#4c6ef5".into(),
            }],
            groups: vec![],
            workspace_session: None,
            folders: vec![],
            bookmark_folders: vec![],
            permissions: vec![],
        }
    }
}
pub fn directory() -> Result<PathBuf, String> {
    Ok(crate::profiles::active()?.directory.clone())
}
impl Profile {
    pub fn migrate(&mut self) {
        self.recent_backgrounds.retain(|appearance|appearance.validate().is_ok());self.recent_backgrounds.truncate(8);
        self.new_tab.migrate_legacy_default();
        if self.new_tab.validate().is_err() {
            self.new_tab = Default::default();
        }
        if self.favorites.is_none() {
            self.favorites = Some(
                self.bookmarks
                    .iter()
                    .take(24)
                    .enumerate()
                    .filter_map(|(i, b)| {
                        crate::new_tab::Favorite {
                            id: i as u64 + 1,
                            title: b.title.clone(),
                            url: b.url.clone(),
                        }
                        .validated()
                        .ok()
                    })
                    .collect(),
            );
        }
        for url in &mut self.session {
            *url = crate::model::canonical_internal(url);
        }
        if let Some(session) = &mut self.workspace_session {
            for tab in session.tabs.iter_mut().chain(&mut session.closed) {
                tab.url = crate::model::canonical_internal(&tab.url);
                if tab.internal() {
                    tab.title = crate::internal_title(&tab.url);
                }
            }
        }
        for entry in self.bookmarks.iter_mut().chain(&mut self.history) {
            if crate::model::is_internal(&entry.url) {
                entry.url = crate::model::canonical_internal(&entry.url);
                entry.title = crate::internal_title(&entry.url);
            }
        }
        for entry in &mut self.bookmark_folders {
            entry.url = crate::model::canonical_internal(&entry.url);
        }
    }
    pub fn favorite_save(&mut self, favorite: crate::new_tab::Favorite) -> Result<(), String> {
        let mut favorite = favorite.validated()?;
        let items = self.favorites.get_or_insert_with(Vec::new);
        if favorite.id != 0 {
            let current = items
                .iter_mut()
                .find(|f| f.id == favorite.id)
                .ok_or("Favorite no longer exists.")?;
            *current = favorite;
        } else {
            if items.len() >= 48 {
                return Err("You can save up to 48 favorites.".into());
            }
            favorite.id = items.iter().map(|f| f.id).max().unwrap_or(0) + 1;
            items.push(favorite);
        }
        Ok(())
    }
    pub fn favorite_remove(&mut self, id: u64) {
        self.favorites
            .get_or_insert_with(Vec::new)
            .retain(|f| f.id != id);
    }
    pub fn favorite_move(&mut self, id: u64, before: u64) {
        let items = self.favorites.get_or_insert_with(Vec::new);
        if id == before {
            return;
        }
        if let (Some(from), Some(to)) = (
            items.iter().position(|f| f.id == id),
            items.iter().position(|f| f.id == before),
        ) {
            let item = items.remove(from);
            items.insert(to, item);
        }
    }
    pub fn load() -> Result<Self, String> {
        let path = directory()?.join("profile.json");
        match std::fs::read(path) {
            Ok(data) => {
                let legacy = !serde_json::from_slice::<serde_json::Value>(&data)
                    .map_err(|_| "Profile could not be read.")?
                    .as_object()
                    .is_some_and(|o| o.contains_key("onboarding_complete"));
                let mut profile: Self =
                    serde_json::from_slice(&data).map_err(|_| "Profile could not be read.")?;
                if legacy {
                    profile.onboarding_complete = true;
                }
                Ok(profile)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.to_string()),
        }
    }
    pub fn save_at(&self, path: &std::path::Path) -> Result<(), String> {
        let data = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        let temporary = path.with_extension("json.tmp");
        {
            use std::io::Write;
            let mut file = std::fs::File::create(&temporary).map_err(|e| e.to_string())?;
            file.write_all(&data).map_err(|e| e.to_string())?;
            file.sync_all().map_err(|e| e.to_string())?;
        }
        std::fs::rename(temporary, path).map_err(|e| e.to_string())
    }
    pub fn visit(&mut self, url: String, title: String) {
        if !url.starts_with("http://") && !url.starts_with("https://") {
            return;
        }
        self.history.insert(
            0,
            Entry {
                url,
                title,
                time: std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs(),
            },
        );
        self.history.truncate(5000);
    }
}

#[cfg(windows)]
pub fn protect_bytes(value: &[u8]) -> Result<Vec<u8>, String> {
    #[repr(C)]
    struct Blob {
        size: u32,
        data: *mut u8,
    }
    #[link(name = "crypt32")]
    unsafe extern "system" {
        fn CryptProtectData(
            input: *const Blob,
            description: *const u16,
            entropy: *const Blob,
            reserved: *mut std::ffi::c_void,
            prompt: *mut std::ffi::c_void,
            flags: u32,
            output: *mut Blob,
        ) -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LocalFree(memory: *mut std::ffi::c_void) -> *mut std::ffi::c_void;
    }
    let input = Blob {
        size: value.len().try_into().map_err(|_| "Password too long")?,
        data: value.as_ptr() as *mut u8,
    };
    let mut output = Blob {
        size: 0,
        data: std::ptr::null_mut(),
    };
    unsafe {
        if CryptProtectData(
            &input,
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            1,
            &mut output,
        ) == 0
        {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let bytes = std::slice::from_raw_parts(output.data, output.size as usize).to_vec();
        LocalFree(output.data.cast());
        Ok(bytes)
    }
}
#[cfg(not(windows))]
pub fn protect_bytes(_: &[u8]) -> Result<Vec<u8>, String> {
    Err("Password storage requires Windows DPAPI".into())
}

#[cfg(windows)]
pub fn unprotect_bytes(value: &[u8]) -> Result<Vec<u8>, String> {
    #[repr(C)]
    struct Blob {
        size: u32,
        data: *mut u8,
    }
    #[link(name = "crypt32")]
    unsafe extern "system" {
        fn CryptUnprotectData(
            input: *const Blob,
            description: *mut *mut u16,
            entropy: *const Blob,
            reserved: *mut std::ffi::c_void,
            prompt: *mut std::ffi::c_void,
            flags: u32,
            output: *mut Blob,
        ) -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LocalFree(memory: *mut std::ffi::c_void) -> *mut std::ffi::c_void;
    }
    let input = Blob {
        size: value.len().try_into().map_err(|_| "Invalid credential")?,
        data: value.as_ptr() as *mut u8,
    };
    let mut output = Blob {
        size: 0,
        data: std::ptr::null_mut(),
    };
    unsafe {
        if CryptUnprotectData(
            &input,
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            1,
            &mut output,
        ) == 0
        {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let secret = std::slice::from_raw_parts(output.data, output.size as usize).to_vec();
        crate::crypto::wipe(std::slice::from_raw_parts_mut(
            output.data,
            output.size as usize,
        ));
        LocalFree(output.data.cast());
        Ok(secret)
    }
}
#[cfg(not(windows))]
pub fn unprotect_bytes(_: &[u8]) -> Result<Vec<u8>, String> {
    Err("Password storage requires Windows DPAPI".into())
}

#[cfg(test)]
pub fn protect(value: &str) -> Result<Vec<u8>, String> {
    protect_bytes(value.as_bytes())
}
pub fn unprotect(value: &[u8]) -> Result<String, String> {
    String::from_utf8(unprotect_bytes(value)?).map_err(|e| {
        let mut bytes = e.into_bytes();
        crate::crypto::wipe(&mut bytes);
        "Invalid decrypted credential.".into()
    })
}
#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn fresh_and_missing_preferences_use_system_and_no_horizontal_sidebar() {
        for profile in [
            super::Profile::default(),
            serde_json::from_str::<super::Profile>("{}").unwrap(),
            serde_json::from_str::<super::Profile>(r#"{"preferences":{}}"#).unwrap(),
        ] {
            assert_eq!(profile.theme, "system");
            assert_eq!(profile.preferences.layout, "horizontal");
            assert!(!profile.preferences.sidebar_open);
        }
        let mut chosen: super::Profile =
            serde_json::from_str(r#"{"theme":"light","preferences":{"sidebar_open":true}}"#)
                .unwrap();
        chosen.migrate();
        assert_eq!(chosen.theme, "light");
        assert!(chosen.preferences.sidebar_open);
    }
    #[test]
    fn stride_migration_preserves_data_and_favorites_stay_independent() {
        let data = r#"{"theme":"dark","session":["airflight://settings"],"bookmarks":[{"url":"https://example.com","title":"Example","time":123}],"passwords":[{"site":"https://example.com","username":"saved","encrypted":[1,2,3]}],"downloads":[{"url":"https://example.com/a.zip","title":"a.zip","time":123}],"preferences":{"layout":"vertical","search_engine":"bing"}}"#;
        let mut profile: super::Profile = serde_json::from_str(data).unwrap();
        profile.migrate();
        assert_eq!(profile.session[0], "stride://settings");
        assert_eq!(profile.preferences.layout, "vertical");
        assert_eq!(profile.preferences.search_engine, "bing");
        assert_eq!(profile.passwords[0].encrypted, vec![1, 2, 3]);
        assert_eq!(profile.downloads.len(), 1);
        assert_eq!(profile.favorites.as_ref().unwrap().len(), 1);
        profile
            .favorite_save(crate::new_tab::Favorite {
                id: 0,
                title: "Two".into(),
                url: "https://two.example".into(),
            })
            .unwrap();
        let second = profile.favorites.as_ref().unwrap()[1].id;
        profile.favorite_move(second, 1);
        assert_eq!(profile.favorites.as_ref().unwrap()[0].title, "Two");
        profile
            .favorite_save(crate::new_tab::Favorite {
                id: second,
                title: "Edited".into(),
                url: "https://two.example/path".into(),
            })
            .unwrap();
        assert_eq!(profile.favorites.as_ref().unwrap()[0].title, "Edited");
        profile.favorite_remove(1);
        profile.favorite_remove(second);
        profile.migrate();
        assert!(profile.favorites.as_ref().unwrap().is_empty());
        assert_eq!(profile.bookmarks.len(), 1);
        let restored: super::Profile =
            serde_json::from_slice(&serde_json::to_vec(&profile).unwrap()).unwrap();
        assert!(restored.favorites.unwrap().is_empty());
    }
    #[test]
    fn legacy_profiles_keep_history_and_gain_workspace_defaults() {
        let data = r#"{"theme":"dark","session":["https://example.com"],"history":[{"url":"https://example.com","title":"Example","time":123}]}"#;
        let profile: super::Profile = serde_json::from_str(data).unwrap();
        assert_eq!(profile.history.len(), 1);
        assert_eq!(profile.session.len(), 1);
        assert_eq!(profile.preferences.layout, "horizontal");
        assert_eq!(profile.spaces[0].name, "Personal");
    }
    #[test]
    fn workspace_metadata_and_preferences_roundtrip() {
        let mut profile = super::Profile::default();
        profile.preferences.layout = "vertical".into();
        profile.preferences.sidebar_collapsed = true;
        profile.preferences.sidebar_keep_expanded = true;
        profile.workspace_session = Some(crate::model::Session {
            tabs: vec![crate::model::Tab {
                id: 7,
                pinned: true,
                group: Some(3),
                ..crate::model::Tab::default()
            }],
            active: 7,
            ..crate::model::Session::default()
        });
        let restored: super::Profile =
            serde_json::from_slice(&serde_json::to_vec(&profile).unwrap()).unwrap();
        assert!(restored.preferences.sidebar_collapsed);
        assert!(restored.preferences.sidebar_keep_expanded);
        assert_eq!(restored.preferences.layout, "vertical");
        let tab = &restored.workspace_session.unwrap().tabs[0];
        assert!(tab.pinned);
        assert_eq!(tab.group, Some(3));
    }
    #[test]
    fn encrypted_credential_roundtrip() {
        let plaintext = "Stride test password: \u{1f680}";
        let encrypted = super::protect(plaintext).unwrap();
        assert_ne!(encrypted, plaintext.as_bytes());
        assert_eq!(super::unprotect(&encrypted).unwrap(), plaintext);
        assert!(super::unprotect(b"invalid DPAPI data").is_err());
    }
}
