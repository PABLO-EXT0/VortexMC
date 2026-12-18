//! health_rules/base.py: what every rule receives (`Ctx`, `Mod`) and the one way a finding is built.

use serde_json::{json, Value};
use sha1::{Digest, Sha1};
use std::collections::HashMap;
use vx_content::content::types::loader_pref;
use vx_content::mods::meta::pick;

pub const RANK: [(&str, u8); 3] = [("red", 0), ("amber", 1), ("blue", 2)];

pub fn rank(sev: &str) -> u8 {
    RANK.iter()
        .find(|(k, _)| *k == sev)
        .map(|(_, v)| *v)
        .unwrap_or(9)
}

/// Seriousness for ignores: blue 0, amber 1, red 2. An unknown severity counts as worst, so it is never hidden.
pub fn severity_level(sev: &str) -> u8 {
    match sev {
        "blue" => 0,
        "amber" => 1,
        "red" => 2,
        _ => 3,
    }
}

pub fn loader_name(loader: &str) -> String {
    match loader {
        "fabric" => "Fabric".into(),
        "quilt" => "Quilt".into(),
        "forge" => "Forge".into(),
        "neoforge" => "NeoForge".into(),
        "" => "vanilla".into(),
        o => {
            let mut c = o.chars();
            c.next()
                .map(|f| f.to_uppercase().collect::<String>() + &c.as_str().to_lowercase())
                .unwrap_or_default()
        }
    }
}

#[derive(Clone, Debug)]
pub struct Mod {
    /// "mods/x.jar", always the turned-on name
    pub path: String,
    pub file: String,
    pub enabled: bool,
    pub size: u64,
    pub mtime: f64,
    pub sha1: String,
    /// loader -> metadata (modmeta)
    pub variants: Value,
    pub error: Option<String>,
    /// what VortexMC recorded when it installed this file
    pub entry: Value,
}

impl Mod {
    pub fn meta(&self, accepted: &[&str]) -> Option<&Value> {
        if self.variants.as_object().is_none_or(|o| o.is_empty()) {
            None
        } else {
            pick(&self.variants, accepted)
        }
    }

    pub fn title(&self) -> String {
        let first = self.variants.as_object().and_then(|o| o.values().next());
        let name = first
            .and_then(|m| m["name"].as_str())
            .filter(|s| !s.is_empty());
        let entry = self.entry["title"].as_str().filter(|s| !s.is_empty());
        name.or(entry).map(String::from).unwrap_or_else(|| {
            let f = self.file.strip_suffix(".disabled").unwrap_or(&self.file);
            f.strip_suffix(".jar").unwrap_or(f).to_string()
        })
    }

