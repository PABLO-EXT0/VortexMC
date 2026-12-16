//! JSON config (core/config.py): schema-validated, atomic writes with a last-good copy, recovers from corrupt files.

pub mod migrate;
pub mod rules;

use crate::error::{VxError, VxResult};
use crate::fsutil;
use rules::Rule::{self, *};
use rules::*;
use serde_json::{json, Map, Value};
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex, RwLock};

pub use migrate::CONFIG_VERSION;

/// A schema node: a rule for a value, or a nested group.
#[derive(Debug, Clone, Copy)]
pub enum Node {
    Rule(Rule),
    Group(&'static [(&'static str, Node)]),
}
use Node::{Group as G, Rule as V};

const UI: &[(&str, Node)] = &[
    ("theme", V(Enum(THEMES))),
    ("accent", V(Hex)),
    ("colors", V(Colors)),
    ("nav", V(Enum(&["sidebar", "top"]))),
    ("tabs_order", V(TabIds)),
    ("tabs_hidden", V(HiddenTabs)),
    ("density", V(Enum(&["comfortable", "compact"]))),
    ("radius", V(Int(0, 24))),
    ("font", V(Enum(FONTS))),
    ("bg_image", V(Background)),
    ("wallpaper_mode", V(Enum(&["off", "fixed", "daily"]))),
    ("wallpaper_index", V(Int(0, 3))),
    ("wallpaper_epoch", V(Int(0, 5_000_000))),
    ("bg_blur", V(Int(0, 30))),
    ("bg_dim", V(Int(0, 90))),
    ("glass_intensity", V(Int(0, 100))),
    ("reduced_transparency", V(Bool)),
    ("reduced_motion", V(Bool)),
    ("motion_mode", V(Enum(&["animated", "motionless"]))),
    ("language", V(Enum(&["en"]))),
    ("splash", V(Bool)),
    ("lite", V(Bool)),
    ("hero", V(Bool)),
    ("hero_skin", V(Bool)),
    ("sound", V(Bool)),
    ("sound_volume", V(Int(0, 100))),
    ("pointer_effects", V(Bool)),
    ("follow_system_motion", V(Bool)),
    ("layout", V(Enum(LAYOUTS))),
    ("nav_compact", V(Bool)),
    ("title_bar", V(Bool)),
    ("palette_recent", V(PaletteRecent)),
    ("instances_view", V(Enum(&["grid", "list"]))),
    ("instances_sort", V(Enum(&["recent", "name", "played"]))),
    // APPEARANCE_SCHEMA
    ("theme_id", V(RecordId)),
    ("preset_id", V(RecordId)),
    ("themes", V(ThemeRecords)),
    ("presets", V(PresetRecords)),
    ("instance_presets", V(Bindings)),
    ("page_accents", V(PageAccents)),
    ("prismlayout", V(PrismLayout)),
    ("track_outside", V(Bool)),
    ("community_url", V(CommunityUrl)),
    ("tint_hue", V(Int(0, 360))),
    ("tint_strength", V(Int(0, 100))),
    ("warmth", V(Int(-100, 100))),
    ("surface_style", V(Enum(SURFACES))),
    ("glass_blur", V(Int(-1, 40))),
    ("glass_opacity", V(Int(-1, 100))),
    ("glass_sat", V(Int(100, 240))),
    ("border_strength", V(Int(0, 100))),
    ("shadow_strength", V(Int(0, 200))),
    ("ui_scale", V(Int(80, 130))),
    ("tint_auto", V(Enum(TINT_SOURCES))),
    ("skin_source", V(Enum(SKIN_SOURCES))),
    ("skin_file", V(Background)),
    ("skin_variant", V(Enum(&["classic", "slim"]))),
    ("cape_file", V(Background)),
    ("flat_file", V(Background)),
    ("instance_notice_key", V(Int(0, 9_007_199_254_740_991))),
    ("instance_notice_until", V(Int(0, 9_007_199_254_740_991))),
];

