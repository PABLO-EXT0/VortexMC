//! Settings page view model and bridge controller.
pub const ROUTE_ID: &str = "settings";
pub const ROUTE_TITLE: &str = "Settings";
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use vx_ui_bridge::{ApiError, Bridge};

pub const NAVIGATION: &[&str] = &[
    "Appearance",
    "Interface",
    "Home & startup",
    "Motion & sound",
    "Launcher",
    "Java",
    "Downloads",
    "Storage",
    "Security & privacy",
    "Updates",
    "About",
];
pub const TAB_IDS: &[&str] = &[
    "home",
    "discover",
    "instances",
    "skin",
    "accounts",
    "horizon",
];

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
    pub config: Value,
    pub values: SettingsValues,
    pub wallpapers: Vec<Wallpaper>,
    pub selected_wallpaper: Option<String>,
    pub presets: Vec<String>,
    pub filtered_sections: Vec<String>,
    pub loading: bool,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SettingsValues {
    pub theme: Option<String>,
    pub theme_name: Option<String>,
    pub accent: Option<String>,
    pub glass: Option<i32>,
    pub blur: Option<String>,
    pub wallpaper: Option<String>,
    pub wallpaper_rotate: Option<String>,
    pub wallpaper_match_accent: Option<bool>,
    pub wallpaper_dimming: Option<i32>,
    pub layout: Option<String>,
    pub navigation: Option<String>,
    pub density: Option<String>,
    pub font: Option<String>,
    pub corner_radius: Option<i32>,
    pub start_on: Option<String>,
    pub splash: Option<bool>,
    pub scenery: Option<bool>,
    pub player_model: Option<bool>,
    pub skin_source: Option<String>,
    pub track_outside: Option<bool>,
    pub community_url: Option<String>,
    pub reduced_motion: Option<bool>,
    pub reduce_transparency: Option<bool>,
    pub lite: Option<bool>,
    pub sound_enabled: Option<bool>,
    pub sound_volume: Option<i32>,
    pub title_bar: Option<bool>,
}

impl SettingsModel {
    pub fn filter_sections(query: &str, labels: &[&str]) -> Vec<String> {
        let query = query.trim().to_lowercase();
        labels
            .iter()
            .filter(|label| label.to_lowercase().contains(&query))
            .map(|label| (*label).to_owned())
            .collect()
    }

    pub fn search(&mut self, query: &str) {
        self.filtered_sections = Self::filter_sections(query, NAVIGATION);
    }

    pub fn apply_config(&mut self, value: Value) {
        let ui = &value["ui"];
        let launcher = &value["launcher"];
        self.values.splash = ui["splash"].as_bool();
        self.values.track_outside = ui["track_outside"].as_bool();
        self.values.reduced_motion = ui["reduced_motion"].as_bool();
        self.values.lite = ui["lite"].as_bool();
        self.values.title_bar = ui["title_bar"].as_bool();
        self.values.community_url = ui["community_url"].as_str().map(str::to_owned);
        self.values.start_on = launcher["start_on"].as_str().map(str::to_owned);
        self.config = value;
        self.loading = false;
        self.error = None;
    }

    /// Apply list_wallpapers output without inventing wallpaper rows after failure.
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

    pub fn format_percent(value: i32) -> String {
        format!("{}%", value.clamp(0, 100))
    }

    /// Move an existing tab by one position, returning false at either boundary.
    pub fn move_tab(order: &mut Vec<String>, tab: &str, direction: &str) -> bool {
        if order.is_empty() {
            *order = TAB_IDS.iter().map(|id| id.to_string()).collect();
        }
        let Some(index) = order.iter().position(|name| name == tab) else {
            return false;
        };
        let target = match direction {
            "up" if index > 0 => index - 1,
            "down" if index + 1 < order.len() => index + 1,
            _ => return false,
        };
        order.swap(index, target);
        true
    }

    /// Tabs may be hidden except Home, matching the accepted settings decision.
    pub fn hidden_tabs(hidden: &[String], tab: &str, is_visible: bool) -> Vec<String> {
        if tab.eq_ignore_ascii_case("home") {
            return hidden
                .iter()
                .filter(|id| id.as_str() != "home")
                .cloned()
                .collect();
        }
        let id = tab.to_lowercase();
        let mut next = hidden.to_vec();
        if is_visible {
            next.retain(|entry| entry != &id);
        } else if !next.contains(&id) {
            next.push(id);
        }
        next
    }

