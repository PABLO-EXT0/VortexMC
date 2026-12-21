//! Home page data and bridge loading. Screenshot fixtures are isolated from the
//! production bridge path and are only returned by `fixture`.
pub const ROUTE_ID: &str = "home";
pub const ROUTE_TITLE: &str = "Home";

use serde_json::{json, Value};
use slint::ComponentHandle;
use std::cmp::Ordering;
use vx_ui_bridge::{ApiError, Bridge};
use vx_ui_skin::cover::Picture;
use vx_ui_slint::AppWindow;

pub mod cover_art;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct HomeViewModel {
    pub account_name: String,
    pub account_type: String,
    pub account_id: String,
    pub selected_id: String,
    pub recent: Vec<InstanceViewModel>,
    /// In the order the user gave them in the sidebar; ones they never placed come first, latest played on top.
    pub instances: Vec<InstanceViewModel>,
    /// Ids the sidebar leaves out.
    pub hidden: Vec<String>,
    pub launch_state: String,
    pub picker_open: bool,
    pub carousel_page: i32,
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
    /// Total time played, empty before the first launch.
    pub total: String,
    pub screenshots: u64,
    pub cover: Option<String>,
    pub icon: Option<String>,
    pub icon_data: Option<String>,
    /// The player picked this card's picture (the backend's `cover_custom`).
    pub cover_custom: bool,
    pub state: String,
    /// An install, download or update runs on this instance: its Launch button is off.
    pub downloading: bool,
    /// The name of the task holding the instance (the backend's `busy_task`), or None.
    pub busy_task: Option<String>,
}

const SCREENSHOT_STATES: &[&str] = &[
    "default",
    "empty",
    "loading",
    "error",
    "01-home-bookshelf",
    "02-home-lakeside",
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
            account_id: "fixture-account".into(),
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
            "builtin:lakeside",
        ),
        (
            "lakeside",
            "Lakeside",
            "Fabric",
            "1.21.1",
            86_400.0,
            "builtin:lakeside",
        ),
        (
            "better-adventures",
            "Better Adventures",
            "Fabric",
            "1.20.1",
            259_200.0,
            "builtin:tropical-cove",
        ),
        (
            "sky-factory",
            "Sky Factory",
            "Forge",
            "1.20.1",
            432_000.0,
            "builtin:windmill-dusk",
        ),
        (
            "winterhold",
            "Winterhold",
            "Quilt",
            "1.21.1",
            604_800.0,
            "builtin:aurora",
        ),
    ];
    let recent: Vec<InstanceViewModel> = rows
        .iter()
        .map(
            |(id, name, loader, version, age, cover)| InstanceViewModel {
                id: (*id).into(),
                name: (*name).into(),
                loader: (*loader).into(),
                version: (*version).into(),
                last_played: now - age,
                played_label: relative_time(now - age, now),
                total: "84h 12m".into(),
                screenshots: 24,
                cover: Some((*cover).into()),
                icon: None,
                icon_data: None,
                cover_custom: false,
                state: "stopped".into(),
                downloading: false,
                busy_task: None,
            },
        )
        .collect();
    let instances = recent.clone();
    HomeViewModel {
        account_name: "Pablo".into(),
        // Mockups 01 to 07 read "Online" under the greeting.
        account_type: "Online".into(),
        account_id: "fixture-account".into(),
        selected_id: "northstar".into(),
        recent,
        instances,
        ..HomeViewModel::default()
    }
}

/// Loads real account and instance records off the UI thread, then applies the complete model on Slint's event loop.
/// The caller owns component properties.
pub fn load<T, F>(bridge: Bridge, weak: slint::Weak<T>, now: f64, apply: F)
where
    T: ComponentHandle + 'static,
    F: FnOnce(T, Result<HomeViewModel, ApiError>) + Send + 'static,
{
    let account_bridge = bridge.clone();
    let config_bridge = bridge.clone();
    bridge.spawn("list_instances", vec![], move |instances| {
        account_bridge.spawn("list_accounts", vec![], move |accounts| {
            config_bridge.spawn("get_config", vec![], move |config| {
                let result = combine(instances, accounts, config, now);
                vx_ui_core::upgrade_in_event_loop(weak, move |ui| apply(ui, result));
            });
        });
    });
}

