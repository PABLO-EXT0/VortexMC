//! components/updates.js: tell the player once when the background check finds a newer version. Installing happens in
//! Settings, so the toast's action only navigates there.

use crate::i18n::t_with;
use serde_json::Value;

#[derive(Default)]
pub struct Told(String);

impl Told {
    /// The `update` event: the toast text when `state` is "available" and this `latest` was not announced yet.
    pub fn on_update(&mut self, status: &Value) -> Option<String> {
        let latest = status["latest"].as_str().unwrap_or("");
        if status["state"] != "available" || latest == self.0 {
            return None;
        }
        self.0 = latest.into();
        Some(t_with(
            "common.vortexmc_latest_is_available",
            &[("latest", latest)],
        ))
    }
}

/// Where the toast's View button goes.
pub const VIEW_HASH: &str = "#/settings";

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn told_once_per_version() {
        crate::i18n::set_locale("en");
        let mut t = Told::default();
        assert!(t
            .on_update(&json!({"state":"checking","latest":"1.2.0"}))
            .is_none());
        assert!(t
            .on_update(&json!({"state":"available","latest":"1.2.0"}))
            .unwrap()
            .contains("1.2.0"));
        assert!(t
            .on_update(&json!({"state":"available","latest":"1.2.0"}))
            .is_none());
        assert!(t
            .on_update(&json!({"state":"available","latest":"1.3.0"}))
            .is_some());
    }
}
