//! services/modmeta.py: read what a mod jar says about itself (Fabric, Quilt, Forge, NeoForge) without extracting
//! anything. A jar is untrusted: only a few fixed members are opened, each read is size-capped (the cap is on the bytes
//! actually read), and every string that comes out is length-limited and shape-checked.
//!
//! meta shape: {loader, id, ids, version, name, depends, breaks, client_only, needs [{id, range}],
//!              incompat [{id, range, hard}], side}. Ranges are kept as written.

use regex::Regex;
use serde_json::{json, Map, Value};
use std::io::{Cursor, Read, Seek};
use std::path::Path;
use std::sync::LazyLock;
use vx_core::security::open_jar;
use zip::ZipArchive;

pub const MAX_META: u64 = 1 << 20;
pub const MAX_NESTED: u64 = 8 << 20;
pub const MAX_NESTED_COUNT: usize = 100;
pub const MAX_NESTED_TOTAL: u64 = 32 << 20;
const NESTED_DIRS: [&str; 2] = ["META-INF/jars/", "META-INF/jarjar/"];
static ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z0-9_.\-]{1,100}$").unwrap());
/// Provided by the game or the loader, never a separate mod file.
pub const PLATFORM: [&str; 10] = [
    "minecraft",
    "java",
    "fabricloader",
    "fabric-loader",
    "quilt_loader",
    "quilt-loader",
    "forge",
    "neoforge",
    "fml",
    "javafml",
];

fn text(v: &Value, limit: usize) -> String {
    v.as_str()
        .map(|s| s.trim().chars().take(limit).collect())
        .unwrap_or_default()
}

fn id(v: &Value) -> Option<String> {
    v.as_str().filter(|s| ID.is_match(s)).map(String::from)
}

/// Ids from a list of strings or {id: ...} objects, or the keys of a dict.
fn ids(items: &Value) -> Vec<String> {
    let list: Vec<Value> = match items {
        Value::Object(o) => o.keys().map(|k| json!(k)).collect(),
        Value::Array(a) => a.clone(),
        _ => vec![],
    };
    list.iter()
        .filter_map(|it| id(if it.is_object() { &it["id"] } else { it }))
        .take(200)
        .collect()
}

/// A version range as written: one string or a short list of strings, each length-limited. "*" when absent.
fn spec(v: &Value) -> Value {
    match v {
        Value::String(s) => {
            let t: String = s.trim().chars().take(80).collect();
            json!(if t.is_empty() { "*".to_string() } else { t })
        }
        Value::Array(a) => {
            let out: Vec<String> = a
                .iter()
                .filter_map(|x| x.as_str())
                .filter(|x| !x.trim().is_empty())
                .map(|x| x.trim().chars().take(80).collect())
                .take(20)
                .collect();
            if out.is_empty() {
                json!("*")
            } else {
                json!(out)
            }
        }
        _ => json!("*"),
    }
}

/// [{id, range}] from {id: range}, or from a list of ids / {id, <key>} objects.
fn pairs(items: &Value, key: &str) -> Vec<Value> {
    let list: Vec<Value> = match items {
        Value::Object(o) => o.iter().map(|(k, v)| json!({"id": k, key: v})).collect(),
        Value::Array(a) => a.clone(),
        _ => vec![],
    };
    list.iter().filter_map(|it| {
        let mid = id(if it.is_object() { &it["id"] } else { it })?;
        Some(json!({"id": mid, "range": spec(if it.is_object() { &it[key] } else { &Value::Null })}))
    }).take(200).collect()
}

pub(crate) fn read<R: Read + Seek>(
    zf: &mut ZipArchive<R>,
    name: &str,
    limit: u64,
) -> Option<Vec<u8>> {
    let mut f = zf.by_name(name).ok()?;
    let mut data = Vec::new();
    (&mut f).take(limit + 1).read_to_end(&mut data).ok()?;
    if data.len() as u64 > limit {
        None
    } else {
        Some(data)
    }
}

fn strip_bom(d: &[u8]) -> &[u8] {
    d.strip_prefix(b"\xef\xbb\xbf").unwrap_or(d)
}

pub(crate) fn json_of<R: Read + Seek>(zf: &mut ZipArchive<R>, name: &str) -> Option<Value> {
    let data = read(zf, name, MAX_META)?;
    let v: Value = serde_json::from_slice(strip_bom(&data)).ok()?;
    v.is_object().then_some(v)
}