/// Fetches the account's skin and draws its figure: standing on the island, and walking for a trip through the world.
/// An account without a readable skin gets the default figure, never an empty spot.
pub fn load_player<T, F>(
    bridge: Bridge,
    account_id: String,
    dpr: f64,
    weak: slint::Weak<T>,
    apply: F,
) where
    T: ComponentHandle + 'static,
    F: FnOnce(T, Player) + Send + 'static,
{
    bridge.spawn("get_account_skin", vec![json!(account_id)], move |skin| {
        let skin = skin.unwrap_or(Value::Null);
        let texture = skin["data"]
            .as_str()
            .and_then(vx_ui_skin::decode_png_b64)
            .unwrap_or_else(default_texture);
        let player = Player::draw(&texture, skin["variant"].as_str() == Some("slim"), dpr);
        vx_ui_core::upgrade_in_event_loop(weak, move |ui| apply(ui, player));
    });
}

/// The default figure's texture (64x64): brown hair, face, teal shirt, blue trousers, grey shoes.
pub fn default_texture() -> vx_ui_skin::Texture {
    const W: usize = 64;
    let mut data = vec![0u8; W * W * 4];
    let mut fill = |x: usize, y: usize, w: usize, h: usize, c: [u8; 3]| {
        for yy in y..y + h {
            for xx in x..x + w {
                let o = (yy * W + xx) * 4;
                data[o..o + 4].copy_from_slice(&[c[0], c[1], c[2], 0xFF]);
            }
        }
    };
    let (skin, hair, shirt, pants, shoe) = (
        [0xC2, 0x8E, 0x6A],
        [0x4A, 0x2F, 0x1B],
        [0x00, 0xA8, 0xA8],
        [0x3B, 0x34, 0x8C],
        [0x5A, 0x5D, 0x66],
    );
    fill(0, 0, 32, 16, skin); // head
    fill(8, 0, 8, 8, hair); // top
    fill(0, 8, 32, 3, hair); // fringe and sides
    fill(24, 8, 8, 8, hair); // back of the head
    fill(9, 12, 2, 1, [0xFF, 0xFF, 0xFF]); // eyes
    fill(13, 12, 2, 1, [0xFF, 0xFF, 0xFF]);
    fill(10, 12, 1, 1, [0x3A, 0x4A, 0x9A]);
    fill(13, 12, 1, 1, [0x3A, 0x4A, 0x9A]);
    fill(11, 14, 2, 1, [0x8A, 0x55, 0x3F]); // mouth
    fill(16, 16, 24, 16, shirt); // body
    for x in [40, 32] {
        let y = if x == 40 { 16 } else { 48 };
        fill(x, y, 16, 16, skin); // arms
        fill(x, y, 16, 8, shirt); // sleeves
    }
    for (x, y) in [(0, 16), (16, 48)] {
        fill(x, y, 16, 16, pants); // legs
        fill(x, y + 12, 16, 4, shoe);
    }
    vx_ui_skin::Texture {
        data,
        w: W,
        h: W,
        k: 1,
    }
}

type Frame = slint::SharedPixelBuffer<slint::Rgba8Pixel>;

/// The player's figure as loops of small pictures. They are drawn once, so an idle Home costs next to nothing.
pub struct Player {
    pub idle: Vec<Frame>,
    pub walk: Vec<Frame>,
}

impl Player {
    /// Draws both loops at `dpr` physical pixels per design pixel. Call it on a worker.
    pub fn draw(texture: &vx_ui_skin::Texture, slim: bool, dpr: f64) -> Self {
        let dpr = dpr.clamp(0.5, 4.0);
        Self {
            idle: figure_loop(texture, slim, (112.0 * dpr, 178.0 * dpr), 12, 0.0),
            walk: figure_loop(texture, slim, (200.0 * dpr, 294.0 * dpr), 8, 1.0),
        }
    }
}

/// `count` pictures of one round of the idle sway (`stride` 0) or the walk (1).
fn figure_loop(
    texture: &vx_ui_skin::Texture,
    slim: bool,
    (w, h): (f64, f64),
    count: usize,
    stride: f64,
) -> Vec<Frame> {
    let copy = vx_ui_skin::Texture {
        data: texture.data.clone(),
        w: texture.w,
        h: texture.h,
        k: texture.k,
    };
    let mut figure =
        vx_ui_skin::Figure::new(w, h, 1.0, copy, slim, "#ffffff", None, 0.0, 0.82, 0.0);
    figure.set_view(0.5, 0.42);
    figure.set_head(-0.2, 0.0);
    figure.set_shadow(stride == 0.0);
    (0..count)
        .map(|i| {
            let t = i as f64 / count as f64;
            figure.set_stride(stride, t * std::f64::consts::TAU);
            let (rgba, width, height) = figure.render(t * vx_ui_skin::motion::BREATH_MS);
            Frame::clone_from_slice(rgba, width as u32, height as u32)
        })
        .collect()
}

