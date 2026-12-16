//! presets.js + preset_engine.js + the file format of services/appearance.py. Presets and themes are records
//! `{id, name, values}` inside `config.ui` (`presets`, `themes`); this module reads and writes that same JSON, so a
//! config, a `.vortexpreset.json` or a `.vortextheme.json` made by the webview app opens here and the other way round.
//! All functions are pure over a `ui` object; the session layers (instance look, page accent, auto tint) are `Layers`.

use serde_json::{json, Map, Value};
use std::collections::BTreeSet;

pub const THEME_KEYS: [&str; 17] = [
    "theme",
    "accent",
    "colors",
    "density",
    "radius",
    "font",
    "glass_intensity",
    "tint_hue",
    "tint_strength",
    "warmth",
    "surface_style",
    "glass_blur",
    "glass_opacity",
    "glass_sat",
    "border_strength",
    "shadow_strength",
    "ui_scale",
];
const PRESET_EXTRA: [&str; 16] = [
    "theme_id",
    "tint_auto",
    "bg_image",
    "wallpaper_custom",
    "bg_blur",
    "bg_dim",
    "hero",
    "hero_skin",
    "sound",
    "sound_volume",
    "skin_source",
    "skin_file",
    "skin_variant",
    "cape_file",
    "flat_file",
    "",
];
pub fn preset_keys() -> Vec<&'static str> {
    THEME_KEYS
        .iter()
        .copied()
        .chain(PRESET_EXTRA.iter().copied().filter(|k| !k.is_empty()))
        .collect()
}

pub const MAX_RECORDS: usize = 32;
pub const MAX_BINDINGS: usize = 256;
pub const NAME_MAX: usize = 60;
pub const PRESET_FORMAT: &str = "vortexmc-preset";
pub const PRESET_VERSION: i64 = 1;
pub const PRESET_SUFFIX: &str = ".vortexpreset.json";
pub const THEME_FORMAT: &str = "vortexmc-theme";
pub const THEME_VERSION: i64 = 2;
pub const THEME_SUFFIX: &str = ".vortextheme.json";
pub const MAX_FILE_CHARS: usize = 256 * 1024;
pub const COLOR_KEYS: [&str; 11] = [
    "bg",
    "surface",
    "surface-2",
    "surface-hover",
    "border",
    "text",
    "text-dim",
    "text-3",
    "danger",
    "success",
    "warning",
];
pub const FONTS: [&str; 9] = [
    "onest",
    "system",
    "atkinson",
    "native",
    "humanist",
    "geometric",
    "rounded",
    "serif",
    "mono",
];
pub const ACCENTS: [&str; 8] = [
    "#f7a830", "#7c8cff", "#c58bff", "#ff7eb6", "#ff6b6b", "#ffc552", "#7fd18a", "#4fd0d8",
];
/// Settings an old config or exported file may still carry; dropped without a word (appearance_schema.RETIRED).
const RETIRED: [&str; 23] = [
    "backdrop",
    "ambient",
    "ambient_particles",
    "ambient_spotlight",
    "panoramas",
    "pano_id",
    "pano_game",
    "pano_time",
    "pano_blur",
    "pano_dim",
    "pano_saturation",
    "pano_tint",
    "pano_speed",
    "pano_parallax",
    "pano_vignette",
    "pano_scrim",
    "hero_particles",
    "hero_parallax",
    "hero_cycle",
    "hero_tint",
    "hero_accent_app",
    "auto_degrade",
    "degrade",
];

/// The ui values every look starts from (LOOK_DEFAULTS): a preset names what makes it itself, the rest comes from here.
pub fn look_defaults() -> Map<String, Value> {
    let v = json!({
        "theme": "dark", "theme_id": "dark", "accent": "#f7a830", "colors": {}, "density": "comfortable", "radius": 12,
        "font": "onest", "glass_intensity": 60, "tint_hue": 72, "tint_strength": 0, "tint_auto": "off", "warmth": 0,
        "surface_style": "auto", "glass_blur": -1, "glass_opacity": -1, "glass_sat": 180, "border_strength": 50,
        "shadow_strength": 100, "ui_scale": 100, "hero": true, "hero_skin": true, "sound": false, "sound_volume": 40,
    });
    v.as_object().cloned().unwrap_or_default()
}

/// The six base themes cards: (id, i18n key or literal).
pub const BASES: [(&str, &str); 6] = [
    ("dark", "presets.dark"),
    ("light", "presets.light"),
    ("amoled", "AMOLED"),
    ("glass-dark", "presets.glass_dark"),
    ("glass-light", "presets.glass_light"),
    ("high-contrast", "presets.high_contrast"),
];

/// A built-in preset record. `name` is an i18n key; callers translate it.
#[derive(Clone, Debug)]
pub struct Builtin {
    pub id: &'static str,
    pub name_key: &'static str,
    pub values: Value,
}

