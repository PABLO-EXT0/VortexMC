//! modpack_formats.py: reading modpack archives, Modrinth `.mrpack` and CurseForge zips. Pure parsing, nothing is written.
//! Everything in an archive is untrusted: names, paths, URLs, sizes, versions. A parsed pack is plain JSON data:
//! `{format, name, version, summary, author, mc_version, loader, loader_version, notes[], files[], cf_files[], overrides[]}`.

use regex::Regex;
use serde_json::{json, Map, Value};
use std::path::Path;
use std::sync::LazyLock;
use vx_core::security::{
    check_zip, host_in, open_zip, read_member, safe_relative, Zip, ZipEntry, ZipLimits,
    MAX_ARCHIVE_FILES,
};
use vx_core::{VxError, VxResult};
use vx_game::loaders::meta::LOADERS;

pub const INDEX_LIMIT: u64 = 16 * 1024 * 1024;
pub const MAX_PACK_FILES: usize = 5000;
pub const MR_HOSTS: [&str; 4] = [
    "cdn.modrinth.com",
    "github.com",
    "raw.githubusercontent.com",
    "gitlab.com",
];
pub const CF_HOSTS: [&str; 2] = ["forgecdn.net", "curseforge.com"];
const MR_KEYS: [(&str, &str); 4] = [
    ("fabric-loader", "fabric"),
    ("quilt-loader", "quilt"),
    ("forge", "forge"),
    ("neoforge", "neoforge"),
];
const SIDES: [&str; 3] = ["required", "optional", "unsupported"];
const RESERVED_TOP: &str = ".vortex";
static SHA1: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[0-9a-f]{40}$").unwrap());
static SHA512: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[0-9a-f]{128}$").unwrap());
pub static SAFE_VERSION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z0-9][A-Za-z0-9._+-]{0,63}$").unwrap());

pub fn mr_loader_key(loader: &str) -> Option<&'static str> {
    MR_KEYS.iter().find(|(_, l)| *l == loader).map(|(k, _)| *k)
}

fn bad(m: impl Into<String>) -> VxError {
    VxError::validation(m)
}

