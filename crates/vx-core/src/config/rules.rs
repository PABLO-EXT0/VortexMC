//! Validators shared by the settings schema (core/config_rules.py and the config.py extras).
//! Each returns the clean value or an error message; messages are Python's, word for word.

use crate::pyjson;
use regex::Regex;
use serde_json::{Map, Value};
use std::sync::LazyLock;

pub const ONBOARDING_STEPS: &[&str] = &[
    "welcome", "look", "folder", "profile", "import", "instance", "done",
];
pub const NO_POSITION: i64 = -32768;
pub const LOCKED_TABS: &[&str] = &["home", "settings"];
pub const URL_MAX: usize = 200;
pub const SESSION_MAX_BYTES: usize = 3000;
pub const PALETTE_RECENT_MAX: usize = 6;
pub const SESSION_FILTER_KEYS: usize = 12;

macro_rules! re {
    ($name:ident, $pat:expr) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pat).unwrap());
    };
}
re!(TAB_ID, r"^[a-z][a-z0-9_-]{0,31}\z");
re!(APPEARANCE_ID, r"^[a-z0-9][a-z0-9_-]{0,63}\z");
re!(ACCENT_HEX, r"^#[0-9a-fA-F]{6}\z");
re!(
    COMMUNITY_URL,
    r"^https://[A-Za-z0-9.-]+(:\d{1,5})?(/[A-Za-z0-9._~%/?#=&+-]*)?\z"
);
re!(ROUTE, r"^/[a-z0-9/_-]{0,40}\z");
re!(SESSION_ID, r"^[A-Za-z0-9_.-]{0,64}\z");
re!(PALETTE_ID, r"^[a-z]{2,8}:[A-Za-z0-9_.-]{1,64}\z");

/// One settings rule. `Group` nodes live in the schema, not here.
#[derive(Debug, Clone, Copy)]
pub enum Rule {
    Enum(&'static [&'static str]),
    Bool,
    Text(usize),
    Int(i64, i64),
    TabIds,
    HiddenTabs,
    Session,
    PaletteRecent,
    /// A list of instance ids, each once.
    InstanceIds,
    CommunityUrl,
    AppearanceId,
    AppearanceName,
    AccentHex,
    /// Wallpaper blur in percent. Settings files and themes saved before 1.3.6 hold a level name instead.
    BlurPercent,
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
            Rule::BlurPercent => match x.as_str() {
                Some("off") => Ok(0.into()),
                Some("low") => Ok(25.into()),
                Some("medium") => Ok(56.into()),
                Some("high") => Ok(100.into()),
                _ => Rule::Int(0, 100).apply(x),
            },
            Rule::Enum(opts) => match x.as_str() {
                Some(s) if opts.contains(&s) => Ok(x.clone()),
                _ => Err(format!("must be one of: {}", opts.join(", "))),
            },
            Rule::Bool => x
                .as_bool()
                .map(Value::Bool)
                .ok_or_else(|| "must be true or false".into()),
            Rule::Text(max) => match x.as_str() {
                Some(s) if chars(s) <= max => Ok(Value::String(s.to_string())),
                _ => Err(format!("must be text of up to {max} characters")),
            },
            Rule::Int(lo, hi) => match is_int(x) {
                Some(i) if (lo as i128) <= i && i <= hi as i128 => Ok(x.clone()),
                _ => Err(format!("must be an integer from {lo} to {hi}")),
            },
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
            Rule::Session => session(x),
            Rule::PaletteRecent => palette_recent(x),
            Rule::InstanceIds => instance_ids(x),
            Rule::CommunityUrl => community_url(x),
            Rule::AppearanceId => x
                .as_str()
                .filter(|s| APPEARANCE_ID.is_match(s))
                .map(|_| x.clone())
                .ok_or_else(|| "must be an appearance id".into()),
            Rule::AppearanceName => x
                .as_str()
                .map(str::trim)
                .filter(|s| (1..=32).contains(&chars(s)) && !s.chars().any(char::is_control))
                .map(|s| Value::String(s.into()))
                .ok_or_else(|| "must be a name with 1 to 32 printable characters".into()),
            Rule::AccentHex => x
                .as_str()
                .filter(|s| ACCENT_HEX.is_match(s))
                .map(|s| Value::String(s.to_ascii_uppercase()))
                .ok_or_else(|| "must be a hex colour in #RRGGBB form".into()),
        }
    }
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

fn instance_ids(x: &Value) -> R {
    let list = x.as_array().filter(|l| l.len() <= 1000);
    let list = list.ok_or("must be a list of up to 1000 instance ids")?;
    let mut out: Vec<Value> = Vec::new();
    for v in list {
        if !v.as_str().is_some_and(|s| (1..=64).contains(&chars(s))) {
            return Err("unexpected instance id".into());
        }
        if !out.contains(v) {
            out.push(v.clone());
        }
    }
    Ok(Value::Array(out))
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

fn community_url(x: &Value) -> R {
    match x.as_str() {
        Some("") => Ok(x.clone()),
        Some(s) if chars(s) <= URL_MAX && COMMUNITY_URL.is_match(s) => Ok(x.clone()),
        _ => Err("must be an https link".into()),
    }
}