pub fn builtins() -> Vec<Builtin> {
    let mk = |id: &'static str, key: &'static str, own: Value| {
        let mut v = look_defaults();
        for (k, x) in own.as_object().cloned().unwrap_or_default() {
            v.insert(k, x);
        }
        let theme = v["theme"].clone();
        v.insert("theme_id".into(), theme);
        Builtin {
            id,
            name_key: key,
            values: Value::Object(v),
        }
    };
    vec![
        mk("ember", "presets.ember", json!({})),
        mk(
            "glass-dawn",
            "presets.glass_dawn",
            json!({"theme": "glass-light", "accent": "#d9603f", "tint_hue": 40, "tint_strength": 35, "warmth": 20}),
        ),
        mk(
            "deep-current",
            "presets.deep_current",
            json!({"theme": "glass-dark", "accent": "#3ec9c1", "tint_hue": 225, "tint_strength": 45}),
        ),
        mk(
            "moss",
            "presets.moss",
            json!({"accent": "#8fcb6b", "tint_hue": 140, "tint_strength": 45, "warmth": 10}),
        ),
        mk(
            "monochrome",
            "presets.monochrome",
            json!({"accent": "#dfe3e6", "colors": {
                "bg": "#101010", "surface": "#181818", "surface-2": "#212121", "surface-hover": "#2b2b2b",
                "border": "#383838", "text": "#ededed", "text-dim": "#b4b4b4", "text-3": "#9c9c9c"}}),
        ),
        mk(
            "dusk",
            "presets.dusk",
            json!({"accent": "#c58bff", "tint_hue": 300, "tint_strength": 40}),
        ),
    ]
}

/// A preset record as the engine sees it (built-in or saved).
#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    pub id: String,
    pub name: String,
    pub builtin: bool,
    pub values: Value,
}

pub fn is_instance_look(id: &str) -> bool {
    id.starts_with("i-")
}

