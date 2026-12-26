//! Wires the SettingsState global to the bridge. `attach` runs on the UI thread; workers carry only
//! owned `Send` data, and images and models are built inside `upgrade_in_event_loop`.
use crate::{
    blur_radius_px, config_patch, effective_glass_strength, label_for, slug, tab_patch,
    SettingPatch, SettingsModel, BLUR_RADIUS_EVENT, NAVIGATION,
};
use serde_json::{json, Value};
use slint::{
    Color, ComponentHandle, Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;
use vx_core::config::DEFAULT_ACCENT;
use vx_ui_bridge::{ApiError, Bridge};
use vx_ui_slint::{AppWindow, Nav, SettingsState, Tokens};

thread_local! {
    static MODEL: RefCell<SettingsModel> = RefCell::new(SettingsModel::default());
}

/// Rotation-card picture size: 280x168 at 2x.
const THUMB_SIZE: (u32, u32) = (560, 336);

type Thumbs = HashMap<String, SharedPixelBuffer<Rgba8Pixel>>;
type CachedThumb = (Option<SystemTime>, SharedPixelBuffer<Rgba8Pixel>);
static THUMB_CACHE: OnceLock<Mutex<HashMap<String, CachedThumb>>> = OnceLock::new();

/// Thumbnail for one wallpaper file, decoded once per path and modification time. Call from a worker thread.
fn thumbnail(path: &str) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    let modified = std::fs::metadata(path).and_then(|m| m.modified()).ok();
    let cache = THUMB_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(entries) = cache.lock() {
        if let Some((seen, buffer)) = entries.get(path) {
            if *seen == modified {
                return Some(buffer.clone());
            }
        }
    }
    // Decode outside the lock so a slow file does not block other refreshes.
    let buffer = vx_ui_core::image_file::load_thumbnail(path, THUMB_SIZE.0, THUMB_SIZE.1)?;
    if let Ok(mut entries) = cache.lock() {
        entries.insert(path.to_owned(), (modified, buffer.clone()));
    }
    Some(buffer)
}

/// Thumbnails for every listed wallpaper; drops cache entries for wallpapers that are gone. Call from a worker thread.
fn thumbnails(wallpapers: &Result<Value, ApiError>) -> Thumbs {
    let Ok(value) = wallpapers else {
        return Thumbs::new();
    };
    let thumbs: Thumbs = value["wallpapers"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|w| w["path"].as_str())
        .filter_map(|path| thumbnail(path).map(|buffer| (path.to_owned(), buffer)))
        .collect();
    if let Ok(mut entries) = THUMB_CACHE
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
    {
        entries.retain(|path, _| thumbs.contains_key(path));
    }
    thumbs
}

/// A built-in theme: the appearance values it sets. Picking one applies all of them at once.
struct BuiltinTheme {
    name: &'static str,
    glass: i64,
    blur: i64,
    dimming: i64,
    accent: &'static str,
    match_accent: bool,
}

const BUILTIN_THEMES: &[BuiltinTheme] = &[
    BuiltinTheme {
        name: "VortexMC",
        glass: 72,
        blur: 56,
        dimming: 0,
        accent: DEFAULT_ACCENT,
        match_accent: true,
    },
    BuiltinTheme {
        name: "Midnight",
        glass: 92,
        blur: 100,
        dimming: 70,
        accent: "#7AA2F7",
        match_accent: false,
    },
    BuiltinTheme {
        name: "Evening Glow",
        glass: 72,
        blur: 56,
        dimming: 25,
        accent: "#FF8A65",
        match_accent: false,
    },
    BuiltinTheme {
        name: "Frost",
        glass: 40,
        blur: 25,
        dimming: 0,
        accent: "#8BD3F7",
        match_accent: false,
    },
];

impl BuiltinTheme {
    /// Config patch that applies the theme and names it.
    fn patch(&self) -> Value {
        json!({"appearance": {
            "theme": slug(self.name),
            "theme_name": self.name,
            "glass": self.glass,
            "blur": self.blur,
            "wallpaper_dimming": self.dimming,
            "accent": self.accent,
            "wallpaper_match_accent": self.match_accent,
        }})
    }
}

