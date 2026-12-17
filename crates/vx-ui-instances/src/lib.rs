//! View model for the launcher instances page.
use serde_json::Value;
use vx_ui_bridge::{ApiError, Bridge};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Instance {
    pub id: String,
    pub name: String,
    pub loader: String,
    pub version: String,
    pub playtime: String,
    pub last_played: String,
    pub cover: Option<String>,
    pub running: bool,
    pub broken: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    All,
    Modded,
    Vanilla,
    Horizon,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sort {
    #[default]
    RecentlyPlayed,
    Name,
    MostPlayed,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Cards,
    Compact,
}

#[derive(Clone, Debug, Default)]
pub struct Model {
    pub instances: Vec<Instance>,
    pub broken: Vec<String>,
    pub loading: bool,
    pub error: Option<String>,
}

impl Model {
    pub fn from_response(data: &Value, now_seconds: i64) -> Self {
        let instances = data["instances"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|v| {
                let playtime = v["playtime_s"].as_i64().unwrap_or(0).max(0);
                let loader = text(v, "loader");
                Instance {
                    id: text(v, "id"),
                    name: text(v, "name"),
                    loader: if loader.is_empty() || loader == "vanilla" {
                        "Vanilla".into()
                    } else {
                        capitalize(&loader)
                    },
                    version: text(v, "mc_version"),
                    playtime: format_duration(playtime),
                    last_played: relative_time(v["last_played"].as_i64(), now_seconds),
                    cover: v["cover"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned),
                    running: v["state"].as_str() == Some("running"),
                    broken: false,
                }
            })
            .collect();
        Self {
            instances,
            broken: data["broken"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect(),
            loading: false,
            error: None,
        }
    }

    pub fn visible(&self, query: &str, filter: Filter, sort: Sort) -> Vec<Instance> {
        let needle = query.trim().to_lowercase();
        let mut rows: Vec<_> = self
            .instances
            .iter()
            .filter(|i| {
                let text_match = needle.is_empty() || i.name.to_lowercase().contains(&needle);
                let kind_match = match filter {
                    Filter::All => true,
                    Filter::Vanilla => i.loader == "Vanilla",
                    Filter::Horizon => i.loader == "Horizon",
                    Filter::Modded => i.loader != "Vanilla" && i.loader != "Horizon",
                };
                text_match && kind_match
            })
            .cloned()
            .collect();
        match sort {
            Sort::Name => rows.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
            Sort::MostPlayed => rows
                .sort_by(|a, b| duration_seconds(&b.playtime).cmp(&duration_seconds(&a.playtime))),
            Sort::RecentlyPlayed => {} // API provides this order.
        }
        rows
    }
}

pub fn load(bridge: &Bridge) -> Result<Model, ApiError> {
    bridge
        .call("list_instances", vec![])
        .map(|v| Model::from_response(&v, unix_now()))
}

pub fn launch(bridge: &Bridge, id: &str) -> Result<Value, ApiError> {
    bridge.call("launch_instance", vec![Value::String(id.to_owned())])
}

pub fn screenshot_states() -> &'static [&'static str] {
    &[
        "default",
        "empty",
        "loading",
        "error",
        "17-instances-cards",
        "18-instances-compact",
        "19-instances-sort",
    ]
}

/// Deterministic fixtures are exposed only to the screenshot harness.
pub fn screenshot_fixture(state: &str) -> Model {
    if state == "loading" {
        return Model {
            loading: true,
            ..Model::default()
        };
    }
    if state == "error" {
        return Model {
            error: Some("Could not load instances".into()),
            ..Model::default()
        };
    }
    if state == "empty" {
        return Model::default();
    }
    let rows = [
        ("Northstar", "horizon", "1.21.4", 84 * 3600 + 12 * 60, 720),
        (
            "Cherry Grove",
            "vanilla",
            "1.21.5",
            32 * 3600 + 8 * 60,
            86400,
        ),
        (
            "Better Adventures",
            "fabric",
            "1.21.1",
            18 * 3600 + 24 * 60,
            3 * 86400,
        ),
        (
            "Sky Factory",
            "forge",
            "1.20.1",
            9 * 3600 + 3 * 60,
            5 * 86400,
        ),
        (
            "Winterhold",
            "quilt",
            "1.20.1",
            6 * 3600 + 42 * 60,
            7 * 86400,
        ),
        (
            "Create Workshop",
            "neoforge",
            "1.21.1",
            2 * 3600 + 11 * 60,
            14 * 86400,
        ),
    ];
    Model {
        instances: rows
            .iter()
            .enumerate()
            .map(|(i, (name, loader, version, played, age))| Instance {
                id: format!("fixture-{i}"),
                name: (*name).into(),
                loader: capitalize(loader),
                version: (*version).into(),
                playtime: format_duration(*played),
                last_played: relative_time(Some(unix_now() - age), unix_now()),
                cover: None,
                running: false,
                broken: false,
            })
            .collect(),
        ..Model::default()
    }
}

pub fn format_duration(seconds: i64) -> String {
    format!(
        "{}h {:02}m",
        seconds.max(0) / 3600,
        (seconds.max(0) % 3600) / 60
    )
}
fn duration_seconds(value: &str) -> i64 {
    let mut p = value.split(|c| c == 'h' || c == 'm');
    p.next()
        .and_then(|v| v.trim().parse::<i64>().ok())
        .unwrap_or(0)
        * 3600
        + p.next()
            .and_then(|v| v.trim().parse::<i64>().ok())
            .unwrap_or(0)
            * 60
}
fn relative_time(timestamp: Option<i64>, now: i64) -> String {
    let Some(t) = timestamp.filter(|t| *t > 0) else {
        return "Never".into();
    };
    let mins = now.saturating_sub(t).max(0) / 60;
    match mins {
        0..=1 => "Just now".into(),
        2..=59 => format!("{mins} min ago"),
        60..=1439 => format!("{} hr ago", mins / 60),
        1440..=2879 => "Yesterday".into(),
        _ => format!("{} days ago", mins / 1440),
    }
}
fn text(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap_or("").to_owned()
}
fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}
fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn sorts_filters_and_searches() {
        let m = Model::from_response(
            &json!({"instances":[{"id":"a","name":"Beta","loader":"fabric","mc_version":"1.20","playtime_s":4000},{"id":"b","name":"alpha","loader":"vanilla","mc_version":"1.21","playtime_s":8000}]}),
            10000,
        );
        assert_eq!(m.visible("", Filter::All, Sort::Name)[0].name, "alpha");
        assert_eq!(m.visible("", Filter::Modded, Sort::RecentlyPlayed).len(), 1);
        assert_eq!(m.visible("BET", Filter::All, Sort::RecentlyPlayed).len(), 1);
        assert_eq!(
            m.visible("", Filter::All, Sort::MostPlayed)[0].name,
            "alpha"
        );
    }
    #[test]
    fn formats_playtime_and_relative_time() {
        assert_eq!(format_duration(5052), "1h 24m");
        assert_eq!(relative_time(Some(1000), 1720), "12 min ago");
        assert_eq!(relative_time(Some(1000), 87400), "Yesterday");
    }
    #[test]
    fn screenshot_states_have_six_deterministic_rows() {
        assert_eq!(screenshot_fixture("17-instances-cards").instances.len(), 6);
        assert_eq!(screenshot_fixture("empty").instances.len(), 0);
        assert!(screenshot_states().contains(&"19-instances-sort"));
    }
}
