//! Reading Horizon mod files (horizon_bundle.py). Nothing here runs anything, and nothing is unpacked until a file has
//! passed. An .hnmod is untrusted input: every path, size, entry type and manifest field is checked before a byte is used.

use regex::Regex;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use vx_core::security::{open_zip, safe_join, walk_central, Zip};
use vx_core::{VxError, VxResult};

pub const MANIFEST: &str = "horizon-native.json";
pub const MIXIN: &str = "horizon-mixin.toml";
pub const CONTENT: &str = "horizon-mod.toml";
pub const PACK: &str = "horizon-modpack.toml";
pub const SHADER: &str = "horizon-shaders.toml";
pub static ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-z0-9_]{1,64}$").unwrap());
static REVISION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[0-9a-f]{40}$").unwrap());
static SHA256: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[0-9a-f]{64}$").unwrap());
pub const MAX_FILE: u64 = 64 * 1024 * 1024;
pub const MAX_NATIVE_ENTRIES: usize = 512;
pub const MAX_TOML: u64 = 1024 * 1024;
pub const MAX_CONTENT_FILES: usize = 65_536;
pub const MAX_CONTENT_ENTRY: u64 = 16 * 1024 * 1024;
pub const MAX_CONTENT_TOTAL: u64 = 512 * 1024 * 1024;
pub const MAX_RATIO: u64 = 500;
const LISTING_CACHE_CAP: usize = 512;
type ListingCache = Mutex<BTreeMap<(PathBuf, u64, u128), VxResult<Info>>>;
static LISTING_CACHE: LazyLock<ListingCache> = LazyLock::new(|| Mutex::new(BTreeMap::new()));
#[cfg(test)]
static LISTING_HASHES: LazyLock<Mutex<BTreeMap<PathBuf, usize>>> =
    LazyLock::new(|| Mutex::new(BTreeMap::new()));
const TEXT_NAMES: &[&str] = &["README", "LICENSE", "LICENCE", "COPYING", "NOTICE"];
const UNSUPPORTED_TABLES: &[(&str, &str)] = &[
    ("api", "a trait mod ([api])"),
    ("dependencies", "mod dependencies ([dependencies])"),
    ("post_build", "a post-build step ([[post_build]])"),
];
pub const KINDS: &[(&str, &str)] = &[
    (".hmod", "content"),
    (".hnmod", "native"),
    (".hpack", "pack"),
    (".hshader", "shader"),
];
pub const PACK_FILES: &[&str] = &["options.txt", "horizon-graphics.txt", "horizon-extras.txt"];

/// `BadBundle` (a ValidationError with code `bad_mod_file`).
pub fn bad(message: impl Into<String>) -> VxError {
    VxError::new("bad_mod_file", message)
}

/// The kind a file extension promises (`KINDS.get(suffix.lower())`).
pub fn kind_of(suffix: &str) -> Option<&'static str> {
    let s = suffix.to_lowercase();
    KINDS.iter().find(|(k, _)| *k == s).map(|(_, v)| *v)
}

/// Python's `Path(x).suffix`.
pub fn suffix(name: &str) -> String {
    let last = name.rsplit(['/', '\\']).next().unwrap_or("");
    match last.rfind('.') {
        Some(i) if i > 0 && i + 1 < last.len() => last[i..].to_string(),
        _ => String::new(),
    }
}

/// Python's `Path(x).stem`.
pub fn stem(name: &str) -> String {
    let last = name.rsplit(['/', '\\']).next().unwrap_or("");
    let s = suffix(last);
    last[..last.len() - s.len()].to_string()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Native {
    /// A flat SDK package (.hmod), as opposed to a legacy mixin bundle.
    pub flat: bool,
    pub id: String,
    pub version: String,
    pub game: String,
    pub horizon: String,
    pub mixins: String,
    pub hooks: Option<i64>,
    pub crates: bool,
    pub unsupported: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Info {
    /// content | native | pack | shader
    pub kind: String,
    pub id: String,
    pub name: String,
    pub version: String,
    pub sha256: String,
    pub size: u64,
    pub native: Option<Native>,
    pub manifest: Value,
}

fn short(name: &str) -> String {
    name.chars().take(80).collect()
}

/// Python's `repr()` of a short string, for error texts.
fn repr(s: &str) -> String {
    let q = if s.contains('\'') && !s.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::from(q);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == q => {
                out.push('\\');
                out.push(c)
            }
            c if (c as u32) < 32 || c as u32 == 127 => {
                out.push_str(&format!("\\x{:02x}", c as u32))
            }
            c => out.push(c),
        }
    }
    out.push(q);
    out
}

