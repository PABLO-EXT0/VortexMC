//! View model for the launcher instances page.
pub const ROUTE_ID: &str = "instances";
pub const ROUTE_TITLE: &str = "Instances";
use serde_json::Value;
use vx_ui_bridge::{ApiError, Bridge};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Instance {
    pub id: String,
    pub name: String,
    pub loader: String,
    pub version: String,
    pub playtime: String,
    pub playtime_s: i64,
    pub last_played: String,
    pub cover: Option<String>,
    pub world_count: usize,
    pub screenshot_count: usize,
    pub running: bool,
    pub installing: bool,
    /// An install, download or update runs on this instance: Play is off until it ends.
    pub downloading: bool,
    /// The name of the task holding the instance (the backend's `busy_task`), or None.
    pub busy_task: Option<String>,
    pub broken: bool,
    /// Screenshot fixture only: a bundled wallpaper id used as the cover art.
    pub fixture_cover: Option<&'static str>,
}

impl Instance {
    /// Decode the bridge's cover path for the Slint image property. The caller should keep
    /// the returned image on the UI model and use the wallpaper behind the card when absent.
    pub fn cover_image(&self, size: (u32, u32)) -> Option<slint::Image> {
        if let Some(name) = self.fixture_cover {
            return fixture_cover(name);
        }
        self.cover
            .as_deref()
            .and_then(|path| vx_ui_skin::cover::cover_image(path, size))
    }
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

/// A broken folder the bridge reports. The bridge sends only folder names today, so
/// `actionable` stays false and Repair/Remove stay disabled until structured ids exist.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BrokenRow {
    pub id: String,
    pub name: String,
    pub actionable: bool,
}

/// Page state the screenshot harness can set alongside the model.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ViewState {
    pub compact: bool,
    pub sort_open: bool,
    pub sort_key: &'static str,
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
                        loader_label(&loader)
                    },
                    version: text(v, "mc_version"),
                    playtime: format_duration(playtime),
                    playtime_s: playtime,
                    // The backend writes `last_played` as a float; `as_i64` would drop every value.
                    last_played: relative_time(
                        v["last_played"].as_f64().map(|t| t as i64),
                        now_seconds,
                    ),
                    cover: v["cover"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned),
                    world_count: v["world_count"].as_u64().unwrap_or(0) as usize,
                    screenshot_count: v["screenshot_count"].as_u64().unwrap_or(0) as usize,
                    // The backend's active states are "preparing" and "running" (launch/launcher.rs).
                    running: v["state"].as_str() == Some("running"),
                    installing: v["state"].as_str() == Some("preparing"),
                    downloading: v["downloading"].as_bool().unwrap_or(false),
                    busy_task: v["busy_task"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned),
                    broken: false,
                    fixture_cover: None,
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
            Sort::Name => rows.sort_by_key(|row| row.name.to_lowercase()),
            Sort::MostPlayed => rows.sort_by_key(|row| std::cmp::Reverse(row.playtime_s)),
            Sort::RecentlyPlayed => {} // API provides this order.
        }
        rows
    }

    /// Broken folders as rows. Ids equal names until the bridge returns structured ids.
    pub fn broken_rows(&self) -> Vec<BrokenRow> {
        self.broken
            .iter()
            .map(|name| BrokenRow {
                id: name.clone(),
                name: name.clone(),
                actionable: false,
            })
            .collect()
    }
}

pub fn load<T: slint::ComponentHandle + 'static>(
    bridge: &Bridge,
    ui: slint::Weak<T>,
    done: impl FnOnce(T, Result<Model, ApiError>) + Send + 'static,
) {
    bridge.spawn("list_instances", vec![], move |result| {
        let model = result.map(|v| Model::from_response(&v, unix_now()));
        vx_ui_core::upgrade_in_event_loop(ui, move |component| done(component, model));
    });
}

pub fn launch<T: slint::ComponentHandle + 'static>(
    bridge: &Bridge,
    id: &str,
    ui: slint::Weak<T>,
    done: impl FnOnce(T, Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn(
        "launch_instance",
        vec![Value::String(id.to_owned())],
        move |result| {
            vx_ui_core::upgrade_in_event_loop(ui, move |component| done(component, result));
        },
    );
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
        "running",
        "installing",
        "broken",
    ]
}

/// Bundled wallpapers that stand in for screenshot covers in the screenshot fixture.
const FIXTURE_IMAGES: &[(&str, &[u8])] = &[
    (
        "lakeside",
        include_bytes!("../../vx-home/assets/wallpapers/lakeside.webp"),
    ),
    (
        "cherry-grove",
        include_bytes!("../../vx-home/assets/wallpapers/cherry-grove.webp"),
    ),
    (
        "tropical-cove",
        include_bytes!("../../vx-home/assets/wallpapers/tropical-cove.webp"),
    ),
    (
        "windmill-dusk",
        include_bytes!("../../vx-home/assets/wallpapers/windmill-dusk.webp"),
    ),
    (
        "aurora",
        include_bytes!("../../vx-home/assets/wallpapers/aurora.webp"),
    ),
];

/// Cover per fixture row, in the order of the fixture rows below.
const FIXTURE_COVERS: [Option<&str>; 6] = [
    Some("lakeside"),
    Some("cherry-grove"),
    Some("tropical-cove"),
    Some("windmill-dusk"),
    Some("aurora"),
    Some("lakeside"),
];

