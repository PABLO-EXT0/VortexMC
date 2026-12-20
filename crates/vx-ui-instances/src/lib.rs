//! View model for the launcher instances page.
pub const ROUTE_ID: &str = "instances";
pub const ROUTE_TITLE: &str = "Instances";
use serde_json::{json, Value};
use vx_ui_bridge::{ApiError, Bridge};
use vx_ui_skin::cover::{Picture, HERO_COVER, INSTANCE_CARD_COVER};

pub mod filter;
pub use filter::{filter_from_key, Filter};

/// The generated cover (a bundled wallpaper picked by id) for an instance with no picture, as a Slint image.
fn generated_cover(id: &str, size: (u32, u32)) -> Option<slint::Image> {
    vx_ui_home::cover_art::picture(id, size).into_image()
}

/// The cover at `size`: the custom picture when it reads, else the bundled wallpaper generated for the instance.
fn picture_for(instance: &Instance, size: (u32, u32)) -> CoverPicture {
    let custom = instance
        .cover
        .as_deref()
        .map(|path| Picture::decode(path, size))
        .filter(|p| p.pixels.is_ok());
    CoverPicture(custom.unwrap_or_else(|| vx_ui_home::cover_art::picture(&instance.id, size)))
}

/// A card cover decoded on the bridge worker at `INSTANCE_CARD_COVER`. Equal when the source path is equal.
#[derive(Clone)]
pub struct CoverPicture(pub Picture);

impl std::fmt::Debug for CoverPicture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("CoverPicture").field(&self.0.source).finish()
    }
}
impl PartialEq for CoverPicture {
    fn eq(&self, other: &Self) -> bool {
        self.0.source == other.0.source
    }
}
impl Eq for CoverPicture {}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Instance {
    pub id: String,
    pub name: String,
    pub loader: String,
    pub version: String,
    pub playtime: String,
    pub playtime_s: i64,
    pub last_played: String,
    /// Unix seconds of the last play, or 0 when never played. Drives the Recent chip and the hero.
    pub last_played_s: i64,
    pub cover: Option<String>,
    /// The cover, decoded off the UI thread by `Model::decode_covers`. None when there is no cover file.
    pub cover_picture: Option<CoverPicture>,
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
    /// The Slint image for the card cover. A cover decoded by `Model::decode_covers` is wrapped without
    /// any file read (its size is `INSTANCE_CARD_COVER`, so `size` only applies to the fallback decode).
    /// None means no cover: the card draws its palette gradient and a small item icon.
    pub fn cover_image(&self, size: (u32, u32)) -> Option<slint::Image> {
        if let Some(name) = self.fixture_cover {
            return fixture_cover(name);
        }
        if let Some(picture) = &self.cover_picture {
            return picture.0.clone().into_image();
        }
        self.cover
            .as_deref()
            .and_then(|path| vx_ui_skin::cover::cover_image(path, size))
            .or_else(|| generated_cover(&self.id, size))
    }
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

/// A broken folder the bridge reports. Its id is the folder name, which is what the repair and remove calls take,
/// so Repair and Remove are actionable.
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
    /// The clock the Recent filter counts from (unix seconds).
    pub now_seconds: i64,
    /// The hero's cover decoded at `HERO_COVER` by `decode_covers`, with the id of the instance it belongs to.
    pub hero_picture: Option<(String, CoverPicture)>,
}