/// Settings that the user changes by hand. Such a change makes the look custom, so the theme is saved as "custom".
const BY_HAND: &[&str] = &[
    "appearance.accent",
    "appearance.wallpaper_match_accent",
    "appearance.glass",
    "appearance.blur",
    "appearance.wallpaper_dimming",
];

/// Adds `"theme": "custom"` to a patch that sets a look value by hand.
fn as_custom(patch: &mut Value) {
    patch["appearance"]["theme"] = json!("custom");
}

/// The name a hand-made look gets when it leaves a built-in theme, so it is not saved under that theme's name.
const HAND_MADE_NAME: &str = "My look";

/// Dropdown choices: "Custom" only while the look is hand-made, then the named themes.
fn theme_options(custom: bool, names: Vec<String>) -> ModelRc<SharedString> {
    strings(theme_choices(custom, names))
}

fn theme_choices(custom: bool, names: Vec<String>) -> Vec<String> {
    custom
        .then(|| "Custom".to_string())
        .into_iter()
        .chain(names)
        .collect()
}

/// Theme names for the dropdown: built-in themes first, then saved ones (duplicates skipped).
fn theme_names(saved: &[String]) -> Vec<String> {
    let mut names: Vec<String> = BUILTIN_THEMES.iter().map(|t| t.name.to_owned()).collect();
    for name in saved {
        if !names.contains(name) {
            names.push(name.clone());
        }
    }
    names
}

/// `[hue degrees, saturation, value]` for a `#RRGGBB` (or `RRGGBB`) text; empty when it is not a colour.
fn hex_to_hsv(text: &str) -> Vec<f32> {
    let Some(color) = hex(&format!("#{}", text.trim().trim_start_matches('#'))) else {
        return Vec::new();
    };
    let (r, g, b) = (
        f32::from(color.red()) / 255.0,
        f32::from(color.green()) / 255.0,
        f32::from(color.blue()) / 255.0,
    );
    let max = r.max(g).max(b);
    let delta = max - r.min(g).min(b);
    let hue = if delta == 0.0 {
        0.0
    } else if max == r {
        60.0 * ((g - b) / delta).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / delta + 2.0)
    } else {
        60.0 * ((r - g) / delta + 4.0)
    };
    let saturation = if max == 0.0 { 0.0 } else { delta / max };
    vec![hue, saturation, max]
}

fn strings(rows: impl IntoIterator<Item = String>) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(
        rows.into_iter().map(SharedString::from).collect::<Vec<_>>(),
    ))
}

fn hex(value: &str) -> Option<Color> {
    let v = value.strip_prefix('#')?;
    let n = u32::from_str_radix(v, 16).ok().filter(|_| v.len() == 6)?;
    Some(Color::from_rgb_u8((n >> 16) as u8, (n >> 8) as u8, n as u8))
}

/// Everything one refresh fetches; plain JSON so it can cross to the UI thread.
struct Fetched {
    config: Result<Value, ApiError>,
    wallpapers: Result<Value, ApiError>,
    presets: Option<Value>,
    account: Option<String>,
    thumbs: Thumbs,
}

fn refresh(ui: &AppWindow, bridge: &Bridge) {
    let (b, w) = (bridge.clone(), ui.as_weak());
    let spawned = std::thread::Builder::new()
        .name("vx-settings-load".into())
        .spawn(move || {
            let account = b.call("list_accounts", vec![]).ok().and_then(|v| {
                let active = v["active"].as_str()?.to_owned();
                v["accounts"]
                    .as_array()?
                    .iter()
                    .find(|a| a["id"].as_str() == Some(active.as_str()))?["name"]
                    .as_str()
                    .map(str::to_owned)
            });
            let wallpapers = b.call("list_wallpapers", vec![]);
            let thumbs = thumbnails(&wallpapers);
            let fetched = Fetched {
                config: b.call("get_config", vec![]),
                wallpapers,
                presets: b.call("list_appearance_presets", vec![]).ok(),
                account,
                thumbs,
            };
            let applied = b.clone();
            vx_ui_core::upgrade_in_event_loop(w, move |ui| apply(&ui, fetched, &applied));
        });
    if spawned.is_err() {
        ui.global::<SettingsState>().set_state("error".into());
    }
}

