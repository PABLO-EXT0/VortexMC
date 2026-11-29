//! services/loader_meta.py: loader version lists for Fabric, Quilt, Forge and NeoForge. Cached; a stale copy stands
//! in offline.

use regex::Regex;
use serde_json::{json, Map, Value};
use std::path::PathBuf;
use std::sync::LazyLock;
use vx_core::fsutil::{read_json, write_json};
use vx_core::{VxError, VxResult};
use vx_net::net::{fetch_bytes, fetch_json, MAX_BYTES};

pub const LOADERS: [(&str, &str); 4] = [
    ("fabric", "Fabric"),
    ("quilt", "Quilt"),
    ("forge", "Forge"),
    ("neoforge", "NeoForge"),
];
pub const TTL: f64 = 3600.0;

static SAFE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z0-9][A-Za-z0-9._+-]{0,63}$").unwrap());
static PRE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(alpha|beta|pre|rc|snapshot)").unwrap());

pub fn display(loader: &str) -> &'static str {
    LOADERS
        .iter()
        .find(|(k, _)| *k == loader)
        .map(|(_, v)| *v)
        .unwrap_or("")
}

/// Where the lists come from (tests point these at a fake server).
#[derive(Clone)]
pub struct Endpoints {
    pub fabric: String,
    pub quilt: String,
    pub forge_maven: String,
    pub forge_promos: String,
    pub neo_maven: String,
}

impl Default for Endpoints {
    fn default() -> Self {
        Self {
            fabric: "https://meta.fabricmc.net/v2".into(),
            quilt: "https://meta.quiltmc.org/v3".into(),
            forge_maven: "https://maven.minecraftforge.net".into(),
            forge_promos:
                "https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json"
                    .into(),
            neo_maven: "https://maven.neoforged.net/releases".into(),
        }
    }
}

pub fn check_loader(v: &Value) -> VxResult<String> {
    match v.as_str() {
        Some(s) if LOADERS.iter().any(|(k, _)| *k == s) => Ok(s.to_string()),
        _ => Err(VxError::validation(format!(
            "Unknown loader: {}",
            crate::loaders::py_str(v)
        ))),
    }
}

pub fn check_id(v: &Value, what: &str) -> VxResult<String> {
    match v.as_str() {
        Some(s) if SAFE.is_match(s) => Ok(s.to_string()),
        _ => Err(VxError::validation(format!("Bad {what}"))),
    }
}

pub fn sort_key(version: &str) -> Vec<u64> {
    let head = version.split('-').next().unwrap_or("");
    let re = LazyLock::force(&DIGITS);
    re.find_iter(head)
        .map(|m| m.as_str().parse().unwrap_or(u64::MAX))
        .collect()
}
static DIGITS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d+").unwrap());

/// 21.1.265 is Minecraft 1.21.1, 21.0.x is 1.21, 26.1.2.126 is 26.1.2, 26.3.0.x is 26.3.
pub fn neoforge_minecraft(version: &str) -> Option<String> {
    let base = version.split('-').next().unwrap_or("");
    let parts: Vec<&str> = base.split('.').collect();
    if version.contains('+')
        || !parts
            .iter()
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
    {
        return None;
    }
    match parts.len() {
        3 => Some(
            format!("1.{}", parts[0])
                + &if parts[1] == "0" {
                    String::new()
                } else {
                    format!(".{}", parts[1])
                },
        ),
        4 => Some(
            format!("{}.{}", parts[0], parts[1])
                + &if parts[2] == "0" {
                    String::new()
                } else {
                    format!(".{}", parts[2])
                },
        ),
        _ => None,
    }
}

/// Fabric and Quilt answer with `[{loader: {version, ...}, ...}]`, newest first.
pub fn parse_profiles(data: &Value, quilt: bool) -> Vec<Value> {
    let mut out = vec![];
    for entry in data.as_array().into_iter().flatten() {
        let loader = &entry["loader"];
        let Some(version) = loader["version"].as_str().filter(|v| SAFE.is_match(v)) else {
            continue;
        };
        let stable = if quilt {
            !PRE.is_match(version)
        } else {
            loader
                .get("stable")
                .map(vx_core::bridge::truthy)
                .unwrap_or(true)
        };
        out.push(json!({"version": version, "stable": stable}));
    }
    out
}

