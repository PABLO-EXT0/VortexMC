//! The header's tab row, built from `ui.tabs_order` and `ui.tabs_hidden`.
use crate::SettingsModel;
use serde_json::Value;
use slint::{ModelRc, VecModel};
use vx_ui_slint::HeaderTab;

/// Left edge of each header slot on the 1920 reference canvas, in display order. The shipped labels were
/// placed at these measured positions, so the default order and no hidden tabs match the original header.
const SLOTS: &[f32] = &[277.0, 383.0, 517.0, 665.0, 754.0, 893.0, 1010.0];

/// The model the header's `Nav.header-tabs` takes.
pub fn header_tab_model(config: &Value) -> ModelRc<HeaderTab> {
    ModelRc::new(VecModel::from(
        header_tabs(config)
            .into_iter()
            .map(|(id, label, x)| HeaderTab {
                id: id.into(),
                label: label.into(),
                x,
            })
            .collect::<Vec<_>>(),
    ))
}

/// The header's own tab ids and labels. "My servers" is not in the Settings tab list, so it always keeps the
/// last place and cannot be reordered from Settings.
const HEADER_TABS: &[(&str, &str)] = &[
    ("home", "Home"),
    ("discover", "Discover"),
    ("instances", "Instances"),
    ("skin", "Skin"),
    ("accounts", "Accounts"),
    ("horizon", "Horizon"),
    ("servers", "My servers"),
];

/// The visible header tabs as `(id, label, x)`, in the saved order, with hidden tabs left out. Home is never
/// hidden (see `SettingsModel::tab_hidden`); Settings is not a tab, it is the gear in the header.
pub fn header_tabs(config: &Value) -> Vec<(String, String, f32)> {
    let model = SettingsModel {
        config: config.clone(),
        ..Default::default()
    };
    let mut order = model.tab_order();
    order.push("servers".into());
    order
        .iter()
        .filter(|id| !model.tab_hidden(id))
        .filter_map(|id| {
            let (_, label) = HEADER_TABS.iter().find(|(tab, _)| tab == id)?;
            Some(((*id).clone(), (*label).to_owned()))
        })
        .zip(SLOTS.iter().copied())
        .map(|((id, label), x)| (id, label, x))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ids(rows: &[(String, String, f32)]) -> Vec<&str> {
        rows.iter().map(|r| r.0.as_str()).collect()
    }

    #[test]
    fn defaults_keep_the_shipped_tabs_and_positions() {
        let rows = header_tabs(&json!({"ui": {"tabs_order": [], "tabs_hidden": []}}));
        assert_eq!(
            ids(&rows),
            [
                "home",
                "discover",
                "instances",
                "skin",
                "accounts",
                "horizon",
                "servers"
            ]
        );
        assert_eq!(rows[1].2, 383.0);
        assert_eq!(rows[6].2, 1010.0);
    }

    #[test]
    fn saved_order_moves_tabs_and_hidden_tabs_are_left_out() {
        let rows = header_tabs(&json!({"ui": {
            "tabs_order": ["skin", "home", "instances", "discover", "accounts", "horizon"],
            "tabs_hidden": ["accounts", "home"]
        }}));
        assert_eq!(
            ids(&rows),
            [
                "skin",
                "home",
                "instances",
                "discover",
                "horizon",
                "servers"
            ]
        );
        // Slots are assigned by visible position, so the first visible tab takes the first slot.
        assert_eq!(rows[0].2, 277.0);
        assert_eq!(rows[0].1, "Skin");
    }

    #[test]
    fn a_missing_config_is_the_default_row() {
        assert_eq!(header_tabs(&Value::Null).len(), 7);
    }
}