fn apply(ui: &AppWindow, f: Fetched, bridge: &Bridge) {
    let s = ui.global::<SettingsState>();
    s.set_account_name(f.account.unwrap_or_default().into());
    s.set_wallpaper_state(
        if f.wallpapers.is_ok() {
            "ready"
        } else {
            "error"
        }
        .into(),
    );
    MODEL.with(|m| {
        let mut m = m.borrow_mut();
        if let Some(p) = &f.presets {
            m.apply_presets(p);
        }
        if let Ok(w) = &f.wallpapers {
            m.apply_wallpapers(w);
        }
        match f.config {
            Ok(c) => {
                m.apply_config(c);
                s.set_state("ready".into());
                push(ui, &m, &f.thumbs, bridge);
            }
            Err(e) => {
                m.error = Some(e.to_string());
                s.set_state("error".into());
            }
        }
    });
}

/// Sets Tokens.accent for the current match setting: the wallpaper's accent when match is on and one has
/// decoded (vx-ui-shell applies it when it arrives), otherwise the saved accent. Call on the UI thread.
fn apply_accent(ui: &AppWindow, match_accent: bool) {
    let s = ui.global::<SettingsState>();
    let color = if match_accent {
        s.get_has_wallpaper_accent()
            .then(|| s.get_wallpaper_accent())
    } else {
        let saved = s.get_accent_text();
        hex(saved.get(..7).unwrap_or(""))
    };
    if let Some(color) = color {
        ui.global::<Tokens>().set_accent(color);
    }
}

/// Picks the active wallpaper id for the UI, falling back to `"windmill-dusk"` (or the first listed wallpaper)
/// when the saved id matches no entry (such as removed legacy ids).
fn selected_wallpaper_id(m: &SettingsModel) -> String {
    let candidate = m
        .selected_wallpaper
        .as_deref()
        .or_else(|| m.config["appearance"]["wallpaper"].as_str());
    if let Some(id) = candidate.filter(|id| m.wallpapers.iter().any(|w| w.id == *id)) {
        return id.to_string();
    }
    m.wallpapers
        .iter()
        .find(|w| w.id == "windmill-dusk")
        .or_else(|| m.wallpapers.first())
        .map(|w| w.id.clone())
        .unwrap_or_default()
}

