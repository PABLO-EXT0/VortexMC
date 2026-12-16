//! Validators shared by the settings schema (core/config_rules.py, core/appearance_schema.py, the config.py extras).
//! Each returns the clean value or an error message; messages are Python's, word for word.

use crate::pyjson;
use regex::Regex;
use serde_json::{Map, Value};
use std::sync::LazyLock;

pub const COLOR_KEYS: &[&str] = &[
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
pub const ONBOARDING_STEPS: &[&str] = &[
    "welcome", "look", "folder", "profile", "import", "instance", "done",
];
pub const THEMES: &[&str] = &[
    "dark",
    "light",
    "amoled",
    "glass-dark",
    "glass-light",
    "high-contrast",
];
pub const NO_POSITION: i64 = -32768;
pub const FONTS: &[&str] = &[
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
pub const LOCKED_TABS: &[&str] = &["settings"];
pub const LAYOUTS: &[&str] = &[
    "vortex",
    "prismlayout",
    "xmcllayout",
    "critlayout",
    "leatherlayout",
];
pub const SURFACES: &[&str] = &["auto", "solid", "frosted", "glass"];
pub const SKIN_SOURCES: &[&str] = &["account", "custom", "flat"];
pub const TINT_SOURCES: &[&str] = &["off", "skin", "backdrop", "instance"];

pub const MAX_RECORDS: usize = 32;
pub const MAX_BINDINGS: usize = 256;
pub const NAME_MAX: usize = 60;
pub const URL_MAX: usize = 200;
pub const PRISM_GROUPS_MAX: usize = 64;
pub const PRISM_NOTE_MAX: usize = 8000;
pub const SESSION_MAX_BYTES: usize = 3000;
pub const PALETTE_RECENT_MAX: usize = 6;
pub const SESSION_FILTER_KEYS: usize = 12;
const PRISM_FLAGS: &[&str] = &["menubar", "statusbar_hidden", "edit_on_double_click"];

/// Settings that no longer exist; dropped silently wherever they appear.
pub const RETIRED: &[&str] = &[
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

macro_rules! re {
    ($name:ident, $pat:expr) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pat).unwrap());
    };
}
re!(HEX, r"^#[0-9a-fA-F]{6}\z");
pub(crate) static BACKGROUND_NAME_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-f0-9]{16}\.(png|jpg|webp|gif)\z").unwrap());
re!(TAB_ID, r"^[a-z][a-z0-9_-]{0,31}\z");
re!(RECORD_ID, r"^[a-z0-9][a-z0-9-]{0,39}\z");
re!(INSTANCE_ID, r"^[A-Za-z0-9_.-]{1,96}\z");
re!(
    COMMUNITY_URL,
    r"^https://[A-Za-z0-9.-]+(:\d{1,5})?(/[A-Za-z0-9._~%/?#=&+-]*)?\z"
);
re!(BAD_NAME, r"(?i)[\x00-\x1f\x7f<>{}]|://|url\(");
re!(
    INVISIBLE,
    "[\u{200b}-\u{200f}\u{202a}-\u{202e}\u{2066}-\u{2069}\u{feff}]"
);
re!(PAGE_ID, r"^[a-z][a-z-]{0,29}\z");
re!(ROUTE, r"^/[a-z0-9/_-]{0,40}\z");
re!(SESSION_ID, r"^[A-Za-z0-9_.-]{0,64}\z");
re!(PALETTE_ID, r"^[a-z]{2,8}:[A-Za-z0-9_.-]{1,64}\z");

pub fn background_name_ok(s: &str) -> bool {
    BACKGROUND_NAME_RE.is_match(s)
}

/// One settings rule. `Group` nodes live in the schema, not here.
#[derive(Debug, Clone, Copy)]
pub enum Rule {
    Enum(&'static [&'static str]),
    Bool,
    Int(i64, i64),
    Hex,
    Colors,
    TabIds,
    HiddenTabs,
    Background,
    Session,
    PaletteRecent,
    /// `_record_id`: "" allowed
    RecordId,
    /// `_record_id(x, empty=False)`
    RecordIdStrict,
    ThemeRecords,
    PresetRecords,
    Bindings,
    PageAccents,
    PrismLayout,
    CommunityUrl,
}