impl Model {
    pub fn from_response(data: &Value, now_seconds: i64) -> Self {
        let instances = data["instances"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|v| {
                let playtime = v["playtime_s"].as_i64().unwrap_or(0).max(0);
                // The backend writes `last_played` as a float; `as_i64` would drop every value.
                let played_at = v["last_played"].as_f64().map(|t| t as i64);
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
                    last_played: relative_time(played_at, now_seconds),
                    last_played_s: played_at.filter(|t| *t > 0).unwrap_or(0),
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
                    cover_picture: None,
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
            now_seconds,
            hero_picture: None,
        }
    }

    /// Decodes every cover at the card's drawn size. Call on the worker thread, before the model reaches the UI.
    /// An instance with no custom cover, or one that cannot be read, gets its generated bundled wallpaper.
    pub fn decode_covers(&mut self) {
        for instance in &mut self.instances {
            instance.cover_picture = Some(picture_for(instance, INSTANCE_CARD_COVER));
        }
        self.hero_picture = self
            .hero()
            .map(|hero| (hero.id.clone(), picture_for(hero, HERO_COVER)));
    }

    /// The hero's cover at `HERO_COVER`, from `decode_covers`. Falls back to the card cover when it was not decoded.
    pub fn hero_cover_image(&self) -> Option<slint::Image> {
        let hero = self.hero()?;
        match &self.hero_picture {
            Some((id, picture)) if id == &hero.id && hero.fixture_cover.is_none() => {
                picture.0.clone().into_image()
            }
            _ => hero.cover_image(HERO_COVER),
        }
    }

    pub fn visible(&self, query: &str, filter: Filter, sort: Sort) -> Vec<Instance> {
        let needle = query.trim().to_lowercase();
        let mut rows: Vec<_> = self
            .instances
            .iter()
            .filter(|i| {
                let text_match = needle.is_empty() || i.name.to_lowercase().contains(&needle);
                text_match && filter.matches(i, self.now_seconds)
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

    /// The chips the filter row offers for the current instances: (key, label). See `filter::chips`.
    pub fn filter_chips(&self) -> Vec<(String, String)> {
        filter::chips(&self.instances, self.now_seconds)
    }

    /// The instance the hero card features: the most recently played (the first one when none was played).
    pub fn hero(&self) -> Option<&Instance> {
        self.instances
            .iter()
            .enumerate()
            .max_by_key(|(index, i)| (i.last_played_s, std::cmp::Reverse(*index)))
            .map(|(_, i)| i)
    }

    /// Broken folders as rows. The id is the folder name, passed back to repair_broken_instance / remove_broken_instance.
    pub fn broken_rows(&self) -> Vec<BrokenRow> {
        self.broken
            .iter()
            .map(|name| BrokenRow {
                id: name.clone(),
                name: name.clone(),
                actionable: true,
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
        let model = result.map(|v| {
            let mut model = Model::from_response(&v, unix_now());
            model.decode_covers();
            model
        });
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
                cover_picture: None,
                world_count: [4, 8, 12, 21, 6, 3][i],
                screenshot_count: [2, 14, 8, 19, 11, 5][i],
                running: false,
                installing: false,
                downloading: false,
                busy_task: None,
                broken: false,
                fixture_cover: FIXTURE_COVERS[i],
                last_played_s: unix_now() - age,
            })
            .collect(),
        now_seconds: unix_now(),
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

/// The toolbar's saved view, sort and filter: (compact, sort key, filter key). Filter keys are lowercase
/// (the chip keys), as stored in config.
pub fn saved_toolbar(config: &Value) -> (bool, String, String) {
    let compact = config["ui"]["instances_view"].as_str() == Some("list");
    let sort = config["ui"]["instances_sort"]
        .as_str()
        .unwrap_or("recent")
        .to_owned();
    let filter = config["ui"]["instances"]["filter_tab"]
        .as_str()
        .filter(|key| !key.is_empty())
        .unwrap_or("all");
    (compact, sort, filter.to_owned())
}

/// The config patch that saves one toolbar change ("view", "sort" or "filter"). Search text is not saved.
pub fn toolbar_patch(kind: &str, value: &str) -> Option<Value> {
    match kind {
        "view" => {
            let view = if value == "compact" { "list" } else { "grid" };
            Some(json!({"ui": {"instances_view": view}}))
        }
        "sort" => Some(json!({"ui": {"instances_sort": value}})),
        "filter" => Some(json!({"ui": {"instances": {"filter_tab": value.to_ascii_lowercase()}}})),
        _ => None,
    }
}

/// Saves one toolbar change to config; search text and unknown kinds are ignored.
pub fn save_toolbar(bridge: &Bridge, kind: &str, value: &str) {
    if let Some(patch) = toolbar_patch(kind, value) {
        bridge.spawn("set_config", vec![patch], |_| {});
    }
}

/// Reads the saved view, sort and filter once and hands them to `done` on the UI thread.
pub fn load_saved_toolbar<T: slint::ComponentHandle + 'static>(
    bridge: &Bridge,
    ui: slint::Weak<T>,
    done: impl FnOnce(T, (bool, String, String)) + Send + 'static,
) {
    bridge.spawn("get_config", vec![], move |result| {
        if let Ok(config) = result {
            let saved = saved_toolbar(&config);
            vx_ui_core::upgrade_in_event_loop(ui, move |c| done(c, saved));
        }
    });
}

pub fn sort_from_key(key: &str) -> Sort {
    match key {
        "name" => Sort::Name,
        "played" => Sort::MostPlayed,
        _ => Sort::RecentlyPlayed,
    }
}

#[cfg(test)]
mod toolbar_prefs_tests {
    use super::*;

    #[test]
    fn saved_view_sort_and_filter_map_to_the_toolbar() {
        let saved = json!({"ui": {"instances_view": "list", "instances_sort": "played",
            "instances": {"filter_tab": "horizon"}}});
        assert_eq!(
            saved_toolbar(&saved),
            (true, "played".to_owned(), "horizon".to_owned())
        );
        let defaults = json!({"ui": {"instances_view": "grid", "instances_sort": "recent",
            "instances": {"filter_tab": "all"}}});
        assert_eq!(
            saved_toolbar(&defaults),
            (false, "recent".to_owned(), "all".to_owned())
        );
        assert_eq!(saved_toolbar(&Value::Null).2, "all");
    }

    #[test]
    fn toolbar_changes_save_to_their_config_keys() {
        assert_eq!(
            toolbar_patch("view", "compact"),
            Some(json!({"ui": {"instances_view": "list"}}))
        );
        assert_eq!(
            toolbar_patch("view", "cards"),
            Some(json!({"ui": {"instances_view": "grid"}}))
        );
        assert_eq!(
            toolbar_patch("sort", "name"),
            Some(json!({"ui": {"instances_sort": "name"}}))
        );
        assert_eq!(
            toolbar_patch("filter", "Modded"),
            Some(json!({"ui": {"instances": {"filter_tab": "modded"}}}))
        );
        assert_eq!(toolbar_patch("search", "forge"), None);
    }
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
    fn broken_folders_become_actionable_rows() {
        let model = Model {
            broken: vec!["old-pack".into()],
            ..Model::default()
        };
        let rows = model.broken_rows();
        assert_eq!(rows[0].id, "old-pack");
        assert!(rows[0].actionable);
    }

    #[test]
    fn screenshot_views_for_compact_and_sort_states() {
        assert!(screenshot_view("18-instances-compact").compact);
        let sort = screenshot_view("19-instances-sort");
        assert!(sort.compact && sort.sort_open);
        assert_eq!(sort.sort_key, "recent");
        assert!(!screenshot_view("17-instances-cards").compact);
    }

    /// A 1x1 PNG, for the cover decode test.
    const PNG_1X1: &[u8] = &[
        0x89, 0x50, 0x4e, 0x47, 0xd, 0xa, 0x1a, 0xa, 0x0, 0x0, 0x0, 0xd, 0x49, 0x48, 0x44, 0x52,
        0x0, 0x0, 0x0, 0x1, 0x0, 0x0, 0x0, 0x1, 0x8, 0x6, 0x0, 0x0, 0x0, 0x1f, 0x15, 0xc4, 0x89,
        0x0, 0x0, 0x0, 0xd, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0xf8, 0xdf, 0xe0, 0xf0, 0x1f,
        0x0, 0x7, 0x0, 0x2, 0xbf, 0x2b, 0xd7, 0xc7, 0xe2, 0x0, 0x0, 0x0, 0x0, 0x49, 0x45, 0x4e,
        0x44, 0xae, 0x42, 0x60, 0x82,
    ];

    #[test]
    fn cover_choice_follows_the_bridge_cover_and_falls_back_to_no_cover() {
        let dir = std::env::temp_dir().join(format!("vx-inst-cover-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let shot = dir.join("shot.png");
        std::fs::write(&shot, PNG_1X1).unwrap();
        let mut model = Model::from_response(
            &json!({"instances":[
                {"id":"a","name":"Shot","cover": shot.to_string_lossy()},
                {"id":"b","name":"Bare","cover": null},
                {"id":"c","name":"Empty","cover": ""},
                {"id":"d","name":"Gone","cover": "/nonexistent/vx/none.png"}
            ]}),
            100,
        );
        model.decode_covers();
        let [shot_row, bare, empty, gone] = &model.instances[..] else {
            panic!("four rows expected");
        };
        // A readable screenshot is the cover, decoded before the UI thread asks for it.
        assert!(shot_row
            .cover_picture
            .as_ref()
            .is_some_and(|p| p.0.pixels.is_ok()));
        assert!(shot_row.cover_image(INSTANCE_CARD_COVER).is_some());
        // No cover, an empty path and an unreadable file all get a bundled wallpaper, never a broken image.
        assert!(bare
            .cover_picture
            .as_ref()
            .is_some_and(|p| p.0.pixels.is_ok()));
        assert!(empty.cover.is_none() && empty.cover_image(INSTANCE_CARD_COVER).is_some());
        assert!(gone.cover_image(INSTANCE_CARD_COVER).is_some());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn hero_is_the_most_recently_played_instance_or_the_first() {
        let m = Model::from_response(
            &json!({"instances":[
                {"id":"a","name":"Old","loader":"fabric","mc_version":"1.20","last_played":100.0},
                {"id":"b","name":"Newest","loader":"forge","mc_version":"1.20","last_played":900.0},
                {"id":"c","name":"Never","loader":"vanilla","mc_version":"1.21"}]}),
            1000,
        );
        assert_eq!(m.hero().map(|i| i.id.as_str()), Some("b"));
        assert_eq!(m.visible("", Filter::Recent, Sort::RecentlyPlayed).len(), 2);
        let unplayed = Model::from_response(
            &json!({"instances":[{"id":"x","name":"X","loader":"vanilla","mc_version":"1.21"}]}),
            1000,
        );
        assert_eq!(unplayed.hero().map(|i| i.id.as_str()), Some("x"));
        assert!(Model::default().hero().is_none());
    }
}