fn check_path(name: &str) -> VxResult<()> {
    let unsafe_path = || {
        bad(format!(
            "The file holds an unsafe path: {}",
            repr(&short(name))
        ))
    };
    if name.is_empty()
        || name.starts_with('/')
        || name.contains('\\')
        || name.contains(':')
        || name.chars().any(|c| (c as u32) < 32)
    {
        return Err(unsafe_path());
    }
    if name
        .split('/')
        .any(|p| p.is_empty() || p == "." || p == "..")
    {
        return Err(unsafe_path());
    }
    Ok(())
}

/// One file entry that passed `entries`.
#[derive(Debug, Clone)]
pub struct Entry {
    pub index: usize,
    pub name: String,
    pub size: u64,
}

/// Every file entry, after refusing what mod-files.md refuses and anything that lies about its size.
fn entries(z: &mut Zip, max_files: usize, max_entry: u64, max_total: u64) -> VxResult<Vec<Entry>> {
    let records = walk_central(z)?;
    let (mut out, mut seen, mut total) = (Vec::new(), HashSet::new(), 0u64);
    for (index, c) in records.iter().enumerate() {
        let name = &c.name;
        if name.ends_with('/') {
            check_path(name.trim_end_matches('/'))?;
            continue;
        }
        check_path(name)?;
        let mode = c.ext_attr >> 16;
        if c.system == 3 && !matches!(mode & 0o170000, 0 | 0o100000) {
            return Err(bad(format!(
                "The file holds a link or device: {}",
                short(name)
            )));
        }
        if c.method != 0 && c.method != 8 {
            return Err(bad(format!(
                "The file uses a compression method Horizon does not read: {}",
                short(name)
            )));
        }
        if c.flags & 0x1 != 0 {
            return Err(bad("Encrypted mod files are refused"));
        }
        let folded = casefold(name);
        if seen.contains(name) || seen.contains(&folded) {
            return Err(bad(format!("The file lists a path twice: {}", short(name))));
        }
        seen.insert(name.clone());
        seen.insert(folded);
        // saturating: a zip64 size near u64::MAX must fail the bound below, not overflow
        total = total.saturating_add(c.size);
        if out.len() >= max_files {
            return Err(bad("The file holds too many entries"));
        }
        if c.size > max_entry || total > max_total {
            return Err(bad("The file unpacks to too much data"));
        }
        if c.csize > 0 && c.size as f64 / c.csize as f64 > MAX_RATIO as f64 && c.size > 1024 * 1024
        {
            return Err(bad("The file looks like a zip bomb"));
        }
        out.push(Entry {
            index,
            name: name.clone(),
            size: c.size,
        });
    }
    if z.archive.len() != records.len() {
        return Err(bad("The file lists a path twice"));
    }
    Ok(out)
}

/// Python's `str.casefold()` for the names a mod file can hold (full Unicode folding is close enough to lower()).
fn casefold(s: &str) -> String {
    s.to_lowercase().replace('ß', "ss")
}

fn read(z: &mut Zip, e: &Entry, limit: u64) -> VxResult<Vec<u8>> {
    let mut f = z
        .archive
        .by_index(e.index)
        .map_err(|_| bad("The file is not a readable mod file"))?;
    let mut data = Vec::new();
    (&mut f)
        .take(limit + 1)
        .read_to_end(&mut data)
        .map_err(|_| bad("The file is not a readable mod file"))?;
    if data.len() as u64 > limit {
        return Err(bad(format!("{} is too big", short(&e.name))));
    }
    Ok(data)
}

/// TOML text as JSON (tomllib.loads); dates become their text.
pub fn toml_value(raw: &[u8], name: &str) -> VxResult<Value> {
    let text = std::str::from_utf8(raw)
        .map_err(|e| bad(format!("{name} is not valid: {e}")))?
        .trim_start_matches('\u{feff}');
    let parsed: toml::Table = text
        .parse()
        .map_err(|e: toml::de::Error| bad(format!("{name} is not valid: {}", e.message())))?;
    Ok(from_toml(toml::Value::Table(parsed)))
}

pub fn from_toml(v: toml::Value) -> Value {
    match v {
        toml::Value::String(s) => json!(s),
        toml::Value::Integer(i) => json!(i),
        toml::Value::Float(f) => json!(f),
        toml::Value::Boolean(b) => json!(b),
        toml::Value::Datetime(d) => json!(d.to_string()),
        toml::Value::Array(a) => Value::Array(a.into_iter().map(from_toml).collect()),
        toml::Value::Table(t) => {
            Value::Object(t.into_iter().map(|(k, v)| (k, from_toml(v))).collect())
        }
    }
}