    /// Set explicit fixture data only for named screenshot states.
    pub fn set_fixture(&mut self, state: &str) {
        self.loading = state == "loading";
        self.error = (state == "error").then(|| "Could not load settings".into());
        self.wallpapers.clear();
        self.selected_wallpaper = None;
        self.presets.clear();
        if state == "wallpapers" || state == "38-wallpapers" {
            self.wallpapers = vec![
                wallpaper("lakeside", "Lakeside", "#FFC079"),
                wallpaper("cherry-dusk", "Cherry dusk", "#E68AAE"),
                wallpaper("aurora", "Aurora", "#69D9CF"),
            ];
            self.selected_wallpaper = Some("aurora".into());
        }
        if state == "presets" || state == "39-presets" {
            self.presets = vec!["Lakeside".into()];
        }
        match state {
            "37-appearance" => {
                self.values = SettingsValues {
                    theme: Some("Custom".into()),
                    theme_name: Some("Lakeside".into()),
                    accent: Some("#FFBC79".into()),
                    glass: Some(72),
                    blur: Some("Medium".into()),
                    ..SettingsValues::default()
                }
            }
            "38-wallpapers" => {
                self.values = SettingsValues {
                    wallpaper: Some("aurora".into()),
                    wallpaper_rotate: Some("Daily".into()),
                    wallpaper_match_accent: Some(true),
                    wallpaper_dimming: Some(35),
                    ..SettingsValues::default()
                }
            }
            "40-interface" => {
                self.values = SettingsValues {
                    layout: Some("VortexMC".into()),
                    navigation: Some("Top tabs".into()),
                    density: Some("Comfortable".into()),
                    font: Some("Inter".into()),
                    corner_radius: Some(12),
                    title_bar: Some(true),
                    ..SettingsValues::default()
                }
            }
            "41-home-startup" => {
                self.values = SettingsValues {
                    start_on: Some("home".into()),
                    splash: Some(true),
                    scenery: Some(true),
                    player_model: Some(true),
                    skin_source: Some("Active account".into()),
                    track_outside: Some(false),
                    ..SettingsValues::default()
                }
            }
            "42-motion-sound" => {
                self.values = SettingsValues {
                    reduced_motion: Some(false),
                    reduce_transparency: Some(false),
                    lite: Some(false),
                    sound_enabled: Some(true),
                    sound_volume: Some(45),
                    ..SettingsValues::default()
                }
            }
            _ => {}
        }
    }
}

fn wallpaper(id: &str, name: &str, accent: &str) -> Wallpaper {
    Wallpaper {
        id: id.into(),
        name: name.into(),
        path: String::new(),
        accent: accent.into(),
        builtin: true,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum SettingPatch {
    Supported(Value),
    Unsupported(String),
}

pub fn config_patch(key: &str, value: &str) -> SettingPatch {
    let (group, field, parsed) = match key {
        "ui.splash" | "ui.reduced_motion" | "ui.lite" | "ui.track_outside" | "ui.title_bar" => {
            let Ok(value) = value.parse::<bool>() else {
                return SettingPatch::Unsupported(format!("Invalid bool for {key}"));
            };
            ("ui", key.trim_start_matches("ui."), json!(value))
        }
        "launcher.start_on" if value == "home" || value == "last" => {
            ("launcher", "start_on", json!(value))
        }
        "ui.tabs_order" => {
            let tabs = value
                .split(',')
                .filter(|id| TAB_IDS.contains(id))
                .collect::<Vec<_>>();
            ("ui", "tabs_order", json!(tabs))
        }
        _ => {
            return SettingPatch::Unsupported(format!("The current backend does not support {key}"))
        }
    };
    let mut section = Map::new();
    section.insert(field.into(), parsed);
    let mut patch = Map::new();
    patch.insert(group.into(), Value::Object(section));
    SettingPatch::Supported(Value::Object(patch))
}

fn tab_id(label: &str) -> Option<&'static str> {
    match label.to_lowercase().as_str() {
        "home" => Some("home"),
        "discover" => Some("discover"),
        "instances" => Some("instances"),
        "skin" => Some("skin"),
        "accounts" => Some("accounts"),
        "horizon" => Some("horizon"),
        _ => None,
    }
}

/// Build tab settings against the live config so visibility updates preserve other tabs.
pub fn tab_patch(config: &Value, operation: &str, tab: &str, value: &str) -> SettingPatch {
    let Some(id) = tab_id(tab) else {
        return SettingPatch::Unsupported(format!("Unknown tab {tab}"));
    };
    let current = config["ui"]["tabs_order"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let mut order = if current.is_empty() {
        TAB_IDS
            .iter()
            .map(|id| Value::String((*id).into()))
            .collect::<Vec<_>>()
    } else {
        current
    };
    if operation == "move" {
        let Some(index) = order.iter().position(|v| v.as_str() == Some(id)) else {
            return SettingPatch::Unsupported("Tab is missing from order".into());
        };
        let target = match value {
            "up" if index > 0 => index - 1,
            "down" if index + 1 < order.len() => index + 1,
            _ => return SettingPatch::Unsupported("Tab is already at that boundary".into()),
        };
        order.swap(index, target);
        return SettingPatch::Supported(json!({"ui":{"tabs_order":order}}));
    }
    if operation == "visibility" {
        let mut hidden = config["ui"]["tabs_hidden"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        hidden.retain(|entry| entry.as_str() != Some("home"));
        let visible = value == "visible";
        if id == "home" || id == "settings" {
            // Home and Settings stay available even when asked to hide them.
        } else if visible {
            hidden.retain(|entry| entry.as_str() != Some(id));
        } else if !hidden.iter().any(|entry| entry.as_str() == Some(id)) {
            hidden.push(Value::String(id.into()));
        }
        return SettingPatch::Supported(json!({"ui":{"tabs_hidden":hidden}}));
    }
    SettingPatch::Unsupported(format!("Unknown tab operation {operation}"))
}

pub struct SettingsController {
    bridge: Bridge,
}
impl SettingsController {
    pub fn new(bridge: Bridge) -> Self {
        Self { bridge }
    }

    pub fn load<T: slint::ComponentHandle + 'static>(
        &self,
        weak: slint::Weak<T>,
        apply: impl FnOnce(T, Result<Value, ApiError>) + 'static,
    ) {
        self.bridge.spawn("get_config", vec![], move |result| {
            vx_ui_core::upgrade_in_event_loop(weak, move |ui| apply(ui, result));
        });
    }

    pub fn save<T: slint::ComponentHandle + 'static>(
        &self,
        key: &str,
        value: &str,
        weak: slint::Weak<T>,
        apply: impl FnOnce(T, Result<Value, ApiError>) + 'static,
    ) -> Result<(), String> {
        let patch = match config_patch(key, value) {
            SettingPatch::Supported(patch) => patch,
            SettingPatch::Unsupported(reason) => return Err(reason),
        };
        self.bridge.spawn("set_config", vec![patch], move |result| {
            vx_ui_core::upgrade_in_event_loop(weak, move |ui| apply(ui, result));
        });
        Ok(())
    }

    pub fn save_tab<T: slint::ComponentHandle + 'static>(
        &self,
        config: &Value,
        operation: &str,
        tab: &str,
        value: &str,
        weak: slint::Weak<T>,
        apply: impl FnOnce(T, Result<Value, ApiError>) + 'static,
    ) -> Result<(), String> {
        let patch = match tab_patch(config, operation, tab, value) {
            SettingPatch::Supported(patch) => patch,
            SettingPatch::Unsupported(reason) => return Err(reason),
        };
        self.bridge.spawn("set_config", vec![patch], move |result| {
            vx_ui_core::upgrade_in_event_loop(weak, move |ui| apply(ui, result));
        });
        Ok(())
    }
}