fn push(ui: &AppWindow, m: &SettingsModel, thumbs: &Thumbs, bridge: &Bridge) {
    let s = ui.global::<SettingsState>();
    let (c, ap) = (&m.config, &m.config["appearance"]);
    let text = |v: &Value, d: &str| SharedString::from(v.as_str().unwrap_or(d));
    let int = |v: &Value, d: i32| v.as_i64().map_or(d, |n| n as i32);
    let flag = |v: &Value, d: bool| v.as_bool().unwrap_or(d);

    let current = ap["theme"].as_str().unwrap_or("custom");
    let names = theme_names(&m.presets);
    let named = names.iter().find(|p| slug(p) == current).cloned();
    s.set_theme(named.clone().unwrap_or_else(|| "Custom".into()).into());
    s.set_theme_options(theme_options(named.is_none(), names));
    s.set_theme_name(text(&ap["theme_name"], ""));
    s.set_accent_text(text(&ap["accent"], DEFAULT_ACCENT));
    let match_accent = flag(&ap["wallpaper_match_accent"], true);
    apply_accent(ui, match_accent);
    let glass = int(&ap["glass"], 72);
    s.set_glass(glass);
    let reduce = flag(&ap["reduce_transparency"], false);
    ui.global::<Tokens>()
        .set_glass_strength(effective_glass_strength(glass as i64, reduce));
    let blur = int(&ap["blur"], 56);
    s.set_blur(blur);
    // The shell re-decodes the blurred wallpaper only when the radius differs from the one it holds.
    bridge
        .bus()
        .emit(BLUR_RADIUS_EVENT, json!(blur_radius_px(blur.into())));
    s.set_reduce_transparency(flag(&ap["reduce_transparency"], false));
    s.set_wallpaper_rotate(
        label_for("appearance.wallpaper_rotate", c)
            .unwrap_or("Daily")
            .into(),
    );
    s.set_match_accent(match_accent);
    s.set_dimming(int(&ap["wallpaper_dimming"], 0));
    s.set_layout(
        label_for("appearance.layout", c)
            .unwrap_or("VortexMC")
            .into(),
    );
    s.set_navigation(
        label_for("appearance.navigation", c)
            .unwrap_or("Top tabs")
            .into(),
    );
    s.set_density(
        label_for("appearance.density", c)
            .unwrap_or("Comfortable")
            .into(),
    );
    s.set_font(label_for("appearance.font", c).unwrap_or("Inter").into());
    s.set_corner_radius(int(&ap["corner_radius"], 12));
    s.set_start_on(label_for("launcher.start_on", c).unwrap_or("Home").into());
    s.set_splash(flag(&c["ui"]["splash"], true));
    s.set_scenery(flag(&ap["scenery"], true));
    s.set_player_model(flag(&ap["player_model"], true));
    s.set_skin_source(
        label_for("appearance.skin_source", c)
            .unwrap_or("Active account")
            .into(),
    );
    s.set_track_outside(flag(&c["ui"]["track_outside"], false));
    let still = flag(&c["ui"]["reduced_motion"], false);
    s.set_reduced_motion(still);
    vx_ui_skin::motion_still(still);
    s.set_motion_style(text(&c["ui"]["motion_style"], "lively"));
    s.set_lite(flag(&c["ui"]["lite"], false));
    s.set_sound_enabled(flag(&ap["sound_enabled"], true));
    s.set_sound_volume(int(&ap["sound_volume"], 45));

    show_tabs(ui, m);

    let selected = selected_wallpaper_id(m);
    s.set_wallpaper_selected(selected.as_str().into());
    s.set_wallpaper_ids(strings(m.wallpapers.iter().map(|w| w.id.clone())));
    s.set_wallpaper_names(strings(m.wallpapers.iter().map(|w| w.name.clone())));
    // Thumbnails were decoded on the worker. A file the renderer cannot decode has no thumbnail and
    // loads as an empty image; the page then falls back to its bundled scene.
    let images: Vec<Image> = m
        .wallpapers
        .iter()
        .map(|w| {
            thumbs
                .get(&w.path)
                .cloned()
                .map(Image::from_rgba8)
                .unwrap_or_default()
        })
        .collect();
    s.set_theme_preview(
        m.wallpapers
            .iter()
            .zip(&images)
            .find(|(w, _)| w.id == selected)
            .map(|(_, i)| i.clone())
            .unwrap_or_default(),
    );
    s.set_wallpaper_images(ModelRc::new(VecModel::from(images)));
    s.set_wallpaper_accents(ModelRc::new(VecModel::from(
        m.wallpapers
            .iter()
            .map(|w| hex(&w.accent).unwrap_or(Color::from_rgb_u8(255, 188, 121)))
            .collect::<Vec<_>>(),
    )));
    s.set_wallpaper_builtin(ModelRc::new(VecModel::from(
        m.wallpapers.iter().map(|w| w.builtin).collect::<Vec<_>>(),
    )));
    s.set_preset_names(strings(m.presets.iter().cloned()));
}

/// Run one backend call off the UI thread; on failure show the message, and refresh when asked or on failure.
fn run(ui: &AppWindow, bridge: &Bridge, method: &'static str, args: Vec<Value>, reload: bool) {
    run_noted(ui, bridge, method, args, reload, |_| None);
}

/// `run`, and on success a notice worked out from the result (None for no notice). A success clears the error
/// and the old notice.
fn run_noted(
    ui: &AppWindow,
    bridge: &Bridge,
    method: &'static str,
    args: Vec<Value>,
    reload: bool,
    notice: fn(&Value) -> Option<String>,
) {
    let (b, w) = (bridge.clone(), ui.as_weak());
    bridge.spawn(method, args, move |result| {
        vx_ui_core::upgrade_in_event_loop(w, move |ui| {
            let s = ui.global::<SettingsState>();
            let failed = result.is_err();
            match &result {
                Ok(value) => {
                    s.set_save_error("".into());
                    s.set_notice(notice(value).unwrap_or_default().into());
                }
                Err(e) => s.set_save_error(e.to_string().into()),
            }
            if reload || failed {
                refresh(&ui, &b);
            }
        });
    });
}