/// mod-files.md: under mixins/<id>/ only sources, data folders and a crate folder's text files.
fn allowed(rest: &str) -> bool {
    let parts: Vec<&str> = rest.split('/').collect();
    if rest.ends_with(".rs") || rest.ends_with(".toml") {
        return true;
    }
    if parts.len() >= 2 && (parts[0] == "data" || (parts.len() >= 3 && parts[1] == "data")) {
        return true;
    }
    let last = parts[parts.len() - 1];
    parts.len() <= 2
        && (TEXT_NAMES.iter().any(|t| last.starts_with(t))
            || matches!(last, ".gitignore" | "Cargo.lock" | "uses.json"))
}

/// `isinstance(v, int) and not isinstance(v, bool)`
fn int_of(v: &Value) -> Option<i64> {
    v.as_i64()
}

/// Python's `value == n` for a JSON value (True == 1, 1.0 == 1).
pub fn py_eq_int(v: &Value, n: i64) -> bool {
    match v {
        Value::Bool(b) => (*b as i64) == n,
        Value::Number(x) => x.as_f64() == Some(n as f64),
        _ => false,
    }
}

fn str_of(v: &Value) -> Option<&str> {
    v.as_str()
}

fn read_native(z: &mut Zip, files: &[Entry]) -> VxResult<Native> {
    let by_name: BTreeMap<&str, &Entry> = files.iter().map(|e| (e.name.as_str(), e)).collect();
    let Some(m) = by_name.get(MANIFEST) else {
        return Err(bad(format!(
            "This is not a native mod: it has no {MANIFEST}"
        )));
    };
    let raw = read(z, m, MAX_TOML)?;
    let data: Value = std::str::from_utf8(&raw)
        .ok()
        .and_then(|t| serde_json::from_str(t).ok())
        .ok_or_else(|| bad(format!("{MANIFEST} is not valid JSON")))?;
    let known = [
        "schema", "id", "version", "game", "horizon", "mixins", "hooks",
    ];
    let Some(obj) = data.as_object() else {
        return Err(bad(format!("{MANIFEST} has fields Horizon does not know")));
    };
    if obj.keys().any(|k| !known.contains(&k.as_str())) {
        return Err(bad(format!("{MANIFEST} has fields Horizon does not know")));
    }
    let id = str_of(&data["id"]).unwrap_or("");
    if !py_eq_int(&data["schema"], 1) || data["id"].as_str().is_none() || !ID.is_match(id) {
        return Err(bad(format!("{MANIFEST} has no valid schema and id")));
    }
    let version = str_of(&data["version"]);
    let game = str_of(&data["game"]);
    let ok_text =
        |v: Option<&str>, max: usize| v.is_some_and(|s| !s.is_empty() && s.chars().count() <= max);
    if !(ok_text(version, 64) && ok_text(game, 16)) {
        return Err(bad(format!("{MANIFEST} has no valid version and game")));
    }
    let (horizon, mixins) = (str_of(&data["horizon"]), str_of(&data["mixins"]));
    if !(horizon.is_some_and(|h| REVISION.is_match(h))
        && mixins.is_some_and(|m| REVISION.is_match(m)))
    {
        return Err(bad(format!(
            "{MANIFEST} must pin exact Horizon and horizon-mixins commits"
        )));
    }
    let hooks = match obj.get("hooks") {
        None | Some(Value::Null) => None,
        Some(v) => match int_of(v) {
            Some(h) if h >= 1 && !v.is_boolean() => Some(h),
            _ => return Err(bad(format!("{MANIFEST} has an invalid hooks version"))),
        },
    };
    let prefix = format!("mixins/{id}/");
    for name in by_name.keys() {
        if *name != MANIFEST && (!name.starts_with(&prefix) || !allowed(&name[prefix.len()..])) {
            return Err(bad(format!(
                "The mod holds an unexpected file: {}",
                short(name)
            )));
        }
    }
    let mixin_name = format!("{prefix}{MIXIN}");
    let Some(me) = by_name.get(mixin_name.as_str()) else {
        return Err(bad(format!("The mod has no {MIXIN}")));
    };
    let mixin = toml_value(&read(z, me, MAX_TOML)?, MIXIN)?;
    let (head, compat) = (&mixin["mod"], &mixin["compatibility"]);
    if !head.is_object() || head["id"].as_str() != Some(id) || head["version"].as_str() != version {
        return Err(bad(format!("{MIXIN} and {MANIFEST} name different mods")));
    }
    if !compat.is_object() || compat["horizon_revision"].as_str() != horizon {
        return Err(bad(format!(
            "{MIXIN} and {MANIFEST} pin different Horizon commits"
        )));
    }
    let unsupported = UNSUPPORTED_TABLES
        .iter()
        .filter(|(k, _)| mixin.get(*k).is_some())
        .map(|(_, t)| t.to_string())
        .collect();
    Ok(Native {
        flat: false,
        id: id.into(),
        version: version.unwrap().into(),
        game: game.unwrap().into(),
        horizon: horizon.unwrap().into(),
        mixins: mixins.unwrap().into(),
        hooks,
        crates: mixin.get("crate").is_some(),
        unsupported,
    })
}

