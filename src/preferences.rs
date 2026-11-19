use serde::{Deserialize, Serialize};
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Privacy {
    pub third_party_cookies: String,
    pub tracking: String,
    pub do_not_track: bool,
    pub clear_history_on_exit: bool,
    pub clear_site_data_on_exit: bool,
    pub local_diagnostics: bool,
}
impl Default for Privacy {
    fn default() -> Self {
        Self {
            third_party_cookies: "system".into(),
            tracking: "balanced".into(),
            do_not_track: false,
            clear_history_on_exit: false,
            clear_site_data_on_exit: false,
            local_diagnostics: false,
        }
    }
}
impl Privacy {
    pub fn validate(&self) -> bool {
        matches!(self.third_party_cookies.as_str(), "system" | "block")
            && matches!(
                self.tracking.as_str(),
                "off" | "basic" | "balanced" | "strict"
            )
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Performance {
    pub memory_saver: bool,
    pub inactive_minutes: u32,
    pub energy_saver: bool,
    pub hardware_acceleration: bool,
    pub startup_new_tab: bool,
}
impl Default for Performance {
    fn default() -> Self {
        Self {
            memory_saver: true,
            inactive_minutes: 15,
            energy_saver: false,
            hardware_acceleration: true,
            startup_new_tab: false,
        }
    }
}
impl Performance {
    pub fn validate(&self) -> bool {
        (1..=240).contains(&self.inactive_minutes)
    }
    pub fn timeout_seconds(&self) -> u64 {
        u64::from(if self.energy_saver {
            self.inactive_minutes.min(1)
        } else {
            self.inactive_minutes
        }) * 60
    }
}
/// Unknown activity is protected. Sleep is only attempted after native and page checks agree.
pub fn may_sleep(
    active: bool,
    pinned: bool,
    keep_awake: bool,
    loading: bool,
    downloads: bool,
    permission: bool,
    audio: Option<bool>,
    network_busy: Option<bool>,
) -> bool {
    !active
        && !pinned
        && !keep_awake
        && !loading
        && !downloads
        && !permission
        && audio == Some(false)
        && network_busy == Some(false)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn protects_activity_and_unknown_capabilities() {
        assert!(may_sleep(
            false,
            false,
            false,
            false,
            false,
            false,
            Some(false),
            Some(false)
        ));
        assert!(!may_sleep(
            true,
            false,
            false,
            false,
            false,
            false,
            Some(false),
            Some(false)
        ));
        assert!(!may_sleep(
            false,
            true,
            false,
            false,
            false,
            false,
            Some(false),
            Some(false)
        ));
        assert!(!may_sleep(
            false,
            false,
            true,
            false,
            false,
            false,
            Some(false),
            Some(false)
        ));
        assert!(!may_sleep(
            false,
            false,
            false,
            true,
            false,
            false,
            Some(false),
            Some(false)
        ));
        assert!(!may_sleep(
            false,
            false,
            false,
            false,
            true,
            false,
            Some(false),
            Some(false)
        ));
        assert!(!may_sleep(
            false,
            false,
            false,
            false,
            false,
            true,
            Some(false),
            Some(false)
        ));
        assert!(!may_sleep(
            false,
            false,
            false,
            false,
            false,
            false,
            Some(true),
            Some(false)
        ));
        assert!(!may_sleep(
            false,
            false,
            false,
            false,
            false,
            false,
            None,
            Some(false)
        ));
        assert!(!may_sleep(
            false,
            false,
            false,
            false,
            false,
            false,
            Some(false),
            None
        ));
    }
}