pub(crate) fn toml_of<R: Read + Seek>(zf: &mut ZipArchive<R>, name: &str) -> Option<Value> {
    let data = read(zf, name, MAX_META)?;
    toml::from_str::<Value>(std::str::from_utf8(strip_bom(&data)).ok()?).ok()
}

fn flag(extra: &mut Vec<Value>, items: Vec<Value>, hard: bool) {
    for mut x in items {
        x["hard"] = json!(hard);
        extra.push(x)
    }
}

fn with_nested<R: Read + Seek>(zf: &mut ZipArchive<R>, mut ids: Vec<String>) -> Vec<String> {
    for n in nested_ids(zf) {
        if !ids.contains(&n) {
            ids.push(n)
        }
    }
    ids
}

fn fabric<R: Read + Seek>(zf: &mut ZipArchive<R>) -> Option<Value> {
    let d = json_of(zf, "fabric.mod.json")?;
    let mid = id(&d["id"])?;
    let all = with_nested(zf, [vec![mid.clone()], ids(&d["provides"])].concat());
    let env = d["environment"].as_str();
    let (hard, soft) = (
        pairs(&d["breaks"], "range"),
        pairs(&d["conflicts"], "range"),
    );
    let mut incompat = vec![];
    flag(&mut incompat, hard, true);
    flag(&mut incompat, soft, false);
    let breaks_all = [ids(&d["breaks"]), ids(&d["conflicts"])].concat();
    Some(
        json!({"loader": "fabric", "id": mid, "ids": all, "version": text(&d["version"], 60), "name": text(&d["name"], 120),
        "depends": ids(&d["depends"]), "breaks": breaks_all, "client_only": env == Some("client"),
        "needs": pairs(&d["depends"], "range"), "incompat": incompat,
        "side": match env { Some("client") => "client", Some("server") => "server", _ => "both" }}),
    )
}

/// Ids of jars bundled inside (Fabric API ships its modules this way; Forge calls it JarJar).
fn nested_ids<R: Read + Seek>(zf: &mut ZipArchive<R>) -> Vec<String> {
    let (mut out, mut budget) = (vec![], MAX_NESTED_TOTAL);
    let names: Vec<String> = zf
        .file_names()
        .filter_map(Result::ok)
        .filter(|n| NESTED_DIRS.iter().any(|d| n.starts_with(d)) && n.ends_with(".jar"))
        .map(String::from)
        .take(MAX_NESTED_COUNT)
        .collect();
    for name in names {
        let Some(data) = read(zf, &name, MAX_NESTED.min(budget)) else {
            continue;
        };
        budget = budget.saturating_sub(data.len() as u64);
        if let Ok(mut inner) = ZipArchive::new(Cursor::new(data)) {
            out.extend(own_ids(&mut inner));
        }
    }
    out
}

/// The mod ids a nested jar declares itself (no nesting further).
fn own_ids<R: Read + Seek>(inner: &mut ZipArchive<R>) -> Vec<String> {
    let d = json_of(inner, "fabric.mod.json")
        .or_else(|| json_of(inner, "quilt.mod.json"))
        .unwrap_or(Value::Null);
    if let Some(mid) = id(&d["id"]).or_else(|| id(&d["quilt_loader"]["id"])) {
        return vec![mid];
    }
    let mut found = vec![];
    for name in ["META-INF/mods.toml", "META-INF/neoforge.mods.toml"] {
        let Some(t) = toml_of(inner, name) else {
            continue;
        };
        if let Some(mods) = t["mods"].as_array() {
            found.extend(mods.iter().filter_map(|m| {
                if m.is_object() {
                    id(&m["modId"])
                } else {
                    None
                }
            }));
        }
    }
    found.truncate(20);
    found
}