type R = Result<Value, String>;

fn is_int(v: &Value) -> Option<i128> {
    match v {
        Value::Number(n) if n.is_i64() => n.as_i64().map(i128::from),
        Value::Number(n) if n.is_u64() => n.as_u64().map(i128::from),
        _ => None,
    }
}

/// Python's `str(x)` for a JSON value (used where Python compares `str()` forms).
pub fn py_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "None".into(),
        Value::Bool(b) => if *b { "True" } else { "False" }.into(),
        Value::Number(n) => match is_int(v) {
            Some(i) => i.to_string(),
            None => pyjson::float_repr(n.as_f64().unwrap_or(0.0)),
        },
        other => pyjson::dumps(other, pyjson::Style::Default),
    }
}

fn chars(s: &str) -> usize {
    s.chars().count()
}

impl Rule {
    pub fn apply(&self, x: &Value) -> R {
        match *self {
            Rule::Enum(opts) => match x.as_str() {
                Some(s) if opts.contains(&s) => Ok(x.clone()),
                _ => Err(format!("must be one of: {}", opts.join(", "))),
            },
            Rule::Bool => x
                .as_bool()
                .map(Value::Bool)
                .ok_or_else(|| "must be true or false".into()),
            Rule::Int(lo, hi) => match is_int(x) {
                Some(i) if (lo as i128) <= i && i <= hi as i128 => Ok(x.clone()),
                _ => Err(format!("must be an integer from {lo} to {hi}")),
            },
            Rule::Hex => hex(x),
            Rule::Colors => colors(x),
            Rule::TabIds => tab_ids(x),
            Rule::HiddenTabs => {
                let ids = tab_ids(x)?;
                let locked: Vec<&str> = ids
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter_map(|t| t.as_str())
                    .filter(|t| LOCKED_TABS.contains(t))
                    .collect();
                if !locked.is_empty() {
                    return Err(format!("cannot hide: {}", locked.join(", ")));
                }
                Ok(ids)
            }
            Rule::Background => background(x),
            Rule::Session => session(x),
            Rule::PaletteRecent => palette_recent(x),
            Rule::RecordId => record_id(x, true),
            Rule::RecordIdStrict => record_id(x, false),
            Rule::ThemeRecords => records(x, THEME_RULES),
            Rule::PresetRecords => records(x, PRESET_RULES),
            Rule::Bindings => bindings(x),
            Rule::PageAccents => page_accents(x),
            Rule::PrismLayout => prismlayout(x),
            Rule::CommunityUrl => community_url(x),
        }
    }
}

pub fn hex(x: &Value) -> R {
    match x.as_str() {
        Some(s) if HEX.is_match(s) => Ok(Value::String(s.to_lowercase())),
        _ => Err("must be a color like #7c8cff".into()),
    }
}

fn colors(x: &Value) -> R {
    let m = x.as_object().ok_or("must be an object of color tokens")?;
    let mut unknown: Vec<&String> = m
        .keys()
        .filter(|k| !COLOR_KEYS.contains(&k.as_str()))
        .collect();
    unknown.sort();
    if !unknown.is_empty() {
        let names: Vec<&str> = unknown.iter().map(|s| s.as_str()).collect();
        return Err(format!("unknown color tokens: {}", names.join(", ")));
    }
    let mut out = Map::new();
    for (k, v) in m {
        out.insert(k.clone(), hex(v)?);
    }
    Ok(Value::Object(out))
}

fn tab_ids(x: &Value) -> R {
    let list = match x.as_array() {
        Some(l) if l.len() <= 32 => l,
        _ => return Err("must be a list of unique tab ids".into()),
    };
    let mut seen = std::collections::HashSet::new();
    for t in list {
        seen.insert(py_str(t));
    }
    if seen.len() != list.len() {
        return Err("must be a list of unique tab ids".into());
    }
    if !list
        .iter()
        .all(|t| t.as_str().is_some_and(|s| TAB_ID.is_match(s)))
    {
        return Err("contains an invalid tab id".into());
    }
    Ok(x.clone())
}

