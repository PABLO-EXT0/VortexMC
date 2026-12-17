//! Home page data and bridge loading. Screenshot fixtures are isolated from the
//! production bridge path and are only returned by `fixture`.

use serde_json::{json, Value};
use slint::ComponentHandle;
use std::cmp::Ordering;
use vx_ui_bridge::{ApiError, Bridge};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct HomeViewModel {
    pub account_name: String,
    pub account_type: String,
    pub selected_id: String,
    pub recent: Vec<InstanceViewModel>,
    pub loading: bool,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct InstanceViewModel {
    pub id: String,
    pub name: String,
    pub loader: String,
    pub version: String,
    pub last_played: f64,
    pub played_label: String,
    pub cover: Option<String>,
    pub icon: Option<String>,
}

const SCREENSHOT_STATES: &[&str] = &[
    "default",
    "empty",
    "loading",
    "error",
    "01-home-bookshelf",
    "02-home-cherry-dusk",
    "03-home-aurora",
    "07-home-maximized",
];

pub fn screenshot_states() -> &'static [&'static str] {
    SCREENSHOT_STATES
}

/// A named, deterministic fixture for screenshot hosts. Never used by `load`.
pub fn fixture(state: &str, now: f64) -> HomeViewModel {
    if state == "loading" {
        return HomeViewModel {
            loading: true,
            ..HomeViewModel::default()
        };
    }
    if state == "empty" {
        return HomeViewModel {
            account_name: "Pablo".into(),
            account_type: "Microsoft".into(),
            ..HomeViewModel::default()
        };
    }
    if state == "error" {
        return HomeViewModel {
            account_name: "Pablo".into(),
            account_type: "Microsoft".into(),
            error: Some("Could not load instances. Try again.".into()),
            ..HomeViewModel::default()
        };
    }
    let rows = [
        (
            "northstar",
            "Northstar",
            "Horizon",
            "1.21.4",
            720.0,
            "Northstar.png",
        ),
        (
            "cherry-grove",
            "Cherry Grove",
            "Fabric",
            "1.21.1",
            86_400.0,
            "Cherry-Grove.png",
        ),
        (
            "better-adventures",
            "Better Adventures",
            "Fabric",
            "1.20.1",
            259_200.0,
            "04.jpg",
        ),
        (
            "sky-factory",
            "Sky Factory",
            "Forge",
            "1.20.1",
            432_000.0,
            "Windmill.png",
        ),
        (
            "winterhold",
            "Winterhold",
            "Quilt",
            "1.21.1",
            604_800.0,
            "02.jpg",
        ),
    ];
    let recent = rows
        .iter()
        .map(
            |(id, name, loader, version, age, cover)| InstanceViewModel {
                id: (*id).into(),
                name: (*name).into(),
                loader: (*loader).into(),
                version: (*version).into(),
                last_played: now - age,
                played_label: relative_time(now - age, now),
                cover: Some((*cover).into()),
                icon: None,
            },
        )
        .collect();
    HomeViewModel {
        account_name: "Pablo".into(),
        account_type: "Microsoft".into(),
        selected_id: "northstar".into(),
        recent,
        ..HomeViewModel::default()
    }
}

/// Loads real account and instance records off the UI thread, then applies the
/// complete model on Slint's event loop. The caller owns component properties.
pub fn load<T, F>(bridge: Bridge, weak: slint::Weak<T>, now: f64, apply: F)
where
    T: ComponentHandle + 'static,
    F: FnOnce(T, Result<HomeViewModel, ApiError>) + Send + 'static,
{
    let account_bridge = bridge.clone();
    bridge.spawn("list_instances", vec![], move |instances| {
        account_bridge.spawn("list_accounts", vec![], move |accounts| {
            let result = combine(instances, accounts, now);
            vx_ui_core::upgrade_in_event_loop(weak, move |ui| apply(ui, result));
        });
    });
}

/// Launch the selected real instance through the registered backend method.
pub fn launch(
    bridge: &Bridge,
    instance_id: &str,
    done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn(
        "launch_instance",
        vec![json!(instance_id), json!(false), Value::Null],
        done,
    );
}