fn quilt<R: Read + Seek>(zf: &mut ZipArchive<R>) -> Option<Value> {
    let d = json_of(zf, "quilt.mod.json")?;
    let q = d["quilt_loader"].as_object().map(|_| &d["quilt_loader"])?;
    let mid = id(&q["id"])?;
    let meta = if q["metadata"].is_object() {
        &q["metadata"]
    } else {
        &Value::Null
    };
    let depends: Vec<Value> = q["depends"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|it| {
            !(it.is_object() && (it["optional"] == true || vx_core::bridge::truthy(&it["unless"])))
        })
        .cloned()
        .collect();
    let breaks: Vec<Value> = q["breaks"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|it| !(it.is_object() && vx_core::bridge::truthy(&it["unless"])))
        .cloned()
        .collect();
    let env = if d["minecraft"].is_object() {
        d["minecraft"]["environment"].as_str()
    } else {
        None
    };
    let all = with_nested(zf, [vec![mid.clone()], ids(&q["provides"])].concat());
    let mut incompat = vec![];
    flag(&mut incompat, pairs(&json!(breaks), "versions"), true);
    Some(
        json!({"loader": "quilt", "id": mid, "ids": all, "version": text(&q["version"], 60), "name": text(&meta["name"], 120),
        "depends": ids(&json!(depends)), "breaks": ids(&q["breaks"]), "client_only": env == Some("client"),
        "needs": pairs(&json!(depends), "versions"), "incompat": incompat,
        "side": match env { Some("client") => "client", Some("dedicated_server") => "server", _ => "both" }}),
    )
}

fn toml_meta<R: Read + Seek>(zf: &mut ZipArchive<R>, name: &str, loader: &str) -> Option<Value> {
    let d = toml_of(zf, name)?;
    let mods: Vec<&Value> = d["mods"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|m| m.is_object() && id(&m["modId"]).is_some())
        .collect();
    let first = *mods.first()?;
    let mut all: Vec<String> = mods
        .iter()
        .filter_map(|m| m["modId"].as_str().map(String::from))
        .take(50)
        .collect();
    let (mut depends, mut breaks, mut needs, mut incompat) = (vec![], vec![], vec![], vec![]);
    let mut sides = std::collections::BTreeSet::new();
    for owner in &all {
        let list = d["dependencies"]
            .as_object()
            .and_then(|o| o.get(owner))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        for dep in list {
            let Some(did) = (if dep.is_object() {
                id(&dep["modId"])
            } else {
                None
            }) else {
                continue;
            };
            let kind = dep["type"].as_str().unwrap_or("").to_lowercase();
            let rng = spec(&dep["versionRange"]);
            if did == "minecraft" {
                sides.insert(dep["side"].as_str().unwrap_or("BOTH").to_uppercase());
            }
            if kind == "incompatible" || kind == "discouraged" {
                if kind == "incompatible" {
                    breaks.push(did.clone())
                }
                incompat.push(json!({"id": did, "range": rng, "hard": kind == "incompatible"}));
            } else if kind == "required" || (kind.is_empty() && dep["mandatory"] == true) {
                depends.push(did.clone());
                needs.push(json!({"id": did, "range": rng}));
            }
        }
    }
    let side = if sides.len() == 1 && sides.contains("CLIENT") {
        "client"
    } else if sides.len() == 1 && sides.contains("SERVER") {
        "server"
    } else {
        "both"
    };
    all = with_nested(zf, all);
    let version = text(&first["version"], 60);
    needs.truncate(200);
    incompat.truncate(200);
    Some(
        json!({"loader": loader, "id": first["modId"], "ids": all, "version": if version.starts_with("${") { String::new() } else { version },
        "name": text(&first["displayName"], 120), "depends": depends, "breaks": breaks, "client_only": side == "client", "needs": needs, "incompat": incompat, "side": side}),
    )
}

/// Metadata of every loader a jar supports. `error` is set when the file is not a readable jar.
pub fn read_mod(path: &Path) -> Value {
    let Ok(mut z) = open_jar(path) else {
        return json!({"variants": {}, "error": "This file is not a readable .jar"});
    };
    let zf = &mut z.archive;
    let found = [
        fabric(zf),
        quilt(zf),
        toml_meta(zf, "META-INF/mods.toml", "forge"),
        toml_meta(zf, "META-INF/neoforge.mods.toml", "neoforge"),
    ];
    let variants: Map<String, Value> = found
        .into_iter()
        .flatten()
        .map(|m| (m["loader"].as_str().unwrap().to_string(), m))
        .collect();
    json!({"variants": variants, "error": null})
}

/// The metadata that applies to an instance: its loader's, else the first one the jar has.
pub fn pick<'a>(variants: &'a Value, accepted: &[&str]) -> Option<&'a Value> {
    let o = variants.as_object()?;
    accepted
        .iter()
        .find_map(|l| o.get(*l))
        .or_else(|| o.values().next())
}
