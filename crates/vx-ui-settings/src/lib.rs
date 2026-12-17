//! Settings page view model and appearance bridge actions.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use vx_ui_bridge::Bridge;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Wallpaper {
    pub id: String,
    pub name: String,
    pub path: String,
    pub accent: String,
    #[serde(default)]
    pub builtin: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SettingsModel {
    pub wallpapers: Vec<Wallpaper>,
    pub selected_wallpaper: Option<String>,
    pub presets: Vec<String>,
    pub loading: bool,
    pub error: Option<String>,
}

impl SettingsModel {
    /// Case-insensitive label filter for the settings navigation list.
    pub fn filter_sections<'a>(query: &str, labels: &'a [&'a str]) -> Vec<&'a str> {
        let query = query.trim().to_lowercase();
        labels
            .iter()
            .copied()
            .filter(|label| label.to_lowercase().contains(&query))
            .collect()
    }

    /// Apply list_wallpapers output without inventing wallpaper rows on failures.
    pub fn apply_wallpapers(&mut self, value: &Value) {
        let rows = value
            .as_array()
            .or_else(|| value.get("wallpapers").and_then(Value::as_array));
        let Some(rows) = rows else {
            self.error = Some("Wallpaper list response was malformed".into());
            return;
        };
        self.wallpapers = rows
            .iter()
            .filter_map(|row| serde_json::from_value(row.clone()).ok())
            .collect();
        self.selected_wallpaper = value
            .get("current")
            .and_then(Value::as_str)
            .map(str::to_owned);
        self.loading = false;
        self.error = None;
    }

    /// Stable human-readable byte sizes for view labels.
    pub fn format_percent(value: i32) -> String {
        format!("{}%", value.clamp(0, 100))
    }

    pub fn set_fixture(&mut self, state: &str) {
        self.loading = state == "loading";
        self.error = (state == "error").then(|| "Could not load appearance settings".into());
        self.wallpapers.clear();
        self.selected_wallpaper = None;
        self.presets.clear();
        if matches!(state, "wallpapers" | "appearance" | "default") {
            self.wallpapers = vec![
                Wallpaper {
                    id: "lakeside".into(),
                    name: "Lakeside".into(),
                    path: String::new(),
                    accent: "#FFC079".into(),
                    builtin: true,
                },
                Wallpaper {
                    id: "cherry-dusk".into(),
                    name: "Cherry dusk".into(),
                    path: String::new(),
                    accent: "#E68AAE".into(),
                    builtin: true,
                },
                Wallpaper {
                    id: "aurora".into(),
                    name: "Aurora".into(),
                    path: String::new(),
                    accent: "#65D6C5".into(),
                    builtin: true,
                },
            ];
            self.selected_wallpaper = Some("lakeside".into());
        }
        if state == "presets" {
            self.presets = vec!["Lakeside".into()];
        }
    }
}

pub const SCREENSHOT_STATES: &[&str] = &[
    "default",
    "empty",
    "loading",
    "error",
    "appearance",
    "wallpapers",
    "presets",
    "interface",
    "home-startup",
    "motion-sound",
    "tab-order",
];
pub fn screenshot_states() -> &'static [&'static str] {
    SCREENSHOT_STATES
}

/// The bridge methods are being added in parallel. Calls deliberately use those public method names.
pub struct AppearanceBridge {
    bridge: Bridge,
}
impl AppearanceBridge {
    pub fn new(bridge: Bridge) -> Self {
        Self { bridge }
    }
    pub fn list_wallpapers(
        &self,
        done: impl FnOnce(Result<Value, vx_ui_bridge::ApiError>) + Send + 'static,
    ) {
        self.bridge.spawn("list_wallpapers", vec![], done);
    }
    pub fn add_wallpaper(
        &self,
        path: String,
        done: impl FnOnce(Result<Value, vx_ui_bridge::ApiError>) + Send + 'static,
    ) {
        self.bridge
            .spawn("add_wallpaper", vec![json!({"path": path})], done);
    }
    pub fn remove_wallpaper(
        &self,
        id: String,
        done: impl FnOnce(Result<Value, vx_ui_bridge::ApiError>) + Send + 'static,
    ) {
        self.bridge
            .spawn("remove_wallpaper", vec![json!({"id": id})], done);
    }
    pub fn next_wallpaper(
        &self,
        done: impl FnOnce(Result<Value, vx_ui_bridge::ApiError>) + Send + 'static,
    ) {
        self.bridge.spawn("next_wallpaper", vec![], done);
    }
    pub fn current_wallpaper(
        &self,
        id: String,
        done: impl FnOnce(Result<Value, vx_ui_bridge::ApiError>) + Send + 'static,
    ) {
        self.bridge
            .spawn("current_wallpaper", vec![json!({"id": id})], done);
    }
    pub fn presets(
        &self,
        done: impl FnOnce(Result<Value, vx_ui_bridge::ApiError>) + Send + 'static,
    ) {
        self.bridge.spawn("presets", vec![], done);
    }
    pub fn reset_appearance(
        &self,
        done: impl FnOnce(Result<Value, vx_ui_bridge::ApiError>) + Send + 'static,
    ) {
        self.bridge.spawn("reset_appearance", vec![], done);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn section_search_is_case_insensitive_and_trimmed() {
        assert_eq!(
            SettingsModel::filter_sections("  APP ", &["Appearance", "Interface", "About"]),
            vec!["Appearance"]
        );
        assert_eq!(
            SettingsModel::filter_sections("missing", &["Appearance"]),
            Vec::<&str>::new()
        );
    }
    #[test]
    fn percent_format_is_clamped() {
        assert_eq!(SettingsModel::format_percent(-4), "0%");
        assert_eq!(SettingsModel::format_percent(45), "45%");
        assert_eq!(SettingsModel::format_percent(140), "100%");
    }
    #[test]
    fn fixtures_are_explicit_and_empty_is_not_faked() {
        let mut model = SettingsModel::default();
        model.set_fixture("empty");
        assert!(model.wallpapers.is_empty());
        model.set_fixture("wallpapers");
        assert_eq!(model.wallpapers.len(), 3);
        assert_eq!(screenshot_states().len(), 11);
    }
    #[test]
    fn malformed_wallpaper_data_surfaces_an_error() {
        let mut model = SettingsModel::default();
        model.apply_wallpapers(&json!({"unexpected": true}));
        assert!(model.error.is_some());
    }
}