fn combine(
    instances: Result<Value, ApiError>,
    accounts: Result<Value, ApiError>,
    now: f64,
) -> Result<HomeViewModel, ApiError> {
    let instances = instances?;
    let accounts = accounts?;
    let active = accounts["active"].as_str().unwrap_or_default();
    let account = accounts["accounts"]
        .as_array()
        .and_then(|rows| rows.iter().find(|row| row["id"].as_str() == Some(active)));
    let mut vm = from_instances(
        instances["instances"]
            .as_array()
            .cloned()
            .unwrap_or_default(),
        "",
        now,
    );
    if let Some(account) = account {
        vm.account_name = account["name"].as_str().unwrap_or("Player").to_owned();
        vm.account_type = account_type(account["type"].as_str().unwrap_or_default()).to_owned();
    }
    Ok(vm)
}

pub fn from_instances(rows: Vec<Value>, selected_id: &str, now: f64) -> HomeViewModel {
    let mut rows: Vec<_> = rows
        .into_iter()
        .filter(|row| row["last_played"].as_f64().unwrap_or(0.0) > 0.0)
        .collect();
    rows.sort_by(|a, b| {
        b["last_played"]
            .as_f64()
            .unwrap_or(0.0)
            .partial_cmp(&a["last_played"].as_f64().unwrap_or(0.0))
            .unwrap_or(Ordering::Equal)
    });
    let mut recent: Vec<_> = rows
        .into_iter()
        .take(5)
        .map(|row| {
            let played = row["last_played"].as_f64().unwrap_or(0.0);
            InstanceViewModel {
                id: row["id"].as_str().unwrap_or_default().into(),
                name: row["name"].as_str().unwrap_or("Unnamed instance").into(),
                loader: display_loader(row["loader"].as_str().unwrap_or("")),
                version: row["mc_version"].as_str().unwrap_or("").into(),
                last_played: played,
                played_label: relative_time(played, now),
                cover: row["cover"].as_str().map(str::to_owned),
                icon: row["icon"].as_str().map(str::to_owned),
            }
        })
        .collect();
    let chosen = recent
        .iter()
        .find(|i| i.id == selected_id)
        .map(|i| i.id.clone())
        .or_else(|| recent.first().map(|i| i.id.clone()))
        .unwrap_or_default();
    if !chosen.is_empty() {
        if let Some(i) = recent.iter().position(|i| i.id == chosen) {
            let picked = recent.remove(i);
            recent.insert(0, picked);
        }
    }
    HomeViewModel {
        selected_id: chosen,
        recent,
        ..HomeViewModel::default()
    }
}

pub fn account_type(kind: &str) -> &'static str {
    match kind {
        "microsoft" => "Microsoft",
        "elyby" => "Ely.by",
        "offline" => "Offline",
        _ => "Account",
    }
}

pub fn relative_time(timestamp: f64, now: f64) -> String {
    if timestamp <= 0.0 || now <= timestamp {
        return "Just now".into();
    }
    let mins = ((now - timestamp) / 60.0).floor() as u64;
    if mins < 1 {
        return "Just now".into();
    }
    if mins < 60 {
        return format!("{mins} min ago");
    }
    let hours = mins / 60;
    if hours < 24 {
        return format!("{hours} {} ago", if hours == 1 { "hour" } else { "hours" });
    }
    let days = hours / 24;
    if days == 1 {
        "Yesterday".into()
    } else if days < 7 {
        format!("{days} days ago")
    } else {
        format!(
            "{} week{} ago",
            days / 7,
            if days / 7 == 1 { "" } else { "s" }
        )
    }
}

fn display_loader(loader: &str) -> String {
    if loader.is_empty() {
        return "Vanilla".into();
    }
    let mut chars = loader.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().collect::<String>() + chars.as_str())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorts_filters_unplayed_and_caps_recents_at_five() {
        let rows: Vec<_> = (0..8).map(|i| json!({"id":format!("i{i}"),"name":format!("Inst {i}"),"last_played":i,"loader":"fabric","mc_version":"1.21"})).collect();
        let vm = from_instances(rows, "i2", 100.0);
        assert_eq!(vm.recent.len(), 5);
        assert_eq!(vm.recent[0].id, "i2");
        assert_eq!(vm.recent[1].id, "i7");
        assert!(!vm.recent.iter().any(|i| i.id == "i0"));
    }

    #[test]
    fn relative_time_formats_minutes_days_and_weeks() {
        assert_eq!(relative_time(940.0, 1000.0), "1 min ago");
        assert_eq!(relative_time(1000.0 - 86_400.0, 1000.0), "Yesterday");
        assert_eq!(
            relative_time(1000.0 - 14.0 * 86_400.0, 1000.0),
            "2 weeks ago"
        );
    }

    #[test]
    fn account_badge_uses_real_account_kind() {
        assert_eq!(account_type("elyby"), "Ely.by");
        assert_eq!(account_type("offline"), "Offline");
    }
}