/// Read the native pins from the flat SDK manifest. The content API is a separate field.
fn read_flat_native(z: &mut Zip, files: &[Entry]) -> VxResult<Info> {
    let data = manifest(z, files, CONTENT)?;
    let (id, version) = id_version(&data, CONTENT)?;
    let reserved = matches!(
        id.as_str(),
        "minecraft" | "c" | "horizon" | "con" | "prn" | "aux" | "nul"
    ) || (id.len() == 4
        && (id.starts_with("com") || id.starts_with("lpt"))
        && matches!(id.as_bytes()[3], b'1'..=b'9'));
    if reserved
        || data["api"].as_str() != Some("0.2")
        || !data["capabilities"].is_array()
        || data.get("wasm").is_some()
    {
        return Err(bad(
            "The native package has an invalid manifest or content API",
        ));
    }
    let native = &data["native"];
    let game = native["game"]
        .as_str()
        .filter(|s| !s.is_empty() && s.len() <= 16);
    let horizon = native["horizon"].as_str().filter(|s| REVISION.is_match(s));
    let mixins = native["mixins"].as_str().filter(|s| REVISION.is_match(s));
    let (Some(game), Some(horizon), Some(mixins)) = (game, horizon, mixins) else {
        return Err(bad(
            "The native package must pin its game and exact Horizon and horizon-mixins commits",
        ));
    };
    let allowed_native = [
        "game",
        "horizon",
        "mixins",
        "mixin",
        "module",
        "bridge",
        "state",
        "loop",
        "world_control",
    ];
    if !native.is_object()
        || native
            .as_object()
            .unwrap()
            .keys()
            .any(|k| !allowed_native.contains(&k.as_str()))
    {
        return Err(bad("The native package has unknown native fields"));
    }
    for key in ["mixin", "module", "bridge", "state", "loop"] {
        if native.get(key).is_some_and(|v| !v.is_array()) {
            return Err(bad("The native package has an invalid native declaration"));
        }
    }
    if native.get("world_control").is_some_and(|v| !v.is_boolean()) {
        return Err(bad(
            "The native package has an invalid world_control declaration",
        ));
    }
    for e in files {
        if e.name == "mod.wasm" || !content_allowed(&e.name) {
            return Err(bad(format!(
                "The mod holds an unexpected file: {}",
                short(&e.name)
            )));
        }
    }
    if !files.iter().any(|e| e.name == "Cargo.toml")
        || !files.iter().any(|e| e.name == "src/lib.rs")
    {
        return Err(bad(
            "The native package must include Cargo.toml and src/lib.rs",
        ));
    }
    let name = name_of(&data, &id);
    Ok(Info {
        kind: "native".into(),
        id: id.clone(),
        name,
        version: version.clone(),
        sha256: String::new(),
        size: 0,
        native: Some(Native {
            flat: true,
            id,
            version,
            game: game.into(),
            horizon: horizon.into(),
            mixins: mixins.into(),
            hooks: None,
            crates: false,
            unsupported: vec![],
        }),
        manifest: data,
    })
}

fn name_of(table: &Value, fallback: &str) -> String {
    match table["name"].as_str() {
        Some(n) if !n.is_empty() => n.chars().take(120).collect(),
        _ => fallback.to_string(),
    }
}