pub fn maven_versions(xml: &[u8]) -> VxResult<Vec<String>> {
    let bad = || VxError::network("The version list sent invalid data");
    let has = |needle: &[u8]| xml.windows(needle.len()).any(|w| w == needle);
    if has(b"<!DOCTYPE") || has(b"<!ENTITY") {
        return Err(bad()); // maven metadata never needs them; entity bombs do
    }
    let text = std::str::from_utf8(xml).map_err(|_| bad())?;
    let doc = roxmltree::Document::parse(text).map_err(|_| bad())?;
    Ok(doc
        .descendants()
        .filter(|n| n.has_tag_name("version"))
        .filter_map(|n| n.text().map(|t| t.trim().to_string()))
        .filter(|t| !t.is_empty() && SAFE.is_match(t))
        .collect())
}

fn sorted_rows(rows: &mut [Value]) {
    rows.sort_by(|a, b| {
        sort_key(b["version"].as_str().unwrap()).cmp(&sort_key(a["version"].as_str().unwrap()))
    });
}

pub fn forge_index(versions: &[String], promos: &Value) -> Value {
    let mut index: Map<String, Value> = Map::new();
    for full in versions {
        let Some((mc, rest)) = full.split_once('-') else {
            continue;
        };
        let row = json!({"version": rest.split('-').next().unwrap(), "artifact": full, "module": "forge", "stable": true});
        index
            .entry(mc.to_string())
            .or_insert_with(|| json!([]))
            .as_array_mut()
            .unwrap()
            .push(row);
    }
    for (mc, rows) in index.iter_mut() {
        let rows = rows.as_array_mut().unwrap();
        sorted_rows(rows);
        let pick = [format!("{mc}-recommended"), format!("{mc}-latest")]
            .iter()
            .map(|k| &promos[k.as_str()])
            .find(|v| vx_core::bridge::truthy(v))
            .cloned()
            .unwrap_or(Value::Null);
        for r in rows.iter_mut() {
            r["recommended"] = json!(r["version"] == pick);
        }
    }
    Value::Object(index)
}

pub fn neoforge_index(modern: &[String], legacy: &[String]) -> Value {
    let mut index: Map<String, Value> = Map::new();
    for v in modern {
        if let Some(mc) = neoforge_minecraft(v) {
            let row = json!({"version": v, "artifact": v, "module": "neoforge", "stable": !PRE.is_match(v)});
            index
                .entry(mc)
                .or_insert_with(|| json!([]))
                .as_array_mut()
                .unwrap()
                .push(row);
        }
    }
    for full in legacy {
        if let Some((mc, rest)) = full.split_once('-') {
            let row = json!({"version": rest, "artifact": full, "module": "forge", "stable": !PRE.is_match(rest)});
            index
                .entry(mc.to_string())
                .or_insert_with(|| json!([]))
                .as_array_mut()
                .unwrap()
                .push(row);
        }
    }
    for rows in index.values_mut() {
        let rows = rows.as_array_mut().unwrap();
        sorted_rows(rows);
        let best = rows.iter().position(|r| r["stable"] == true).unwrap_or(0);
        for (i, r) in rows.iter_mut().enumerate() {
            r["recommended"] = json!(i == best);
        }
    }
    Value::Object(index)
}

/// Fabric and Quilt: the newest stable build is the recommended one.
pub fn mark(rows: Vec<Value>) -> Vec<Value> {
    let best = rows.iter().position(|r| r["stable"] == true).unwrap_or(0);
    rows.into_iter()
        .enumerate()
        .map(|(i, mut r)| {
            r["recommended"] = json!(i == best);
            r
        })
        .collect()
}

pub struct LoaderMeta {
    dir: PathBuf,
    pub ep: Endpoints,
}

impl LoaderMeta {
    pub fn new(cache_dir: PathBuf) -> Self {
        Self {
            dir: cache_dir.join("loaders"),
            ep: Endpoints::default(),
        }
    }

    /// (data, stale).
    fn get(
        &self,
        key: &str,
        load: impl FnOnce() -> VxResult<Value>,
        refresh: bool,
    ) -> VxResult<(Value, bool)> {
        let path = self.dir.join(format!("{key}.json"));
        let cached = read_json(&path).filter(|c| c.is_object() && c.get("data").is_some());
        if let Some(c) = &cached {
            if !refresh && vx_core::now() - c["at"].as_f64().unwrap_or(0.0) < TTL {
                return Ok((c["data"].clone(), false));
            }
        }
        match load() {
            Ok(d) => {
                let _ = write_json(&path, &json!({"at": vx_core::now(), "data": d}), false);
                Ok((d, false))
            }
            Err(e) if e.is_network() => match cached {
                Some(c) => {
                    tracing::warn!("Using the saved {key} list");
                    Ok((c["data"].clone(), true))
                }
                None => Err(e),
            },
            Err(e) => Err(e),
        }
    }

    fn base(&self, loader: &str) -> &str {
        if loader == "fabric" {
            &self.ep.fabric
        } else {
            &self.ep.quilt
        }
    }