fn background(x: &Value) -> R {
    match x.as_str() {
        Some("") => Ok(x.clone()),
        Some(s) if BACKGROUND_NAME_RE.is_match(s) => Ok(x.clone()),
        _ => Err("must be a stored background file name".into()),
    }
}

fn session(x: &Value) -> R {
    let m = x.as_object().ok_or("must be an object")?;
    let mut out = Map::new();
    let route = m
        .get("route")
        .cloned()
        .unwrap_or(Value::String(String::new()));
    let ok_route = matches!(&route, Value::String(s) if s.is_empty() || ROUTE.is_match(s));
    if !ok_route {
        return Err("route must be a page path".into());
    }
    out.insert("route".into(), route);
    let scroll = m.get("scroll").cloned().unwrap_or(Value::from(0));
    let n = match &scroll {
        Value::Number(n) => n.as_f64().filter(|f| (0.0..=10_000_000.0).contains(f)),
        _ => None,
    }
    .ok_or("scroll must be a number")?;
    out.insert("scroll".into(), Value::from(n.trunc() as i64));
    for key in ["instance", "tab"] {
        let v = m.get(key).cloned().unwrap_or(Value::String(String::new()));
        match v.as_str() {
            Some(s) if SESSION_ID.is_match(s) => {}
            _ => return Err(format!("{key} must be a short id")),
        }
        out.insert(key.into(), v);
    }
    let q = m
        .get("query")
        .cloned()
        .unwrap_or(Value::String(String::new()));
    match q.as_str() {
        Some(s) if chars(s) <= 100 => {}
        _ => return Err("query must be text of up to 100 characters".into()),
    }
    out.insert("query".into(), q);
    let filters = m
        .get("filters")
        .cloned()
        .unwrap_or(Value::Object(Map::new()));
    let fm = match filters.as_object() {
        Some(f) if f.len() <= SESSION_FILTER_KEYS => f,
        _ => return Err("filters must be a small object".into()),
    };
    let mut clean = Map::new();
    for (k, v) in fm {
        let ok_v = matches!(v, Value::Bool(_))
            || is_int(v).is_some()
            || v.as_str().is_some_and(|s| chars(s) <= 64);
        if !SESSION_ID.is_match(k) || !ok_v {
            return Err("filters hold short text, numbers or true/false".into());
        }
        clean.insert(k.clone(), v.clone());
    }
    out.insert("filters".into(), Value::Object(clean));
    let out = Value::Object(out);
    if pyjson::dumps(&out, pyjson::Style::Default).len() > SESSION_MAX_BYTES {
        return Err("too large".into());
    }
    Ok(out)
}

fn palette_recent(x: &Value) -> R {
    let list = match x.as_array() {
        Some(l) if l.len() <= PALETTE_RECENT_MAX => l,
        _ => return Err(format!("up to {PALETTE_RECENT_MAX} ids")),
    };
    if !list
        .iter()
        .all(|v| v.as_str().is_some_and(|s| PALETTE_ID.is_match(s)))
    {
        return Err("unexpected palette id".into());
    }
    let mut out: Vec<Value> = Vec::new();
    for v in list {
        if !out.contains(v) {
            out.push(v.clone());
        }
    }
    Ok(Value::Array(out))
}

pub fn clean_name(x: &Value) -> Result<String, String> {
    let err = || format!("must be a plain name of up to {NAME_MAX} characters");
    let s = x.as_str().ok_or_else(err)?;
    let s = INVISIBLE.replace_all(s, "").into_owned();
    let stripped = s.trim();
    if !(0 < chars(stripped) && chars(stripped) <= NAME_MAX) || BAD_NAME.is_match(&s) {
        return Err(err());
    }
    Ok(stripped.to_string())
}

fn record_id(x: &Value, empty: bool) -> R {
    match x.as_str() {
        Some("") if empty => Ok(x.clone()),
        Some(s) if RECORD_ID.is_match(s) => Ok(x.clone()),
        _ => Err("must be a short id".into()),
    }
}

pub type Rules = &'static [(&'static str, Rule)];

