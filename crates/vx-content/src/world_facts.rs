//! services/world_facts.py: what a world transfer needs to know about a world and a target, read without trusting
//! anything. Folder names that land on disk are cleaned for every OS.

use crate::worlds::{tag_int, tag_text, tag_truthy, MAX_LEVEL_DAT};
use regex::Regex;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use vx_core::nbt::{self, Tag};
use vx_core::security::{open_jar, read_member, MAX_JAR_BYTES};
use vx_core::{VxError, VxResult};

pub const MAX_VERSION_JSON: u64 = 64 * 1024;
pub const MAX_FOLDER: usize = 80;
pub const FALLBACK_NAME: &str = "World";
const MODDED_KEYS: [&str; 6] = ["FML", "fml", "forge", "Forge", "fabric", "quilt"];
const LEVELS: [&str; 3] = ["red", "amber", "blue"];

static RELEASE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\d+)\.(\d+)(?:\.(\d+))?$").unwrap());

/// pack_formats.version_key: (major, minor, patch) of a release name, None for snapshots and odd ids.
pub fn version_key(mc: &str) -> Option<(u64, u64, u64)> {
    let m = RELEASE.captures(mc)?;
    let n = |i| {
        m.get(i)
            .map(|x| x.as_str().parse().unwrap_or(0))
            .unwrap_or(0)
    };
    Some((n(1), n(2), n(3)))
}

fn data_version(v: Option<i64>) -> Value {
    match v {
        Some(n) if 0 < n && n < 1 << 31 => json!(n),
        _ => Value::Null,
    }
}

/// Name, data version, version name, last played and whether it was ever modded. Damaged: `damaged: true`.
pub fn level_facts(folder: &Path) -> Value {
    let bad = json!({"damaged": true, "name": "", "data_version": null, "version": "", "last_played": null, "modded": false});
    let file = folder.join("level.dat");
    let Ok(md) = std::fs::symlink_metadata(&file) else {
        return bad;
    };
    if md.file_type().is_symlink() || md.len() > MAX_LEVEL_DAT {
        return bad;
    }
    let Ok(bytes) = std::fs::read(&file) else {
        return bad;
    };
    let Ok((_, root)) = nbt::loads(&bytes) else {
        return bad;
    };
    let Some(Tag::Compound(data)) = root.get("Data") else {
        return bad;
    };
    let version = match data.get("Version") {
        Some(Tag::Compound(c)) => c.clone(),
        _ => nbt::Compound::default(),
    };
    let played = tag_int(data.get("LastPlayed")).filter(|p| *p > 0);
    let modded = tag_truthy(data.get("WasModded"))
        || MODDED_KEYS
            .iter()
            .any(|k| root.get(k).is_some() || data.get(k).is_some());
    let dv = match data_version(tag_int(data.get("DataVersion"))) {
        Value::Null => data_version(tag_int(version.get("Id"))),
        v => v,
    };
    json!({"damaged": false, "name": tag_text(data.get("LevelName"), 80), "data_version": dv,
        "version": tag_text(version.get("Name"), 32),
        "last_played": played.map(|p| json!(p as f64 / 1000.0)).unwrap_or(Value::Null), "modded": modded})
}

/// `world_version` from a client jar's version.json, or None.
pub fn world_version_in_jar(jar: &Path) -> Option<i64> {
    if std::fs::metadata(jar).ok()?.len() > MAX_JAR_BYTES {
        return None;
    }
    let mut zf = open_jar(jar).ok()?;
    let raw = read_member(&mut zf, "version.json", MAX_VERSION_JSON).ok()?;
    let v: Value = serde_json::from_slice(&raw).ok()?;
    match data_version(tag_int_of(&v["world_version"])) {
        Value::Number(n) => n.as_i64(),
        _ => None,
    }
}

fn tag_int_of(v: &Value) -> Option<i64> {
    v.as_i64()
}

/// Data version per Minecraft version, from the installed client jar, cached by the jar's size and time.
pub struct DataVersions {
    jar_of: Box<dyn Fn(&str) -> VxResult<PathBuf> + Send + Sync>,
    seen: Mutex<HashMap<(String, u64, u128), Option<i64>>>,
}

impl DataVersions {
    pub fn new(jar_of: impl Fn(&str) -> VxResult<PathBuf> + Send + Sync + 'static) -> Self {
        Self {
            jar_of: Box::new(jar_of),
            seen: Mutex::new(HashMap::new()),
        }
    }

    pub fn of(&self, mc: &str) -> Option<i64> {
        let jar = (self.jar_of)(mc).ok()?;
        let md = std::fs::metadata(&jar).ok()?;
        let mtime = md
            .modified()
            .ok()?
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_nanos();
        let key = (jar.to_string_lossy().to_string(), md.len(), mtime);
        let mut seen = self.seen.lock().unwrap();
        *seen
            .entry(key)
            .or_insert_with(|| world_version_in_jar(&jar))
    }
}

/// newer | older | same | unknown: the world against the target game.
pub fn compare(world: &Value, target_mc: &str, target_dv: Option<i64>) -> &'static str {
    let wdv = world["data_version"].as_i64().filter(|v| *v != 0);
    if let (Some(w), Some(t)) = (wdv, target_dv.filter(|v| *v != 0)) {
        return if w > t {
            "newer"
        } else if w < t {
            "older"
        } else {
            "same"
        };
    }
    let (a, b) = (
        version_key(world["version"].as_str().unwrap_or("")),
        version_key(target_mc),
    );
    match (a, b) {
        (Some(a), Some(b)) => {
            if a > b {
                "newer"
            } else if a < b {
                "older"
            } else {
                "same"
            }
        }
        _ => "unknown",
    }
}

