//! Settings page view model and bridge controller.
mod controller;
mod header_tabs;
mod patch;

pub use header_tabs::{header_tab_model, header_tabs, tab_label};

pub use controller::attach;
pub use patch::{
    blur_radius_px, config_patch, effective_glass_strength, glass_strength, label_for, slug,
    tab_patch, SettingPatch,
};

/// Bus event carrying the backdrop blur radius (a number of logical pixels). vx-ui-shell subscribes to it and
/// re-decodes the wallpaper; the name must match there.
pub const BLUR_RADIUS_EVENT: &str = "appearance_blur_radius";
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const ROUTE_ID: &str = "settings";
pub const ROUTE_TITLE: &str = "Settings";
pub const NAVIGATION: &[&str] = &[
    "Appearance",
    "Interface",
    "Home & startup",
    "Motion",
    "Launcher",
    "Java",
    "Downloads",
    "Storage",
    "Security & privacy",
    "Updates",
    "About",
];
/// The sidebar's pages in their shipped order: the way they lie in the world, from the sky down.
pub const TAB_IDS: &[&str] = &[
    "instances",
    "home",
    "servers",
    "discover",
    "skin",
    "horizon",
];
/// The order every version before the sidebar shipped. Moving a tab there saved the whole list, so a list that still
/// reads like this was never changed on purpose.
const OLD_TAB_IDS: &[&str] = &["home", "discover", "instances", "skin", "horizon"];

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
    pub wallpapers: Vec<Wallpaper>,
    pub selected_wallpaper: Option<String>,
    pub presets: Vec<String>,
    pub error: Option<String>,
}

impl SettingsModel {
    pub fn filter_sections(query: &str, labels: &[&str]) -> Vec<String> {
        let query = query.trim().to_lowercase();
        labels
            .iter()
            .filter(|l| l.to_lowercase().contains(&query))
            .map(|l| (*l).to_owned())
            .collect()
    }

    pub fn apply_config(&mut self, value: Value) {
        self.config = value;
        self.error = None;
    }

    /// Apply list_wallpapers output (`{wallpapers, selected}`); a bad shape is an error, never invented rows.
    pub fn apply_wallpapers(&mut self, value: &Value) {
        let Some(rows) = value.get("wallpapers").and_then(Value::as_array) else {
            self.error = Some("Wallpaper list response was malformed".into());
            return;
        };
        self.wallpapers = rows
            .iter()
            .filter_map(|r| serde_json::from_value(r.clone()).ok())
            .collect();
        self.selected_wallpaper = value
            .get("selected")
            .and_then(Value::as_str)
            .map(str::to_owned);
        self.error = None;
    }