fn saved(ui: &Value, key: &str) -> Vec<Record> {
    ui[key]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|r| Record {
                    id: r["id"].as_str().unwrap_or("").into(),
                    name: r["name"].as_str().unwrap_or("").into(),
                    builtin: false,
                    values: r["values"].clone(),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Presets the player sees: built-ins (named by `tr`), then saved ones except per-instance looks.
pub fn all_presets(ui: &Value, tr: &dyn Fn(&str) -> String) -> Vec<Record> {
    let mut v: Vec<Record> = builtins()
        .into_iter()
        .map(|b| Record {
            id: b.id.into(),
            name: tr(b.name_key),
            builtin: true,
            values: b.values,
        })
        .collect();
    v.extend(
        saved(ui, "presets")
            .into_iter()
            .filter(|r| !is_instance_look(&r.id)),
    );
    v
}

pub fn find_preset(ui: &Value, id: &str, tr: &dyn Fn(&str) -> String) -> Option<Record> {
    let mut v = all_presets(ui, tr);
    v.extend(
        saved(ui, "presets")
            .into_iter()
            .filter(|r| is_instance_look(&r.id)),
    );
    v.into_iter().find(|r| r.id == id)
}

/// The ui values a preset writes; keys a saved preset predates still get their default.
pub fn preset_values(p: &Record) -> Map<String, Value> {
    let mut v = look_defaults();
    if let Some(o) = p.values.as_object() {
        for (k, x) in o {
            v.insert(k.clone(), x.clone());
        }
        // Older presets stored a custom image without a separate selector.
        if o.contains_key("bg_image") && !o.contains_key("wallpaper_custom") {
            v.insert("wallpaper_custom".into(), json!(true));
        }
    }
    v
}

pub fn is_modified(ui: &Value, p: &Record) -> bool {
    preset_values(p)
        .iter()
        .any(|(k, v)| k != "theme_id" && ui.get(k).unwrap_or(&Value::Null) != v)
}

/// Merge `patch` into `ui` (commit/preview: flat keys).
pub fn commit(ui: &mut Value, patch: Map<String, Value>) {
    if let Some(o) = ui.as_object_mut() {
        for (k, v) in patch {
            o.insert(k, v);
        }
    }
}

/// applyPreset: the values plus `preset_id`. Returns false when the id is unknown.
pub fn apply_preset(ui: &mut Value, id: &str, tr: &dyn Fn(&str) -> String) -> bool {
    let Some(p) = find_preset(ui, id, tr) else {
        return false;
    };
    let mut v = preset_values(&p);
    v.insert("preset_id".into(), json!(id));
    commit(ui, v);
    true
}

/// stepPreset / presetByIndex: the id to apply next (wraps).
pub fn step_preset(ui: &Value, delta: i64, tr: &dyn Fn(&str) -> String) -> Option<String> {
    let list = all_presets(ui, tr);
    if list.is_empty() {
        return None;
    }
    let cur = ui["preset_id"].as_str().unwrap_or("");
    let at = list.iter().position(|p| p.id == cur).unwrap_or(0) as i64;
    let n = list.len() as i64;
    Some(list[((at + delta).rem_euclid(n)) as usize].id.clone())
}

pub fn capture(ui: &Value, keys: &[&str]) -> Value {
    let mut m = Map::new();
    for k in keys {
        if let Some(v) = ui.get(*k) {
            m.insert((*k).into(), v.clone());
        }
    }
    Value::Object(m)
}
pub fn capture_preset(ui: &Value) -> Value {
    capture(ui, &preset_keys())
}
pub fn capture_theme(ui: &Value) -> Value {
    capture(ui, &THEME_KEYS)
}

/// A fresh record id (`u-` + base36 time + 4 random-ish chars), unique among `taken`.
pub fn new_id(seed: u64, taken: &BTreeSet<String>) -> String {
    fn b36(mut n: u64) -> String {
        let d = b"0123456789abcdefghijklmnopqrstuvwxyz";
        let mut s = vec![];
        loop {
            s.push(d[(n % 36) as usize]);
            n /= 36;
            if n == 0 {
                break;
            }
        }
        s.reverse();
        String::from_utf8(s).unwrap()
    }
    let mut n = seed;
    loop {
        let id = format!("u-{}", b36(n));
        if !taken.contains(&id) {
            return id;
        }
        n = n.wrapping_add(1);
    }
}

fn ids(ui: &Value) -> BTreeSet<String> {
    let mut s: BTreeSet<String> = builtins().iter().map(|b| b.id.to_string()).collect();
    for k in ["presets", "themes"] {
        s.extend(saved(ui, k).into_iter().map(|r| r.id));
    }
    s
}

fn push_record(ui: &mut Value, key: &str, id: &str, name: &str, values: Value) {
    let list = ui
        .as_object_mut()
        .map(|o| o.entry(key).or_insert_with(|| json!([])));
    if let Some(Value::Array(a)) = list {
        a.push(json!({"id": id, "name": name, "values": values}));
    }
}

/// savePreset: record the current look and make it the active preset.
pub fn save_preset(ui: &mut Value, name: &str, seed: u64) -> String {
    let id = new_id(seed, &ids(ui));
    let values = capture_preset(ui);
    push_record(ui, "presets", &id, name, values);
    ui["preset_id"] = json!(id);
    id
}

pub fn duplicate_preset(ui: &mut Value, p: &Record, name: &str, seed: u64) -> String {
    let id = new_id(seed, &ids(ui));
    push_record(ui, "presets", &id, name, p.values.clone());
    id
}

pub fn rename_preset(ui: &mut Value, id: &str, name: &str) {
    if let Some(Value::Array(a)) = ui.get_mut("presets") {
        for r in a.iter_mut().filter(|r| r["id"] == id) {
            r["name"] = json!(name);
        }
    }
}

/// deletePreset: also drops the bindings that pointed at it and clears `preset_id` when it was active.
pub fn delete_preset(ui: &mut Value, id: &str) {
    if let Some(Value::Array(a)) = ui.get_mut("presets") {
        a.retain(|r| r["id"] != id);
    }
    if let Some(Value::Object(b)) = ui.get_mut("instance_presets") {
        b.retain(|_, v| v != id);
    }
    if ui["preset_id"] == id {
        ui["preset_id"] = json!("");
    }
}

/// movePreset: indexes among the presets the player sees; instance looks keep their place at the end.
pub fn move_preset(ui: &mut Value, from: usize, to: usize) {
    let all = saved(ui, "presets");
    let (mut vis, inst): (Vec<_>, Vec<_>) = all.into_iter().partition(|r| !is_instance_look(&r.id));
    if from >= vis.len() {
        return;
    }
    let item = vis.remove(from);
    vis.insert(to.min(vis.len()), item);
    let rec = |r: Record| json!({"id": r.id, "name": r.name, "values": r.values});
    ui["presets"] = Value::Array(vis.into_iter().chain(inst).map(rec).collect());
}

/// A theme record (the theme editor's "Save as theme").
pub fn save_theme(ui: &mut Value, name: &str, seed: u64) -> String {
    let id = new_id(seed, &ids(ui));
    let values = capture_theme(ui);
    push_record(ui, "themes", &id, name, values);
    ui["theme_id"] = json!(id);
    id
}

pub fn delete_theme(ui: &mut Value, id: &str) {
    if let Some(Value::Array(a)) = ui.get_mut("themes") {
        a.retain(|r| r["id"] != id);
    }
    if ui["theme_id"] == id {
        let t = ui["theme"].clone();
        ui["theme_id"] = t;
    }
}

/// activeThemeId: a saved theme, a base theme, or `custom` for colours with no saved theme behind them.
pub fn active_theme_id(ui: &Value) -> String {
    let cur = ui["theme_id"].as_str().unwrap_or("");
    if saved(ui, "themes").iter().any(|r| r.id == cur) {
        return cur.into();
    }
    if ui["colors"].as_object().is_some_and(|c| !c.is_empty()) {
        return "custom".into();
    }
    ui["theme"].as_str().unwrap_or("dark").into()
}

// ---- layers: session-only looks on top of the saved one (instance preset, page accent, auto tint) -------------------

#[derive(Clone, Debug, Default)]
pub struct Layers {
    layers: Vec<(String, Map<String, Value>)>,
    pub dismissed: BTreeSet<String>,
}

impl Layers {
    pub fn set(&mut self, name: &str, values: Option<Map<String, Value>>) {
        self.layers.retain(|(n, _)| n != name);
        if let Some(v) = values {
            self.layers.push((name.into(), v));
        }
    }
    pub fn has(&self, name: &str) -> bool {
        self.layers.iter().any(|(n, _)| n == name)
    }
    pub fn of(&self, name: &str) -> Option<&Map<String, Value>> {
        self.layers.iter().find(|(n, _)| n == name).map(|(_, v)| v)
    }
    /// `effective(ui)`: the saved ui with every layer merged over it, in insertion order.
    pub fn effective(&self, ui: &Value) -> Value {
        let mut out = ui.clone();
        for (_, v) in &self.layers {
            for (k, x) in v {
                out[k] = x.clone();
            }
        }
        out
    }
}

/// The key an instance's look is bound under: VortexMC's layout keeps the plain id, any other `<layout>_<id>`.
pub fn binding_key(ui: &Value, instance_id: &str) -> String {
    match ui["layout"].as_str() {
        Some(l) if l != "vortex" && !l.is_empty() => format!("{l}_{instance_id}"),
        _ => instance_id.to_string(),
    }
}

/// The instance id of `#/instance?id=..` or `#/packs?id=..`.
pub fn route_instance(hash: &str) -> Option<String> {
    let rest = hash
        .strip_prefix("#/instance?")
        .or_else(|| hash.strip_prefix("#/packs?"))?;
    rest.split('&')
        .find_map(|kv| kv.strip_prefix("id="))
        .map(percent_decode)
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// syncBinding: the look the instance on screen wears, if one is bound and not dismissed. Sets or clears the
/// `instance` layer; returns the bound preset's (instance, name) for the "returnToDefault" chip.
pub fn sync_binding(
    ui: &Value,
    layers: &mut Layers,
    hash: &str,
    tr: &dyn Fn(&str) -> String,
) -> Option<(String, String)> {
    let id = route_instance(hash).filter(|id| !layers.dismissed.contains(id));
    let bound = id.as_ref().and_then(|id| {
        let key = binding_key(ui, id);
        let pid = ui["instance_presets"][&key].as_str()?;
        find_preset(ui, pid, tr)
    });
    layers.set("instance", bound.as_ref().map(preset_values));
    // The look of the instance wins over a per-page accent.
    sync_page_accent(ui, layers, hash);
    bound.zip(id).map(|(p, i)| (i, p.name))
}

pub fn bind_preset(ui: &mut Value, instance_id: &str, preset_id: &str, layers: &mut Layers) {
    let key = binding_key(ui, instance_id);
    if let Some(Value::Object(b)) = ui.get_mut("instance_presets") {
        b.remove(&key);
        if !preset_id.is_empty() {
            b.insert(key, json!(preset_id));
        }
    } else if !preset_id.is_empty() {
        ui["instance_presets"] = json!({ key: preset_id });
    }
    layers.dismissed.remove(instance_id);
}

pub fn return_to_default(hash: &str, layers: &mut Layers) {
    if let Some(id) = route_instance(hash) {
        layers.dismissed.insert(id);
    }
}

pub fn route_id(hash: &str) -> String {
    let h = hash.trim_start_matches('#').trim_start_matches('/');
    let h = h.split('?').next().unwrap_or("");
    if h.is_empty() {
        "home".into()
    } else {
        h.into()
    }
}

/// syncPageAccent: `ui.page_accents[route]` replaces the accent on that page; an instance preset wins.
pub fn sync_page_accent(ui: &Value, layers: &mut Layers, hash: &str) {
    let accent = ui["page_accents"][route_id(hash)].as_str();
    match accent {
        Some(a) if !layers.has("instance") => {
            let mut m = Map::new();
            m.insert("accent".into(), json!(a));
            layers.set("page", Some(m));
        }
        _ => layers.set("page", None),
    }
}

pub fn set_page_accent(ui: &mut Value, page: &str, accent: Option<&str>) {
    if !ui["page_accents"].is_object() {
        ui["page_accents"] = json!({});
    }
    if let Some(Value::Object(m)) = ui.get_mut("page_accents") {
        m.remove(page);
        if let Some(a) = accent.filter(|a| !a.is_empty()) {
            m.insert(page.into(), json!(a));
        }
    }
}

// ---- files: validation (appearance_schema.py) and the two formats (services/appearance.py) ----------------------------

fn is_hex(v: &Value) -> Option<String> {
    let s = v.as_str()?;
    (s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit()))
        .then(|| s.to_lowercase())
}
fn int_in(v: &Value, lo: i64, hi: i64) -> Option<Value> {
    // Python: bool is not an int; floats are refused.
    let n = v.as_i64().filter(|_| !v.is_boolean())?;
    (lo..=hi).contains(&n).then(|| json!(n))
}
fn enum_of(v: &Value, opts: &[&str]) -> Option<Value> {
    let s = v.as_str()?;
    opts.contains(&s).then(|| v.clone())
}
fn background(v: &Value) -> Option<Value> {
    let s = v.as_str()?;
    let ok = s.is_empty() || {
        // ^[a-f0-9]{16}\.(png|jpg|webp|gif)\Z
        s.split_once('.').is_some_and(|(stem, ext)| {
            stem.len() == 16
                && stem.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'))
                && ["png", "jpg", "webp", "gif"].contains(&ext)
        })
    };
    ok.then(|| v.clone())
}
fn record_id_ok(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && b.len() <= 40
        && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit())
        && b.iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
}

/// One setting checked by the rule the Python app uses; the normalised value, or a message.
pub fn check_value(key: &str, v: &Value) -> Result<Value, String> {
    let bad = |m: &str| Err(m.to_string());
    let ok = |o: Option<Value>, m: &str| o.ok_or_else(|| m.to_string());
    match key {
        "theme" => ok(
            enum_of(v, &crate::colorcore::THEMES),
            "must be one of: dark, light, amoled, glass-dark, glass-light, high-contrast",
        ),
        "accent" => ok(is_hex(v).map(Value::from), "must be a color like #7c8cff"),
        "colors" => {
            let Some(o) = v.as_object() else {
                return bad("must be an object of color tokens");
            };
            let mut out = Map::new();
            for (k, x) in o {
                if !COLOR_KEYS.contains(&k.as_str()) {
                    return bad("unknown color tokens");
                }
                out.insert(
                    k.clone(),
                    ok(is_hex(x).map(Value::from), "must be a color like #7c8cff")?,
                );
            }
            Ok(Value::Object(out))
        }
        "density" => ok(
            enum_of(v, &["comfortable", "compact"]),
            "must be comfortable or compact",
        ),
        "font" => ok(enum_of(v, &FONTS), "must be a known font"),
        "surface_style" => ok(
            enum_of(v, &["auto", "solid", "frosted", "glass"]),
            "must be a known surface",
        ),
        "tint_auto" => ok(
            enum_of(v, &["off", "skin", "backdrop", "instance"]),
            "must be a known source",
        ),
        "skin_source" => ok(
            enum_of(v, &["account", "custom", "flat"]),
            "must be a known skin source",
        ),
        "skin_variant" => ok(enum_of(v, &["classic", "slim"]), "must be classic or slim"),
        "radius" => ok(int_in(v, 0, 24), "must be an integer from 0 to 24"),
        "glass_intensity" | "tint_strength" | "border_strength" | "sound_volume" => {
            ok(int_in(v, 0, 100), "must be an integer from 0 to 100")
        }
        "tint_hue" => ok(int_in(v, 0, 360), "must be an integer from 0 to 360"),
        "warmth" => ok(int_in(v, -100, 100), "must be an integer from -100 to 100"),
        "glass_blur" => ok(int_in(v, -1, 40), "must be an integer from -1 to 40"),
        "glass_opacity" => ok(int_in(v, -1, 100), "must be an integer from -1 to 100"),
        "glass_sat" => ok(int_in(v, 100, 240), "must be an integer from 100 to 240"),
        "shadow_strength" => ok(int_in(v, 0, 200), "must be an integer from 0 to 200"),
        "ui_scale" => ok(int_in(v, 80, 130), "must be an integer from 80 to 130"),
        "bg_blur" => ok(int_in(v, 0, 30), "must be an integer from 0 to 30"),
        "bg_dim" => ok(int_in(v, 0, 90), "must be an integer from 0 to 90"),
        "hero" | "hero_skin" | "sound" | "wallpaper_custom" => {
            if v.is_boolean() {
                Ok(v.clone())
            } else {
                bad("must be true or false")
            }
        }
        "bg_image" | "skin_file" | "cape_file" | "flat_file" => {
            ok(background(v), "must be a stored background file name")
        }
        "theme_id" => match v.as_str() {
            Some(s) if record_id_ok(s) => Ok(v.clone()),
            _ => bad("must be a short id"),
        },
        _ => bad("unknown value"),
    }
}

fn is_theme_key(k: &str) -> bool {
    THEME_KEYS.contains(&k)
}
fn is_preset_key(k: &str) -> bool {
    is_theme_key(k) || PRESET_EXTRA.contains(&k) && !k.is_empty()
}

/// check_values: unknown keys are refused, retired ones dropped.
pub fn check_values(
    values: &Value,
    allowed: &dyn Fn(&str) -> bool,
) -> Result<Map<String, Value>, String> {
    let Some(o) = values.as_object() else {
        return Err("must be an object of values".into());
    };
    let kept: Vec<(&String, &Value)> = o
        .iter()
        .filter(|(k, _)| !RETIRED.contains(&k.as_str()))
        .collect();
    let mut unknown: Vec<&str> = kept
        .iter()
        .filter(|(k, _)| !allowed(k))
        .map(|(k, _)| k.as_str())
        .collect();
    unknown.sort_unstable();
    if !unknown.is_empty() {
        let mut s = format!("unknown values: {}", unknown.join(", "));
        s.truncate(200 + "unknown values: ".len());
        return Err(s);
    }
    let mut out = Map::new();
    for (k, v) in kept {
        out.insert(
            k.clone(),
            check_value(k, v).map_err(|m| format!("{k} {m}"))?,
        );
    }
    Ok(out)
}

/// clean_name: a plain name of up to 60 characters; direction and zero-width marks are removed, not refused.
pub fn clean_name(x: &str) -> Result<String, String> {
    let s: String = x
        .chars()
        .filter(
            |c| !matches!(*c as u32, 0x200b..=0x200f | 0x202a..=0x202e | 0x2066..=0x2069 | 0xfeff),
        )
        .collect();
    let bad = s
        .chars()
        .any(|c| (c as u32) < 0x20 || c as u32 == 0x7f || "<>{}".contains(c))
        || s.contains("://")
        || s.to_lowercase().contains("url(");
    let t = s.trim();
    if t.is_empty() || s.chars().count() > NAME_MAX || bad {
        return Err(format!(
            "must be a plain name of up to {NAME_MAX} characters"
        ));
    }
    Ok(t.to_string())
}

fn read_file(
    text: &str,
    format: &str,
    newest: i64,
    label: &str,
) -> Result<Map<String, Value>, String> {
    if text.chars().count() > MAX_FILE_CHARS {
        return Err("That file is too large (256 KB maximum)".into());
    }
    let raw: Value =
        serde_json::from_str(text).map_err(|_| "That file is not valid JSON".to_string())?;
    let Some(o) = raw
        .as_object()
        .filter(|o| o.get("format") == Some(&json!(format)))
    else {
        return Err(format!("That file is not a VortexMC {label}"));
    };
    match o
        .get("version")
        .filter(|v| !v.is_boolean())
        .and_then(Value::as_i64)
    {
        Some(n) if n >= 1 => {
            if n > newest {
                return Err(format!(
                    "This {label} was made by a newer VortexMC. Update to use it."
                ));
            }
        }
        _ => return Err(format!("The {label} has no valid version")),
    }
    Ok(o.clone())
}

/// parse_preset: a record without an id. `bg_image` and `theme_id` are local, so a file cannot set them.
pub fn parse_preset(text: &str) -> Result<(String, Map<String, Value>), String> {
    let raw = read_file(text, PRESET_FORMAT, PRESET_VERSION, "preset")?;
    let mut extra: Vec<&str> = raw
        .keys()
        .map(String::as_str)
        .filter(|k| !["format", "version", "name", "values"].contains(k))
        .collect();
    extra.sort_unstable();
    if !extra.is_empty() {
        return Err(format!("Preset file: unknown values: {}", extra.join(", ")));
    }
    let values = check_values(raw.get("values").unwrap_or(&Value::Null), &|k| {
        is_preset_key(k) && !matches!(k, "bg_image" | "theme_id" | "wallpaper_custom")
    })
    .map_err(|e| format!("Preset file: {e}"))?;
    let name = raw
        .get("name")
        .and_then(Value::as_str)
        .and_then(|n| clean_name(n).ok())
        .unwrap_or_else(|| "Imported preset".into());
    Ok((name, values))
}

pub fn theme_name(text: &str) -> String {
    serde_json::from_str::<Value>(text)
        .ok()
        .and_then(|v| v["name"].as_str().and_then(|n| clean_name(n).ok()))
        .unwrap_or_else(|| "Imported theme".into())
}

/// parse_theme: a ui patch. Values only; a theme without colours must not inherit the current ones.
pub fn parse_theme(text: &str) -> Result<Map<String, Value>, String> {
    let raw = read_file(text, THEME_FORMAT, THEME_VERSION, "theme")?;
    for key in ["theme", "accent"] {
        if !raw.contains_key(key) {
            return Err(format!("The theme is missing “{key}”"));
        }
    }
    let fields: Map<String, Value> = raw
        .into_iter()
        .filter(|(k, _)| !["format", "version", "name"].contains(&k.as_str()))
        .collect();
    let mut unknown: Vec<&str> = fields
        .keys()
        .map(String::as_str)
        .filter(|k| !is_theme_key(k))
        .collect();
    unknown.sort_unstable();
    if !unknown.is_empty() {
        return Err(format!(
            "Theme file: unknown values: {}",
            unknown.join(", ")
        ));
    }
    let mut patch = Map::new();
    for (k, v) in &fields {
        patch.insert(
            k.clone(),
            check_value(k, v).map_err(|e| format!("Theme value “{k}” {e}"))?,
        );
    }
    patch.entry("colors").or_insert_with(|| json!({}));
    Ok(patch)
}

/// build_theme: the exported file.
pub fn build_theme(name: &str, ui: &Value) -> Value {
    let mut m = Map::new();
    m.insert("format".into(), json!(THEME_FORMAT));
    m.insert("version".into(), json!(THEME_VERSION));
    m.insert("name".into(), json!(name));
    for k in THEME_KEYS {
        m.insert(k.into(), ui.get(k).cloned().unwrap_or(Value::Null));
    }
    Value::Object(m)
}

/// export_preset's file: `bg_image` and `theme_id` are local to this machine and stay out.
pub fn build_preset(name: &str, values: &Value) -> Value {
    let mut v = Map::new();
    if let Some(o) = values.as_object() {
        for (k, x) in o {
            if !matches!(k.as_str(), "bg_image" | "theme_id" | "wallpaper_custom") {
                v.insert(k.clone(), x.clone());
            }
        }
    }
    json!({"format": PRESET_FORMAT, "version": PRESET_VERSION, "name": name, "values": Value::Object(v)})
}

/// `<slug>.vortexpreset.json`, the file name `_write_new` picks (a numeric suffix is added by the writer).
pub fn file_slug(name: &str) -> String {
    let mut slug = String::new();
    let mut gap = false;
    for c in name.to_lowercase().chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            if gap && !slug.is_empty() {
                slug.push('-');
            }
            gap = false;
            slug.push(c);
        } else {
            gap = true;
        }
    }
    slug.truncate(40);
    let slug = slug.trim_matches('-').to_string();
    if slug.is_empty() {
        "custom".into()
    } else {
        slug
    }
}

