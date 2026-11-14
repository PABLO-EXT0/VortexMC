//! services/worlds.py: worlds of an instance, `minecraft/saves/<folder>/level.dat`. Read-only; names, versions and
//! icons read from a world are untrusted text, capped before they reach the UI.

use crate::clean_text;
use base64::Engine;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use vx_core::nbt::{self, Tag};
use vx_core::security::safe_join;
use vx_core::{VxError, VxResult};
use vx_game::instances::Instances;

pub const MAX_LEVEL_DAT: u64 = 4 * 1024 * 1024;
pub const MAX_ICON: u64 = 64 * 1024;
pub const MAX_WORLDS: usize = 500;
pub const SIZE_FILE_LIMIT: usize = 60_000;
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

/// (bytes, complete). Links are never followed.
pub fn dir_size(path: &Path, limit_files: usize) -> (u64, bool) {
    let (mut total, mut seen, mut stack) = (0u64, 0usize, vec![path.to_path_buf()]);
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in rd.flatten() {
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                stack.push(e.path());
            } else if ft.is_file() {
                seen += 1;
                if seen > limit_files {
                    return (total, false);
                }
                total += e.metadata().map(|m| m.len()).unwrap_or(0);
            }
        }
    }
    (total, true)
}

/// A small PNG as a data URL, or "" when it is missing, too big, or not a PNG.
pub fn png_data_url(path: &Path, limit: u64) -> String {
    let ok = std::fs::symlink_metadata(path)
        .map(|m| m.is_file() && m.len() <= limit)
        .unwrap_or(false);
    if !ok {
        return String::new();
    }
    match std::fs::read(path) {
        Ok(d) if d.starts_with(PNG) => format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(d)
        ),
        _ => String::new(),
    }
}

pub fn tag_int(t: Option<&Tag>) -> Option<i64> {
    match t? {
        Tag::Byte(v) => Some(*v as i64),
        Tag::Short(v) => Some(*v as i64),
        Tag::Int(v) => Some(*v as i64),
        Tag::Long(v) => Some(*v),
        _ => None,
    }
}

pub fn tag_text(t: Option<&Tag>, limit: usize) -> String {
    match t {
        Some(Tag::String(s)) => clean_text(s, limit),
        _ => String::new(),
    }
}

/// Python truthiness of a tag (`bool(data.get(...))`).
pub fn tag_truthy(t: Option<&Tag>) -> bool {
    match t {
        None => false,
        Some(Tag::Float(f)) => *f != 0.0,
        Some(Tag::Double(f)) => *f != 0.0,
        Some(Tag::String(s)) => !s.is_empty(),
        Some(Tag::ByteArray(b)) => !b.is_empty(),
        Some(Tag::List(_, l)) => !l.is_empty(),
        Some(Tag::Compound(c)) => !c.0.is_empty(),
        Some(Tag::IntArray(v)) => !v.is_empty(),
        Some(Tag::LongArray(v)) => !v.is_empty(),
        Some(t) => tag_int(Some(t)).unwrap_or(0) != 0,
    }
}

fn mode_name(m: i64) -> &'static str {
    match m {
        0 => "Survival",
        1 => "Creative",
        2 => "Adventure",
        3 => "Spectator",
        _ => "",
    }
}

/// What the world list shows, from level.dat. A damaged file gives `{"damaged": true}`.
pub fn read_level(folder: &Path) -> Value {
    let read = || -> VxResult<nbt::Compound> {
        let file = folder.join("level.dat");
        if std::fs::metadata(&file)?.len() > MAX_LEVEL_DAT {
            return Err(VxError::validation("level.dat is too large"));
        }
        let (_, root) = nbt::loads(&std::fs::read(&file)?)?;
        match root.get("Data") {
            Some(Tag::Compound(c)) => Ok(c.clone()),
            _ => Err(VxError::validation("level.dat has no world data")),
        }
    };
    let data = match read() {
        Ok(d) => d,
        Err(e) => {
            tracing::info!("Unreadable world {}: {}", folder.display(), e.message);
            return json!({"damaged": true});
        }
    };
    let version = match data.get("Version") {
        Some(Tag::Compound(c)) => tag_text(c.get("Name"), 32),
        _ => String::new(),
    };
    let played = tag_int(data.get("LastPlayed")).filter(|p| *p > 0);
    json!({"damaged": false, "title": tag_text(data.get("LevelName"), 80),
        "last_played": played.map(|p| json!(p as f64 / 1000.0)).unwrap_or(Value::Null),
        "mode": tag_int(data.get("GameType")).map(mode_name).unwrap_or(""),
        "hardcore": tag_truthy(data.get("hardcore")), "version": version})
}

pub type IsActive = Arc<dyn Fn(&str) -> bool + Send + Sync>;

pub struct Worlds {
    pub instances: Arc<Instances>,
    pub is_active: IsActive,
}

impl Worlds {
    pub fn new(instances: Arc<Instances>, is_active: IsActive) -> Self {
        Self {
            instances,
            is_active,
        }
    }

    pub fn saves(&self, instance_id: &str) -> VxResult<PathBuf> {
        self.instances.get(instance_id)?;
        Ok(self.instances.game_dir(instance_id)?.join("saves"))
    }

    /// One world's folder, contained in saves/. `world` is a folder name from the list.
    pub fn path(&self, instance_id: &str, world: &Value) -> VxResult<PathBuf> {
        let name = match world.as_str() {
            Some(s) if !s.contains('/') && !s.contains('\\') => s,
            _ => return Err(VxError::validation("Pick a world from the list")),
        };
        let saves = self.saves(instance_id)?;
        let folder = safe_join(&saves, name)?;
        let link = std::fs::symlink_metadata(&folder).is_ok_and(|m| m.file_type().is_symlink());
        if !folder.join("level.dat").is_file() || link {
            return Err(VxError::validation("That world is no longer there"));
        }
        Ok(folder)
    }

    pub fn list(&self, instance_id: &str) -> VxResult<Vec<Value>> {
        let saves = self.saves(instance_id)?;
        let mut found = Vec::new();
        if !saves.is_dir() {
            return Ok(found);
        }
        let mut names: Vec<_> = std::fs::read_dir(&saves)?
            .flatten()
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        names.sort();
        for name in names.into_iter().take(MAX_WORLDS) {
            let d = saves.join(&name);
            let link = std::fs::symlink_metadata(&d).is_ok_and(|m| m.file_type().is_symlink());
            if link || !d.is_dir() || !d.join("level.dat").is_file() {
                continue;
            }
            let Ok(folder) = self.path(instance_id, &json!(name)) else {
                continue;
            };
            let (size, complete) = dir_size(&folder, SIZE_FILE_LIMIT);
            let info = read_level(&folder);
            let title = info["title"]
                .as_str()
                .filter(|t| !t.is_empty())
                .unwrap_or(&name)
                .to_string();
            found.push(json!({"folder": name, "title": title, "damaged": info["damaged"],
                "last_played": info["last_played"], "mode": info["mode"].as_str().unwrap_or(""),
                "hardcore": info["hardcore"].as_bool().unwrap_or(false),
                "version": info["version"].as_str().unwrap_or(""),
                "size": size, "size_exact": complete, "icon": png_data_url(&folder.join("icon.png"), MAX_ICON)}));
        }
        found.sort_by(|a, b| {
            let k = |v: &Value| v["last_played"].as_f64().unwrap_or(0.0);
            k(b).partial_cmp(&k(a)).unwrap_or(std::cmp::Ordering::Equal)
        });
        Ok(found)
    }
}