/// The pages in their saved order: the rows that arrange them, and the sidebar itself.
fn show_tabs(ui: &AppWindow, m: &SettingsModel) {
    let s = ui.global::<SettingsState>();
    let order = m.tab_order();
    s.set_tab_labels(strings(
        order.iter().map(|id| crate::tab_label(id).to_owned()),
    ));
    s.set_tab_visible(ModelRc::new(VecModel::from(
        order.iter().map(|id| !m.tab_hidden(id)).collect::<Vec<_>>(),
    )));
    ui.global::<Nav>()
        .set_header_tabs(crate::header_tab_model(&m.config));
}

/// Shows a new page order at once, so a dropped row does not jump back while the setting is being saved.
fn arrange_now(ui: &AppWindow, patch: &SettingPatch) {
    let SettingPatch::Supported(patch) = patch else {
        return;
    };
    MODEL.with(|m| {
        let mut model = m.borrow_mut();
        model.config["ui"]["tabs_order"] = patch["ui"]["tabs_order"].clone();
        show_tabs(ui, &model);
    });
}

fn save(ui: &AppWindow, bridge: &Bridge, patch: SettingPatch, reload: bool) {
    let s = ui.global::<SettingsState>();
    match patch {
        SettingPatch::Supported(p) => {
            s.set_save_error("".into());
            run(ui, bridge, "set_config", vec![p], reload);
        }
        SettingPatch::Skip => {}
        SettingPatch::Unsupported(reason) => {
            s.set_save_error(reason.into());
            refresh(ui, bridge); // put the control back on the saved value
        }
    }
}