fn chars(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// A path inside the game directory taken from a pack.
pub fn game_path(path: &str) -> VxResult<String> {
    let rel = safe_relative(path)?;
    if rel.split('/').next().unwrap_or("").to_lowercase() == RESERVED_TOP {
        return Err(bad(format!(
            "The pack tries to write into VortexMC's own folder: {}",
            chars(&rel, 60)
        )));
    }
    Ok(rel)
}

fn text(v: &Value, default: &str, limit: usize) -> String {
    match v.as_str() {
        Some(s) => chars(s.trim(), limit),
        None => default.to_string(),
    }
}

fn json_member(zip: &mut Zip, name: &str) -> VxResult<Map<String, Value>> {
    let bytes = read_member(zip, name, INDEX_LIMIT)?;
    let data: Value = std::str::from_utf8(&bytes)
        .ok()
        .and_then(|s| serde_json::from_str(s).ok())
        .ok_or_else(|| bad(format!("{name} is not valid JSON")))?;
    match data {
        Value::Object(o) => Ok(o),
        _ => Err(bad(format!("{name} is not a modpack description"))),
    }
}

/// Archive files that ship inside the pack. Later layers (client overrides) replace earlier ones.
fn overrides(infos: &[ZipEntry], layers: &[(&str, &str)]) -> VxResult<Vec<Value>> {
    let mut out: std::collections::BTreeMap<String, Value> = Default::default();
    let mut order: Vec<String> = vec![];
    for (prefix, side) in layers {
        for info in infos {
            if let Some(rest) = info.raw_name.strip_prefix(&format!("{prefix}/")) {
                let rel = game_path(rest)?;
                let key = rel.to_lowercase();
                if !out.contains_key(&key) {
                    order.push(key.clone());
                }
                out.insert(
                    key,
                    json!({"member": info.raw_name, "path": rel, "size": info.size, "side": side}),
                );
            }
        }
    }
    let mut v: Vec<Value> = out.into_values().collect();
    v.sort_by(|a, b| a["path"].as_str().cmp(&b["path"].as_str()));
    Ok(v)
}

fn mr_loader(deps: &Value) -> VxResult<(String, String, Vec<String>)> {
    let Some(d) = deps
        .as_object()
        .filter(|d| d.get("minecraft").is_some_and(Value::is_string))
    else {
        return Err(bad(
            "The pack does not say which Minecraft version it needs",
        ));
    };
    let found: Vec<(&str, &Value)> = d
        .iter()
        .filter_map(|(k, v)| {
            MR_KEYS
                .iter()
                .find(|(key, _)| key == k)
                .map(|(_, l)| (*l, v))
        })
        .collect();
    if found.len() > 1 {
        return Err(bad("The pack asks for more than one mod loader"));
    }
    let notes: Vec<String> = d
        .keys()
        .filter(|k| *k != "minecraft" && !MR_KEYS.iter().any(|(key, _)| key == k))
        .take(3)
        .map(|k| format!("Unknown requirement ignored: {k}"))
        .collect();
    let (loader, version) = found
        .first()
        .map(|(l, v)| (l.to_string(), (*v).clone()))
        .unwrap_or_default_pair();
    if !loader.is_empty() && !version.as_str().is_some_and(|s| SAFE_VERSION.is_match(s)) {
        return Err(bad("The pack names an invalid loader version"));
    }
    Ok((loader, version.as_str().unwrap_or("").to_string(), notes))
}

trait DefaultPair {
    fn unwrap_or_default_pair(self) -> (String, Value);
}
impl DefaultPair for Option<(String, Value)> {
    fn unwrap_or_default_pair(self) -> (String, Value) {
        self.unwrap_or((String::new(), json!("")))
    }
}

fn mr_file(raw: &Value, seen: &mut std::collections::HashSet<String>) -> VxResult<Value> {
    let Some(raw) = raw.as_object() else {
        return Err(bad(
            "The pack lists a file in a form VortexMC does not understand",
        ));
    };
    let path = game_path(
        raw.get("path")
            .and_then(Value::as_str)
            .ok_or_else(|| bad("Unsafe path in the archive: None"))?,
    )?;
    if !seen.insert(path.to_lowercase()) {
        return Err(bad(format!("The pack lists {path} twice")));
    }
    let empty = Map::new();
    let hashes = raw
        .get("hashes")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    let hash = |k: &str| {
        hashes
            .get(k)
            .map(|v| crate::pystr(v).to_lowercase())
            .unwrap_or_default()
    };
    let (sha1, sha512) = (hash("sha1"), hash("sha512"));
    if !SHA1.is_match(&sha1) || (!sha512.is_empty() && !SHA512.is_match(&sha512)) {
        return Err(bad(format!(
            "{path} has no valid checksum, so it cannot be verified"
        )));
    }
    let urls: Vec<String> = raw
        .get("downloads")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(String::from)
                .collect()
        })
        .unwrap_or_default();
    if urls.is_empty() {
        return Err(bad(format!("{path} has no download link")));
    }
    let env = raw.get("env").and_then(Value::as_object).unwrap_or(&empty);
    let side = |s: &str| {
        env.get(s)
            .and_then(Value::as_str)
            .filter(|v| SIDES.contains(v))
            .unwrap_or("required")
            .to_string()
    };
    let size = raw
        .get("fileSize")
        .and_then(Value::as_i64)
        .filter(|n| (0..1i64 << 40).contains(n));
    Ok(
        json!({"path": path, "urls": urls.into_iter().take(8).collect::<Vec<_>>(), "sha1": sha1, "sha512": sha512,
        "client": side("client"), "server": side("server"), "size": size}),
    )
}

fn read_mrpack(zip: &mut Zip, infos: &[ZipEntry]) -> VxResult<Value> {
    let index = json_member(zip, "modrinth.index.json")?;
    if index.get("formatVersion") != Some(&json!(1))
        || index.get("game") != Some(&json!("minecraft"))
    {
        return Err(bad(
            "This modpack uses a format version VortexMC does not support",
        ));
    }
    let deps = index.get("dependencies").cloned().unwrap_or(Value::Null);
    let (loader, loader_version, notes) = mr_loader(&deps)?;
    let raw = match index.get("files") {
        Some(Value::Array(a)) if a.len() <= MAX_PACK_FILES => a,
        _ => {
            return Err(bad(
                "The pack lists too many files, or none in a readable form",
            ))
        }
    };
    let mut seen = Default::default();
    let files = raw
        .iter()
        .map(|f| mr_file(f, &mut seen))
        .collect::<VxResult<Vec<_>>>()?;
    let get = |k: &str| index.get(k).cloned().unwrap_or(Value::Null);
    Ok(
        json!({"format": "mrpack", "name": text(&get("name"), "Modpack", 64), "version": text(&get("versionId"), "", 64),
        "summary": text(&get("summary"), "", 300), "author": "", "mc_version": deps["minecraft"], "loader": loader,
        "loader_version": loader_version, "notes": notes, "files": files, "cf_files": [],
        "overrides": overrides(infos, &[("overrides", "all"), ("client-overrides", "client")])?}),
    )
}