/// What a theme decides (THEME_RULES), in Python's order.
pub const THEME_RULES: Rules = &[
    ("theme", Rule::Enum(THEMES)),
    ("accent", Rule::Hex),
    ("colors", Rule::Colors),
    ("density", Rule::Enum(&["comfortable", "compact"])),
    ("radius", Rule::Int(0, 24)),
    ("font", Rule::Enum(FONTS)),
    ("glass_intensity", Rule::Int(0, 100)),
    ("tint_hue", Rule::Int(0, 360)),
    ("tint_strength", Rule::Int(0, 100)),
    ("warmth", Rule::Int(-100, 100)),
    ("surface_style", Rule::Enum(SURFACES)),
    ("glass_blur", Rule::Int(-1, 40)),
    ("glass_opacity", Rule::Int(-1, 100)),
    ("glass_sat", Rule::Int(100, 240)),
    ("border_strength", Rule::Int(0, 100)),
    ("shadow_strength", Rule::Int(0, 200)),
    ("ui_scale", Rule::Int(80, 130)),
];

/// PRESET_RULES = THEME_RULES + these, in Python's order.
pub const PRESET_EXTRA: Rules = &[
    ("theme_id", Rule::RecordIdStrict),
    ("tint_auto", Rule::Enum(TINT_SOURCES)),
    ("bg_image", Rule::Background),
    ("wallpaper_custom", Rule::Bool),
    ("bg_blur", Rule::Int(0, 30)),
    ("bg_dim", Rule::Int(0, 90)),
    ("hero", Rule::Bool),
    ("hero_skin", Rule::Bool),
    ("sound", Rule::Bool),
    ("sound_volume", Rule::Int(0, 100)),
    ("skin_source", Rule::Enum(SKIN_SOURCES)),
    ("skin_file", Rule::Background),
    ("skin_variant", Rule::Enum(&["classic", "slim"])),
    ("cape_file", Rule::Background),
    ("flat_file", Rule::Background),
];

/// Marker: records check against THEME_RULES + PRESET_EXTRA.
pub const PRESET_RULES: Rules = &[];

fn find(rules: Rules, key: &str) -> Option<Rule> {
    let lookup = |r: Rules| r.iter().find(|(k, _)| *k == key).map(|(_, r)| *r);
    if std::ptr::eq(rules, PRESET_RULES) {
        lookup(THEME_RULES).or_else(|| lookup(PRESET_EXTRA))
    } else {
        lookup(rules)
    }
}

/// `check_values`: unknown keys are refused, retired ones dropped.
pub fn check_values(values: &Value, rules: Rules) -> R {
    let m = values.as_object().ok_or("must be an object of values")?;
    let kept: Vec<(&String, &Value)> = m
        .iter()
        .filter(|(k, _)| !RETIRED.contains(&k.as_str()))
        .collect();
    let mut unknown: Vec<&str> = kept
        .iter()
        .filter(|(k, _)| find(rules, k).is_none())
        .map(|(k, _)| k.as_str())
        .collect();
    unknown.sort();
    if !unknown.is_empty() {
        let joined = unknown.join(", ");
        return Err(format!(
            "unknown values: {}",
            joined.chars().take(200).collect::<String>()
        ));
    }
    let mut out = Map::new();
    for (k, v) in kept {
        out.insert(k.clone(), find(rules, k).unwrap().apply(v)?);
    }
    Ok(Value::Object(out))
}

fn records(x: &Value, rules: Rules) -> R {
    let list = match x.as_array() {
        Some(l) if l.len() <= MAX_RECORDS => l,
        _ => return Err(format!("must be a list of up to {MAX_RECORDS}")),
    };
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for item in list {
        let m = match item.as_object() {
            Some(m)
                if m.len() == 3 && ["id", "name", "values"].iter().all(|k| m.contains_key(*k)) =>
            {
                m
            }
            _ => return Err("each item needs an id, a name and values".into()),
        };
        let rid = record_id(&m["id"], false)?;
        if !seen.insert(rid.as_str().unwrap().to_string()) {
            return Err("ids must be unique".into());
        }
        let name = clean_name(&m["name"])?;
        let values = check_values(&m["values"], rules)?;
        let mut r = Map::new();
        r.insert("id".into(), rid);
        r.insert("name".into(), Value::String(name));
        r.insert("values".into(), values);
        out.push(Value::Object(r));
    }
    Ok(Value::Array(out))
}