pub fn attach(ui: &AppWindow, bridge: &Bridge) {
    let s = ui.global::<SettingsState>();
    s.set_state("loading".into());
    refresh(ui, bridge);

    let (b, w) = (bridge.clone(), ui.as_weak());
    s.on_setting_changed(move |key, value| {
        let Some(ui) = w.upgrade() else { return };
        let (key, value) = (key.as_str(), value.as_str());
        if key == "appearance.theme" {
            if let Some(theme) = BUILTIN_THEMES.iter().find(|t| t.name == value) {
                return save(&ui, &b, SettingPatch::Supported(theme.patch()), true);
            }
        }
        let named_preset = key == "appearance.theme"
            && value != "Custom"
            && MODEL.with(|m| m.borrow().presets.iter().any(|p| p == value));
        if named_preset {
            return run(&ui, &b, "apply_appearance_preset", vec![json!(value)], true);
        }
        let patch = match (key, value.split_once(':')) {
            ("ui.tabs_hidden", Some((tab, state))) => {
                MODEL.with(|m| tab_patch(&m.borrow().config, "visibility", tab, state))
            }
            _ => config_patch(key, value),
        };
        let patch = match patch {
            SettingPatch::Supported(mut p) if BY_HAND.contains(&key) => {
                as_custom(&mut p);
                // The dropdown shows Custom at once; the saved value follows in the same patch.
                let s = ui.global::<SettingsState>();
                let from_builtin = BUILTIN_THEMES
                    .iter()
                    .any(|t| t.name == s.get_theme().as_str());
                if from_builtin {
                    p["appearance"]["theme_name"] = json!(HAND_MADE_NAME);
                    s.set_theme_name(HAND_MADE_NAME.into());
                }
                s.set_theme("Custom".into());
                MODEL.with(|m| {
                    let names = theme_names(&m.borrow().presets);
                    s.set_theme_options(theme_options(true, names));
                });
                SettingPatch::Supported(p)
            }
            other => other,
        };
        if key == "appearance.glass" {
            if let Ok(glass) = value.parse::<i64>() {
                let reduce = ui.global::<SettingsState>().get_reduce_transparency();
                ui.global::<Tokens>()
                    .set_glass_strength(effective_glass_strength(glass, reduce));
            }
        }
        if key == "appearance.reduce_transparency" {
            let glass = ui.global::<SettingsState>().get_glass() as i64;
            ui.global::<Tokens>()
                .set_glass_strength(effective_glass_strength(glass, value == "true"));
        }
        if key == "appearance.blur" {
            if let Ok(percent) = value.parse::<i64>() {
                b.bus()
                    .emit(BLUR_RADIUS_EVENT, json!(blur_radius_px(percent)));
            }
        }
        if key == "appearance.wallpaper_match_accent" {
            apply_accent(&ui, value == "true");
        }
        if key == "appearance.accent" {
            if let Some(color) = hex(value) {
                ui.global::<Tokens>().set_accent(color);
            }
        }
        let reload = matches!(
            key,
            "appearance.theme" | "appearance.wallpaper" | "ui.tabs_hidden"
        );
        save(&ui, &b, patch, reload);
    });

    s.on_hex_to_hsv(|text| ModelRc::new(VecModel::from(hex_to_hsv(&text))));

    let (b, w) = (bridge.clone(), ui.as_weak());
    s.on_action(move |key, value| {
        let Some(ui) = w.upgrade() else { return };
        let value = value.to_string();
        match key.as_str() {
            "reset_appearance" => run(&ui, &b, "reset_appearance", vec![], true),
            "add_wallpaper" => run(&ui, &b, "add_wallpaper", vec![], true),
            "remove_wallpaper" => run(&ui, &b, "remove_wallpaper", vec![json!(value)], true),
            "save_preset" if value.trim().is_empty() => ui
                .global::<SettingsState>()
                .set_save_error("Enter a theme name first.".into()),
            "save_preset" => run_noted(
                &ui,
                &b,
                "save_appearance_preset",
                vec![json!(value.trim())],
                true,
                |v| v["name"].as_str().map(|n| format!("Saved as {n}")),
            ),
            "import_preset" => run_noted(&ui, &b, "import_appearance_preset", vec![], true, |v| {
                v["name"].as_str().map(|n| format!("Imported {n}"))
            }),
            "export_preset" => run_noted(
                &ui,
                &b,
                "export_appearance_preset",
                vec![json!(value)],
                false,
                |v| v["path"].as_str().map(|_| "Theme shared".to_string()),
            ),
            "open_presets_folder" => run(&ui, &b, "open_appearance_presets_folder", vec![], false),
            "move_tab" => {
                let patch = value
                    .split_once(':')
                    .map_or(SettingPatch::Skip, |(tab, dir)| {
                        MODEL.with(|m| tab_patch(&m.borrow().config, "move", tab, dir))
                    });
                save(&ui, &b, patch, true);
            }
            "place_tab" => {
                let patch = value
                    .split_once(':')
                    .map_or(SettingPatch::Skip, |(tab, to)| {
                        MODEL.with(|m| tab_patch(&m.borrow().config, "place", tab, to))
                    });
                arrange_now(&ui, &patch);
                save(&ui, &b, patch, true);
            }
            "reset_tabs" => {
                let patch = json!({"ui": {"tabs_order": [], "tabs_hidden": []}});
                save(&ui, &b, SettingPatch::Supported(patch), true);
            }
            "navigate" => ui.global::<Nav>().invoke_go(value.to_lowercase().into()),
            _ => ui
                .global::<SettingsState>()
                .set_save_error("Not available in this build yet.".into()),
        }
    });

    let w = ui.as_weak();
    s.on_search_changed(move |query| {
        let Some(ui) = w.upgrade() else { return };
        let found = SettingsModel::filter_sections(&query, NAVIGATION);
        let s = ui.global::<SettingsState>();
        s.set_no_search_results(!query.trim().is_empty() && found.is_empty());
        s.set_filtered_sections(strings(found));
    });

    let (b, w) = (bridge.clone(), ui.as_weak());
    s.on_retry(move || {
        let Some(ui) = w.upgrade() else { return };
        ui.global::<SettingsState>().set_state("loading".into());
        refresh(&ui, &b);
    });
}

#[cfg(test)]
mod theme_tests {
    use super::*;

    #[test]
    fn builtin_themes_keep_the_default_accent_for_vortexmc() {
        let vortex = BUILTIN_THEMES
            .iter()
            .find(|t| t.name == "VortexMC")
            .unwrap();
        assert_eq!(vortex.accent, DEFAULT_ACCENT);
        assert!(BUILTIN_THEMES.iter().all(|t| hex(t.accent).is_some()));
        assert_eq!(
            BUILTIN_THEMES[2].patch()["appearance"]["theme"],
            "evening-glow"
        );
    }