fn cf_loader(manifest: &Map<String, Value>) -> VxResult<(String, String)> {
    let mc = manifest.get("minecraft").and_then(Value::as_object);
    let Some(mc) = mc.filter(|m| m.get("version").is_some_and(Value::is_string)) else {
        return Err(bad(
            "The pack does not say which Minecraft version it needs",
        ));
    };
    let loaders = match mc.get("modLoaders") {
        Some(Value::Array(l)) if !l.is_empty() => l,
        _ => return Ok((String::new(), String::new())),
    };
    let pick = loaders
        .iter()
        .find(|m| m.get("primary").is_some_and(vx_core::bridge::truthy))
        .unwrap_or(&loaders[0]);
    let ident = pick.get("id").and_then(Value::as_str);
    let (name, version) = ident
        .unwrap_or("")
        .split_once('-')
        .unwrap_or((ident.unwrap_or(""), ""));
    if !LOADERS.iter().any(|(k, _)| *k == name) || !SAFE_VERSION.is_match(version) {
        let shown = ident.map(String::from).unwrap_or_else(|| "None".into());
        return Err(bad(format!(
            "The pack needs a mod loader VortexMC does not support ({})",
            chars(&shown, 40)
        )));
    }
    Ok((name.to_string(), version.to_string()))
}

fn id_ok(v: Option<&Value>) -> Option<i64> {
    v.and_then(Value::as_i64)
        .filter(|n| *n > 0 && *n < 1i64 << 40)
}

fn read_curseforge(zip: &mut Zip, infos: &[ZipEntry]) -> VxResult<Value> {
    let manifest = json_member(zip, "manifest.json")?;
    if manifest.get("manifestType") != Some(&json!("minecraftModpack")) {
        return Err(bad("manifest.json is not a Minecraft modpack"));
    }
    let (loader, loader_version) = cf_loader(&manifest)?;
    let raw = match manifest.get("files") {
        Some(Value::Array(a)) if a.len() <= MAX_PACK_FILES => a,
        _ => {
            return Err(bad(
                "The pack lists too many files, or none in a readable form",
            ))
        }
    };
    let (mut files, mut seen) = (vec![], std::collections::HashSet::new());
    for f in raw {
        let (pid, fid) = (id_ok(f.get("projectID")), id_ok(f.get("fileID")));
        let (Some(pid), Some(fid)) = (pid, fid) else {
            return Err(bad(
                "The pack lists a CurseForge file in a form VortexMC does not understand",
            ));
        };
        if seen.insert(fid) {
            files.push(json!({"project_id": pid.to_string(), "file_id": fid.to_string(), "required": f.get("required") != Some(&json!(false))}));
        }
    }
    let folder = manifest
        .get("overrides")
        .and_then(Value::as_str)
        .unwrap_or("overrides");
    if folder.contains('/') || folder.contains('\\') || matches!(folder, "" | "." | "..") {
        return Err(bad("The pack names an invalid overrides folder"));
    }
    let get = |k: &str| manifest.get(k).cloned().unwrap_or(Value::Null);
    Ok(
        json!({"format": "curseforge", "name": text(&get("name"), "Modpack", 64), "version": text(&get("version"), "", 64),
        "summary": "", "author": text(&get("author"), "", 64), "mc_version": manifest["minecraft"]["version"], "loader": loader,
        "loader_version": loader_version, "notes": [], "files": [], "cf_files": files, "overrides": overrides(infos, &[(folder, "all")])?}),
    )
}

pub fn zip_limits() -> ZipLimits {
    ZipLimits {
        max_files: MAX_ARCHIVE_FILES,
        ..ZipLimits::default()
    }
}

/// Parse the archive at `path`; ValidationError with a readable message for anything wrong.
pub fn read_pack(path: &Path) -> VxResult<Value> {
    let mut zip = open_zip(path).map_err(|e| {
        if e.message.starts_with("The file is not a readable") {
            bad("This file is not a valid modpack archive")
        } else {
            e
        }
    })?;
    let infos = check_zip(&mut zip, &zip_limits())?;
    let names: std::collections::HashSet<&str> =
        infos.iter().map(|i| i.raw_name.as_str()).collect();
    let pack = if names.contains("modrinth.index.json") {
        read_mrpack(&mut zip, &infos)?
    } else if names.contains("manifest.json") {
        read_curseforge(&mut zip, &infos)?
    } else {
        return Err(bad(
            "This is not a modpack: it has no modrinth.index.json or manifest.json.",
        ));
    };
    if !pack["mc_version"]
        .as_str()
        .is_some_and(|s| SAFE_VERSION.is_match(s))
    {
        return Err(bad("The pack names an invalid Minecraft version"));
    }
    Ok(pack)
}

pub fn mr_download_host_ok(url: &str) -> bool {
    host_in(url, &MR_HOSTS)
}

pub fn cf_download_host_ok(url: &str) -> bool {
    host_in(url, &CF_HOSTS)
}
