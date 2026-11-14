//! import_formats.py: what another launcher's files say about an instance. Pure: text and values in, a `Mapped` out,
//! nothing touches the disk. Every value read here is untrusted.

use regex::Regex;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::LazyLock;
use vx_content::textconfig::splitlines;
use vx_core::bridge::truthy;
use vx_game::instances::{MEMORY_RANGE, SIZE_RANGE};
use vx_game::launch::command::split_args;
use vx_game::loaders::py_str;

pub const MAX_ARGS: usize = 4000;
const COMMAND_KEYS: [&str; 3] = ["PreLaunchCommand", "WrapperCommand", "PostExitCommand"];
const MMC_LOADERS: [(&str, &str); 4] = [
    ("net.fabricmc.fabric-loader", "fabric"),
    ("org.quiltmc.quilt-loader", "quilt"),
    ("net.minecraftforge", "forge"),
    ("net.neoforged", "neoforge"),
];
const MMC_UNSUPPORTED: [(&str, &str); 3] = [
    ("com.mumfrey.liteloader", "LiteLoader"),
    ("com.cleanroommc", "Cleanroom"),
    ("net.legacyfabric.fabric-loader", "Legacy Fabric"),
];
const MMC_PLAIN: [&str; 6] = [
    "net.minecraft",
    "org.lwjgl",
    "org.lwjgl3",
    "net.fabricmc.intermediary",
    "org.quiltmc.hashed",
    "net.java.dev.jna",
];
const LIB_LOADERS: [(&str, &str); 6] = [
    ("net.fabricmc:fabric-loader", "fabric"),
    ("org.quiltmc:quilt-loader", "quilt"),
    ("net.neoforged:neoforge", "neoforge"),
    ("net.neoforged:forge", "neoforge"),
    ("net.minecraftforge:forge", "forge"),
    ("net.minecraftforge:fmlloader", "forge"),
];
const LIB_UNSUPPORTED: [(&str, &str); 3] = [
    ("optifine:optifine", "OptiFine"),
    ("com.mumfrey:liteloader", "LiteLoader"),
    ("com.cleanroommc:cleanroom", "Cleanroom"),
];

static ID_PATTERNS: LazyLock<Vec<(Regex, &'static str)>> = LazyLock::new(|| {
    vec![
        (
            Regex::new(r"^fabric-loader-(?P<lv>[^-]+)-(?P<mc>.+)$").unwrap(),
            "fabric",
        ),
        (
            Regex::new(r"^quilt-loader-(?P<lv>[^-]+)-(?P<mc>.+)$").unwrap(),
            "quilt",
        ),
        (Regex::new(r"^neoforge-(?P<lv>.+)$").unwrap(), "neoforge"),
        (
            Regex::new(r"(?i)^(?P<mc>\d[\w.]*)-forge-?(?P<lv>[\w.]+)$").unwrap(),
            "forge",
        ),
    ]
});
static MEMORY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^-xmx(\d+)([kmg]?)$").unwrap());

pub fn chars(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// What a source says about an instance (Python's `mapped` dict).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mapped {
    pub name: String,
    pub mc_version: String,
    pub latest: String,
    pub loader: String,
    pub loader_version: String,
    pub memory_mb: i64,
    pub width: i64,
    pub height: i64,
    pub jvm_args: String,
    pub java_path: String,
    pub commands: Vec<(String, String)>,
    pub unsupported: Vec<String>,
}

impl Mapped {
    pub fn to_value(&self) -> Value {
        json!({"name": self.name, "mc_version": self.mc_version, "latest": self.latest, "loader": self.loader,
            "loader_version": self.loader_version, "memory_mb": self.memory_mb, "width": self.width, "height": self.height,
            "jvm_args": self.jvm_args, "java_path": self.java_path,
            "commands": self.commands.iter().map(|(n, v)| json!({"name": n, "value": v})).collect::<Vec<_>>(),
            "unsupported": self.unsupported})
    }
}

pub fn blank() -> Mapped {
    Mapped::default()
}