/// Red: newer than the target. Amber: older. Blue: modded, and "unknown".
pub fn flags(
    world: &Value,
    target: &Value,
    target_dv: Option<i64>,
    source_loader: &str,
) -> Vec<Value> {
    let mut out = Vec::new();
    match compare(
        world,
        target["mc_version"].as_str().unwrap_or(""),
        target_dv,
    ) {
        "newer" => out.push(json!({"level": "red", "code": "newer"})),
        "older" => out.push(json!({"level": "amber", "code": "older"})),
        "unknown" => out.push(json!({"level": "blue", "code": "unknown"})),
        _ => {}
    }
    if vx_core::bridge::truthy(&world["modded"]) || !source_loader.is_empty() {
        let same =
            !source_loader.is_empty() && source_loader == target["loader"].as_str().unwrap_or("");
        out.push(json!({"level": "blue", "code": if same { "modded_same" } else { "modded" }, "loader": source_loader}));
    }
    out
}

pub fn worst(found: &[Value]) -> &'static str {
    LEVELS
        .iter()
        .find(|lv| found.iter().any(|f| f["level"] == **lv))
        .copied()
        .unwrap_or("")
}

// --- names on disk ---
fn bad_char(c: char) -> bool {
    "<>:\"/\\|?*".contains(c) || (c as u32) < 32 || c == '\x7f'
}

fn reserved(stem: &str) -> bool {
    let s = stem.to_lowercase();
    matches!(
        s.as_str(),
        "con" | "prn" | "aux" | "nul" | "conin$" | "conout$"
    ) || (s.len() == 4
        && (s.starts_with("com") || s.starts_with("lpt"))
        && s.as_bytes()[3].is_ascii_digit())
}

/// A folder name every OS can hold, close to what the person sees.
pub fn sanitize_folder(name: &Value) -> String {
    let text: String = match name.as_str() {
        Some(s) => s
            .chars()
            .map(|c| if bad_char(c) { '_' } else { c })
            .collect(),
        None => String::new(),
    };
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let t: String = collapsed
        .trim_start_matches('.')
        .chars()
        .take(MAX_FOLDER)
        .collect();
    let t = t.trim_end_matches([' ', '.']).to_string();
    if t.is_empty() || t.chars().all(|c| c == '_' || c == ' ' || c == '.') {
        return FALLBACK_NAME.into();
    }
    if reserved(t.split('.').next().unwrap_or("").trim()) {
        return format!("{t}_");
    }
    t
}

fn taken_names(saves: &Path) -> std::collections::HashSet<String> {
    std::fs::read_dir(saves)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.file_name().to_string_lossy().to_lowercase())
                .collect()
        })
        .unwrap_or_default()
}

/// `name`, or `name (2)`, `name (3)`... when taken (case-insensitive).
pub fn free_folder(saves: &Path, name: &str) -> VxResult<String> {
    let base = sanitize_folder(&json!(name));
    let taken = if saves.is_dir() {
        taken_names(saves)
    } else {
        Default::default()
    };
    if !taken.contains(&base.to_lowercase()) {
        return Ok(base);
    }
    for n in 2..1000 {
        let head: String = base.chars().take(MAX_FOLDER - 6).collect();
        let c = format!("{head} ({n})");
        if !taken.contains(&c.to_lowercase()) {
            return Ok(c);
        }
    }
    Err(VxError::validation(
        "Too many worlds with that name already exist",
    ))
}

pub fn name_taken(saves: &Path, name: &str) -> bool {
    saves.is_dir() && taken_names(saves).contains(&name.to_lowercase())
}

/// The real folder name in `saves` that matches `name` (case-insensitive). An error when it has gone since
/// `name_taken` looked, so a caller never has to unwrap the lookup.
pub fn existing_name(saves: &Path, name: &str) -> VxResult<String> {
    let want = name.to_lowercase();
    let found = std::fs::read_dir(saves)?
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .find(|n| n.to_lowercase() == want);
    found.ok_or_else(|| {
        VxError::validation(format!(
            "{name} changed while it was being replaced. Try again."
        ))
    })
}

/// True when another program (the game) holds session.lock. Missing or unreadable: not known to be open.
pub fn session_locked(folder: &Path) -> bool {
    let lock = folder.join("session.lock");
    let ok = std::fs::symlink_metadata(&lock).is_ok_and(|m| m.is_file());
    if !ok {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::io::AsRawFd;
        let f = match std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&lock)
        {
            Ok(f) => f,
            Err(_) => return false,
        };
        let mut fl: libc::flock = unsafe { std::mem::zeroed() };
        fl.l_type = libc::F_WRLCK as _;
        fl.l_whence = libc::SEEK_SET as _;
        // F_GETLK reports a conflicting lock without taking one (Python's lockf(LOCK_EX | LOCK_NB) then unlock)
        if unsafe { libc::fcntl(f.as_raw_fd(), libc::F_GETLK, &mut fl) } != 0 {
            return true;
        }
        fl.l_type != libc::F_UNLCK as libc::c_short
    }
    #[cfg(windows)]
    {
        // Minecraft takes a byte-range lock (LockFileEx) on session.lock; opening the file
        // still succeeds, so probe the lock with a non-blocking exclusive attempt instead.
        let f = match std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&lock)
        {
            Ok(f) => f,
            Err(_) => return true,
        };
        match f.try_lock() {
            Ok(()) => {
                let _ = f.unlock();
                false
            }
            Err(_) => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn existing_name_finds_the_folder_or_errors_when_it_is_gone() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir(d.path().join("My World")).unwrap();
        assert_eq!(existing_name(d.path(), "my world").unwrap(), "My World");
        std::fs::remove_dir(d.path().join("My World")).unwrap();
        assert!(existing_name(d.path(), "My World").is_err());
    }
}