thread_local! {
    static FIXTURE_IMAGE_CACHE: std::cell::RefCell<std::collections::HashMap<&'static str, slint::Image>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

fn fixture_cover(name: &str) -> Option<slint::Image> {
    FIXTURE_IMAGE_CACHE.with(|cache| {
        if let Some(image) = cache.borrow().get(name) {
            return Some(image.clone());
        }
        let (key, bytes) = FIXTURE_IMAGES.iter().find(|(key, _)| *key == name)?;
        let image = slint::Image::load_from_data(bytes, Some("webp")).ok()?;
        cache.borrow_mut().insert(key, image.clone());
        Some(image)
    })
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
    let mut model = Model {
        instances: rows
            .iter()
            .enumerate()
            .map(|(i, (name, loader, version, played, age))| Instance {
                id: format!("fixture-{i}"),
                name: (*name).into(),
                loader: loader_label(loader),
                version: (*version).into(),
                playtime: format_duration(*played),
                playtime_s: *played,
                last_played: relative_time(Some(unix_now() - age), unix_now()),
                cover: None,
                world_count: [4, 8, 12, 21, 6, 3][i],
                screenshot_count: [2, 14, 8, 19, 11, 5][i],
                running: false,
                installing: false,
                downloading: false,
                busy_task: None,
                broken: false,
                fixture_cover: FIXTURE_COVERS[i],
            })
            .collect(),
        ..Model::default()
    };
    match state {
        "running" => model.instances[0].running = true,
        "installing" => model.instances[2].installing = true,
        "broken" => model.instances[4].broken = true,
        _ => {}
    }
    model
}

/// View state for a screenshot state. Only the two instance-list mockups change it.
pub fn screenshot_view(state: &str) -> ViewState {
    match state {
        "18-instances-compact" => ViewState {
            compact: true,
            sort_open: false,
            sort_key: "recent",
        },
        "19-instances-sort" => ViewState {
            compact: true,
            sort_open: true,
            sort_key: "recent",
        },
        _ => ViewState {
            compact: false,
            sort_open: false,
            sort_key: "recent",
        },
    }
}

pub fn format_duration(seconds: i64) -> String {
    format!(
        "{}h {:02}m",
        seconds.max(0) / 3600,
        (seconds.max(0) % 3600) / 60
    )
}
fn relative_time(timestamp: Option<i64>, now: i64) -> String {
    let Some(t) = timestamp.filter(|t| *t > 0) else {
        return "Never".into();
    };
    vx_ui_core::age::relative_age(now.saturating_sub(t).max(0) as u64)
}
fn text(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap_or("").to_owned()
}
/// Display name for a loader id; the loader names keep their official casing.
fn loader_label(s: &str) -> String {
    match s {
        "neoforge" => "NeoForge".into(),
        _ => capitalize(s),
    }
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
        assert_eq!(relative_time(Some(1000), 1000 + 14 * 86400), "2 weeks ago");
    }
    #[test]
    fn screenshot_states_have_six_deterministic_rows() {
        assert_eq!(screenshot_fixture("17-instances-cards").instances.len(), 6);
        assert_eq!(screenshot_fixture("empty").instances.len(), 0);
        assert!(screenshot_states().contains(&"19-instances-sort"));
    }

    #[test]
    fn reads_media_counts_and_running_state_from_bridge_response() {
        let model = Model::from_response(
            &json!({"instances":[{"id":"a","name":"World","loader":"fabric","mc_version":"1.21","world_count":3,"screenshot_count":7,"state":"running"}]}),
            100,
        );
        let row = &model.instances[0];
        assert_eq!(row.world_count, 3);
        assert_eq!(row.screenshot_count, 7);
        assert!(row.running);
    }

    #[test]
    fn maps_backend_preparing_state_to_installing() {
        let model = Model::from_response(
            &json!({"instances":[
                {"id":"a","name":"A","state":"preparing"},
                {"id":"b","name":"B","state":"running"}
            ]}),
            100,
        );
        assert!(model.instances[0].installing && !model.instances[0].running);
        assert!(model.instances[1].running && !model.instances[1].installing);
    }

    #[test]
    fn maps_backend_downloading_flag() {
        let model = Model::from_response(
            &json!({"instances":[
                {"id":"a","name":"A","state":"stopped","downloading":true},
                {"id":"b","name":"B","state":"stopped"}
            ]}),
            100,
        );
        assert!(model.instances[0].downloading);
        assert!(!model.instances[1].downloading);
    }

    #[test]
    fn last_played_reads_float_timestamps() {
        // 1000 - 700.5 truncates to 1000 - 700 = 300 s, which is 5 minutes.
        let m = Model::from_response(
            &json!({"instances":[
                {"id":"a","name":"Float","last_played": 700.5},
                {"id":"b","name":"Never","last_played": 0}
            ]}),
            1000,
        );
        assert_eq!(m.instances[0].last_played, "5 min ago");
        assert_eq!(m.instances[1].last_played, "Never");
    }

    #[test]
    fn most_played_sorts_on_seconds_not_display_text() {
        let m = Model::from_response(
            &json!({"instances":[
                {"id":"a","name":"Short","playtime_s":3600},
                {"id":"b","name":"Long","playtime_s":90000}
            ]}),
            100,
        );
        assert_eq!(m.visible("", Filter::All, Sort::MostPlayed)[0].name, "Long");
    }

    #[test]
    fn broken_folders_become_non_actionable_rows() {
        let model = Model {
            broken: vec!["old-pack".into()],
            ..Model::default()
        };
        let rows = model.broken_rows();
        assert_eq!(rows[0].id, "old-pack");
        assert!(!rows[0].actionable);
    }

    #[test]
    fn screenshot_views_for_compact_and_sort_states() {
        assert!(screenshot_view("18-instances-compact").compact);
        let sort = screenshot_view("19-instances-sort");
        assert!(sort.compact && sort.sort_open);
        assert_eq!(sort.sort_key, "recent");
        assert!(!screenshot_view("17-instances-cards").compact);
    }
}