/// Cover art for a Home card, decoded at `size`, as a worker-safe `Picture`. Fixtures name a bundled
/// picture as `builtin:<name>`; anything else is a file path.
pub fn decode_cover(cover: &str, size: (u32, u32)) -> Picture {
    let Some(name) = cover.strip_prefix("builtin:") else {
        return Picture::decode(cover, size);
    };
    cover_art::named(name, size)
}

/// Persist the Home card selection in the approved launcher config key.
pub fn persist_selection(
    bridge: &Bridge,
    instance_id: &str,
    done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn(
        "set_config",
        vec![json!({"ui": {"home": {"selected_instance": instance_id}}})],
        done,
    );
}

fn ids(list: &Value) -> Vec<String> {
    let rows = list.as_array().into_iter().flatten();
    rows.filter_map(|id| id.as_str().map(str::to_owned))
        .collect()
}

/// Puts the rows in the saved order. A row it does not name keeps its place before all named ones.
fn arrange(rows: &mut [InstanceViewModel], order: &[String]) {
    rows.sort_by_key(|row| {
        order
            .iter()
            .position(|id| *id == row.id)
            .map_or(0, |i| i + 1)
    });
}

/// Saves which instances the sidebar shows, and in which order.
pub fn persist_sidebar(bridge: &Bridge, order: &[String], hidden: &[String]) {
    let patch = json!({"ui": {"sidebar_order": order, "sidebar_hidden": hidden}});
    bridge.spawn("set_config", vec![patch], |_| {});
}

fn combine(
    instances: Result<Value, ApiError>,
    accounts: Result<Value, ApiError>,
    config: Result<Value, ApiError>,
    now: f64,
) -> Result<HomeViewModel, ApiError> {
    let instances = instances?;
    let accounts = accounts?;
    let config = config?;
    let active = accounts["active"].as_str().unwrap_or_default();
    let account = accounts["accounts"]
        .as_array()
        .and_then(|rows| rows.iter().find(|row| row["id"].as_str() == Some(active)));
    let mut vm = from_instances(
        instances["instances"]
            .as_array()
            .cloned()
            .unwrap_or_default(),
        config["ui"]["home"]["selected_instance"]
            .as_str()
            .unwrap_or_default(),
        now,
    );
    let configured = config["ui"]["home"]["selected_instance"]
        .as_str()
        .unwrap_or_default();
    if vm.recent.iter().any(|row| row.id == configured) {
        vm.selected_id = configured.to_owned();
        if let Some(position) = vm.recent.iter().position(|row| row.id == configured) {
            let selected = vm.recent.remove(position);
            vm.recent.insert(0, selected);
        }
    }
    vm.hidden = ids(&config["ui"]["sidebar_hidden"]);
    arrange(&mut vm.instances, &ids(&config["ui"]["sidebar_order"]));
    vm.account_id = active.to_owned();
    if let Some(account) = account {
        vm.account_name = account["name"].as_str().unwrap_or("Player").to_owned();
        vm.account_type = account_type(account["type"].as_str().unwrap_or_default()).to_owned();
    }
    Ok(vm)
}

/// How many played instances the Home rail keeps; the rail pages through them four at a time.
pub const RECENT_MAX: usize = 15;

pub fn from_instances(rows: Vec<Value>, selected_id: &str, now: f64) -> HomeViewModel {
    let instances: Vec<_> = rows
        .iter()
        .map(|row| instance_from_value(row, now))
        .collect();
    // The rail only holds played instances. A picked (or saved) instance that was never played still takes the big slot.
    let picked = instances.iter().find(|i| i.id == selected_id).cloned();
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
        .take(RECENT_MAX)
        .map(|row| instance_from_value(&row, now))
        .collect();
    if let Some(picked) = picked.filter(|p| !recent.iter().any(|i| i.id == p.id)) {
        recent.insert(0, picked);
        recent.truncate(RECENT_MAX);
    }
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
        instances,
        ..HomeViewModel::default()
    }
}