    #[test]
    fn builtin_themes_set_every_look_value_they_name() {
        let patch = BUILTIN_THEMES[1].patch();
        let ap = &patch["appearance"];
        assert_eq!(ap["glass"], 92);
        assert_eq!(ap["blur"], 100);
        assert_eq!(ap["wallpaper_dimming"], 70);
        assert_eq!(ap["accent"], "#7AA2F7");
        assert_eq!(ap["wallpaper_match_accent"], false);
        // VortexMC follows the wallpaper; the others use their own accent.
        assert_eq!(
            BUILTIN_THEMES[0].patch()["appearance"]["wallpaper_match_accent"],
            true
        );
        assert_eq!(
            BUILTIN_THEMES[0].patch()["appearance"]["wallpaper_dimming"],
            0
        );
        assert_eq!(BUILTIN_THEMES[3].patch()["appearance"]["glass"], 40);
        assert_eq!(BUILTIN_THEMES[3].patch()["appearance"]["blur"], 25);
    }

    #[test]
    fn custom_is_listed_only_for_a_hand_made_look() {
        let names = theme_names(&["Midnight".to_owned()]);
        let hand_made = theme_choices(true, names.clone());
        assert_eq!(hand_made[0], "Custom");
        assert_eq!(hand_made.len(), names.len() + 1);
        let named = theme_choices(false, names.clone());
        assert_eq!(named, names);
    }

    #[test]
    fn by_hand_changes_save_the_look_as_custom() {
        let mut patch = json!({"appearance": {"glass": 50}});
        as_custom(&mut patch);
        assert_eq!(
            patch,
            json!({"appearance": {"glass": 50, "theme": "custom"}})
        );
        assert!(BY_HAND.contains(&"appearance.glass"));
        assert!(BY_HAND.contains(&"appearance.wallpaper_match_accent"));
        assert!(!BY_HAND.contains(&"appearance.theme"));
    }

    #[test]
    fn theme_names_put_builtins_first_and_skip_duplicates() {
        let names = theme_names(&["Midnight".to_owned(), "Lakeside".to_owned()]);
        assert_eq!(
            &names[..4],
            ["VortexMC", "Midnight", "Evening Glow", "Frost"]
        );
        assert_eq!(names[4], "Lakeside");
        assert_eq!(names.len(), 5);
    }

    #[test]
    fn hex_to_hsv_round_trips_the_default_accent() {
        let hsv = hex_to_hsv("#FFBC79");
        assert_eq!(hsv.len(), 3);
        assert!((hsv[0] - 30.0).abs() < 0.5);
        assert!((hsv[1] - 0.5255).abs() < 0.01);
        assert!((hsv[2] - 1.0).abs() < 0.001);
        assert_eq!(hex_to_hsv("ff0000"), vec![0.0, 1.0, 1.0]);
        assert_eq!(hex_to_hsv("#00FF00")[0], 120.0);
        assert_eq!(hex_to_hsv("#0000FF")[0], 240.0);
    }

    #[test]
    fn hex_to_hsv_rejects_bad_input() {
        assert!(hex_to_hsv("").is_empty());
        assert!(hex_to_hsv("#12345").is_empty());
        assert!(hex_to_hsv("#GGGGGG").is_empty());
    }

    #[test]
    fn selected_wallpaper_falls_back_from_removed_legacy_ids() {
        let mut model = SettingsModel::default();
        model.apply_wallpapers(&json!({
            "wallpapers": [
                {"id": "windmill-dusk", "name": "Windmill dusk", "path": "/w.webp", "accent": "#E8BA6E", "builtin": true},
                {"id": "lakeside", "name": "Lakeside", "path": "/l.webp", "accent": "#FFBC79", "builtin": true}
            ],
            "selected": "cherry-dusk"
        }));
        assert_eq!(selected_wallpaper_id(&model), "windmill-dusk");

        model.selected_wallpaper = None;
        model.apply_config(json!({"appearance": {"wallpaper": "cherry-grove"}}));
        assert_eq!(selected_wallpaper_id(&model), "windmill-dusk");

        model.apply_config(json!({"appearance": {"wallpaper": "lakeside"}}));
        assert_eq!(selected_wallpaper_id(&model), "lakeside");
    }
}