    /// Apply list_appearance_presets output (`{presets:[{name,file}]}`).
    pub fn apply_presets(&mut self, value: &Value) {
        self.presets = value["presets"]
            .as_array()
            .map(|rows| {
                rows.iter()
                    .filter_map(|r| r["name"].as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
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

    /// Tabs may be hidden except Home.
    pub fn hidden_tabs(hidden: &[String], tab: &str, is_visible: bool) -> Vec<String> {
        let id = tab.to_lowercase();
        let mut next: Vec<String> = hidden
            .iter()
            .filter(|h| h.as_str() != "home")
            .cloned()
            .collect();
        if id == "home" {
            return next;
        }
        if is_visible {
            next.retain(|entry| entry != &id);
        } else if !next.contains(&id) {
            next.push(id);
        }
        next
    }

    /// Tab ids in display order: the saved order first, then any tab the saved list lacks.
    pub fn tab_order(&self) -> Vec<String> {
        let mut order: Vec<String> = self.config["ui"]["tabs_order"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str())
                    .filter(|id| TAB_IDS.contains(id))
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        if order == OLD_TAB_IDS {
            order.clear();
        }
        for id in TAB_IDS {
            if !order.iter().any(|o| o == id) {
                order.push((*id).into());
            }
        }
        order
    }

    pub fn tab_hidden(&self, id: &str) -> bool {
        id != "home"
            && self.config["ui"]["tabs_hidden"]
                .as_array()
                .is_some_and(|a| a.iter().any(|v| v.as_str() == Some(id)))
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
    use serde_json::json;

    fn patch(key: &str, value: &str) -> Value {
        match config_patch(key, value) {
            SettingPatch::Supported(v) => v,
            other => panic!("{key}: {other:?}"),
        }
    }

    #[test]
    fn section_search_is_case_insensitive_trimmed_and_empty_lists_all() {
        assert_eq!(
            SettingsModel::filter_sections("  APP ", &["Appearance", "Interface", "About"]),
            vec!["Appearance"]
        );
        assert!(SettingsModel::filter_sections("missing", &["Appearance"]).is_empty());
        assert_eq!(
            SettingsModel::filter_sections("", &["Appearance", "About"]).len(),
            2
        );
    }

    #[test]
    fn tab_order_moves_and_obeys_boundaries() {
        let mut tabs = TAB_IDS.iter().map(|id| id.to_string()).collect::<Vec<_>>();
        assert!(SettingsModel::move_tab(&mut tabs, "servers", "up"));
        assert_eq!(tabs[1], "servers");
        assert!(!SettingsModel::move_tab(&mut tabs, "instances", "up"));
        assert!(!SettingsModel::move_tab(&mut tabs, "horizon", "down"));
    }

    #[test]
    fn appearance_keys_use_the_backend_schema() {
        assert_eq!(
            patch("appearance.glass", "140"),
            json!({"appearance":{"glass":100}})
        );
        assert_eq!(
            patch("appearance.corner_radius", "30"),
            json!({"appearance":{"corner_radius":24}})
        );
        assert_eq!(
            patch("appearance.blur", "High"),
            json!({"appearance":{"blur":"high"}})
        );
        assert_eq!(
            patch("appearance.accent", "#ffbc79"),
            json!({"appearance":{"accent":"#FFBC79"}})
        );
        assert_eq!(
            patch("appearance.theme", "Evening Glow"),
            json!({"appearance":{"theme":"evening-glow"}})
        );
        assert_eq!(
            patch("appearance.layout", "Classic"),
            json!({"appearance":{"layout":"wide"}})
        );
        assert_eq!(
            patch("appearance.wallpaper_rotate", "Weekly"),
            json!({"appearance":{"wallpaper_rotate":"weekly"}})
        );
        assert_eq!(
            patch("ui.title_bar", "System"),
            json!({"ui":{"title_bar":false}})
        );
        assert_eq!(
            patch("launcher.start_on", "Last page"),
            json!({"launcher":{"start_on":"last"}})
        );
        assert_eq!(config_patch("appearance.accent", "#FF"), SettingPatch::Skip);
        assert!(matches!(
            config_patch("appearance.accent", "nonsense"),
            SettingPatch::Unsupported(_)
        ));
        assert!(matches!(
            config_patch("appearance.font", "Space Grotesk"),
            SettingPatch::Unsupported(_)
        ));
        assert!(matches!(
            config_patch("nope", "x"),
            SettingPatch::Unsupported(_)
        ));
    }

    #[test]
    fn labels_round_trip_and_pick_the_first_match() {
        let cfg = json!({"appearance":{"density":"comfortable","wallpaper_rotate":"daily"},"ui":{"title_bar":false}});
        assert_eq!(label_for("appearance.density", &cfg), Some("Comfortable"));
        assert_eq!(
            label_for("appearance.wallpaper_rotate", &cfg),
            Some("Daily")
        );
        let weekly = json!({"appearance":{"wallpaper_rotate":"weekly"}});
        assert_eq!(
            label_for("appearance.wallpaper_rotate", &weekly),
            Some("Weekly")
        );
        assert_eq!(label_for("ui.title_bar", &cfg), Some("System"));
    }

    #[test]
    fn tab_patches_keep_home_visible_and_swap_order() {
        let cfg = json!({"ui":{"tabs_order":[],"tabs_hidden":["skin"]}});
        assert_eq!(
            tab_patch(&cfg, "visibility", "Home", "hidden"),
            SettingPatch::Supported(json!({"ui":{"tabs_hidden":["skin"]}}))
        );
        assert_eq!(
            tab_patch(&cfg, "visibility", "Player", "visible"),
            SettingPatch::Supported(json!({"ui":{"tabs_hidden":[]}}))
        );
        assert_eq!(
            tab_patch(&cfg, "move", "Discover", "up"),
            SettingPatch::Supported(
                json!({"ui":{"tabs_order":["instances","home","discover","servers","skin","horizon"]}})
            )
        );
        assert_eq!(
            tab_patch(&cfg, "move", "Instances", "up"),
            SettingPatch::Skip
        );
    }

    #[test]
    fn wallpaper_list_reads_selected_and_bad_data_is_an_error() {
        let mut model = SettingsModel::default();
        model.apply_wallpapers(&json!({"wallpapers":[{"id":"aurora","name":"Aurora","path":"/a.webp","accent":"#69D9CF","builtin":true}],"selected":"aurora"}));
        assert_eq!(model.selected_wallpaper.as_deref(), Some("aurora"));
        assert_eq!(model.wallpapers.len(), 1);
        model.apply_wallpapers(&json!({"unexpected": true}));
        assert!(model.error.is_some());
    }

    #[test]
    fn presets_and_tab_order_come_from_config() {
        let mut model = SettingsModel::default();
        model.apply_presets(&json!({"presets":[{"name":"Lakeside","file":"lakeside.json"}]}));
        assert_eq!(model.presets, vec!["Lakeside"]);
        model.apply_config(json!({"ui":{"tabs_order":["skin"],"tabs_hidden":["horizon"]}}));
        assert_eq!(model.tab_order()[0], "skin");
        assert_eq!(model.tab_order().len(), 6);
        model.apply_config(json!({"ui":{"tabs_order":["home","discover","instances","skin","accounts","horizon"],"tabs_hidden":["horizon"]}}));
        assert_eq!(model.tab_order(), TAB_IDS);
        assert!(model.tab_hidden("horizon") && !model.tab_hidden("home"));
    }
}