    fn games_list(&self, loader: &str, refresh: bool) -> VxResult<(Vec<String>, bool)> {
        if loader == "fabric" || loader == "quilt" {
            let url = format!("{}/versions/game", self.base(loader));
            let (data, stale) = self.get(
                &format!("{loader}-games"),
                || {
                    let (d, _) = fetch_json(&url, None)?;
                    Ok(json!(d
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|e| e["version"].as_str().map(String::from))
                        .collect::<Vec<_>>()))
                },
                refresh,
            )?;
            return Ok((
                data.as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect(),
                stale,
            ));
        }
        let (index, stale) = self.index(loader, refresh)?;
        let mut keys: Vec<String> = index
            .as_object()
            .map(|o| o.keys().cloned().collect())
            .unwrap_or_default();
        keys.sort();
        Ok((keys, stale))
    }

    fn index(&self, loader: &str, refresh: bool) -> VxResult<(Value, bool)> {
        let ep = self.ep.clone();
        if loader == "forge" {
            self.get(
                "forge-index",
                move || {
                    let promos = fetch_json(&ep.forge_promos, None)
                        .map(|p| p.0)
                        .unwrap_or(json!({}));
                    let table = if promos["promos"].is_object() {
                        promos["promos"].clone()
                    } else {
                        json!({})
                    };
                    let xml = fetch_bytes(
                        &format!(
                            "{}/net/minecraftforge/forge/maven-metadata.xml",
                            ep.forge_maven
                        ),
                        2,
                        MAX_BYTES,
                    )?;
                    Ok(forge_index(&maven_versions(&xml)?, &table))
                },
                refresh,
            )
        } else {
            self.get(
                "neoforge-index",
                move || {
                    let modern = maven_versions(&fetch_bytes(
                        &format!("{}/net/neoforged/neoforge/maven-metadata.xml", ep.neo_maven),
                        2,
                        MAX_BYTES,
                    )?)?;
                    let legacy = match fetch_bytes(
                        &format!("{}/net/neoforged/forge/maven-metadata.xml", ep.neo_maven),
                        2,
                        MAX_BYTES,
                    ) {
                        Ok(x) => maven_versions(&x)?,
                        Err(e) if e.is_network() => vec![],
                        Err(e) => return Err(e),
                    };
                    Ok(neoforge_index(&modern, &legacy))
                },
                refresh,
            )
        }
    }

    pub fn games(&self, loader: &str, refresh: bool) -> VxResult<Value> {
        let (games, stale) = self.games_list(loader, refresh)?;
        Ok(json!({"versions": games, "stale": stale}))
    }

    pub fn entries(&self, loader: &str, mc: &str, refresh: bool) -> VxResult<(Vec<Value>, bool)> {
        check_id(&json!(mc), "Minecraft version")?;
        if loader == "fabric" || loader == "quilt" {
            let url = format!("{}/versions/loader/{mc}", self.base(loader));
            let quilt = loader == "quilt";
            let (data, stale) = self.get(
                &format!("{loader}-{mc}"),
                || {
                    let (d, _) = fetch_json(&url, None)?;
                    Ok(json!(mark(parse_profiles(&d, quilt))))
                },
                refresh,
            )?;
            return Ok((data.as_array().cloned().unwrap_or_default(), stale));
        }
        let (index, stale) = self.index(loader, refresh)?;
        Ok((index[mc].as_array().cloned().unwrap_or_default(), stale))
    }

    pub fn versions(&self, loader: &str, mc: &str, refresh: bool) -> VxResult<Value> {
        let (rows, stale) = self.entries(loader, mc, refresh)?;
        let v: Vec<Value> = rows.iter().map(|r| json!({"version": r["version"], "stable": r["stable"], "recommended": vx_core::bridge::truthy(&r["recommended"])})).collect();
        Ok(json!({"versions": v, "stale": stale}))
    }

    /// The list entry for a version; an empty version means the recommended one.
    pub fn resolve(&self, loader: &str, mc: &str, version: &str) -> VxResult<Value> {
        let (rows, _) = self.entries(loader, mc, false)?;
        if rows.is_empty() {
            return Err(VxError::not_found(format!(
                "{} has no version for Minecraft {mc}",
                display(loader)
            )));
        }
        if version.is_empty() {
            return Ok(rows
                .iter()
                .find(|r| vx_core::bridge::truthy(&r["recommended"]))
                .unwrap_or(&rows[0])
                .clone());
        }
        check_id(&json!(version), "loader version")?;
        rows.into_iter()
            .find(|r| r["version"] == version)
            .ok_or_else(|| {
                VxError::not_found(format!(
                    "{} {version} is not available for Minecraft {mc}",
                    display(loader)
                ))
            })
    }
}
