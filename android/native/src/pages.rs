//! Wires Settings, LogViewer, Instance Detail, Trash, and Servers Slint pages on Android.
use crate::{
    library, AppWindow, ConsoleLine, HeaderTab, HomeState, InstanceMoreState, InstanceState,
    LogViewerState, MoreRow, Nav, SavedServer, ServersState, SettingsMoreState, SettingsState,
    Tokens, TrashRow, TrashState,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use slint::{Color, ComponentHandle, SharedString};
use std::cell::RefCell;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct SettingsPayload {
    pub accent: String,
    pub match_accent: bool,
    pub glass: i32,
    pub blur: i32,
    pub dimming: i32,
    pub wallpaper: String,
    pub wallpaper_rotate: String,
    pub theme: String,
    pub motion_style: String,
    pub reduced_motion: bool,
    pub reduce_transparency: bool,
    pub lite: bool,
    pub start_on: String,
    pub splash: bool,
    pub scenery: bool,
    pub player_model: bool,
    pub tab_labels: Vec<String>,
    pub tab_visible: Vec<bool>,
    pub android_fps: bool,
    pub android_fps_bypass: bool,
    pub android_double_swipe: bool,
    pub android_gamepad_hide: bool,
    pub prefetch: bool,
    pub auto_backups: bool,
    pub keep_auto: i32,
    pub trash_days: i32,
    pub trash_max_mb: i32,
    pub downloads_parallel: i32,
    pub downloads_resume: String,
    pub check_updates: bool,
}

impl Default for SettingsPayload {
    fn default() -> Self {
        Self {
            accent: "#FFCC4DFF".to_owned(),
            match_accent: false,
            glass: 72,
            blur: 56,
            dimming: 0,
            wallpaper: "windmill-dusk".to_owned(),
            wallpaper_rotate: "Daily".to_owned(),
            theme: "Custom".to_owned(),
            motion_style: "subtle".to_owned(),
            reduced_motion: false,
            reduce_transparency: false,
            lite: false,
            start_on: "Home".to_owned(),
            splash: true,
            scenery: true,
            player_model: true,
            tab_labels: vec![
                "Instances".into(),
                "Home".into(),
                "Servers".into(),
                "Discover".into(),
                "Player".into(),
                "Horizon".into(),
            ],
            tab_visible: vec![true, true, true, true, true, true],
            android_fps: true,
            android_fps_bypass: false,
            android_double_swipe: true,
            android_gamepad_hide: true,
            prefetch: false,
            auto_backups: true,
            keep_auto: 3,
            trash_days: 30,
            trash_max_mb: 2048,
            downloads_parallel: 2,
            downloads_resume: "ask".to_owned(),
            check_updates: true,
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct StorageStatsPayload {
    pub used: String,
    pub free: String,
    pub fill: f32,
    pub data_folder: String,
    pub instances: String,
    pub worlds: String,
    pub backups: String,
    pub java: String,
    pub trash: String,
    pub screenshots: String,
    pub instances_fill: f32,
    pub worlds_fill: f32,
    pub backups_fill: f32,
    pub java_fill: f32,
    pub trash_fill: f32,
    pub screenshots_fill: f32,
    pub java_names: Vec<String>,
    pub java_subs: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct LogsPayload {
    pub source: String,
    pub instance_id: String,
    pub game_state: String,
    pub lines: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct DetailItemRow {
    pub file: String,
    pub name: String,
    pub detail: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
}
fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct InstanceDetailPayload {
    pub id: String,
    pub name: String,
    pub loader: String,
    pub version: String,
    pub is_horizon: bool,
    pub playtime: String,
    pub sessions: String,
    pub last_played: String,
    pub worlds_count: i32,
    pub shots_count: i32,
    pub mods: Vec<DetailItemRow>,
    pub resourcepacks: Vec<DetailItemRow>,
    pub shaderpacks: Vec<DetailItemRow>,
    pub datapacks: Vec<DetailItemRow>,
    pub worlds: Vec<DetailItemRow>,
    pub screenshots: Vec<DetailItemRow>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct TrashItemPayload {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub size_text: String,
    pub left_text: String,
    pub can_restore: bool,
    pub kind: String,
    pub kind_text: String,
    pub island: String,
    pub days: i32,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct TrashPayload {
    pub items: Vec<TrashItemPayload>,
    pub summary: String,
    pub keep_days: i32,
    pub count_all: i32,
    pub count_instances: i32,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ServerPayload {
    pub id: String,
    pub name: String,
    pub address: String,
    pub status: String,
    pub ping: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ServersPayload {
    pub saved: Vec<ServerPayload>,
}

thread_local! {
    static RAW_LOGS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static CURRENT_DETAIL: RefCell<Option<InstanceDetailPayload>> = const { RefCell::new(None) };
    static TRASH_CACHE: RefCell<Vec<TrashItemPayload>> = const { RefCell::new(Vec::new()) };
    static TRASH_FILTER: RefCell<String> = RefCell::new("all".to_owned());
    static TRASH_QUERY: RefCell<String> = const { RefCell::new(String::new()) };
    static PENDING_TRASH_CONFIRM: RefCell<String> = const { RefCell::new(String::new()) };
    static SERVERS_CACHE: RefCell<Vec<ServerPayload>> = const { RefCell::new(Vec::new()) };
    static SETTINGS_CACHE: RefCell<SettingsPayload> = RefCell::new(SettingsPayload::default());
}

fn parse_hex_color(raw: &str) -> Option<(u8, u8, u8, u8)> {
    let hex = raw.trim().trim_start_matches('#');
    match hex.len() {
        6 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            Some((r, g, b, 255))
        }
        8 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
            Some((r, g, b, a))
        }
        _ => None,
    }
}

fn rgb_to_hsv(r: u8, g: u8, b: u8) -> [f32; 3] {
    let (rf, gf, bf) = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let delta = max - min;
    let h = if delta < 1e-5 {
        0.0
    } else if (max - rf).abs() < 1e-5 {
        60.0 * (((gf - bf) / delta) % 6.0)
    } else if (max - gf).abs() < 1e-5 {
        60.0 * (((bf - rf) / delta) + 2.0)
    } else {
        60.0 * (((rf - gf) / delta) + 4.0)
    };
    let hue = if h < 0.0 { h + 360.0 } else { h };
    let sat = if max < 1e-5 { 0.0 } else { delta / max };
    [hue, sat, max]
}

fn tab_id_for_label(label: &str) -> &'static str {
    match label {
        "Instances" => "instances",
        "Home" => "home",
        "Servers" => "servers",
        "Discover" => "discover",
        "Player" => "skin",
        "Horizon" => "horizon",
        _ => "home",
    }
}

fn rebuild_sidebar_tabs(app: &AppWindow, labels: &[String], visible: &[bool]) {
    let s = app.global::<SettingsState>();
    s.set_tab_labels(crate::model(
        labels.iter().map(|l| SharedString::from(l.as_str())).collect(),
    ));
    s.set_tab_visible(crate::model(visible.to_vec()));
    let tabs: Vec<HeaderTab> = labels
        .iter()
        .enumerate()
        .filter(|(i, l)| l.as_str() == "Home" || visible.get(*i).copied().unwrap_or(true))
        .map(|(_, l)| HeaderTab {
            id: tab_id_for_label(l.as_str()).into(),
            label: l.clone().into(),
        })
        .collect();
    app.global::<Nav>().set_header_tabs(crate::model(tabs));
}

fn apply_glass(app: &AppWindow, glass: i32, reduce_transparency: bool) {
    let clamped = glass.clamp(0, 100);
    app.global::<SettingsState>().set_glass(clamped);
    let strength = if reduce_transparency {
        1.15
    } else {
        0.55 + (clamped as f32 / 100.0) * 0.60
    };
    app.global::<Tokens>().set_glass_strength(strength);
}

fn apply_accent(app: &AppWindow, hex: &str) {
    if let Some((r, g, b, a)) = parse_hex_color(hex) {
        app.global::<Tokens>().set_accent(Color::from_argb_u8(a, r, g, b));
        let normalized = format!("#{:02X}{:02X}{:02X}{:02X}", r, g, b, a);
        app.global::<SettingsState>().set_accent_text(normalized.into());
    }
}

fn wallpaper_accent_hex(idx: usize) -> &'static str {
    match idx {
        1 => "#78E0C6FF",
        2 => "#8AC4FFFF",
        3 => "#FFC476FF",
        _ => "#FFBC79FF",
    }
}

fn persist_settings() {
    SETTINGS_CACHE.with_borrow(|cfg| {
        if let Ok(val) = serde_json::to_value(cfg) {
            library::send(json!({"op":"save_settings","settings":val}));
        }
    });
}

pub fn apply_settings(app: &AppWindow, payload: SettingsPayload) {
    SETTINGS_CACHE.with_borrow_mut(|slot| *slot = payload.clone());
    let s = app.global::<SettingsState>();
    s.set_match_accent(payload.match_accent);
    s.set_blur(payload.blur.clamp(0, 100));
    crate::set_wallpaper_blur(app, payload.blur);
    s.set_dimming(payload.dimming.clamp(0, 100));
    s.set_theme(payload.theme.into());
    s.set_wallpaper_rotate(payload.wallpaper_rotate.into());
    if let Some(idx) = crate::WALLPAPER_IDS.iter().position(|id| *id == payload.wallpaper) {
        crate::apply_wallpaper(app, idx);
        if payload.match_accent {
            apply_accent(app, wallpaper_accent_hex(idx));
        } else {
            apply_accent(app, &payload.accent);
        }
    } else {
        apply_accent(app, &payload.accent);
    }
    s.set_motion_style(payload.motion_style.into());
    s.set_reduced_motion(payload.reduced_motion);
    s.set_reduce_transparency(payload.reduce_transparency);
    apply_glass(app, payload.glass, payload.reduce_transparency);
    s.set_lite(payload.lite);
    s.set_start_on(payload.start_on.clone().into());
    s.set_splash(payload.splash);
    s.set_scenery(payload.scenery);
    s.set_player_model(payload.player_model);
    if !payload.tab_labels.is_empty() && payload.tab_labels.len() == payload.tab_visible.len() {
        rebuild_sidebar_tabs(app, &payload.tab_labels, &payload.tab_visible);
    }
    let more = app.global::<SettingsMoreState>();
    more.set_cfg_show_fps(payload.android_fps);
    more.set_cfg_fps_bypass(payload.android_fps_bypass);
    more.set_cfg_double_swipe(payload.android_double_swipe);
    more.set_cfg_gamepad_hide(payload.android_gamepad_hide);
    more.set_cfg_prefetch(payload.prefetch);
    more.set_cfg_auto_backups(payload.auto_backups);
    more.set_backups_keep_auto(payload.keep_auto.to_string().into());
    more.set_trash_days(format!("{} days", payload.trash_days).into());
    more.set_trash_limit(format!("{} MiB", payload.trash_max_mb).into());
    more.set_downloads_parallel(payload.downloads_parallel.to_string().into());
    more.set_downloads_resume(payload.downloads_resume.into());
    more.set_cfg_check_updates(payload.check_updates);
}

pub fn apply_storage_stats(app: &AppWindow, stats: StorageStatsPayload) {
    let m = app.global::<SettingsMoreState>();
    m.set_storage_used(stats.used.into());
    m.set_storage_free(stats.free.into());
    m.set_storage_fill(stats.fill.clamp(0.0, 1.0));
    m.set_data_folder_value(stats.data_folder.into());
    m.set_usage_instances(stats.instances.into());
    m.set_usage_worlds(stats.worlds.into());
    m.set_usage_backups(stats.backups.into());
    m.set_usage_java(stats.java.into());
    m.set_usage_trash(stats.trash.into());
    m.set_usage_screenshots(stats.screenshots.into());
    m.set_usage_instances_fill(stats.instances_fill);
    m.set_usage_worlds_fill(stats.worlds_fill);
    m.set_usage_backups_fill(stats.backups_fill);
    m.set_usage_java_fill(stats.java_fill);
    m.set_usage_trash_fill(stats.trash_fill);
    m.set_usage_screenshots_fill(stats.screenshots_fill);
    m.set_java_names(crate::model(
        stats.java_names.into_iter().map(SharedString::from).collect(),
    ));
    m.set_java_subs(crate::model(
        stats.java_subs.into_iter().map(SharedString::from).collect(),
    ));
}

pub fn setup(app: &AppWindow) {
    setup_settings(app);
    setup_logs(app);
    setup_instance_detail(app);
    setup_trash(app);
    setup_servers(app);
}

fn setup_settings(app: &AppWindow) {
    let settings = app.global::<SettingsState>();
    settings.set_state("ready".into());
    settings.set_wallpaper_state("ready".into());
    settings.set_wallpaper_selected("windmill-dusk".into());
    settings.set_wallpaper_ids(crate::model(vec![
        "windmill-dusk".into(),
        "aurora".into(),
        "lakeside".into(),
        "tropical-cove".into(),
    ]));
    settings.set_wallpaper_names(crate::model(vec![
        "Windmill Dusk".into(),
        "Aurora".into(),
        "Lakeside".into(),
        "Tropical Cove".into(),
    ]));
    settings.set_wallpaper_accents(crate::model(vec![
        Color::from_rgb_u8(255, 188, 121),
        Color::from_rgb_u8(120, 224, 198),
        Color::from_rgb_u8(138, 196, 255),
        Color::from_rgb_u8(255, 196, 118),
    ]));
    settings.set_wallpaper_builtin(crate::model(vec![true, true, true, true]));
    settings.set_theme_options(crate::model(vec![
        "Custom".into(),
        "Windmill Dusk".into(),
        "Aurora".into(),
        "Lakeside".into(),
        "Tropical Cove".into(),
    ]));
    settings.set_preset_names(crate::model(vec!["Windmill Dusk".into()]));

    let more = app.global::<SettingsMoreState>();
    more.set_app_platform("Android · ARM64".into());
    more.set_app_version("0.3.8-dev".into());
    more.set_tray_supported(false);
    more.set_protections_active(true);
    more.set_update_status("Up to date · 0.3.8-dev".into());
    more.set_update_ok(true);
    more.set_downloads_parallel("2".into());
    more.set_backups_keep_auto("3".into());
    more.set_trash_days("30 days".into());
    more.set_trash_limit("2048 MiB".into());

    settings.on_hex_to_hsv(|hex| {
        if let Some((r, g, b, _)) = parse_hex_color(hex.as_str()) {
            let [h, s, v] = rgb_to_hsv(r, g, b);
            crate::model(vec![h, s, v])
        } else {
            crate::model(vec![])
        }
    });

    let weak = app.as_weak();
    settings.on_setting_changed(move |key, value| {
        let Some(app) = weak.upgrade() else { return };
        let s = app.global::<SettingsState>();
        let v = value.as_str();
        SETTINGS_CACHE.with_borrow_mut(|cfg| match key.as_str() {
            "appearance.wallpaper_match_accent" => {
                let on = v == "true";
                cfg.match_accent = on;
                s.set_match_accent(on);
                if on {
                    let slot = crate::current_wallpaper_slot();
                    let hex = wallpaper_accent_hex(slot);
                    cfg.accent = hex.to_owned();
                    apply_accent(&app, hex);
                }
            }
            "appearance.accent" => {
                cfg.match_accent = false;
                s.set_match_accent(false);
                cfg.accent = v.to_owned();
                cfg.theme = "Custom".to_owned();
                s.set_theme("Custom".into());
                apply_accent(&app, v);
            }
            "appearance.glass" | "theme.glass" => {
                if let Ok(n) = v.parse::<i32>() {
                    cfg.glass = n.clamp(0, 100);
                    cfg.theme = "Custom".to_owned();
                    s.set_theme("Custom".into());
                    apply_glass(&app, cfg.glass, cfg.reduce_transparency);
                }
            }
            "appearance.blur" | "theme.blur" => {
                if let Ok(n) = v.parse::<i32>() {
                    cfg.blur = n.clamp(0, 100);
                    s.set_blur(cfg.blur);
                    crate::set_wallpaper_blur(&app, cfg.blur);
                }
            }
            "appearance.wallpaper_dimming" | "theme.dimming" => {
                if let Ok(n) = v.parse::<i32>() {
                    cfg.dimming = n.clamp(0, 100);
                    s.set_dimming(cfg.dimming);
                }
            }
            "appearance.wallpaper" | "theme.wallpaper" => {
                if let Some(idx) = crate::WALLPAPER_IDS.iter().position(|id| *id == v) {
                    cfg.wallpaper = v.to_owned();
                    crate::apply_wallpaper(&app, idx);
                    let hex = wallpaper_accent_hex(idx);
                    if let Some((r, g, b, a)) = parse_hex_color(hex) {
                        s.set_wallpaper_accent(Color::from_argb_u8(a, r, g, b));
                        s.set_has_wallpaper_accent(true);
                    }
                    if cfg.match_accent {
                        cfg.accent = hex.to_owned();
                        apply_accent(&app, hex);
                    }
                }
            }
            "appearance.wallpaper_rotate" => {
                cfg.wallpaper_rotate = v.to_owned();
                s.set_wallpaper_rotate(value.clone());
            }
            "appearance.theme" => {
                cfg.theme = v.to_owned();
                s.set_theme(value.clone());
                let (wp, hex) = match v {
                    "Windmill Dusk" => ("windmill-dusk", "#FFCC4DFF"),
                    "Aurora" => ("aurora", "#78E0C6FF"),
                    "Lakeside" => ("lakeside", "#8AC4FFFF"),
                    "Tropical Cove" => ("tropical-cove", "#FF9A60FF"),
                    _ => return,
                };
                cfg.wallpaper = wp.to_owned();
                cfg.accent = hex.to_owned();
                cfg.glass = 72;
                cfg.blur = 56;
                cfg.dimming = 0;
                s.set_blur(56);
                s.set_dimming(0);
                apply_glass(&app, 72, cfg.reduce_transparency);
                apply_accent(&app, hex);
                if let Some(idx) = crate::WALLPAPER_IDS.iter().position(|id| *id == wp) {
                    crate::set_wallpaper_blur(&app, 56);
                    crate::apply_wallpaper(&app, idx);
                }
            }
            "appearance.reduce_transparency" => {
                let on = v == "true";
                cfg.reduce_transparency = on;
                s.set_reduce_transparency(on);
                apply_glass(&app, cfg.glass, on);
            }
            "ui.motion_style" | "motion.style" => {
                cfg.motion_style = v.to_owned();
                s.set_motion_style(value.clone());
            }
            "ui.reduced_motion" | "motion.reduced" => {
                let on = v == "true";
                cfg.reduced_motion = on;
                s.set_reduced_motion(on);
            }
            "ui.lite" | "motion.lite" => {
                let on = v == "true";
                cfg.lite = on;
                s.set_lite(on);
            }
            "launcher.start_on" => {
                cfg.start_on = v.to_owned();
                s.set_start_on(value.clone());
            }
            "ui.splash" => {
                let on = v == "true";
                cfg.splash = on;
                s.set_splash(on);
            }
            "appearance.scenery" => {
                let on = v == "true";
                cfg.scenery = on;
                s.set_scenery(on);
            }
            "appearance.player_model" => {
                let on = v == "true";
                cfg.player_model = on;
                s.set_player_model(on);
            }
            "ui.tabs_hidden" => {
                if let Some((label, vis)) = v.rsplit_once(':') {
                    if let Some(idx) = cfg.tab_labels.iter().position(|l| l == label) {
                        if let Some(slot) = cfg.tab_visible.get_mut(idx) {
                            *slot = label == "Home" || vis == "visible";
                        }
                        rebuild_sidebar_tabs(&app, &cfg.tab_labels, &cfg.tab_visible);
                    }
                }
            }
            _ => {}
        });
        persist_settings();
    });

    let weak = app.as_weak();
    settings.on_action(move |act, arg| {
        let Some(app) = weak.upgrade() else { return };
        let s = app.global::<SettingsState>();
        match act.as_str() {
            "controls" => {
                let id = app.global::<HomeState>().get_selected_id();
                library::send(json!({"op":"controls","id": id.as_str()}));
            }
            "check_updates" => {
                library::send(json!({"op":"check_updates"}));
            }
            "navigate" => {
                if arg == "Skin" {
                    app.global::<Nav>().invoke_go("skin".into());
                }
            }
            "reset_appearance" => {
                SETTINGS_CACHE.with_borrow_mut(|cfg| {
                    cfg.accent = "#FFCC4DFF".to_owned();
                    cfg.match_accent = false;
                    cfg.glass = 72;
                    cfg.blur = 56;
                    cfg.dimming = 0;
                    cfg.theme = "Custom".to_owned();
                    cfg.wallpaper = "windmill-dusk".to_owned();
                    s.set_match_accent(false);
                    s.set_theme("Custom".into());
                    s.set_dimming(0);
                    s.set_blur(56);
                    apply_glass(&app, 72, cfg.reduce_transparency);
                    apply_accent(&app, "#FFCC4DFF");
                    crate::set_wallpaper_blur(&app, 56);
                    crate::apply_wallpaper(&app, 0);
                    s.set_notice("Reset appearance to defaults".into());
                });
                persist_settings();
            }
            "move_tab" => {
                if let Some((label, dir)) = arg.as_str().rsplit_once(':') {
                    SETTINGS_CACHE.with_borrow_mut(|cfg| {
                        if let Some(i) = cfg.tab_labels.iter().position(|l| l == label) {
                            let target = if dir == "up" && i > 0 {
                                i - 1
                            } else if dir == "down" && i + 1 < cfg.tab_labels.len() {
                                i + 1
                            } else {
                                i
                            };
                            if target != i {
                                cfg.tab_labels.swap(i, target);
                                cfg.tab_visible.swap(i, target);
                                rebuild_sidebar_tabs(&app, &cfg.tab_labels, &cfg.tab_visible);
                            }
                        }
                    });
                    persist_settings();
                }
            }
            "place_tab" => {
                if let Some((label, to_str)) = arg.as_str().rsplit_once(':') {
                    if let Ok(to) = to_str.parse::<usize>() {
                        SETTINGS_CACHE.with_borrow_mut(|cfg| {
                            if let Some(from) = cfg.tab_labels.iter().position(|l| l == label) {
                                let clamped = to.min(cfg.tab_labels.len().saturating_sub(1));
                                let lbl = cfg.tab_labels.remove(from);
                                let vis = cfg.tab_visible.remove(from);
                                cfg.tab_labels.insert(clamped, lbl);
                                cfg.tab_visible.insert(clamped, vis);
                                rebuild_sidebar_tabs(&app, &cfg.tab_labels, &cfg.tab_visible);
                            }
                        });
                        persist_settings();
                    }
                }
            }
            "reset_tabs" => {
                SETTINGS_CACHE.with_borrow_mut(|cfg| {
                    let def = SettingsPayload::default();
                    cfg.tab_labels = def.tab_labels;
                    cfg.tab_visible = def.tab_visible;
                    rebuild_sidebar_tabs(&app, &cfg.tab_labels, &cfg.tab_visible);
                });
                persist_settings();
            }
            _ => {}
        }
    });

    let weak = app.as_weak();
    more.on_setting_changed(move |key, value| {
        let Some(app) = weak.upgrade() else { return };
        let m = app.global::<SettingsMoreState>();
        let v = value.as_str();
        SETTINGS_CACHE.with_borrow_mut(|cfg| match key.as_str() {
            "android.fps" => {
                let on = v == "true";
                cfg.android_fps = on;
                m.set_cfg_show_fps(on);
                library::send(json!({"op":"android_settings","key":"fps","value":on}));
            }
            "android.fps_bypass" => {
                let on = v == "true";
                cfg.android_fps_bypass = on;
                m.set_cfg_fps_bypass(on);
                library::send(json!({"op":"android_settings","key":"fps_bypass","value":on}));
            }
            "android.double_swipe" => {
                let on = v == "true";
                cfg.android_double_swipe = on;
                m.set_cfg_double_swipe(on);
                library::send(json!({"op":"android_settings","key":"double_swipe","value":on}));
            }
            "android.gamepad_hide" => {
                let on = v == "true";
                cfg.android_gamepad_hide = on;
                m.set_cfg_gamepad_hide(on);
                library::send(json!({"op":"android_settings","key":"gamepad_hide","value":on}));
            }
            "launcher.prefetch" => {
                let on = v == "true";
                cfg.prefetch = on;
                m.set_cfg_prefetch(on);
            }
            "world_backups.auto_on_exit" => {
                let on = v == "true";
                cfg.auto_backups = on;
                m.set_cfg_auto_backups(on);
            }
            "downloads.resume" => {
                cfg.downloads_resume = v.to_owned();
                m.set_downloads_resume(value.clone());
            }
            "launcher.check_updates" => {
                let on = v == "true";
                cfg.check_updates = on;
                m.set_cfg_check_updates(on);
            }
            _ => {}
        });
        persist_settings();
    });

    more.on_section_opened(|sec| {
        if let Some(app) = crate::library::app_window() {
            app.global::<SettingsMoreState>().set_notice("".into());
        }
        if matches!(sec.as_str(), "Storage" | "Usage" | "Java" | "Security & privacy" | "Updates") {
            library::send(json!({"op":"storage_stats"}));
        }
    });

    let weak = app.as_weak();
    more.on_action_requested(move |act| {
        let Some(app) = weak.upgrade() else { return };
        let m = app.global::<SettingsMoreState>();
        match act.as_str() {
            "controls" => {
                let id = app.global::<HomeState>().get_selected_id();
                library::send(json!({"op":"controls","id": id.as_str()}));
            }
            "choose_data_folder" => library::send(json!({"op":"choose"})),
            "open_folder:data" => {
                m.set_notice_error(false);
                m.set_notice("Game files live inside your chosen folder / Android app storage.".into());
            }
            "open_trash" => app.global::<Nav>().invoke_go("trash".into()),
            "check_updates" | "updates_check" | "check_for_updates" => {
                m.set_update_checking(true);
                m.set_update_status("Checking for updates…".into());
                library::send(json!({"op":"check_updates"}));
            }
            "get_release_notes" => {
                m.set_release_version("VortexMC Android 0.3.8-dev".into());
                m.set_release_heads(crate::model(vec![true, false, false, true, false, false]));
                m.set_release_texts(crate::model(vec![
                    "Visual & Engine Highlights".into(),
                    "Horizon unlocked to native display refresh rates (up to 120 FPS) with touch controls and IME support.".into(),
                    "Discover touch scrolling, compact mobile layouts, visual Skin & Cape shelf, and live blur/accent themes.".into(),
                    "Android Ergonomics".into(),
                    "Bedrock Classic and New Touch joystick presets, opacity/scale customization, and per-instance FPS profiles.".into(),
                    "Automatic world backup archive exports and crash log viewer.".into(),
                ]));
                m.set_release_open(true);
            }
            "about_slint" => library::send(json!({"op":"open_url","url":"https://slint.dev"})),
            "get_security_status" => {
                m.set_notice_error(false);
                m.set_notice("SAF storage scoped · M_OWNER / Offline checks active · Game process isolated".into());
                library::send(json!({"op":"storage_stats"}));
            }
            "clear_caches" => {
                library::send(json!({"op":"clear_caches"}));
                m.set_notice_error(false);
                m.set_notice("Clearing temporary cache files…".into());
            }
            "clear_stored_tokens" => {
                library::send(json!({"op":"account_sign_out"}));
                m.set_notice_error(false);
                m.set_notice("Signed out online accounts.".into());
            }
            "export_diagnostics" => {
                library::send(json!({"op":"logs_export","share":true}));
                m.set_notice_error(false);
                m.set_notice("Opening diagnostics share sheet…".into());
            }
            s if s.starts_with("step:") => {
                let inc = s.ends_with(":increment");
                SETTINGS_CACHE.with_borrow_mut(|cfg| {
                    if s.contains("downloads.max_parallel") {
                        cfg.downloads_parallel = (cfg.downloads_parallel + if inc { 1 } else { -1 }).clamp(1, 6);
                        m.set_downloads_parallel(cfg.downloads_parallel.to_string().into());
                    } else if s.contains("world_backups.keep_auto") {
                        cfg.keep_auto = (cfg.keep_auto + if inc { 1 } else { -1 }).clamp(1, 10);
                        m.set_backups_keep_auto(cfg.keep_auto.to_string().into());
                    } else if s.contains("trash.keep_days") {
                        cfg.trash_days = (cfg.trash_days + if inc { 5 } else { -5 }).clamp(1, 90);
                        m.set_trash_days(format!("{} days", cfg.trash_days).into());
                    } else if s.contains("trash.max_mb") {
                        cfg.trash_max_mb = (cfg.trash_max_mb + if inc { 512 } else { -512 }).clamp(256, 8192);
                        m.set_trash_limit(format!("{} MiB", cfg.trash_max_mb).into());
                    }
                });
                persist_settings();
            }
            s if s.starts_with("install_java:") => {
                m.set_notice_error(false);
                m.set_notice("Java runtimes install automatically when you launch an instance.".into());
            }
            _ => {}
        }
    });
}

fn setup_logs(app: &AppWindow) {
    let logs = app.global::<LogViewerState>();

    let weak = app.as_weak();
    logs.on_open_game(move |id, name| {
        if let Some(app) = weak.upgrade() {
            let l = app.global::<LogViewerState>();
            l.set_source("game".into());
            l.set_instance_id(id.clone());
            l.set_instance_name(name);
            l.set_open(true);
            l.set_status("Loading game logs…".into());
            library::send(json!({"op":"logs_fetch","source":"game","id": id.as_str()}));
        }
    });

    let weak = app.as_weak();
    logs.on_open_launcher(move || {
        if let Some(app) = weak.upgrade() {
            open_launcher_logs(&app);
        }
    });

    let weak = app.as_weak();
    logs.on_set_source(move |src| {
        if let Some(app) = weak.upgrade() {
            let l = app.global::<LogViewerState>();
            l.set_source(src.clone());
            let id = l.get_instance_id();
            library::send(json!({"op":"logs_fetch","source": src.as_str(),"id": id.as_str()}));
        }
    });

    let weak = app.as_weak();
    logs.on_filter_changed(move |q| {
        if let Some(app) = weak.upgrade() {
            app.global::<LogViewerState>().set_filter(q);
            render_logs(&app);
        }
    });

    let weak = app.as_weak();
    logs.on_refresh(move || {
        if let Some(app) = weak.upgrade() {
            let l = app.global::<LogViewerState>();
            let src = l.get_source();
            let id = l.get_instance_id();
            library::send(json!({"op":"logs_fetch","source": src.as_str(),"id": id.as_str()}));
        }
    });

    let weak = app.as_weak();
    logs.on_export(move || {
        if let Some(app) = weak.upgrade() {
            let joined = RAW_LOGS.with_borrow(|lines| lines.join("\n"));
            library::send(json!({"op":"logs_export","text": joined,"share": true}));
            app.global::<LogViewerState>()
                .set_status("Copied logs and opened share sheet".into());
        }
    });

    let weak = app.as_weak();
    logs.on_close(move || {
        if let Some(app) = weak.upgrade() {
            app.global::<LogViewerState>().set_open(false);
        }
    });
}

pub fn open_launcher_logs(app: &AppWindow) {
    let l = app.global::<LogViewerState>();
    l.set_source("launcher".into());
    l.set_open(true);
    l.set_status("Loading Android logcat…".into());
    library::send(json!({"op":"logs_fetch","source":"launcher"}));
}

pub fn open_crash_log(app: &AppWindow, instance_id: &str, text: &str) {
    let lines: Vec<String> = text.lines().map(ToOwned::to_owned).collect();
    RAW_LOGS.with_borrow_mut(|slot| *slot = lines);
    let l = app.global::<LogViewerState>();
    l.set_source("game".into());
    l.set_instance_id(instance_id.into());
    l.set_game_state("crashed".into());
    l.set_status("Showing latest crash log".into());
    l.set_open(true);
    render_logs(app);
}

pub fn apply_logs(app: &AppWindow, payload: LogsPayload) {
    RAW_LOGS.with_borrow_mut(|slot| *slot = payload.lines);
    let l = app.global::<LogViewerState>();
    if !payload.source.is_empty() {
        l.set_source(payload.source.into());
    }
    l.set_status("".into());
    render_logs(app);
}

fn render_logs(app: &AppWindow) {
    let l = app.global::<LogViewerState>();
    let q = l.get_filter().to_lowercase();
    let (filtered, total) = RAW_LOGS.with_borrow(|lines| {
        let total = lines.len() as i32;
        let out = lines
            .iter()
            .filter(|line| q.is_empty() || line.to_lowercase().contains(&q))
            .map(|line| {
                let lower = line.to_lowercase();
                let level = if lower.contains("error") || lower.contains("exception") || lower.contains("fatal") {
                    "error"
                } else if lower.contains("warn") {
                    "warn"
                } else {
                    "info"
                };
                ConsoleLine {
                    level: level.into(),
                    text: line.clone().into(),
                }
            })
            .collect::<Vec<_>>();
        (out, total)
    });
    l.set_total_lines(total);
    l.set_lines(crate::model(filtered));
}

pub fn request_instance_detail(app: &AppWindow, id: &str) {
    app.global::<InstanceState>().set_page_status("loading".into());
    app.global::<InstanceMoreState>().set_status("loading".into());
    library::send(json!({"op":"instance_detail","id": id}));
}

fn setup_instance_detail(app: &AppWindow) {
    let inst = app.global::<InstanceState>();
    let more = app.global::<InstanceMoreState>();

    let weak = app.as_weak();
    inst.on_navigate_content(move |tab| {
        if let Some(app) = weak.upgrade() {
            app.global::<InstanceState>().set_content_tab(tab);
            render_instance_detail(&app);
        }
    });

    let weak = app.as_weak();
    inst.on_toggle_item(move |file, _| {
        if let Some(app) = weak.upgrade() {
            let id = app.global::<Nav>().get_instance_id();
            let tab = app.global::<InstanceState>().get_content_tab();
            library::send(json!({
                "op":"instance_toggle_item","id": id.as_str(),"tab": tab.as_str(),"file": file.as_str()
            }));
        }
    });

    let weak = app.as_weak();
    inst.on_remove_item(move |file| {
        if let Some(app) = weak.upgrade() {
            let id = app.global::<Nav>().get_instance_id();
            let tab = app.global::<InstanceState>().get_content_tab();
            library::send(json!({
                "op":"instance_remove_item","id": id.as_str(),"tab": tab.as_str(),"file": file.as_str()
            }));
        }
    });

    let weak = app.as_weak();
    inst.on_launch(move || {
        if let Some(app) = weak.upgrade() {
            let id = app.global::<Nav>().get_instance_id();
            library::play(&app, id.as_str());
        }
    });

    inst.on_stop(|| library::send(json!({"op":"stop"})));

    let weak = app.as_weak();
    inst.on_open_folder(move || {
        if let Some(app) = weak.upgrade() {
            let id = app.global::<Nav>().get_instance_id();
            library::send(json!({"op":"controls","id": id.as_str()}));
        }
    });

    let weak = app.as_weak();
    inst.on_export_content(move || {
        if let Some(app) = weak.upgrade() {
            let id = app.global::<Nav>().get_instance_id();
            library::send(json!({"op":"backup_world","id": id.as_str()}));
        }
    });

    let weak = app.as_weak();
    inst.on_check_updates(move || {
        if let Some(app) = weak.upgrade() {
            let id = app.global::<Nav>().get_instance_id();
            let name = app.global::<InstanceState>().get_instance_name();
            app.global::<LogViewerState>()
                .invoke_open_game(id, name);
        }
    });

    let weak = app.as_weak();
    inst.on_retry(move || {
        if let Some(app) = weak.upgrade() {
            let id = app.global::<Nav>().get_instance_id();
            request_instance_detail(&app, id.as_str());
        }
    });

    let weak = app.as_weak();
    more.on_section_changed(move |sec| {
        if let Some(app) = weak.upgrade() {
            app.global::<InstanceMoreState>().set_section(sec);
            render_instance_more(&app);
        }
    });

    let weak = app.as_weak();
    more.on_header_action(move |sec| {
        if let Some(app) = weak.upgrade() {
            let id = app.global::<Nav>().get_instance_id();
            if sec == "Worlds" || sec == "Backups" {
                library::send(json!({"op":"backup_world","id": id.as_str()}));
            } else if sec == "Servers" {
                app.global::<Nav>().invoke_go("servers".into());
            } else {
                request_instance_detail(&app, id.as_str());
            }
        }
    });

    let weak = app.as_weak();
    more.on_row_action(move |sec, file| {
        if let Some(app) = weak.upgrade() {
            let id = app.global::<Nav>().get_instance_id();
            if sec == "Worlds" {
                library::send(json!({"op":"backup_world","id": id.as_str(),"world": file.as_str()}));
            }
        }
    });

    let weak = app.as_weak();
    more.on_row_menu_action(move |sec, file, action| {
        if let Some(app) = weak.upgrade() {
            let id = app.global::<Nav>().get_instance_id();
            if action == "Delete" {
                let tab = if sec == "Worlds" { "saves" } else { "screenshots" };
                library::send(json!({"op":"instance_remove_item","id": id.as_str(),"tab": tab,"file": file.as_str()}));
            } else if action == "Back up" {
                library::send(json!({"op":"backup_world","id": id.as_str()}));
            }
        }
    });

    let weak = app.as_weak();
    more.on_delete_instance(move || {
        if let Some(app) = weak.upgrade() {
            let id = app.global::<Nav>().get_instance_id();
            library::send(json!({"op":"trash_instance","id": id.as_str()}));
            app.global::<Nav>().invoke_go("instances".into());
        }
    });
}

pub fn apply_instance_detail(app: &AppWindow, detail: InstanceDetailPayload) {
    CURRENT_DETAIL.with_borrow_mut(|slot| *slot = Some(detail));
    render_instance_detail(app);
    render_instance_more(app);
}

fn render_instance_detail(app: &AppWindow) {
    CURRENT_DETAIL.with_borrow(|slot| {
        let Some(d) = slot.as_ref() else { return };
        let inst = app.global::<InstanceState>();
        let running = library::is_running(&d.id);
        inst.set_page_status("ready".into());
        inst.set_instance_name(d.name.clone().into());
        inst.set_subtitle(format!("{} · {}", d.loader, d.version).into());
        inst.set_minecraft_version(d.version.clone().into());
        inst.set_loader(d.loader.clone().into());
        inst.set_is_horizon(d.is_horizon);
        inst.set_playtime(d.playtime.clone().into());
        inst.set_sessions(d.sessions.clone().into());
        inst.set_last_played(d.last_played.clone().into());
        inst.set_worlds(d.worlds_count.to_string().into());
        inst.set_screenshots(d.shots_count.to_string().into());
        inst.set_mod_total(format!("{} installed", d.mods.len()).into());
        inst.set_play_kind(if running { "running" } else { "idle" }.into());
        inst.set_play_label(if running { "Return" } else { "Play" }.into());

        let tab = inst.get_content_tab();
        let list = match tab.as_str() {
            "packs" | "resourcepacks" => &d.resourcepacks,
            "shaders" | "shaderpacks" => &d.shaderpacks,
            "datapacks" => &d.datapacks,
            _ => &d.mods,
        };
        let names: Vec<SharedString> = list.iter().map(|r| r.name.clone().into()).collect();
        let details: Vec<SharedString> = list.iter().map(|r| r.detail.clone().into()).collect();
        let files: Vec<SharedString> = list.iter().map(|r| r.file.clone().into()).collect();
        let ids: Vec<SharedString> = list.iter().map(|r| r.file.clone().into()).collect();
        let enabled: Vec<bool> = list.iter().map(|r| r.enabled).collect();
        let warnings: Vec<SharedString> = list.iter().map(|_| SharedString::default()).collect();
        let switchable: Vec<bool> = list.iter().map(|_| false).collect();
        inst.set_item_names(crate::model(names));
        inst.set_item_details(crate::model(details));
        inst.set_item_files(crate::model(files));
        inst.set_item_ids(crate::model(ids));
        inst.set_item_enabled(crate::model(enabled));
        inst.set_item_warnings(crate::model(warnings.clone()));
        inst.set_item_warning_tones(crate::model(warnings.clone()));
        inst.set_item_warning_peers(crate::model(warnings.clone()));
        inst.set_item_warning_reasons(crate::model(warnings));
        inst.set_item_switchable(crate::model(switchable));
        inst.set_overview_worlds(crate::model(
            d.worlds.iter().take(4).map(to_more_row).collect(),
        ));
        inst.set_overview_shots(crate::model(
            d.screenshots.iter().take(4).map(to_more_row).collect(),
        ));
    });
}

fn render_instance_more(app: &AppWindow) {
    CURRENT_DETAIL.with_borrow(|slot| {
        let Some(d) = slot.as_ref() else { return };
        let more = app.global::<InstanceMoreState>();
        more.set_status("ready".into());
        more.set_instance_name(d.name.clone().into());
        more.set_backup_hint("Saves export to Downloads/VortexMC-Backups".into());
        let rows = match more.get_section().as_str() {
            "Screenshots" => d.screenshots.iter().map(to_more_row).collect(),
            "Worlds" => d.worlds.iter().map(to_more_row).collect(),
            _ => Vec::new(),
        };
        more.set_rows(crate::model(rows));
    });
}

fn to_more_row(item: &DetailItemRow) -> MoreRow {
    MoreRow {
        id: item.file.clone().into(),
        title: item.name.clone().into(),
        detail: item.detail.clone().into(),
        thumb: Default::default(),
        auto: false,
        motd: crate::model(Vec::new()),
        badge: SharedString::default(),
    }
}

fn setup_trash(app: &AppWindow) {
    let trash = app.global::<TrashState>();
    let weak = app.as_weak();
    trash.on_restore(move |id| {
        library::send(json!({"op":"trash_restore","id": id.as_str()}));
        if let Some(app) = weak.upgrade() {
            app.global::<TrashState>().set_busy(true);
        }
    });

    let weak = app.as_weak();
    trash.on_purge(move |id| {
        PENDING_TRASH_CONFIRM.with_borrow_mut(|slot| *slot = id.to_string());
        if let Some(app) = weak.upgrade() {
            let t = app.global::<TrashState>();
            t.set_confirm_title("Delete permanently?".into());
            t.set_confirm_message("This item cannot be recovered after permanent deletion.".into());
            t.set_confirm_label("Delete".into());
            t.set_confirm_open(true);
        }
    });

    let weak = app.as_weak();
    trash.on_empty(move || {
        PENDING_TRASH_CONFIRM.with_borrow_mut(|slot| *slot = "__ALL__".to_owned());
        if let Some(app) = weak.upgrade() {
            let t = app.global::<TrashState>();
            t.set_confirm_title("Empty Trash?".into());
            t.set_confirm_message("Permanently remove all trashed items on this device.".into());
            t.set_confirm_label("Empty".into());
            t.set_confirm_open(true);
        }
    });

    let weak = app.as_weak();
    trash.on_confirm_accepted(move || {
        let target = PENDING_TRASH_CONFIRM.with_borrow_mut(std::mem::take);
        if let Some(app) = weak.upgrade() {
            app.global::<TrashState>().set_confirm_open(false);
        }
        if target == "__ALL__" {
            library::send(json!({"op":"trash_empty"}));
        } else if !target.is_empty() {
            library::send(json!({"op":"trash_purge","id": target}));
        }
    });

    let weak = app.as_weak();
    trash.on_confirm_cancelled(move || {
        PENDING_TRASH_CONFIRM.with_borrow_mut(String::clear);
        if let Some(app) = weak.upgrade() {
            app.global::<TrashState>().set_confirm_open(false);
        }
    });

    let weak = app.as_weak();
    trash.on_filter_selected(move |kind| {
        TRASH_FILTER.with_borrow_mut(|slot| *slot = kind.to_string());
        if let Some(app) = weak.upgrade() {
            render_trash(&app);
        }
    });

    let weak = app.as_weak();
    trash.on_query_changed(move |q| {
        TRASH_QUERY.with_borrow_mut(|slot| *slot = q.to_lowercase());
        if let Some(app) = weak.upgrade() {
            render_trash(&app);
        }
    });
}

pub fn apply_trash(app: &AppWindow, payload: TrashPayload) {
    let t = app.global::<TrashState>();
    t.set_loaded(true);
    t.set_busy(false);
    t.set_summary(payload.summary.into());
    t.set_keep_days(payload.keep_days.max(1));
    t.set_count_all(payload.count_all);
    t.set_count_instances(payload.count_instances);
    TRASH_CACHE.with_borrow_mut(|slot| *slot = payload.items);
    render_trash(app);
}

fn render_trash(app: &AppWindow) {
    let kind = TRASH_FILTER.with_borrow(Clone::clone);
    let q = TRASH_QUERY.with_borrow(Clone::clone);
    let rows = TRASH_CACHE.with_borrow(|items| {
        items
            .iter()
            .filter(|i| {
                (kind == "all" || kind.is_empty() || i.kind == kind)
                    && (q.is_empty() || i.title.to_lowercase().contains(&q))
            })
            .map(|i| TrashRow {
                id: i.id.clone().into(),
                title: i.title.clone().into(),
                subtitle: i.subtitle.clone().into(),
                size_text: i.size_text.clone().into(),
                left_text: i.left_text.clone().into(),
                can_restore: i.can_restore,
                kind: i.kind.clone().into(),
                kind_text: i.kind_text.clone().into(),
                island: i.island.clone().into(),
                days: i.days,
            })
            .collect::<Vec<_>>()
    });
    let first = rows.first().cloned().unwrap_or_else(|| TrashRow {
        id: "".into(),
        title: "".into(),
        subtitle: "".into(),
        size_text: "".into(),
        left_text: "".into(),
        can_restore: false,
        kind: "".into(),
        kind_text: "".into(),
        island: "".into(),
        days: 0,
    });
    let t = app.global::<TrashState>();
    t.set_items(crate::model(rows));
    t.set_selected(first);
}

fn setup_servers(app: &AppWindow) {
    let s = app.global::<ServersState>();
    s.set_page_status("ready".into());

    s.on_refresh(|| library::send(json!({"op":"servers_ping"})));
    s.on_saved_ping(|| library::send(json!({"op":"servers_ping"})));
    s.on_saved_add(|name, addr| {
        library::send(json!({"op":"servers_add","name": name.as_str(),"address": addr.as_str()}));
    });
    s.on_saved_remove(|id| {
        library::send(json!({"op":"servers_remove","id": id.as_str()}));
    });
    s.on_join_requested(|addr, inst_id| {
        library::send(json!({"op":"servers_join","address": addr.as_str(),"id": inst_id.as_str()}));
    });

    let weak = app.as_weak();
    s.on_roster_changed(move || {
        if let Some(app) = weak.upgrade() {
            render_servers(&app);
        }
    });
}

pub fn sync_join_instances(app: &AppWindow) {
    let joins = library::java_join_instances();
    app.global::<ServersState>()
        .set_join_instances(crate::model(joins));
}

pub fn apply_servers(app: &AppWindow, payload: ServersPayload) {
    SERVERS_CACHE.with_borrow_mut(|slot| *slot = payload.saved);
    sync_join_instances(app);
    render_servers(app);
}

fn render_servers(app: &AppWindow) {
    let s = app.global::<ServersState>();
    let q = s.get_roster_query().to_lowercase();
    let filter = s.get_roster_filter();
    let mut rows = Vec::new();
    SERVERS_CACHE.with_borrow(|items| {
        for (idx, item) in items.iter().enumerate() {
            let status_lower = item.status.to_lowercase();
            let online = status_lower == "online";
            let ok_filter = match filter.as_str() {
                "Online" => online,
                "Offline" => status_lower == "offline",
                "Checking" => status_lower.contains("check"),
                _ => true,
            };
            let ok_q = q.is_empty()
                || item.name.to_lowercase().contains(&q)
                || item.address.to_lowercase().contains(&q);
            if ok_filter && ok_q {
                rows.push(SavedServer {
                    id: item.id.clone().into(),
                    name: item.name.clone().into(),
                    address: item.address.clone().into(),
                    motd: item.ping.clone().into(),
                    version: "Java".into(),
                    status: status_lower.into(),
                    online: if online { "1".into() } else { "".into() },
                    max: "".into(),
                    latency_ms: item
                        .ping
                        .split_whitespace()
                        .next()
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(0),
                    bars: if online { 4 } else { 0 },
                    seed: idx as i32,
                });
            }
        }
    });
    s.set_page_status("ready".into());
    s.set_saved(crate::model(rows.clone()));
    s.set_saved_shown(crate::model(rows));
}
