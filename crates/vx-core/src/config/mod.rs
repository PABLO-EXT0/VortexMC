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

/// The default accent (owner decision). The Slint `Tokens.accent` literal in `vx-ui-slint/ui/tokens.slint` must match.
pub const DEFAULT_ACCENT: &str = "#FFBC79";

/// The top-level pages `launcher.last_route` may remember ("Start on: Last page" reopens one of these).
pub const LAST_ROUTES: &[&str] = &[
    "home",
    "discover",
    "instances",
    "skin",
    "accounts",
    "horizon",
    "servers",
    "settings",
];

/// A schema node: a rule for a value, or a nested group.
#[derive(Debug, Clone, Copy)]
pub enum Node {
    Rule(Rule),
    Group(&'static [(&'static str, Node)]),
}
use Node::{Group as G, Rule as V};

const UI: &[(&str, Node)] = &[
    ("tabs_order", V(TabIds)),
    ("tabs_hidden", V(HiddenTabs)),
    ("reduced_motion", V(Bool)),
    ("motion_style", V(Enum(&["lively", "subtle"]))),
    ("language", V(Enum(&["en"]))),
    ("splash", V(Bool)),
    ("lite", V(Bool)),
    ("title_bar", V(Bool)),
    ("palette_recent", V(PaletteRecent)),
    ("sidebar_order", V(InstanceIds)),
    ("sidebar_hidden", V(InstanceIds)),
    ("instances_view", V(Enum(&["grid", "list"]))),
    ("instances_sort", V(Enum(&["recent", "name", "played"]))),
    ("track_outside", V(Bool)),
    ("community_url", V(CommunityUrl)),
    ("instance_notice_key", V(Int(0, 9_007_199_254_740_991))),
    ("instance_notice_until", V(Int(0, 9_007_199_254_740_991))),
    (
        "home",
        G(&[
            ("selected_instance", V(Text(64))),
            ("java_major", V(Int(8, 99))),
        ]),
    ),
    (
        "instances",
        G(&[
            (
                "filter_tab",
                V(Enum(&["all", "modded", "vanilla", "horizon"])),
            ),
            ("last_install_to", V(Text(64))),
        ]),
    ),
];

pub const APPEARANCE: &[(&str, Node)] = &[
    ("theme", V(AppearanceId)),
    ("theme_name", V(AppearanceName)),
    ("accent", V(AccentHex)),
    ("glass", V(Int(0, 100))),
    ("blur", V(Enum(&["off", "low", "medium", "high"]))),
    ("reduce_transparency", V(Bool)),
    ("wallpaper", V(AppearanceId)),
    (
        "wallpaper_rotate",
        V(Enum(&["off", "hourly", "daily", "weekly", "on_launch"])),
    ),
    ("wallpaper_match_accent", V(Bool)),
    ("wallpaper_dimming", V(Int(0, 100))),
    ("layout", V(Enum(&["vortexmc", "wide"]))),
    ("navigation", V(Enum(&["top_tabs", "sidebar"]))),
    ("density", V(Enum(&["comfortable", "compact"]))),
    ("font", V(Enum(&["inter", "system"]))),
    ("corner_radius", V(Int(0, 24))),
    ("scenery", V(Bool)),
    ("player_model", V(Bool)),
    ("home_greeting", V(Bool)),
    ("skin_source", V(Enum(&["active_account", "default"]))),
    ("sound_enabled", V(Bool)),
    ("sound_volume", V(Int(0, 100))),
];