    pub fn from_json(v: &Value) -> Mod {
        Mod {
            path: v["path"].as_str().unwrap_or("").into(),
            file: v["file"].as_str().unwrap_or("").into(),
            enabled: v["enabled"] == true,
            size: v["size"].as_u64().unwrap_or(0),
            mtime: v["mtime"].as_f64().unwrap_or(0.0),
            sha1: v["sha1"].as_str().unwrap_or("").into(),
            variants: if v["variants"].is_object() {
                v["variants"].clone()
            } else {
                json!({})
            },
            error: v["error"].as_str().map(String::from),
            entry: if v["entry"].is_object() {
                v["entry"].clone()
            } else {
                json!({})
            },
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Ctx {
    pub instance: Value,
    pub mc: String,
    pub loader: String,
    pub loader_version: String,
    pub mods: Vec<Mod>,
    pub version_meta: Option<Value>,
    /// what Mojang's version JSON (or the fallback table) asks for
    pub java_required: Option<i64>,
    /// the instance's own Java, probed; None = VortexMC picks one
    pub java_info: Option<Value>,
    /// a Java path is set and does not run
    pub java_failed: bool,
    pub system_mb: Option<i64>,
    pub crashes: Vec<Value>,
    /// Modrinth version id -> project ids it declares incompatible
    pub remote: HashMap<String, Vec<String>>,
    /// repair.local_state
    pub files: Option<Value>,
    /// path -> cached per-jar findings (mcloader, sides)
    pub per_mod: HashMap<String, Vec<Value>>,
    pub horizon: bool,
    /// Horizon: {id, horizon, hooks} of each native mod turned on
    pub native_mods: Vec<Value>,
    /// Horizon: a turned-on native mod that cannot be read
    pub native_error: String,
    /// Horizon: {rows, status, requires}
    pub horizon_facts: Value,
}

impl Ctx {
    pub fn accepted(&self) -> Vec<&'static str> {
        loader_pref(&self.loader)
    }
    pub fn enabled(&self) -> Vec<&Mod> {
        self.mods.iter().filter(|m| m.enabled).collect()
    }
    /// The Java the game will run with: the instance's own, else the one Mojang asks for.
    pub fn java_major(&self) -> Option<i64> {
        match &self.java_info {
            Some(j) => j["major"].as_i64(),
            None => self.java_required,
        }
    }
    pub fn memory_mb(&self) -> i64 {
        self.instance["memory_mb"].as_i64().unwrap_or(4096)
    }

    pub fn from_json(v: &Value) -> Ctx {
        let remote = v["remote"]
            .as_object()
            .map(|o| {
                o.iter()
                    .map(|(k, x)| {
                        (
                            k.clone(),
                            x.as_array()
                                .into_iter()
                                .flatten()
                                .filter_map(|s| s.as_str().map(String::from))
                                .collect(),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        Ctx {
            instance: v["instance"].clone(),
            mc: v["mc"].as_str().unwrap_or("").into(),
            loader: v["loader"].as_str().unwrap_or("").into(),
            loader_version: v["loader_version"].as_str().unwrap_or("").into(),
            mods: v["mods"]
                .as_array()
                .into_iter()
                .flatten()
                .map(Mod::from_json)
                .collect(),
            version_meta: v.get("version_meta").filter(|x| !x.is_null()).cloned(),
            java_required: v["java_required"].as_i64(),
            java_info: v.get("java_info").filter(|x| !x.is_null()).cloned(),
            java_failed: v["java_failed"] == true,
            system_mb: v["system_mb"].as_i64(),
            crashes: v["crashes"].as_array().cloned().unwrap_or_default(),
            remote,
            files: v.get("files").filter(|x| !x.is_null()).cloned(),
            per_mod: HashMap::new(),
            horizon: v["horizon"] == true,
            native_mods: v["native_mods"].as_array().cloned().unwrap_or_default(),
            native_error: v["native_error"].as_str().unwrap_or("").into(),
            horizon_facts: v.get("horizon_facts").cloned().unwrap_or(Value::Null),
        }
    }
}

/// One health rule: a small module with `run`; rules that look at a single jar also implement `check_mod`, whose results
/// the engine caches per file hash.
pub trait Rule: Send + Sync {
    fn id(&self) -> &'static str;
    fn run(&self, ctx: &Ctx) -> Vec<Value>;
    fn check_mod(
        &self,
        _m: &Mod,
        _mc: &str,
        _loader: &str,
        _lv: &str,
        _accepted: &[&str],
    ) -> Vec<Value> {
        vec![]
    }
}

pub struct Opts<'a> {
    pub mods: &'a [&'a Mod],
    pub evidence: &'a str,
    pub fixes: Vec<Value>,
    pub key: &'a str,
}

/// The id is stable for the same rule, mods and `key`, so an ignore survives a re-check.
pub fn finding(rule_id: &str, severity: &str, title: &str, detail: &str, o: Opts) -> Value {
    let mut paths: Vec<&str> = o.mods.iter().map(|m| m.path.as_str()).collect();
    paths.sort();
    let digest = hex::encode(Sha1::digest(
        format!("{rule_id}|{}|{}", o.key, paths.join(",")).as_bytes(),
    ))[..12]
        .to_string();
    json!({"id": digest, "severity": severity, "rule_id": rule_id, "title": title, "detail": detail,
        "mods_involved": o.mods.iter().take(12).map(|m| json!({"path": m.path, "title": m.title()})).collect::<Vec<_>>(),
        "evidence": o.evidence, "fixes": o.fixes})
}

pub fn simple<'a>(mods: &'a [&'a Mod], fixes: Vec<Value>, key: &'a str) -> Opts<'a> {
    Opts {
        mods,
        evidence: "declared",
        fixes,
        key,
    }
}

pub fn disable(mods: &[&Mod], label: &str) -> Value {
    let names = mods
        .iter()
        .map(|m| m.title())
        .collect::<Vec<_>>()
        .join(", ");
    let label = if !label.is_empty() {
        label.to_string()
    } else if names.chars().count() < 40 {
        format!("Turn off {names}")
    } else {
        format!("Turn off {} mods", mods.len())
    };
    json!({"type": "disable", "label": label, "paths": mods.iter().map(|m| m.path.clone()).collect::<Vec<_>>()})
}

pub fn enable(mods: &[&Mod]) -> Value {
    let label: String = format!(
        "Turn on {}",
        mods.iter()
            .map(|m| m.title())
            .collect::<Vec<_>>()
            .join(", ")
    )
    .chars()
    .take(60)
    .collect();
    json!({"type": "enable", "label": label, "paths": mods.iter().map(|m| m.path.clone()).collect::<Vec<_>>()})
}