/// What a mod file is. Refuses anything that is not exactly what its extension promises.
pub fn read_file(path: &Path) -> VxResult<Info> {
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let Some(kind) = kind_of(&suffix(&file_name)) else {
        return Err(bad(
            "VortexMC reads .hmod, .hnmod, .hpack and .hshader files",
        ));
    };
    let size = std::fs::metadata(path)
        .map_err(|e| {
            bad(format!(
                "Could not read {file_name}: {}",
                vx_core::fsutil::os_error(&e, path)
            ))
        })?
        .len();
    if size > MAX_FILE {
        return Err(bad("Mod files can be 64 MiB at most"));
    }
    #[cfg(test)]
    {
        let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        *LISTING_HASHES.lock().unwrap().entry(canonical).or_default() += 1;
    }
    let sha256 = vx_core::security::hash_file(path, "sha256").map_err(|e| {
        bad(format!(
            "Could not read {file_name}: {}",
            vx_core::fsutil::os_error(&e, path)
        ))
    })?;
    let mut z =
        open_zip(path).map_err(|_| bad(format!("{file_name} is not a readable mod file")))?;
    let unreadable = |e: VxError| {
        if e.code == "bad_mod_file" {
            e
        } else {
            bad(format!("{file_name} is not a readable mod file"))
        }
    };
    if kind == "native" {
        let files = entries(&mut z, MAX_NATIVE_ENTRIES, MAX_FILE, MAX_FILE).map_err(unreadable)?;
        let native = read_native(&mut z, &files).map_err(unreadable)?;
        return Ok(Info {
            kind: kind.into(),
            id: native.id.clone(),
            name: native.id.clone(),
            version: native.version.clone(),
            sha256,
            size,
            native: Some(native),
            manifest: json!({}),
        });
    }
    let files = entries(
        &mut z,
        MAX_CONTENT_FILES,
        MAX_CONTENT_ENTRY,
        MAX_CONTENT_TOTAL,
    )
    .map_err(unreadable)?;
    if files.iter().any(|e| e.name == MANIFEST) {
        return Err(bad(
            "A .hmod with a legacy native manifest contains native code and must use .hnmod",
        ));
    }
    if kind == "content" {
        let data = manifest(&mut z, &files, CONTENT)?;
        if data.get("native").is_some() {
            let native_files =
                entries(&mut z, MAX_NATIVE_ENTRIES, MAX_FILE, MAX_FILE).map_err(unreadable)?;
            let mut info = read_flat_native(&mut z, &native_files).map_err(unreadable)?;
            info.sha256 = sha256;
            info.size = size;
            return Ok(info);
        }
    }
    let r = match kind {
        "content" => content(&mut z, &files),
        "pack" => pack(&mut z, &files),
        _ => shader(&mut z, &files),
    }
    .map_err(unreadable)?;
    Ok(Info {
        kind: kind.into(),
        sha256,
        size,
        ..r
    })
}

/// A bounded cache used only by the installed-mod listing. The complete archive is still
/// validated by `read_file`; size and modification time invalidate cached results.
pub fn read_listed(path: &Path) -> VxResult<Info> {
    let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let metadata = std::fs::metadata(path).map_err(|e| {
        bad(format!(
            "Could not read {}: {}",
            name_of_path(path),
            vx_core::fsutil::os_error(&e, path)
        ))
    })?;
    let modified = metadata
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos());
    let key = (canonical, metadata.len(), modified);
    if let Some(info) = LISTING_CACHE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&key)
    {
        return info.clone();
    }
    let info = read_file(path);
    let mut cache = LISTING_CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if cache.len() >= LISTING_CACHE_CAP {
        cache.clear();
    }
    // a transient IO error must be retried, so only validation results are kept
    if info.as_ref().err().is_none_or(crate::is_validation) {
        cache.insert(key, info.clone());
    }
    info
}