pub const SCREENSHOT_STATES: &[&str] = &[
    "default",
    "empty",
    "loading",
    "error",
    "37-appearance",
    "38-wallpapers",
    "39-presets",
    "40-interface",
    "41-home-startup",
    "42-motion-sound",
    "51-tab-order",
];
pub fn screenshot_states() -> &'static [&'static str] {
    SCREENSHOT_STATES
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn section_search_is_case_insensitive_trimmed_and_empty_lists_all() {
        assert_eq!(
            SettingsModel::filter_sections("  APP ", &["Appearance", "Interface", "About"]),
            vec!["Appearance"]
        );
        assert_eq!(
            SettingsModel::filter_sections("missing", &["Appearance"]),
            Vec::<String>::new()
        );
        assert_eq!(
            SettingsModel::filter_sections("", &["Appearance", "About"]).len(),
            2
        );
    }
    #[test]
    fn percent_format_is_clamped() {
        assert_eq!(SettingsModel::format_percent(-4), "0%");
        assert_eq!(SettingsModel::format_percent(45), "45%");
        assert_eq!(SettingsModel::format_percent(140), "100%");
    }
    #[test]
    fn tab_order_moves_and_obeys_boundaries() {
        let mut tabs = TAB_IDS.iter().map(|id| id.to_string()).collect::<Vec<_>>();
        assert!(SettingsModel::move_tab(&mut tabs, "instances", "up"));
        assert_eq!(tabs[1], "instances");
        assert!(!SettingsModel::move_tab(&mut tabs, "home", "up"));
        assert!(!SettingsModel::move_tab(&mut tabs, "horizon", "down"));
    }
    #[test]
    fn home_cannot_be_hidden_and_existing_keys_make_valid_patches() {
        assert!(SettingsModel::hidden_tabs(&["home".into()], "Home", false).is_empty());
        assert_eq!(
            config_patch("ui.splash", "false"),
            SettingPatch::Supported(json!({"ui":{"splash":false}}))
        );
        assert!(matches!(
            config_patch("appearance.accent", "#FFBC79"),
            SettingPatch::Unsupported(_)
        ));
    }
    #[test]
    fn fixture_lists_are_explicit_and_empty_does_not_fake_data() {
        let mut model = SettingsModel::default();
        model.set_fixture("empty");
        assert!(model.wallpapers.is_empty());
        model.set_fixture("38-wallpapers");
        assert_eq!(model.wallpapers.len(), 3);
        assert_eq!(model.selected_wallpaper.as_deref(), Some("aurora"));
        assert_eq!(screenshot_states().len(), 11);
    }
    #[test]
    fn malformed_wallpaper_data_surfaces_an_error() {
        let mut model = SettingsModel::default();
        model.apply_wallpapers(&json!({"unexpected": true}));
        assert!(model.error.is_some());
    }
}