fn unescape(value: &str) -> String {
    let mut out = String::new();
    let mut it = value.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\\' && it.peek().is_some() {
            let n = it.next().unwrap();
            out.push(match n {
                'n' => '\n',
                't' => '\t',
                'r' => '\r',
                other => other,
            });
        } else {
            out.push(c);
        }
    }
    out
}

/// instance.cfg is `key=value` lines, perhaps under [General]. Only short values are kept.
pub fn parse_cfg(text: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for line in splitlines(text, false).into_iter().take(500) {
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        if line.trim_start().starts_with(['#', ';', '[']) {
            continue;
        }
        let v = v.trim();
        let vc: Vec<char> = v.chars().collect();
        let quoted = vc.len() >= 2 && vc[0] == '"' && vc[vc.len() - 1] == '"';
        let inner: String = if quoted {
            vc[1..vc.len() - 1].iter().collect()
        } else {
            v.to_string()
        };
        out.insert(chars(k.trim(), 40), chars(&unescape(&inner), MAX_ARGS + 1));
    }
    out
}

fn on(cfg: &HashMap<String, String>, key: &str) -> bool {
    cfg.get(key)
        .is_some_and(|v| v.trim().eq_ignore_ascii_case("true"))
}

fn digits(s: &str) -> Option<i64> {
    (!s.is_empty() && s.chars().all(|c| c.is_ascii_digit()))
        .then(|| s.parse::<i64>().unwrap_or(i64::MAX))
}

fn as_int(v: &Value) -> Option<i64> {
    match v {
        Value::String(s) => digits(s),
        Value::Number(n) if !n.is_f64() => n.as_i64(),
        _ => None,
    }
}

/// A window size only if VortexMC could store it; anything else means "use the default".
fn size(v: &Value) -> i64 {
    as_int(v)
        .filter(|n| (SIZE_RANGE.0..=SIZE_RANGE.1).contains(n))
        .unwrap_or(0)
}

fn memory(v: &Value) -> i64 {
    as_int(v)
        .filter(|n| (MEMORY_RANGE.0..=MEMORY_RANGE.1).contains(n))
        .unwrap_or(0)
}