pub const SCHEMA: &[(&str, Node)] = &[
    ("ui", G(UI)),
    ("appearance", G(APPEARANCE)),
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
            ("last_route", V(Enum(LAST_ROUTES))),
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
    (
        "world_backups",
        G(&[("auto_on_exit", V(Bool)), ("keep_auto", V(Int(1, 20)))]),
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

/// Defaults for a fresh data directory.
pub static DEFAULTS: LazyLock<Value> = LazyLock::new(|| {
    let ui = json!({
        "tabs_order": [], "tabs_hidden": [], "reduced_motion": false, "motion_style": "lively", "language": "en", "splash": true, "lite": false,
        "title_bar": true, "palette_recent": [], "sidebar_order": [], "sidebar_hidden": [],
        "instances_view": "grid", "instances_sort": "recent",
        "track_outside": false, "community_url": "", "home": {"selected_instance": "", "java_major": 21},
        "instances": {"filter_tab": "all", "last_install_to": ""}
    });
    json!({
        "ui": ui,
        "appearance": {
            "theme": "custom", "theme_name": "Lakeside", "accent": DEFAULT_ACCENT,
            "glass": 72, "blur": "medium", "reduce_transparency": false,
            "wallpaper": "lakeside", "wallpaper_rotate": "daily", "wallpaper_match_accent": true,
            "wallpaper_dimming": 35, "layout": "vortexmc", "navigation": "top_tabs",
            "density": "comfortable", "font": "inter", "corner_radius": 12,
            "scenery": true, "player_model": true, "home_greeting": true, "skin_source": "active_account",
            "sound_enabled": true, "sound_volume": 45
        },
        "launcher": {"minimize_on_launch": false, "check_updates": true, "tray": false, "close_to_tray": false,
                     "discord_rpc": false, "discord_detail": "minimal", "start_on": "home", "last_route": "home", "prefetch": true},
        "downloads": {"max_parallel": 8, "resume": "ask"},
        "trash": {"keep_days": 7, "max_mb": 2048},
        "world_trash": {"keep_days": 7, "max_gb": 50},
        "world_backups": {"auto_on_exit": true, "keep_auto": 3},
        "session": {"route": "", "scroll": 0, "instance": "", "tab": "", "query": "", "filters": {}},
        "window": {"width": 1600, "height": 900, "x": NO_POSITION, "y": NO_POSITION, "maximized": false},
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
    /// The file as a newer version wrote it. Its keys this version does not know are kept on every save.
    newer: Mutex<Option<Map<String, Value>>>,
}

fn is_newer(raw: &Map<String, Value>) -> bool {
    raw.get("version")
        .and_then(Value::as_u64)
        .is_some_and(|v| v > CONFIG_VERSION as u64)
}

/// Writes the schema keys of `data` over `raw` (a newer file): keys this version knows take its values, absent ones
/// are removed, and every other key stays as the newer version wrote it.
fn overlay(
    raw: &mut Map<String, Value>,
    data: Option<&Map<String, Value>>,
    schema: &[(&str, Node)],
) {
    let Some(data) = data else {
        return;
    };
    for (key, node) in schema {
        match data.get(*key) {
            None => {
                raw.remove(*key);
            }
            Some(value) => match node {
                Node::Group(sub) if value.is_object() => {
                    let slot = raw.entry((*key).to_string()).or_insert_with(|| json!({}));
                    if !slot.is_object() {
                        *slot = json!({});
                    }
                    overlay(slot.as_object_mut().unwrap(), value.as_object(), sub);
                }
                _ => {
                    raw.insert((*key).to_string(), value.clone());
                }
            },
        }
    }
}

fn with_version(data: &Value) -> Value {
    let mut m = Map::new();
    m.insert("version".into(), json!(CONFIG_VERSION));
    for (k, v) in data.as_object().unwrap() {
        m.insert(k.clone(), v.clone());
    }
    Value::Object(m)
}

/// Read the settings file, retrying briefly: a Windows sharing violation usually clears within a moment.
fn read_settings_text(path: &std::path::Path) -> std::io::Result<String> {
    let mut attempt = 0;
    loop {
        match std::fs::read_to_string(path) {
            Ok(text) => return Ok(text),
            Err(e) if e.kind() != std::io::ErrorKind::InvalidData && attempt < 3 => {
                attempt += 1;
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            Err(e) => return Err(e),
        }
    }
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
            newer: Mutex::new(None),
        }
    }

    /// Read, upgrade and sanitise the file. A damaged file is set aside (`config.json.bad-<time>`) and the last good
    /// copy (`config.json.bak`) restored when there is one.
    pub fn load(&self) {
        let mut warnings = Vec::new();
        let mut raw: Option<Map<String, Value>> = None;
        if self.path.exists() {
            match read_settings_text(&self.path) {
                // Not damage: the file is busy (AV, backup tool) or not readable right now. Keep it untouched and use
                // the defaults; `raw` stays None, so nothing is saved over it either.
                Err(e) if e.kind() != std::io::ErrorKind::InvalidData => {
                    tracing::warn!("Config unreadable ({e}); using defaults for this run");
                    warnings.push(
                        "The settings file could not be read, so default settings are in use. The file was left as it is."
                            .into(),
                    );
                }
                read => {
                    let parsed = read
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
            }
        }
        *self.newer.lock().unwrap() = raw.clone().filter(is_newer);
        let upgraded = raw.as_ref().and_then(migrate::migrate);
        let source = upgraded
            .as_ref()
            .or(raw.as_ref())
            .map(|m| Value::Object(m.clone()));
        let mut data = sanitize(source.as_ref(), &DEFAULTS, SCHEMA, "", &mut warnings);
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

    /// Settings with the current schema version.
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
        let out = match self.newer.lock().unwrap().clone() {
            Some(mut raw) => {
                overlay(&mut raw, data.as_object(), SCHEMA);
                Value::Object(raw)
            }
            None => with_version(data),
        };
        fsutil::write_json(&self.path, &out, true)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appearance_accepts_the_mockup_defaults_and_normalizes_accent() {
        let defaults = &DEFAULTS["appearance"];
        assert_eq!(defaults.as_object().unwrap().len(), APPEARANCE.len());
        assert_eq!(
            merge(defaults, defaults, APPEARANCE, "appearance.").unwrap(),
            *defaults
        );
        let patch = json!({"accent": "#12ab3f", "wallpaper": "user-01234", "theme": "evening",
            "wallpaper_rotate": "on_launch", "theme_name": " Evening "});
        let next = merge(defaults, &patch, APPEARANCE, "appearance.").unwrap();
        assert_eq!(next["accent"], "#12AB3F");
        assert_eq!(next["theme_name"], "Evening");
        assert_eq!(next["wallpaper"], "user-01234");
        assert_eq!(next["wallpaper_rotate"], "on_launch");
        let weekly = merge(
            defaults,
            &json!({"wallpaper_rotate": "weekly"}),
            APPEARANCE,
            "appearance.",
        )
        .unwrap();
        assert_eq!(weekly["wallpaper_rotate"], "weekly");
    }

    #[test]
    fn invalid_appearance_and_hidden_home_patches_are_rejected() {
        let defaults = &DEFAULTS["appearance"];
        for patch in [
            json!({"accent": "#123"}),
            json!({"theme": "../preset"}),
            json!({"theme_name": "a\nb"}),
            json!({"wallpaper": "subdir/image"}),
            json!({"wallpaper_rotate": "monthly"}),
            json!({"corner_radius": 25}),
            json!({"sound_volume": 101}),
        ] {
            assert!(
                merge(defaults, &patch, APPEARANCE, "appearance.").is_err(),
                "{patch}"
            );
        }
        assert!(merge(
            &DEFAULTS,
            &json!({"ui": {"tabs_hidden": ["home"]}}),
            SCHEMA,
            ""
        )
        .is_err());
        assert!(merge(
            &DEFAULTS,
            &json!({"ui": {"tabs_hidden": ["skin"]}}),
            SCHEMA,
            ""
        )
        .is_ok());
    }

    #[test]
    fn motion_style_defaults_to_lively_and_accepts_only_two_values() {
        let ui = &DEFAULTS["ui"];
        assert_eq!(ui["motion_style"], "lively");
        let subtle = merge(ui, &json!({"motion_style": "subtle"}), UI, "ui.").unwrap();
        assert_eq!(subtle["motion_style"], "subtle");
        for bad in ["off", "Subtle", ""] {
            assert!(
                merge(ui, &json!({"motion_style": bad}), UI, "ui.").is_err(),
                "{bad}"
            );
        }
    }

    #[test]
    fn migration_keeps_explicit_startup_preferences_and_supplies_new_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        let old =
            json!({"version": 7, "ui": {"title_bar": false}, "launcher": {"start_on": "last"}});
        std::fs::write(&path, old.to_string()).unwrap();

        assert_eq!(DEFAULTS["ui"]["title_bar"], true);
        assert_eq!(DEFAULTS["launcher"]["start_on"], "home");
        let config = ConfigStore::new(path);
        config.load();
        let settings = config.get();
        assert_eq!(settings["version"], CONFIG_VERSION);
        assert_eq!(settings["appearance"], DEFAULTS["appearance"]);
        assert_eq!(settings["ui"]["title_bar"], false);
        assert_eq!(settings["launcher"]["start_on"], "last");
    }

    #[test]
    fn newer_config_keeps_keys_this_version_does_not_know() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        let newer = json!({"version": CONFIG_VERSION + 1, "future": {"x": 1},
            "ui": {"future_flag": true, "title_bar": false}});
        std::fs::write(&path, newer.to_string()).unwrap();

        let config = ConfigStore::new(path.clone());
        config.load();
        config.update(&json!({"launcher": {"tray": true}})).unwrap();
        config
            .update(&json!({"launcher": {"tray": false}}))
            .unwrap();

        let saved: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved["version"], CONFIG_VERSION + 1);
        assert_eq!(saved["future"], json!({"x": 1}));
        assert_eq!(saved["ui"]["future_flag"], true);
        assert_eq!(saved["ui"]["title_bar"], false);
        assert_eq!(saved["launcher"]["tray"], false);
        assert_eq!(config.get()["launcher"]["tray"], false);
    }

    #[test]
    fn unreadable_settings_are_not_quarantined_or_overwritten() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("config.json");
        // A directory where the file should be: reading it fails with an I/O error, not a parse error.
        std::fs::create_dir(&path).unwrap();
        let store = ConfigStore::new(&path);
        store.load();
        assert!(path.is_dir(), "the unreadable entry must stay where it was");
        let names: Vec<_> = std::fs::read_dir(d.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec!["config.json".to_string()]);
        assert!(store
            .warnings()
            .iter()
            .any(|w| w.contains("could not be read")));
    }
}
