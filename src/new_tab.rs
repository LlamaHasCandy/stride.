//! New-tab data and profile-owned image storage. No page WebView is required.
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Favorite {
    pub id: u64,
    pub title: String,
    pub url: String,
}
impl Favorite {
    pub fn validated(mut self) -> Result<Self, String> {
        self.title = self.title.trim().chars().take(64).collect();
        let input = self.url.trim().to_owned();
        self.url = crate::model::address(&input, "google")?;
        let url = url::Url::parse(&self.url).map_err(|_| "Enter a website address.")?;
        if !matches!(url.scheme(), "http" | "https")
            || url.host_str().is_none()
            || !url.username().is_empty()
            || url.password().is_some()
            || (!input.contains("://") && !input.contains('.') && !input.starts_with("localhost"))
        {
            return Err("Use a website address starting with https:// or http://.".into());
        }
        if self.title.is_empty() {
            self.title = url.host_str().unwrap().into();
        }
        Ok(self)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub kind: String,
    pub color: String,
    pub gradient: String,
    pub asset: Option<String>,
    pub position: String,
    pub fit: String,
    pub dim: f64,
    pub blur:u8,
    pub gradient_start: String,
    pub gradient_end: String,
    pub gradient_angle: u16,
    pub search_style: String,
    pub search_width: u16,
    pub show_favorites: bool,
    pub show_search: bool,
    pub favorite_style: String,
}
impl Default for Appearance {
    fn default() -> Self {
        Self {
            kind: "default".into(),
            color: "#101722".into(),
            gradient: "midnight".into(),
            asset: None,
            position: "center".into(),
            fit: "cover".into(),
            dim: 0.0,
            blur:0,
            gradient_start: "#102638".into(),
            gradient_end: "#487483".into(),
            gradient_angle: 135,
            search_style: "pill".into(),
            search_width: 440,
            show_favorites: true,
            show_search: true,
            favorite_style: "comfortable".into(),
        }
    }
}
impl Appearance {
    pub fn migrate_legacy_default(&mut self){
        let mut legacy=Self::default();legacy.dim=0.25;legacy.search_style="classic".into();legacy.search_width=600;
        if *self==legacy{*self=Self::default();}
    }
    pub fn validate(&self) -> Result<(), String> {
        if !matches!(
            self.kind.as_str(),
            "default" | "solid" | "gradient" | "image"
        ) || !crate::model::valid_color(&self.color)
            || !matches!(
                self.gradient.as_str(),
                "midnight" | "glacier" | "slate" | "dusk" | "custom"
            )
            || !crate::model::valid_color(&self.gradient_start)
            || !crate::model::valid_color(&self.gradient_end)
            || self.gradient_angle > 360
            || !matches!(self.search_style.as_str(), "classic" | "minimal" | "pill")
            || !(380..=720).contains(&self.search_width)
            || !matches!(self.favorite_style.as_str(), "comfortable" | "compact")
            || !matches!(
                self.position.as_str(),
                "center" | "top" | "bottom" | "left" | "right"
            )
            || !matches!(self.fit.as_str(), "cover" | "contain")
            || self.blur>20
            || !self.dim.is_finite()
            || !(0.0..=0.85).contains(&self.dim)
            || self.asset.as_ref().is_some_and(|a| !valid_asset(a))
            || (self.kind == "image" && self.asset.is_none())
        {
            return Err("Invalid new-tab appearance. Choose a background again.".into());
        }
        Ok(())
    }
}
pub fn valid_asset(name: &str) -> bool {
    name.len() <= 96
        && name.split_once('.').is_some_and(|(stem, ext)| {
            !stem.is_empty()
                && stem.bytes().all(|c| c.is_ascii_hexdigit() || c == b'-')
                && matches!(ext, "png" | "jpg" | "webp")
        })
}
fn image_type(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if bytes.starts_with(b"\xff\xd8\xff") {
        Some("jpg")
    } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("webp")
    } else {
        None
    }
}
#[derive(Deserialize)]
pub struct Update {
    pub appearance: Appearance,
    #[serde(default)]
    pub image: Option<String>,
}
/// Called on a worker; large images never travel through published UI state or profile JSON.
pub fn apply(mut update: Update, root: &Path, inherited: &Path) -> Result<Appearance, String> {
    if let Some(data) = update.image {
        if data.len() > 8_400_000 {
            return Err("Choose an image smaller than 6 MB.".into());
        }
        let (_, encoded) = data.split_once(',').ok_or("Invalid image upload.")?;
        let bytes = STANDARD
            .decode(encoded)
            .map_err(|_| "Invalid image upload.")?;
        if bytes.len() > 6_291_456 {
            return Err("Choose an image smaller than 6 MB.".into());
        }
        let ext = image_type(&bytes).ok_or("Choose a PNG, JPEG or WebP image.")?;
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let name = format!("{:x}-{stamp:x}.{ext}", std::process::id());
        update.appearance.asset = Some(name.clone());
        update.appearance.kind = "image".into();
        update.appearance.validate()?;
        std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
        std::fs::write(root.join(name), bytes).map_err(|e| e.to_string())?;
    }
    update.appearance.validate()?;
    if update.appearance.kind == "image"
        && read_asset(root, inherited, update.appearance.asset.as_deref().unwrap()).is_none()
    {
        return Err("This background image is unavailable. Upload it again.".into());
    }
    Ok(update.appearance)
}
pub fn read_asset(root: &Path, inherited: &Path, name: &str) -> Option<(Vec<u8>, &'static str)> {
    if !valid_asset(name) {
        return None;
    }
    let bytes = std::fs::read(root.join(name))
        .or_else(|_| std::fs::read(inherited.join(name)))
        .ok()?;
    if bytes.len() > 6_291_456 {
        return None;
    }
    let mime = match image_type(&bytes)? {
        "png" => "image/png",
        "jpg" => "image/jpeg",
        _ => "image/webp",
    };
    Some((bytes, mime))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bundled_default_is_an_offline_png_with_the_requested_preferences(){
        let appearance=Appearance::default();appearance.validate().unwrap();
        let bytes=include_bytes!("../wfwefewfwef V2.png");assert_eq!(&bytes[..8],b"\x89PNG\r\n\x1a\n");
        assert_eq!((appearance.kind.as_str(),appearance.fit.as_str(),appearance.position.as_str()),("default","cover","center"));
        assert_eq!(appearance.dim,0.);assert_eq!(appearance.search_style,"pill");assert_eq!(appearance.search_width,440);assert!(appearance.show_search&&appearance.show_favorites);assert_eq!(appearance.favorite_style,"comfortable");
        let mut profile=crate::profile::Profile::default();profile.new_tab=appearance;let restored:crate::profile::Profile=serde_json::from_slice(&serde_json::to_vec(&profile).unwrap()).unwrap();assert_eq!(restored.new_tab,profile.new_tab);
    }
    #[test]
    fn migrates_only_the_untouched_legacy_template(){
        let mut legacy=Appearance::default();legacy.dim=0.25;legacy.search_style="classic".into();legacy.search_width=600;
        let mut custom=legacy.clone();custom.kind="solid".into();custom.color="#112233".into();let original=custom.clone();
        legacy.migrate_legacy_default();custom.migrate_legacy_default();assert_eq!(legacy,Appearance::default());assert_eq!(custom,original);
    }
    #[test]
    fn rejects_paths_invalid_colors_and_unsafe_favorites() {
        for name in [
            "../profile.json",
            "a/b.png",
            "x.svg",
            "C:\\a.png",
            "aa.png/../bb.png",
        ] {
            assert!(!valid_asset(name));
        }
        let mut a = Appearance::default();
        a.dim = 1.0;
        assert!(a.validate().is_err());
        a.dim = 0.5;
        a.color = "url(x)".into();
        assert!(a.validate().is_err());
        for url in [
            "javascript:alert(1)",
            "stride://settings",
            "https://user:secret@example.com",
            "some words",
        ] {
            assert!(
                Favorite {
                    id: 1,
                    title: "".into(),
                    url: url.into()
                }
                .validated()
                .is_err()
            );
        }
        assert_eq!(
            Favorite {
                id: 1,
                title: "".into(),
                url: "example.com".into()
            }
            .validated()
            .unwrap()
            .url,
            "https://example.com/"
        );
    }
    #[test]
    fn uploaded_background_survives_profile_reload_and_private_reads() {
        let root =
            std::env::temp_dir().join(format!("stride-background-test-{}", std::process::id()));
        let assets = root.join("NewTabAssets");
        let image = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=";
        let mut appearance = apply(
            Update {
                appearance: Appearance::default(),
                image: Some(image.into()),
            },
            &assets,
            &assets,
        )
        .unwrap();
        appearance.search_style = "pill".into();
        appearance.search_width = 440;
        appearance.show_favorites = false;
        appearance.favorite_style = "compact".into();
        appearance.gradient = "custom".into();
        appearance.gradient_start = "#182638".into();
        appearance.gradient_end = "#608090".into();
        appearance.gradient_angle = 90;
        appearance.validate().unwrap();
        let mut profile = crate::profile::Profile::default();
        profile.new_tab = appearance.clone();
        profile.favorites = Some(vec![Favorite {
            id: 1,
            title: "Example".into(),
            url: "https://example.com/".into(),
        }]);
        profile.save_at(&root.join("profile.json")).unwrap();
        let reloaded: crate::profile::Profile =
            serde_json::from_slice(&std::fs::read(root.join("profile.json")).unwrap()).unwrap();
        assert_eq!(reloaded.new_tab, appearance);
        assert_eq!(reloaded.favorites.unwrap()[0].title, "Example");
        assert_eq!(
            read_asset(
                &root.join("Private"),
                &assets,
                appearance.asset.as_deref().unwrap()
            )
            .unwrap()
            .1,
            "image/png"
        );
        let bad = Update {
            appearance: Appearance::default(),
            image: Some("data:image/png;base64,YmFk".into()),
        };
        assert!(apply(bad, &assets, &assets).is_err());
        for kind in ["solid", "gradient", "default"] {
            let a = Appearance {
                kind: kind.into(),
                color: "#eeeeee".into(),
                ..Appearance::default()
            };
            assert_eq!(
                apply(
                    Update {
                        appearance: a.clone(),
                        image: None
                    },
                    &assets,
                    &assets
                )
                .unwrap(),
                a
            );
        }
        // Only explicit synthetic test files are removed; no recursive deletion.
        std::fs::remove_file(assets.join(appearance.asset.unwrap())).unwrap();
        std::fs::remove_file(root.join("profile.json")).unwrap();
        std::fs::remove_dir(assets).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
}