pub const SCHEMA: &[(&str, Node)] = &[
    ("ui", G(UI)),
    (
        "launcher",
        G(&[
            ("minimize_on_launch", V(Bool)),
            ("check_updates", V(Bool)),
            ("tray", V(Bool)),
            ("close_to_tray", V(Bool)),
            ("discord_rpc", V(Bool)),
            ("discord_detail", V(Enum(&["minimal", "full"]))),
            ("start_on", V(Enum(&["last", "home"]))),
            ("prefetch", V(Bool)),
        ]),
    ),
    (
        "downloads",
        G(&[
            ("max_parallel", V(Int(1, 32))),
            ("resume", V(Enum(&["ask", "auto", "off"]))),
        ]),
    ),
    (
        "trash",
        G(&[
            ("keep_days", V(Int(1, 90))),
            ("max_mb", V(Int(256, 102400))),
        ]),
    ),
    (
        "world_trash",
        G(&[("keep_days", V(Int(1, 30))), ("max_gb", V(Int(1, 2000)))]),
    ),
    ("session", V(Session)),
    (
        "window",
        G(&[
            ("width", V(Int(900, 10000))),
            ("height", V(Int(600, 10000))),
            ("x", V(Int(NO_POSITION, 32767))),
            ("y", V(Int(NO_POSITION, 32767))),
            ("maximized", V(Bool)),
        ]),
    ),
    (
        "onboarding",
        G(&[
            ("state", V(Enum(&["new", "running", "done"]))),
            ("step", V(Enum(ONBOARDING_STEPS))),
            ("skipped", V(Bool)),
        ]),
    ),
];

/// APPEARANCE_DEFAULTS, in Python's order.
pub fn appearance_defaults() -> Value {
    json!({
        "theme_id": "dark", "preset_id": "ember", "themes": [], "presets": [], "instance_presets": {}, "page_accents": {},
        "prismlayout": {}, "tint_hue": 72, "tint_strength": 0, "tint_auto": "off", "warmth": 0, "surface_style": "auto",
        "glass_blur": -1, "glass_opacity": -1, "glass_sat": 180, "border_strength": 50, "shadow_strength": 100,
        "ui_scale": 100, "skin_source": "account", "skin_file": "", "skin_variant": "classic", "cape_file": "",
        "flat_file": "", "track_outside": false, "community_url": ""
    })
}

/// Local calendar day across restarts, including daylight-saving transitions.
pub fn local_day() -> i64 {
    time::OffsetDateTime::now_local()
        .unwrap_or_else(|_| time::OffsetDateTime::now_utc())
        .date()
        .to_julian_day() as i64
}

/// DEFAULTS, in Python's order.
pub static DEFAULTS: LazyLock<Value> = LazyLock::new(|| {
    let mut ui = json!({
        "theme": "glass-dark", "accent": "#cf9aff", "colors": {}, "nav": "top", "tabs_order": [], "tabs_hidden": [],
        "density": "comfortable", "radius": 12, "font": "onest", "bg_image": "", "bg_blur": 0, "bg_dim": 10,
        "wallpaper_mode":"daily", "wallpaper_index":0, "wallpaper_epoch":local_day(),
        "glass_intensity": 60, "reduced_transparency": false, "reduced_motion": false, "motion_mode": "animated", "language": "en",
        "splash": true, "lite": false, "hero": true, "hero_skin": true, "sound": false, "sound_volume": 40,
        "pointer_effects": true, "follow_system_motion": true, "layout": "vortex", "nav_compact": false,
        "title_bar": cfg!(windows), "palette_recent": [], "instances_view": "grid", "instances_sort": "recent"
    });
    for (k, v) in appearance_defaults().as_object().unwrap() {
        ui[k] = v.clone();
    }
    ui["theme_id"] = json!("glass-dark");
    ui["preset_id"] = json!("");
    json!({
        "ui": ui,
        "launcher": {"minimize_on_launch": false, "check_updates": true, "tray": false, "close_to_tray": false,
                     "discord_rpc": false, "discord_detail": "minimal", "start_on": "last", "prefetch": true},
        "downloads": {"max_parallel": 8, "resume": "ask"},
        "trash": {"keep_days": 7, "max_mb": 2048},
        "world_trash": {"keep_days": 7, "max_gb": 50},
        "session": {"route": "", "scroll": 0, "instance": "", "tab": "", "query": "", "filters": {}},
        "window": {"width": 1180, "height": 760, "x": NO_POSITION, "y": NO_POSITION, "maximized": false},
        "onboarding": {"state": "new", "step": "welcome", "skipped": false}
    })
});