fn name_of_path(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn manifest(z: &mut Zip, files: &[Entry], name: &str) -> VxResult<Value> {
    let Some(e) = files.iter().find(|e| e.name == name) else {
        return Err(bad(format!("The file has no {name}")));
    };
    let raw = read(z, &e.clone(), MAX_TOML)?;
    toml_value(&raw, name)
}

fn id_version(data: &Value, name: &str) -> VxResult<(String, String)> {
    match (data["id"].as_str(), data["version"].as_str()) {
        (Some(i), Some(v)) if ID.is_match(i) && !v.is_empty() => {
            Ok((i.into(), v.chars().take(64).collect()))
        }
        _ => Err(bad(format!("{name} has no valid id and version"))),
    }
}

fn info(kind: &str, id: String, name: String, version: String, manifest: Value) -> Info {
    Info {
        kind: kind.into(),
        id,
        name,
        version,
        sha256: String::new(),
        size: 0,
        native: None,
        manifest,
    }
}

fn is_root_doc(name: &str) -> bool {
    let ext_ok = !name.contains('.') || name.ends_with(".md") || name.ends_with(".txt");
    if !ext_ok {
        return false;
    }
    let upper = name.to_ascii_uppercase();
    TEXT_NAMES
        .iter()
        .any(|t| upper.starts_with(t) || upper.contains(t))
        || upper.starts_with("CHANGELOG")
}

/// Allowed entries inside a `.hmod` package: manifest, resources, WASM binary, Cargo/metadata files, docs, and `src/`.
fn content_allowed(name: &str) -> bool {
    if name == CONTENT {
        return true;
    }
    let top = name.split('/').next().unwrap_or("");
    if matches!(top, "assets" | "data") {
        return true;
    }
    if !name.contains('/') {
        return matches!(
            name,
            "mod.wasm" | "Cargo.toml" | "Cargo.lock" | "uses.json" | ".gitignore" | "icon.png"
        ) || is_root_doc(name);
    }
    if top == "src" {
        return [".rs", ".toml", ".json", ".wgsl", ".glsl", ".txt", ".md"]
            .iter()
            .any(|ext| name.ends_with(ext));
    }
    false
}

fn content(z: &mut Zip, files: &[Entry]) -> VxResult<Info> {
    let data = manifest(z, files, CONTENT)?;
    let (id, version) = id_version(&data, CONTENT)?;
    for e in files {
        if !content_allowed(&e.name) {
            return Err(bad(format!(
                "The mod holds an unexpected file: {}",
                short(&e.name)
            )));
        }
    }
    let name = name_of(&data, &id);
    Ok(info("content", id, name, version, data))
}

fn shader(z: &mut Zip, files: &[Entry]) -> VxResult<Info> {
    let data = manifest(z, files, SHADER)?;
    let (id, version) = id_version(&data, SHADER)?;
    let name = name_of(&data, &id);
    Ok(info("shader", id, name, version, data))
}

/// api/mod-index.md: the only things an .hpack's overrides/ may hold.
pub fn override_allowed(rest: &str, mod_ids: &HashSet<String>) -> bool {
    let parts: Vec<&str> = rest.split('/').collect();
    if PACK_FILES.contains(&rest)
        || (parts.len() == 2 && parts[0] == "resourcepacks" && parts[1].ends_with(".zip"))
    {
        return true;
    }
    parts.len() >= 4
        && parts[0] == "horizon-mods"
        && parts[1] == ".horizon-mod-data"
        && mod_ids.contains(parts[2])
}

fn pack(z: &mut Zip, files: &[Entry]) -> VxResult<Info> {
    let data = manifest(z, files, PACK)?;
    if !py_eq_int(&data["format"], 1) {
        return Err(bad("This pack needs a newer VortexMC"));
    }
    let (id, version) = id_version(&data, PACK)?;
    let empty = vec![];
    let mods = match data.get("mods") {
        None => &empty,
        Some(Value::Array(a)) if a.len() <= 500 => a,
        _ => return Err(bad(format!("{PACK} has no valid mod list"))),
    };
    for m in mods {
        let ok = m["id"].as_str().is_some_and(|i| ID.is_match(i))
            && m["version"].is_string()
            && m["sha256"].as_str().is_some_and(|s| SHA256.is_match(s));
        if !ok {
            return Err(bad(format!(
                "{PACK} lists a mod without an id, version and sha256"
            )));
        }
    }
    let ids: HashSet<String> = mods
        .iter()
        .map(|m| m["id"].as_str().unwrap().into())
        .collect();
    let mut total = 0u64;
    for e in files {
        if e.name == PACK {
            continue;
        }
        if !e.name.starts_with("overrides/")
            || !override_allowed(&e.name["overrides/".len()..], &ids)
        {
            return Err(bad(format!(
                "The pack holds a file it may not: {}",
                short(&e.name)
            )));
        }
        total = total.saturating_add(e.size);
        if e.size > MAX_FILE || total > 256 * 1024 * 1024 {
            return Err(bad("The pack's overrides are too big"));
        }
    }
    let name = name_of(&data, &id);
    Ok(info("pack", id, name, version, data))
}

fn extract(z: &mut Zip, e: &Entry, target: &Path) -> VxResult<()> {
    let entry = vx_core::security::ZipEntry {
        index: e.index,
        name: e.name.clone(),
        raw_name: e.name.clone(),
        size: e.size,
    };
    vx_core::security::extract_member(z, &entry, target, MAX_FILE).map(|_| ())
}

/// Writes one checked bundle's sources to `dest` (dest/mixins/<id>/...), re-reading the file so what is compiled is
/// what was checked, never a stale copy.
pub fn unpack_native(path: &Path, dest: &Path) -> VxResult<Native> {
    let info = read_file(path)?;
    let Some(native) = info.native else {
        return Err(bad("This is not a native mod"));
    };
    if native.flat {
        return Err(bad("Flat native packages require the SDK build pipeline"));
    }
    let prefix = format!("mixins/{}/", info.id);
    let mut z = open_zip(path)?;
    for e in entries(&mut z, MAX_NATIVE_ENTRIES, MAX_FILE, MAX_FILE)? {
        if e.name.starts_with(&prefix) {
            let target = safe_join(dest, &e.name)?;
            extract(&mut z, &e, &target)?;
        }
    }
    Ok(native)
}

/// One `overrides/...` member of a checked pack into the game folder.
pub fn extract_override(pack: &Path, name: &str, game_dir: &Path) -> VxResult<()> {
    let rest = &name["overrides/".len()..];
    let target = safe_join(game_dir, rest)?;
    let mut z = open_zip(pack)?;
    let files = entries(
        &mut z,
        MAX_CONTENT_FILES,
        MAX_CONTENT_ENTRY,
        MAX_CONTENT_TOTAL,
    )?;
    let Some(e) = files.iter().find(|e| e.name == name) else {
        return Err(bad(format!("The pack has no {name}")));
    };
    extract(&mut z, e, &target)
}

/// The file members of a zip (no directories), for pack installs and reviews: (name, size).
pub fn members(path: &Path) -> VxResult<Vec<(String, u64)>> {
    let mut z = open_zip(path)?;
    Ok(walk_central(&mut z)?
        .into_iter()
        .filter(|c| !c.name.ends_with('/'))
        .map(|c| (c.name, c.size))
        .collect())
}

enum Source {
    File(PathBuf),
    Bytes(Vec<u8>),
}

/// A bundle folder (an unpacked .hnmod, or a source folder with horizon-mixin.toml) as a checked .hnmod.
pub fn pack_folder(folder: &Path, out: &Path, default_mixins: &str) -> VxResult<Info> {
    let root = vx_core::security::resolve(folder);
    let mut files = Vec::new();
    walk(&root, &mut files)?;
    files.sort();
    let total: u64 = files
        .iter()
        .map(|p| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0))
        .sum();
    if files.len() > MAX_NATIVE_ENTRIES || total > MAX_FILE {
        return Err(bad("The folder is too big to be a native mod"));
    }
    let mut names: BTreeMap<String, Source> = files
        .iter()
        .map(|p| {
            let rel = p
                .strip_prefix(&root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            (rel, Source::File(p.clone()))
        })
        .collect();
    if !names.contains_key(MANIFEST) && names.contains_key(MIXIN) {
        names = from_source(&root, names, default_mixins)?;
    }
    if !names.contains_key(MANIFEST) {
        return Err(bad(format!("The folder has no {MANIFEST} or {MIXIN}")));
    }
    let io = |e: std::io::Error| VxError::fs(vx_core::fsutil::os_error(&e, out));
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut w = zip::ZipWriter::new(&mut buf);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .last_modified_time(zip::DateTime::default())
            .unix_permissions(0o644);
        for (name, source) in &names {
            w.start_file(name.as_str(), opts)
                .map_err(|e| VxError::fs(e.to_string()))?;
            let data = match source {
                Source::Bytes(b) => b.clone(),
                Source::File(p) => std::fs::read(p).map_err(io)?,
            };
            w.write_all(&data).map_err(io)?;
        }
        w.finish().map_err(|e| VxError::fs(e.to_string()))?;
    }
    std::fs::write(out, buf.into_inner()).map_err(io)?;
    read_file(out)
}