/// (megabytes from -Xmx, the arguments without -Xmx/-Xms). VortexMC sets memory itself, so they must not be doubled.
pub fn memory_from_args(text: &str) -> (i64, String) {
    let Ok(words) = split_args(text) else {
        return (0, text.trim().to_string());
    };
    let (mut mb, mut kept) = (0i64, Vec::new());
    for word in words {
        if let Some(m) = MEMORY.captures(&word) {
            let n: f64 = m[1].parse().unwrap_or(f64::MAX);
            let unit = match m[2].to_lowercase().as_str() {
                "k" => 1.0 / 1024.0,
                "m" => 1.0,
                "g" => 1024.0,
                _ => 1.0 / (1024.0 * 1024.0),
            };
            mb = (n * unit) as i64;
        } else if !word.to_lowercase().starts_with("-xms") {
            kept.push(word);
        }
    }
    let rest = kept
        .iter()
        .map(|w| {
            if w.contains(' ') {
                format!("\"{w}\"")
            } else {
                w.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    (mb, rest)
}

fn pack_components(pack: &Value) -> Vec<&Map<String, Value>> {
    let Some(o) = pack.as_object() else {
        return vec![];
    };
    // Python: `pack.get("formatVersion", 1) != 1`, and True == 1.0 == 1
    let fv_ok = match o.get("formatVersion") {
        None => true,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64() == Some(1.0),
        _ => false,
    };
    let Some(list) = o
        .get("components")
        .and_then(Value::as_array)
        .filter(|_| fv_ok)
    else {
        return vec![];
    };
    list.iter()
        .filter_map(Value::as_object)
        .filter(|c| {
            c.get("uid").is_some_and(Value::is_string) && !c.get("disabled").is_some_and(truthy)
        })
        .collect()
}

/// An instance from mmc-pack.json + instance.cfg.
pub fn map_mmc(pack: &Value, cfg: &HashMap<String, String>) -> Mapped {
    let mut out = blank();
    for c in pack_components(pack) {
        let uid = c["uid"].as_str().unwrap();
        let ver = ["version", "cachedVersion"]
            .iter()
            .filter_map(|k| c.get(*k))
            .find(|v| truthy(v));
        let ver = ver.and_then(Value::as_str).unwrap_or("").to_string();
        if uid == "net.minecraft" {
            out.mc_version = ver;
        } else if let Some((_, l)) = MMC_LOADERS.iter().find(|(u, _)| *u == uid) {
            out.loader = (*l).into();
            out.loader_version = ver;
        } else if let Some((_, label)) = MMC_UNSUPPORTED.iter().find(|(u, _)| *u == uid) {
            out.unsupported.push((*label).into());
        } else if !MMC_PLAIN.contains(&uid) && !c.get("dependencyOnly").is_some_and(truthy) {
            let shown = c
                .get("cachedName")
                .filter(|v| truthy(v))
                .map(py_str)
                .unwrap_or_else(|| uid.to_string());
            out.unsupported.push(chars(&shown, 60));
        }
    }
    let get = |k: &str| cfg.get(k).cloned().unwrap_or_default();
    out.name = chars(&get("name"), 64);
    if on(cfg, "OverrideJavaArgs") {
        out.jvm_args = get("JvmArgs").trim().into();
    }
    if on(cfg, "OverrideJavaLocation") {
        out.java_path = get("JavaPath").trim().into();
    }
    if on(cfg, "OverrideMemory") {
        out.memory_mb = memory(&json!(get("MaxMemAlloc")));
    }
    if on(cfg, "OverrideWindow") {
        out.width = size(&json!(get("MinecraftWinWidth")));
        out.height = size(&json!(get("MinecraftWinHeight")));
    }
    out.commands = COMMAND_KEYS
        .iter()
        .filter(|k| cfg.get(**k).is_some_and(|v| !v.is_empty()))
        .map(|k| ((*k).to_string(), chars(&cfg[*k], 200)))
        .collect();
    out
}

/// Forge names itself `1.20.1-47.3.0` in version files and `47.3.0` everywhere else, old builds also with a -1.7.10 tail.
fn strip_forge(version: &str, mc: &str) -> String {
    let v = if !mc.is_empty() && version.starts_with(&format!("{mc}-")) {
        &version[mc.len() + 1..]
    } else {
        version
    };
    let tail = format!("-{mc}");
    if !mc.is_empty() && v.ends_with(&tail) {
        v[..v.len() - tail.len()].to_string()
    } else {
        v.to_string()
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct LoaderFacts {
    pub mc_version: String,
    pub loader: String,
    pub loader_version: String,
    pub unsupported: Vec<String>,
}

/// {mc_version, loader, loader_version, unsupported} from a version id. `read(id)` gives that version's JSON or None
/// (it may not be on disk, and every value in it is untrusted). inheritsFrom is walked a few steps, never in a loop.
pub fn read_loader(version_id: &str, read: &dyn Fn(&str) -> Option<Value>) -> LoaderFacts {
    let mut out = LoaderFacts::default();
    let (mut current, mut seen, mut libraries): (String, Vec<String>, Vec<String>) =
        (version_id.to_string(), vec![], vec![]);
    while !current.is_empty() && !seen.contains(&current) && seen.len() < 4 {
        seen.push(current.clone());
        let Some(data) = read(&current).filter(Value::is_object) else {
            break;
        };
        if let Some(libs) = data["libraries"].as_array() {
            libraries.extend(
                libs.iter()
                    .take(2000)
                    .filter_map(|x| x["name"].as_str())
                    .map(String::from),
            );
        }
        match data["inheritsFrom"].as_str().filter(|p| !p.is_empty()) {
            None => {
                out.mc_version = data["jar"]
                    .as_str()
                    .filter(|j| !j.is_empty())
                    .unwrap_or(&current)
                    .to_string();
                break;
            }
            Some(parent) => {
                out.mc_version = parent.to_string();
                current = parent.to_string();
            }
        }
    }
    for name in &libraries {
        let parts: Vec<&str> = name.split(':').collect();
        if parts.len() < 3 {
            continue;
        }
        let key = format!("{}:{}", parts[0], parts[1]);
        if let Some((_, label)) = LIB_UNSUPPORTED
            .iter()
            .find(|(k, _)| *k == key.to_lowercase())
        {
            if !out.unsupported.iter().any(|u| u == label) {
                out.unsupported.push((*label).into());
            }
        } else if out.loader.is_empty() {
            if let Some((_, l)) = LIB_LOADERS.iter().find(|(k, _)| *k == key) {
                out.loader = (*l).into();
                out.loader_version = parts[2].into();
            }
        }
    }
    if out.loader.is_empty() {
        for (pattern, loader) in ID_PATTERNS.iter() {
            if let Some(m) = pattern.captures(version_id) {
                out.loader = (*loader).into();
                out.loader_version = m["lv"].into();
                if out.mc_version.is_empty() {
                    out.mc_version = m
                        .name("mc")
                        .map(|x| x.as_str().to_string())
                        .unwrap_or_default();
                }
                break;
            }
        }
    }
    if out.loader == "forge" || out.loader == "neoforge" {
        out.loader_version = strip_forge(&out.loader_version, &out.mc_version);
    }
    if out.mc_version.is_empty() && !ID_PATTERNS.iter().any(|(p, _)| p.is_match(version_id)) {
        out.mc_version = version_id.to_string(); // a plain id such as 1.21.1 that was never played from here
    }
    out
}

/// An installation from launcher_profiles.json, or None when the entry is unusable.
pub fn map_profile(profile: &Value, read: &dyn Fn(&str) -> Option<Value>) -> Option<Mapped> {
    let last = profile
        .as_object()?
        .get("lastVersionId")?
        .as_str()
        .filter(|s| !s.is_empty())?;
    let version_id = chars(last.trim(), 120);
    let mut out = blank();
    let latest = |s: &str| match s {
        "latest-release" => Some("release"),
        "latest-snapshot" => Some("snapshot"),
        _ => None,
    };
    let kind = latest(&version_id).or_else(|| latest(&py_str(&profile["type"])));
    out.name = profile["name"]
        .as_str()
        .map(|n| chars(n.trim(), 64))
        .unwrap_or_default();
    if let Some(k) = kind {
        out.latest = k.into();
    } else {
        let f = read_loader(&version_id, read);
        out.mc_version = f.mc_version;
        out.loader = f.loader;
        out.loader_version = f.loader_version;
        out.unsupported = f.unsupported;
    }
    if let Some(args) = profile["javaArgs"]
        .as_str()
        .filter(|a| !a.trim().is_empty())
    {
        let (mb, rest) = memory_from_args(&chars(args, MAX_ARGS + 1));
        out.memory_mb = memory(&json!(mb));
        out.jvm_args = rest;
    }
    out.java_path = profile["javaDir"]
        .as_str()
        .map(|j| chars(j.trim(), 1024))
        .unwrap_or_default();
    if let Some(r) = profile["resolution"].as_object() {
        out.width = size(r.get("width").unwrap_or(&Value::Null));
        out.height = size(r.get("height").unwrap_or(&Value::Null));
    }
    Some(out)
}

/// The `profiles` map of launcher_profiles.json; the rest of the file is dropped at once. Bad JSON gives nothing.
pub fn read_profiles(text: &str) -> Vec<(String, Value)> {
    let Ok(data) = serde_json::from_str::<Value>(text) else {
        return vec![];
    };
    let Some(profiles) = data.get("profiles").and_then(Value::as_object) else {
        return vec![];
    };
    let mut out: Vec<(String, Value)> = Vec::new();
    for (k, v) in profiles.iter().take(200).filter(|(_, v)| v.is_object()) {
        let key = chars(k, 64);
        match out.iter_mut().find(|(have, _)| *have == key) {
            Some(slot) => slot.1 = v.clone(),
            None => out.push((key, v.clone())),
        }
    }
    out
}