/// `_sanitize`: keep known keys only, replace invalid values with defaults (recording a warning).
pub fn sanitize(
    raw: Option<&Value>,
    defaults: &Value,
    schema: &[(&str, Node)],
    path: &str,
    warnings: &mut Vec<String>,
) -> Value {
    let empty = Map::new();
    let src = raw.and_then(Value::as_object).unwrap_or(&empty);
    let mut out = Map::new();
    for (key, node) in schema {
        let dflt = &defaults[*key];
        let v = match node {
            Node::Group(sub) => {
                sanitize(src.get(*key), dflt, sub, &format!("{path}{key}."), warnings)
            }
            Node::Rule(rule) => match src.get(*key) {
                None => dflt.clone(),
                Some(x) => rule.apply(x).unwrap_or_else(|e| {
                    warnings.push(format!("Ignored invalid setting {path}{key}: {e}"));
                    dflt.clone()
                }),
            },
        };
        out.insert((*key).into(), v);
    }
    Value::Object(out)
}

/// `_merge`: apply a patch from the UI, refusing unknown keys and invalid values (all errors joined with "; ").
pub fn merge(cur: &Value, patch: &Value, schema: &[(&str, Node)], path: &str) -> VxResult<Value> {
    let p = patch.as_object().ok_or_else(|| {
        VxError::validation(format!(
            "{} must be an object",
            if path.is_empty() { "settings" } else { path }
        ))
    })?;
    let mut out = cur.clone();
    let mut errors: Vec<String> = Vec::new();
    for (key, val) in p {
        let Some((_, node)) = schema.iter().find(|(k, _)| k == key) else {
            errors.push(format!("Unknown setting: {path}{key}"));
            continue;
        };
        match node {
            Node::Group(sub) => match merge(&out[key.as_str()], val, sub, &format!("{path}{key}."))
            {
                Ok(v) => out[key.as_str()] = v,
                Err(e) => errors.push(e.message),
            },
            Node::Rule(rule) => match rule.apply(val) {
                Ok(v) => out[key.as_str()] = v,
                Err(e) => errors.push(format!("{path}{key}: {e}")),
            },
        }
    }
    if !errors.is_empty() {
        return Err(VxError::validation(errors.join("; ")));
    }
    Ok(out)
}

/// The settings file. Thread-safe; every successful update is on disk before it is visible.
pub struct ConfigStore {
    pub path: PathBuf,
    inner: Mutex<(Value, Vec<String>)>,
}

fn with_version(data: &Value) -> Value {
    let mut m = Map::new();
    m.insert("version".into(), json!(CONFIG_VERSION));
    for (k, v) in data.as_object().unwrap() {
        m.insert(k.clone(), v.clone());
    }
    Value::Object(m)
}

/// Keep snoozes optional in the stored config, loaded defaults and bridge API.
/// Both validated fields are required for an actual reminder.
fn normalize_instance_notice(config: &mut Value) {
    let Some(ui) = config.get_mut("ui").and_then(Value::as_object_mut) else {
        return;
    };
    let has_key = ui
        .get("instance_notice_key")
        .and_then(Value::as_i64)
        .is_some();
    let has_until = ui
        .get("instance_notice_until")
        .and_then(Value::as_i64)
        .is_some_and(|until| until > 0);
    if !has_key || !has_until {
        ui.remove("instance_notice_key");
        ui.remove("instance_notice_until");
    }
}