/// `rglob("*")`: files, refusing any link.
fn walk(dir: &Path, out: &mut Vec<PathBuf>) -> VxResult<()> {
    let rd = std::fs::read_dir(dir).map_err(|e| VxError::fs(vx_core::fsutil::os_error(&e, dir)))?;
    for e in rd.flatten() {
        let p = e.path();
        let meta = std::fs::symlink_metadata(&p).map_err(|e| VxError::fs(e.to_string()))?;
        if meta.file_type().is_symlink() {
            let n: String = p
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .chars()
                .take(80)
                .collect();
            return Err(bad(format!("The folder holds a link: {n}")));
        }
        if meta.is_dir() {
            walk(&p, out)?;
        } else if meta.is_file() {
            out.push(p);
        }
    }
    Ok(())
}

fn from_source(
    root: &Path,
    names: BTreeMap<String, Source>,
    default_mixins: &str,
) -> VxResult<BTreeMap<String, Source>> {
    let raw = std::fs::read(root.join(MIXIN)).map_err(|e| VxError::fs(e.to_string()))?;
    let data = toml_value(&raw, MIXIN)?;
    let empty = json!({});
    let head = if vx_core::bridge::truthy(&data["mod"]) {
        &data["mod"]
    } else {
        &empty
    };
    let compat = if vx_core::bridge::truthy(&data["compatibility"]) {
        &data["compatibility"]
    } else {
        &empty
    };
    let revision = compat.get("horizon_revision").and_then(Value::as_str);
    let Some(revision) = revision.filter(|r| REVISION.is_match(r)) else {
        return Err(bad(format!(
            "{MIXIN} must pin a Horizon commit ([compatibility] horizon_revision)"
        )));
    };
    let (id, version) = match (
        head.get("id").and_then(Value::as_str),
        head.get("version").and_then(Value::as_str),
    ) {
        (Some(i), Some(v)) if ID.is_match(i) && !v.is_empty() => (i.to_string(), v.to_string()),
        _ => return Err(bad(format!("{MIXIN} has no valid [mod] id and version"))),
    };
    let mut packed: BTreeMap<String, Source> = names
        .into_iter()
        .map(|(n, s)| (format!("mixins/{id}/{n}"), s))
        .collect();
    let mut m = Map::new();
    m.insert("schema".into(), json!(1));
    m.insert("id".into(), json!(id));
    m.insert("version".into(), json!(version));
    m.insert("game".into(), json!("26.3"));
    m.insert("horizon".into(), json!(revision));
    m.insert("mixins".into(), json!(default_mixins));
    let text = vx_core::pyjson::dumps(&Value::Object(m), vx_core::pyjson::Style::Default);
    packed.insert(MANIFEST.into(), Source::Bytes(text.into_bytes()));
    Ok(packed)
}

