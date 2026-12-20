//! Home page data and bridge loading. Screenshot fixtures are isolated from the
//! production bridge path and are only returned by `fixture`.
pub const ROUTE_ID: &str = "home";
pub const ROUTE_TITLE: &str = "Home";

use serde_json::{json, Value};
use slint::ComponentHandle;
use std::cmp::Ordering;
use std::collections::HashMap;
use vx_ui_bridge::{ApiError, Bridge};
use vx_ui_skin::cover::{Picture, HOME_COVER, HOME_ICON};
use vx_ui_slint::AppWindow;

pub mod cover_art;
mod rail;
pub use rail::{page_offset, rail_page, rail_reset, rail_select, set_slots, slots};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct HomeViewModel {
    pub account_name: String,
    pub account_type: String,
    pub account_id: String,
    pub selected_id: String,
    pub recent: Vec<InstanceViewModel>,
    pub instances: Vec<InstanceViewModel>,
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
            "cherry-grove",
            "Cherry Grove",
            "Fabric",
            "1.21.1",
            86_400.0,
            "builtin:cherry-grove",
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

/// Cover and icon pictures for the Home cards, keyed by instance id. Decoded on a worker thread.
#[derive(Clone, Default)]
pub struct HomeImages {
    pub covers: HashMap<String, Picture>,
    pub icons: HashMap<String, Picture>,
}

/// Decodes every card's cover and icon at its drawn size. Safe on a worker thread; the UI thread
/// only wraps the result (`Picture::into_image`).
pub fn decode_images(vm: &HomeViewModel) -> HomeImages {
    let mut images = HomeImages::default();
    for card in vm.recent.iter().chain(vm.instances.iter()) {
        // A card with no picture, or one that fails to decode, gets its generated scene, never an empty slot.
        let cover = card
            .cover
            .as_deref()
            .map(|cover| decode_cover(cover, HOME_COVER))
            .filter(|p| p.pixels.is_ok())
            .unwrap_or_else(|| cover_art::picture(&card.id, HOME_COVER));
        images.covers.insert(card.id.clone(), cover);
        let icon = card
            .icon_data
            .as_deref()
            .map(|d| decode_icon_data(d, HOME_ICON))
            .filter(|p| p.pixels.is_ok())
            .or_else(|| card.icon.as_deref().map(|p| Picture::decode(p, HOME_ICON)));
        if let Some(icon) = icon {
            images.icons.insert(card.id.clone(), icon);
        }
    }
    images
}

/// Loads real account and instance records off the UI thread, decodes their pictures on that same
/// worker, then applies the complete model on Slint's event loop. The caller owns component properties.
pub fn load<T, F>(bridge: Bridge, weak: slint::Weak<T>, now: f64, apply: F)
where
    T: ComponentHandle + 'static,
    F: FnOnce(T, Result<HomeViewModel, ApiError>, HomeImages) + Send + 'static,
{
    let account_bridge = bridge.clone();
    let config_bridge = bridge.clone();
    bridge.spawn("list_instances", vec![], move |instances| {
        account_bridge.spawn("list_accounts", vec![], move |accounts| {
            config_bridge.spawn("get_config", vec![], move |config| {
                let result = combine(instances, accounts, config, now);
                let images = result.as_ref().map(decode_images).unwrap_or_default();
                vx_ui_core::upgrade_in_event_loop(weak, move |ui| apply(ui, result, images));
            });
        });
    });
}

/// Fetch and CPU-render the active account's real skin texture for the Home hero.
/// It returns `None` for accounts without a skin or for an unavailable texture.
pub fn load_player<T, F>(
    bridge: Bridge,
    account_id: String,
    accent: String,
    dpr: f64,
    weak: slint::Weak<T>,
    apply: F,
) where
    T: ComponentHandle + 'static,
    F: FnOnce(T, Result<Option<slint::Image>, String>) + Send + 'static,
{
    bridge.spawn("get_account_skin", vec![json!(account_id)], move |skin| {
        // Only plain pixel bytes cross to the UI thread; slint::Image is built there.
        // A missing or unreadable skin falls back to the default figure, never an empty slot.
        let pixels = match skin {
            Ok(value) => render_player(&value, &accent, dpr),
            Err(_) => render_figure(default_texture(), false, &accent, dpr),
        };
        vx_ui_core::upgrade_in_event_loop(weak, move |ui| {
            apply(ui, Ok(Some(player_image(pixels))));
        });
    });
}

/// The default figure for the Home hero when no account skin is available (signed out, offline,
/// or no skin set). Must run on the UI thread.
pub fn default_player(accent: &str, dpr: f64) -> slint::Image {
    player_image(render_figure(default_texture(), false, accent, dpr))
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

/// RGBA bytes plus width and height of a rendered skin (Send, unlike slint::Image).
type PlayerPixels = (Vec<u8>, u32, u32);

/// Renders the account's skin; falls back to the default texture when the skin is absent or unreadable.
fn render_player(value: &Value, accent: &str, dpr: f64) -> PlayerPixels {
    let texture = value["data"]
        .as_str()
        .and_then(vx_ui_skin::decode_png_b64)
        .unwrap_or_else(default_texture);
    let slim = value["variant"].as_str() == Some("slim");
    render_figure(texture, slim, accent, dpr)
}

fn render_figure(texture: vx_ui_skin::Texture, slim: bool, accent: &str, dpr: f64) -> PlayerPixels {
    let mut figure = vx_ui_skin::Figure::new(
        240.0,
        320.0,
        dpr.clamp(1.0, 4.0),
        texture,
        slim,
        accent,
        None,
        vx_ui_skin::HERO_YAW,
        vx_ui_skin::HERO_ZOOM,
        0.0,
    );
    figure.set_shadow(true);
    figure.set_hero_pose();
    let (rgba, width, height) = figure.render(0.0);
    (rgba.to_vec(), width as u32, height as u32)
}

/// Must run on the UI thread (inside `upgrade_in_event_loop`).
fn player_image((rgba, width, height): PlayerPixels) -> slint::Image {
    let mut buffer = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(width, height);
    buffer.make_mut_bytes().copy_from_slice(&rgba);
    slint::Image::from_rgba8(buffer)
}

/// Builds a slint::Image decoded at the `size` it is drawn at, so call it only on the UI thread.
/// Missing media stays `None`.
pub fn image_from_path(path: &str, size: (u32, u32)) -> Option<slint::Image> {
    vx_ui_skin::cover::cover_image(path, size)
}

/// Cover art for a Home card, decoded at `size`, as a worker-safe `Picture`. Fixtures name a bundled
/// picture as `builtin:<name>`; anything else is a file path.
pub fn decode_cover(cover: &str, size: (u32, u32)) -> Picture {
    let Some(name) = cover.strip_prefix("builtin:") else {
        return Picture::decode(cover, size);
    };
    let bytes: &[u8] = match name {
        "aurora" => include_bytes!("../../vx-home/assets/wallpapers/aurora.webp"),
        "cherry-grove" => include_bytes!("../../vx-home/assets/wallpapers/cherry-grove.webp"),
        "lakeside" => include_bytes!("../../vx-home/assets/wallpapers/lakeside.webp"),
        "tropical-cove" => include_bytes!("../../vx-home/assets/wallpapers/tropical-cove.webp"),
        "windmill-dusk" => include_bytes!("../../vx-home/assets/wallpapers/windmill-dusk.webp"),
        _ => return Picture::decode("", size),
    };
    let pixels = vx_ui_skin::wallpaper::load_blurred_bytes(cover, bytes, size, 0)
        .map(|p| {
            slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
                &p.rgba, p.width, p.height,
            )
        })
        .ok_or(vx_ui_skin::cover::CoverError::Unreadable);
    Picture {
        source: cover.to_string(),
        pixels,
    }
}

/// Decode the backend's `data:image/png;base64,...` custom icon, fitted to `size`, as a `Picture`.
pub fn decode_icon_data(data_uri: &str, size: (u32, u32)) -> Picture {
    let pixels = data_uri
        .split_once(',')
        .and_then(|(_, encoded)| vx_ui_skin::decode_png_b64(encoded))
        .and_then(|t| vx_ui_skin::cover::fit_rgba(t.data, t.w as u32, t.h as u32, size))
        .ok_or(vx_ui_skin::cover::CoverError::Unreadable);
    Picture {
        source: String::new(),
        pixels,
    }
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

/// Let the player choose the picture for an instance card: the native picker opens, and the backend answers with the
/// updated instance view, or null when cancelled.
pub fn pick_cover(
    bridge: &Bridge,
    instance_id: &str,
    done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn("pick_instance_cover", vec![json!(instance_id)], done);
}

/// Go back to the instance's own card picture (its screenshot, or none).
pub fn clear_cover(
    bridge: &Bridge,
    instance_id: &str,
    done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn("clear_instance_cover", vec![json!(instance_id)], done);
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

/// Stop the currently running instance from the Home action button.
pub fn stop(
    bridge: &Bridge,
    instance_id: &str,
    done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn("stop_instance", vec![json!(instance_id)], done);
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