impl ConfigStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            inner: Mutex::new((DEFAULTS.clone(), Vec::new())),
        }
    }

    /// Read, upgrade and sanitise the file. A damaged file is set aside (`config.json.bad-<time>`) and the last good
    /// copy (`config.json.bak`) restored when there is one.
    pub fn load(&self) {
        let mut warnings = Vec::new();
        let mut raw: Option<Map<String, Value>> = None;
        if self.path.exists() {
            let parsed = std::fs::read_to_string(&self.path)
                .map_err(|e| e.to_string())
                .and_then(|t| serde_json::from_str::<Value>(&t).map_err(|e| e.to_string()))
                .and_then(|v| match v {
                    Value::Object(m) => Ok(m),
                    _ => Err("top level must be an object".into()),
                });
            match parsed {
                Ok(m) => raw = Some(m),
                Err(e) => {
                    self.quarantine(&e, &mut warnings);
                    raw = self.last_good(&mut warnings);
                }
            }
        }
        let upgraded = raw.as_ref().and_then(migrate::migrate);
        let source = upgraded
            .as_ref()
            .or(raw.as_ref())
            .map(|m| Value::Object(m.clone()));
        let mut data = sanitize(source.as_ref(), &DEFAULTS, SCHEMA, "", &mut warnings);
        // Old profiles keep their chosen appearance. The gallery can opt them into rotation.
        if source
            .as_ref()
            .is_some_and(|cfg| cfg["ui"].get("wallpaper_mode").is_none())
        {
            data["ui"]["wallpaper_mode"] = json!("off");
        }
        normalize_instance_notice(&mut data);
        if raw.is_some() && upgraded.is_some() {
            if let Err(e) = self.save(&data) {
                tracing::warn!("Could not save upgraded settings: {}", e.message);
            }
        }
        *self.inner.lock().unwrap() = (data, warnings);
    }

    fn last_good(&self, warnings: &mut Vec<String>) -> Option<Map<String, Value>> {
        let bak = fsutil::with_suffix(&self.path, ".bak");
        let v: Value = serde_json::from_str(&std::fs::read_to_string(bak).ok()?).ok()?;
        let m = v.as_object()?.clone();
        warnings.push("The settings file was damaged. The previous version was restored.".into());
        Some(m)
    }

    fn quarantine(&self, err: &str, warnings: &mut Vec<String>) {
        let bad = fsutil::with_suffix(&self.path, &format!(".bad-{}", crate::now() as i64));
        let place = match std::fs::rename(&self.path, &bad) {
            Ok(()) => format!(
                " A copy was kept as {}.",
                bad.file_name().unwrap().to_string_lossy()
            ),
            Err(_) => String::new(),
        };
        tracing::warn!("Config unreadable ({err}); reset to defaults");
        warnings.push(format!(
            "The settings file could not be read and was reset to defaults.{place}"
        ));
    }

    pub fn warnings(&self) -> Vec<String> {
        self.inner.lock().unwrap().1.clone()
    }

    /// `{"version": 7, ...settings}`
    pub fn get(&self) -> Value {
        with_version(&self.inner.lock().unwrap().0)
    }

    /// The `section.key` value (no version), for services.
    pub fn section(&self, name: &str) -> Value {
        self.inner.lock().unwrap().0[name].clone()
    }

    /// Validate, persist, then commit.
    pub fn update(&self, patch: &Value) -> VxResult<Value> {
        let mut guard = self.inner.lock().unwrap();
        let mut merged = merge(&guard.0, patch, SCHEMA, "")?;
        normalize_instance_notice(&mut merged);
        self.save(&merged)?;
        guard.0 = merged;
        Ok(with_version(&guard.0))
    }

    fn save(&self, data: &Value) -> VxResult<()> {
        fsutil::write_json(&self.path, &with_version(data), true)
            .map_err(|e| VxError::fs(format!("Could not save settings: {}", e.message)))
    }
}

// --- feature flags: environment, then .env / config.local.json in the flag folders --------------------------------
static FLAG_DIRS: RwLock<Vec<PathBuf>> = RwLock::new(Vec::new());
const TRUE: &[&str] = &["1", "true", "yes", "on"];

/// Folders searched for .env / config.local.json (set once by the app context).
pub fn set_flag_dirs(dirs: &[PathBuf]) {
    *FLAG_DIRS.write().unwrap() = dirs.to_vec();
}

fn truthy(s: &str) -> bool {
    TRUE.contains(&s.trim().to_lowercase().as_str())
}

fn flag_from_files(env_name: &str, json_name: &str, default: bool) -> bool {
    for d in FLAG_DIRS.read().unwrap().iter() {
        if let Ok(text) = std::fs::read_to_string(d.join(".env")) {
            if let Some(v) = crate::secrets::parse_dotenv(&text).get(env_name) {
                return truthy(v);
            }
        }
        let Some(raw) = fsutil::read_json(&d.join("config.local.json")) else {
            continue;
        };
        if let Some(v) = raw.as_object().and_then(|m| m.get(json_name)) {
            return *v == Value::Bool(true) || v.as_str().is_some_and(truthy);
        }
    }
    default
}

fn env_flag(env: &str, json_name: &str, default: bool) -> bool {
    match std::env::var(env) {
        Ok(v) => truthy(&v),
        Err(_) => flag_from_files(env, json_name, default),
    }
}

/// Microsoft sign-in switch (default on): VORTEX_MS_LOGIN, then `.env`, then config.local.json.
pub fn microsoft_login_enabled() -> bool {
    env_flag("VORTEX_MS_LOGIN", "microsoft_login_enabled", true)
}

/// The owner lock wall (default off): VORTEX_OWNER_GATE, then `.env`, then config.local.json.
pub fn owner_gate_enabled() -> bool {
    env_flag("VORTEX_OWNER_GATE", "owner_gate_enabled", false)
}

/// The data-file name pattern for stored backgrounds (`/media/` and `ui.bg_image`).
pub fn background_name_ok(s: &str) -> bool {
    rules::background_name_ok(s)
}