pub fn hooks_needed(mods: &[Native]) -> i64 {
    mods.iter().map(|m| m.hooks.unwrap_or(0)).max().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listed_files_are_hashed_once_until_their_stamp_changes() {
        let dir = tempfile::tempdir().unwrap();
        let manifest = b"id = \"cache_test\"\nversion = \"1\"\n";
        let mut bytes = std::io::Cursor::new(Vec::new());
        {
            let mut writer = zip::ZipWriter::new(&mut bytes);
            writer
                .start_file("horizon-mod.toml", zip::write::SimpleFileOptions::default())
                .unwrap();
            writer.write_all(manifest).unwrap();
            writer.finish().unwrap();
        }
        let archive = bytes.into_inner();
        let game_dir = dir.path();
        let mod_dir = game_dir.join(crate::store::CONTENT_DIR);
        std::fs::create_dir_all(&mod_dir).unwrap();
        let paths: Vec<_> = (0..200)
            .map(|i| mod_dir.join(format!("mod_{i}.hmod")))
            .collect();
        for path in &paths {
            std::fs::write(path, &archive).unwrap();
        }
        crate::store::ModStore::new(game_dir).rows();
        crate::store::ModStore::new(game_dir).rows();
        for path in &paths {
            let canonical = std::fs::canonicalize(path).unwrap();
            assert_eq!(LISTING_HASHES.lock().unwrap().get(&canonical), Some(&1));
        }
        let changed = &paths[0];
        let mut changed_bytes = archive;
        changed_bytes.extend_from_slice(b"changed");
        std::fs::write(changed, changed_bytes).unwrap();
        crate::store::ModStore::new(game_dir).rows();
        let canonical = std::fs::canonicalize(changed).unwrap();
        assert_eq!(LISTING_HASHES.lock().unwrap().get(&canonical), Some(&2));
    }

    fn write_hmod(path: &Path, entries: &[(&str, &[u8])]) {
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut w = zip::ZipWriter::new(&mut buf);
            let opts = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            for (name, body) in entries {
                w.start_file(*name, opts).unwrap();
                w.write_all(body).unwrap();
            }
            w.finish().unwrap();
        }
        std::fs::write(path, buf.into_inner()).unwrap();
    }

    #[test]
    fn hmod_allows_cargo_lock_wasm_and_sources() {
        let dir = tempfile::tempdir().unwrap();
        let mod_path = dir.path().join("jade_horizon.hmod");
        let manifest = br#"id = "jade_horizon"
version = "0.1.2"
name = "Jade for Horizon"
"#;
        write_hmod(
            &mod_path,
            &[
                ("horizon-mod.toml", manifest),
                ("Cargo.lock", b"# lockfile\n"),
                ("Cargo.toml", b"[package]\nname = \"jade\"\n"),
                ("mod.wasm", b"\0asm\x01\0\0\0"),
                ("src/lib.rs", b"pub fn init() {}\n"),
                ("uses.json", b"{}"),
                ("LICENSE", b"MIT"),
                ("ARTWORK_LICENSE.md", b"CC-BY-4.0"),
                ("NOTICE.md", b"notice"),
                ("README.md", b"# Jade"),
                ("icon.png", b"\x89PNG\r\n\x1a\n"),
                ("assets/jade_horizon/lang/en_us.json", b"{}"),
            ],
        );
        let info = read_file(&mod_path).expect("modern .hmod with Cargo.lock should load");
        assert_eq!(info.kind, "content");
        assert_eq!(info.id, "jade_horizon");
        assert_eq!(info.version, "0.1.2");
    }

    #[test]
    fn hmod_still_refuses_unexpected_files() {
        let dir = tempfile::tempdir().unwrap();
        let mod_path = dir.path().join("bad.hmod");
        write_hmod(
            &mod_path,
            &[
                ("horizon-mod.toml", b"id = \"bad\"\nversion = \"1.0.0\"\n"),
                ("evil.exe", b"MZ"),
            ],
        );
        let err = read_file(&mod_path).unwrap_err();
        assert_eq!(err.code, "bad_mod_file");
        assert!(err.message.contains("unexpected file: evil.exe"), "{err:?}");
    }
}