fn bindings(x: &Value) -> R {
    let m = match x.as_object() {
        Some(m) if m.len() <= MAX_BINDINGS => m,
        _ => return Err(format!("must be an object of up to {MAX_BINDINGS} entries")),
    };
    for (k, v) in m {
        if !INSTANCE_ID.is_match(k) {
            return Err("contains an invalid instance id".into());
        }
        record_id(v, false)?;
    }
    Ok(x.clone())
}

fn page_accents(x: &Value) -> R {
    let m = match x.as_object() {
        Some(m) if m.len() <= MAX_RECORDS => m,
        _ => return Err(format!("must be an object of up to {MAX_RECORDS} entries")),
    };
    let mut out = Map::new();
    for (k, v) in m {
        if !PAGE_ID.is_match(k) {
            return Err("contains an invalid page id".into());
        }
        out.insert(k.clone(), hex(v)?);
    }
    Ok(Value::Object(out))
}

fn prismlayout(x: &Value) -> R {
    let m = x.as_object().ok_or("has an unknown key")?;
    let allowed =
        |k: &str| ["groups", "collapsed", "notes"].contains(&k) || PRISM_FLAGS.contains(&k);
    if m.keys().any(|k| !allowed(k)) {
        return Err("has an unknown key".into());
    }
    let empty_obj = Value::Object(Map::new());
    let empty_list = Value::Array(vec![]);
    let groups = m.get("groups").unwrap_or(&empty_obj);
    let collapsed = m.get("collapsed").unwrap_or(&empty_list);
    let notes = m.get("notes").unwrap_or(&empty_obj);
    let groups = match groups.as_object() {
        Some(g) if g.len() <= PRISM_GROUPS_MAX => g,
        _ => return Err(format!("up to {PRISM_GROUPS_MAX} groups")),
    };
    let collapsed = match collapsed.as_array() {
        Some(c) if c.len() <= PRISM_GROUPS_MAX => c,
        _ => return Err(format!("up to {PRISM_GROUPS_MAX} collapsed groups")),
    };
    let notes = match notes.as_object() {
        Some(n) if n.len() <= MAX_BINDINGS => n,
        _ => return Err(format!("up to {MAX_BINDINGS} notes")),
    };
    let mut col = Vec::new();
    for n in collapsed {
        col.push(if n.as_str() == Some("") {
            n.clone()
        } else {
            Value::String(clean_name(n)?)
        });
    }
    let mut out_groups = Map::new();
    for (name, ids) in groups {
        let ok = ids.as_array().is_some_and(|l| {
            l.len() <= MAX_BINDINGS
                && l.iter()
                    .all(|i| i.as_str().is_some_and(|s| INSTANCE_ID.is_match(s)))
        });
        if !ok {
            return Err("a group holds an invalid instance id".into());
        }
        let mut uniq: Vec<Value> = Vec::new();
        for i in ids.as_array().unwrap() {
            if !uniq.contains(i) {
                uniq.push(i.clone());
            }
        }
        out_groups.insert(
            clean_name(&Value::String(name.clone()))?,
            Value::Array(uniq),
        );
    }
    let mut out_notes = Map::new();
    for (iid, text) in notes {
        let ok =
            INSTANCE_ID.is_match(iid) && text.as_str().is_some_and(|t| chars(t) <= PRISM_NOTE_MAX);
        if !ok {
            return Err("contains an invalid note".into());
        }
        out_notes.insert(iid.clone(), text.clone());
    }
    let mut out = Map::new();
    out.insert("groups".into(), Value::Object(out_groups));
    out.insert("collapsed".into(), Value::Array(col));
    out.insert("notes".into(), Value::Object(out_notes));
    for flag in PRISM_FLAGS {
        if let Some(v) = m.get(*flag) {
            out.insert((*flag).into(), Rule::Bool.apply(v)?);
        }
    }
    Ok(Value::Object(out))
}

fn community_url(x: &Value) -> R {
    match x.as_str() {
        Some("") => Ok(x.clone()),
        Some(s) if chars(s) <= URL_MAX && COMMUNITY_URL.is_match(s) => Ok(x.clone()),
        _ => Err("must be an https link".into()),
    }
}
