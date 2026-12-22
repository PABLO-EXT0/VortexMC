//! The sidebar's pages, built from `ui.tabs_order` and `ui.tabs_hidden`.
use crate::SettingsModel;
use serde_json::Value;
use slint::{ModelRc, VecModel};
use vx_ui_slint::HeaderTab;

/// The model `Nav.header-tabs` takes.
pub fn header_tab_model(config: &Value) -> ModelRc<HeaderTab> {
    ModelRc::new(VecModel::from(
        header_tabs(config)
            .into_iter()
            .map(|(id, label)| HeaderTab {
                id: id.into(),
                label: label.into(),
            })
            .collect::<Vec<_>>(),
    ))
}

/// What a page is called on screen. The skin page also holds the accounts, so it is the Player page.
pub fn tab_label(id: &str) -> &'static str {
    match id {
        "instances" => "Instances",
        "home" => "Home",
        "servers" => "Servers",
        "discover" => "Discover",
        "skin" => "Player",
        "horizon" => "Horizon",
        _ => "",
    }
}

/// The visible pages as `(id, label)`, in the saved order, with hidden ones left out. Home is never hidden (see
/// `SettingsModel::tab_hidden`); Settings and Trash are buttons at the foot of the sidebar.
pub fn header_tabs(config: &Value) -> Vec<(String, String)> {
    let model = SettingsModel {
        config: config.clone(),
        ..Default::default()
    };
    model
        .tab_order()
        .into_iter()
        .filter(|id| !model.tab_hidden(id))
        .map(|id| {
            let label = tab_label(&id).to_owned();
            (id, label)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ids(rows: &[(String, String)]) -> Vec<&str> {
        rows.iter().map(|r| r.0.as_str()).collect()
    }

    #[test]
    fn defaults_keep_the_shipped_order() {
        let rows = header_tabs(&json!({"ui": {"tabs_order": [], "tabs_hidden": []}}));
        assert_eq!(ids(&rows), crate::TAB_IDS);
        assert_eq!(rows[2].1, "Servers");
        assert_eq!(rows[4].1, "Player");
    }

    #[test]
    fn saved_order_moves_pages_and_hidden_ones_are_left_out() {
        let rows = header_tabs(&json!({"ui": {
            "tabs_order": ["skin", "home", "instances", "discover", "accounts", "horizon"],
            "tabs_hidden": ["accounts", "home", "horizon"]
        }}));
        assert_eq!(
            ids(&rows),
            ["skin", "home", "instances", "discover", "servers"]
        );
        assert_eq!(rows[0].1, "Player");
    }

    #[test]
    fn a_missing_config_is_the_default_list() {
        assert_eq!(header_tabs(&Value::Null).len(), 6);
    }
}