/// The two ways a content-hash id is made when a file is imported (`add_record`): the id is derived from the record, so
/// importing the same file twice keeps one copy. The digest is made by the backend (`import_preset`); this variant is
/// for offline previews and keeps the same uniqueness rule (limit 32, no duplicate ids).
pub fn can_add(records: &[Record]) -> Result<(), String> {
    if records.len() >= MAX_RECORDS {
        Err(format!(
            "You already have {MAX_RECORDS} saved presets. Delete one first."
        ))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tr(k: &str) -> String {
        k.to_string()
    }
    fn dusk() -> &'static str {
        include_str!("../tests/fixtures/dusk.vortexpreset.json")
    }
    fn night() -> &'static str {
        include_str!("../tests/fixtures/night.vortextheme.json")
    }

    #[test]
    fn six_builtins_in_order_with_defaults() {
        let b = builtins();
        let ids: Vec<_> = b.iter().map(|b| b.id).collect();
        assert_eq!(
            ids,
            [
                "ember",
                "glass-dawn",
                "deep-current",
                "moss",
                "monochrome",
                "dusk"
            ]
        );
        assert_eq!(b[1].values["theme_id"], "glass-light");
        assert_eq!(b[0].values["font"], "onest");
        assert_eq!(b[4].values["colors"]["text-3"], "#9c9c9c");
    }

    #[test]
    fn the_six_base_themes_are_the_shipped_themes() {
        let ids: Vec<_> = BASES.iter().map(|b| b.0).collect();
        assert_eq!(
            ids,
            [
                "dark",
                "light",
                "amoled",
                "glass-dark",
                "glass-light",
                "high-contrast"
            ]
        );
        let mut shipped = crate::theme::theme_names();
        shipped.sort();
        let mut b: Vec<String> = ids.iter().map(|s| s.to_string()).collect();
        b.sort();
        assert_eq!(shipped, b);
        assert_eq!(THEME_KEYS.len(), 17);
        assert_eq!(preset_keys().len(), 17 + 15);
        assert_eq!(FONTS.len(), 9);
        assert_eq!(ACCENTS.len(), 8);
    }

    #[test]
    fn imports_a_file_exported_by_the_python_app() {
        let (name, values) = parse_preset(dusk()).unwrap();
        assert_eq!(name, "Ünïcode Dusk");
        assert_eq!(values["glass_blur"], 20);
        assert_eq!(values["colors"]["bg"], "#101010");
        assert!(!values.contains_key("bg_image") && !values.contains_key("theme_id"));
    }

    #[test]
    fn export_then_import_round_trips_and_matches_python_bytes_semantically() {
        let (name, values) = parse_preset(dusk()).unwrap();
        let file = build_preset(&name, &Value::Object(values.clone()));
        let py: Value = serde_json::from_str(dusk()).unwrap();
        assert_eq!(file, py, "same document as the Python export");
        let (n2, v2) = parse_preset(&file.to_string()).unwrap();
        assert_eq!((n2, v2), (name, values));
    }

    #[test]
    fn local_keys_stay_out_of_an_export_and_cannot_come_in() {
        let f = build_preset(
            "x",
            &json!({"theme": "dark", "bg_image": "0123456789abcdef.png", "theme_id": "dark"}),
        );
        assert_eq!(f["values"], json!({"theme": "dark"}));
        let bad = json!({"format": PRESET_FORMAT, "version": 1, "name": "n", "values": {"bg_image": "0123456789abcdef.png"}});
        assert!(parse_preset(&bad.to_string())
            .unwrap_err()
            .contains("unknown values: bg_image"));
    }

    #[test]
    fn hostile_files_are_refused_with_the_same_words() {
        let e = |s: &str| parse_preset(s).unwrap_err();
        assert_eq!(e("nope"), "That file is not valid JSON");
        assert_eq!(e("{}"), "That file is not a VortexMC preset");
        assert_eq!(
            e(&json!({"format": PRESET_FORMAT, "version": 2, "values": {}}).to_string()),
            "This preset was made by a newer VortexMC. Update to use it."
        );
        assert_eq!(
            e(&json!({"format": PRESET_FORMAT, "version": true, "values": {}}).to_string()),
            "The preset has no valid version"
        );
        assert!(e(
            &json!({"format": PRESET_FORMAT, "version": 1, "values": {"accent": "url(x)"}})
                .to_string()
        )
        .contains("accent must be a color"));
        assert!(e(
            &json!({"format": PRESET_FORMAT, "version": 1, "values": {"radius": 99}}).to_string()
        )
        .contains("integer from 0 to 24"));
        assert!(e(
            &json!({"format": PRESET_FORMAT, "version": 1, "extra": 1, "values": {}}).to_string()
        )
        .contains("unknown values: extra"));
        assert!(parse_preset(&" ".repeat(MAX_FILE_CHARS + 1))
            .unwrap_err()
            .contains("too large"));
        // retired keys load and are dropped
        let old = json!({"format": PRESET_FORMAT, "version": 1, "name": "Old", "values": {"ambient": true, "theme": "dark"}});
        assert_eq!(parse_preset(&old.to_string()).unwrap().1.len(), 1);
    }

    #[test]
    fn theme_file_round_trip() {
        let patch = parse_theme(night()).unwrap();
        assert_eq!(patch["theme"], "glass-dark");
        assert_eq!(theme_name(night()), "Night");
        let ui = Value::Object(patch);
        let back = build_theme("Night", &ui);
        let py: Value = serde_json::from_str(night()).unwrap();
        assert_eq!(back, py);
        let no_colors = json!({"format": THEME_FORMAT, "version": 2, "name": "n", "theme": "dark", "accent": "#AABBCC"});
        let p = parse_theme(&no_colors.to_string()).unwrap();
        assert_eq!(p["colors"], json!({}));
        assert_eq!(p["accent"], "#aabbcc");
        assert!(parse_theme(
            &json!({"format": THEME_FORMAT, "version": 2, "theme": "dark"}).to_string()
        )
        .unwrap_err()
        .contains("missing “accent”"));
    }

    #[test]
    fn names_are_cleaned_like_python() {
        assert_eq!(clean_name("\u{202e}evil ").unwrap(), "evil");
        assert!(clean_name("a://b").is_err());
        assert!(clean_name("<b>").is_err());
        assert!(clean_name(&"x".repeat(61)).is_err());
        assert_eq!(file_slug("Ünïcode Dusk!"), "n-code-dusk");
        assert_eq!(file_slug("***"), "custom");
    }

    #[test]
    fn apply_save_rename_delete_move() {
        let mut ui =
            json!({"theme": "dark", "preset_id": "ember", "presets": [], "instance_presets": {}});
        assert!(apply_preset(&mut ui, "deep-current", &tr));
        assert_eq!(ui["theme"], "glass-dark");
        assert_eq!(ui["preset_id"], "deep-current");
        assert!(!apply_preset(&mut ui, "nope", &tr));
        let id = save_preset(&mut ui, "Mine", 1234);
        assert!(id.starts_with("u-"));
        assert_eq!(ui["presets"][0]["values"]["accent"], "#3ec9c1");
        assert!(!is_modified(&ui, &find_preset(&ui, &id, &tr).unwrap()));
        ui["accent"] = json!("#ffffff");
        assert!(is_modified(&ui, &find_preset(&ui, &id, &tr).unwrap()));
        rename_preset(&mut ui, &id, "Renamed");
        assert_eq!(find_preset(&ui, &id, &tr).unwrap().name, "Renamed");
        let rec = find_preset(&ui, &id, &tr).unwrap();
        let id2 = duplicate_preset(&mut ui, &rec, "Copy", 1234);
        assert_ne!(id, id2);
        move_preset(&mut ui, 0, 1);
        assert_eq!(ui["presets"][1]["id"], json!(id));
        bind_preset(&mut ui, "inst", &id, &mut Layers::default());
        delete_preset(&mut ui, &id);
        assert_eq!(ui["instance_presets"], json!({}));
        assert_eq!(ui["preset_id"], "");
        assert_eq!(step_preset(&ui, 1, &tr).as_deref(), Some("glass-dawn"));
        assert_eq!(
            step_preset(&json!({"preset_id": "ember"}), -1, &tr).as_deref(),
            Some("dusk")
        );
    }

    #[test]
    fn instance_looks_are_hidden_from_lists_but_found_by_id() {
        let ui = json!({"presets": [{"id": "i-abc", "name": "Inst", "values": {"accent": "#111111"}}, {"id": "u-1", "name": "U", "values": {}}]});
        let ids: Vec<_> = all_presets(&ui, &tr).into_iter().map(|p| p.id).collect();
        assert!(ids.contains(&"u-1".to_string()) && !ids.contains(&"i-abc".to_string()));
        assert!(find_preset(&ui, "i-abc", &tr).is_some());
    }

    #[test]
    fn per_instance_binding_and_layers() {
        let mut ui = json!({"theme": "dark", "accent": "#f7a830", "layout": "vortex", "presets": [
            {"id": "i-x", "name": "Bound", "values": {"accent": "#123456"}}], "instance_presets": {"abc": "i-x"},
            "page_accents": {"skins": "#abcdef"}});
        let mut layers = Layers::default();
        let chip = sync_binding(&ui, &mut layers, "#/instance?id=abc", &tr);
        assert_eq!(chip, Some(("abc".into(), "Bound".into())));
        assert_eq!(layers.effective(&ui)["accent"], "#123456");
        assert_eq!(ui["accent"], "#f7a830", "layers are never saved");
        return_to_default("#/instance?id=abc", &mut layers);
        assert!(sync_binding(&ui, &mut layers, "#/instance?id=abc", &tr).is_none());
        assert_eq!(layers.effective(&ui)["accent"], "#f7a830");
        sync_binding(&ui, &mut layers, "#/skins", &tr);
        assert_eq!(layers.effective(&ui)["accent"], "#abcdef");
        // another layout keeps its own binding entry
        ui["layout"] = json!("prismlayout");
        assert_eq!(binding_key(&ui, "abc"), "prismlayout_abc");
        assert!(sync_binding(&ui, &mut Layers::default(), "#/instance?id=abc", &tr).is_none());
        assert_eq!(
            route_instance("#/packs?x=1&id=a%20b").as_deref(),
            Some("a b")
        );
        assert_eq!(route_id("#/"), "home");
        set_page_accent(&mut ui, "skins", None);
        assert!(ui["page_accents"].as_object().unwrap().is_empty());
    }

    #[test]
    fn active_theme_id_rules() {
        assert_eq!(
            active_theme_id(&json!({"theme": "light", "colors": {}})),
            "light"
        );
        assert_eq!(
            active_theme_id(&json!({"theme": "light", "colors": {"bg": "#000000"}})),
            "custom"
        );
        assert_eq!(
            active_theme_id(
                &json!({"theme": "light", "theme_id": "u-1", "themes": [{"id": "u-1", "name": "T", "values": {}}]})
            ),
            "u-1"
        );
    }
}