fn instance_from_value(row: &Value, now: f64) -> InstanceViewModel {
    let played = row["last_played"].as_f64().unwrap_or(0.0);
    InstanceViewModel {
        id: row["id"].as_str().unwrap_or_default().into(),
        name: row["name"].as_str().unwrap_or("Unnamed instance").into(),
        loader: display_loader(row["loader"].as_str().unwrap_or("")),
        version: row["mc_version"].as_str().unwrap_or("").into(),
        last_played: played,
        played_label: relative_time(played, now),
        total: total_time(row["playtime_s"].as_f64().unwrap_or(0.0)),
        screenshots: row["screenshot_count"].as_u64().unwrap_or(0),
        cover: row["cover"].as_str().map(str::to_owned),
        icon: row["icon"].as_str().map(str::to_owned),
        icon_data: row["icon_data"].as_str().map(str::to_owned),
        cover_custom: row["cover_custom"].as_bool().unwrap_or(false),
        state: row["state"].as_str().unwrap_or("stopped").to_owned(),
        downloading: row["downloading"].as_bool().unwrap_or(false),
        busy_task: row["busy_task"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_owned),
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

/// `84h 12m`, `12m`, or nothing for less than a minute.
fn total_time(seconds: f64) -> String {
    let minutes = (seconds / 60.0) as u64;
    match (minutes / 60, minutes % 60) {
        (0, 0) => String::new(),
        (0, m) => format!("{m}m"),
        (h, m) => format!("{h}h {m}m"),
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

pub fn now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

/// The screenshot tour sets a named Home state; it then gets the fixture and the bridge is not asked.
pub fn tour_fixture(ui: &AppWindow) -> Option<HomeViewModel> {
    let state = ui.get_screenshot_state();
    // The panel shots sit over the bookshelf Home, as in mockups 05 and 06. The picker shots
    // (04 and the CI dropdown-open) open the real picker over the same fixture.
    let name = match state.as_str() {
        "04-home-choose-instance" | "dropdown-open" | "05-downloads" | "06-notifications" => {
            "01-home-bookshelf"
        }
        other => other,
    };
    screenshot_states()
        .contains(&name)
        .then(|| fixture(name, now()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorts_filters_unplayed_and_caps_recents_at_fifteen() {
        let rows: Vec<_> = (0..20).map(|i| json!({"id":format!("i{i}"),"name":format!("Inst {i}"),"last_played":i,"loader":"fabric","mc_version":"1.21"})).collect();
        let vm = from_instances(rows.clone(), "i5", 100.0);
        assert_eq!(vm.recent.len(), RECENT_MAX);
        assert_eq!(vm.recent.len(), 15);
        assert_eq!(vm.instances.len(), 20);
        assert_eq!(vm.recent[0].id, "i5");
        assert_eq!(vm.recent[1].id, "i19");
        assert!(!vm.recent.iter().any(|i| i.id == "i0"));
        assert!(!vm.recent.iter().any(|i| i.id == "i4"));
        // A saved id that no longer exists falls back to the first recent card.
        let stale_selection = from_instances(rows.clone(), "gone", 100.0);
        assert_eq!(stale_selection.selected_id, "i19");
        // A played instance outside the recents takes the big slot.
        let outside = from_instances(rows, "i2", 100.0);
        assert_eq!(outside.selected_id, "i2");
        assert_eq!(outside.recent[0].id, "i2");
        assert_eq!(outside.recent.len(), RECENT_MAX);
    }

    #[test]
    fn relative_time_formats_minutes_days_and_weeks() {
        // Timestamps must be after the epoch: `0` and anything before `now` is "unknown" (see `relative_time`).
        let now = 2_000_000.0;
        assert_eq!(relative_time(now - 30.0, now), "Just now");
        assert_eq!(relative_time(now - 300.0, now), "5 min ago");
        assert_eq!(relative_time(now - 86_400.0, now), "Yesterday");
        assert_eq!(relative_time(now - 14.0 * 86_400.0, now), "2 weeks ago");
    }

    #[test]
    fn account_badge_uses_real_account_kind() {
        assert_eq!(account_type("elyby"), "Ely.by");
        assert_eq!(account_type("offline"), "Offline");
    }
}
