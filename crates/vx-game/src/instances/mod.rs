//! services/instances.py: a folder holding instance.json and the game directory.

pub mod cover;
mod duplicate;
pub mod icons;
pub mod risky;

use crate::launch::command::split_args;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use vx_core::fsutil::{read_json_backup, write_json};
use vx_core::{VxError, VxResult};

pub const DEFAULT_MEMORY: i64 = 4096;
pub const MEMORY_RANGE: (i64, i64) = (512, 262144);
pub const SIZE_RANGE: (i64, i64) = (320, 16384);
pub const HORIZON_MINECRAFT: &str = "26.3";
pub const CHANNELS: [&str; 2] = ["nightly", "native"];

fn valid_id(id: &str) -> bool {
    let b = id.as_bytes();
    !b.is_empty()
        && b.len() <= 64
        && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit())
        && b.iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
}

/// A fresh instance id: a slug of the name plus six random hex digits.
fn new_id(name: &str) -> String {
    let lower = name.to_lowercase();
    let mut slug = String::new();
    let mut gap = false;
    for c in lower.chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            if gap && !slug.is_empty() {
                slug.push('-');
            }
            gap = false;
            slug.push(c);
        } else {
            gap = true;
        }
    }
    let slug: String = slug.chars().take(40).collect();
    let slug = slug.trim_matches('-');
    let slug = if slug.is_empty() { "instance" } else { slug };
    format!("{slug}-{}", &uuid::Uuid::new_v4().simple().to_string()[..6])
}

fn number(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.0)
}

fn clean_name(v: &Value) -> VxResult<String> {
    let name = v.as_str().map(|s| s.trim().to_string()).unwrap_or_default();
    if name.is_empty() || name.chars().count() > 64 {
        return Err(VxError::validation(
            "Give the instance a name of up to 64 characters",
        ));
    }
    Ok(name)
}

fn whole(v: &Value, label: &str, lo: i64, hi: i64) -> VxResult<i64> {
    match v {
        Value::Number(n) => match n.as_i64() {
            Some(i) if (lo..=hi).contains(&i) => Ok(i),
            _ => Err(VxError::validation(format!(
                "{label} must be a whole number from {lo} to {hi}"
            ))),
        },
        _ => Err(VxError::validation(format!(
            "{label} must be a whole number from {lo} to {hi}"
        ))),
    }
}

/// One validated setting (`_clean`).
pub fn clean(field: &str, v: &Value) -> VxResult<Value> {
    Ok(match field {
        "name" => json!(clean_name(v)?),
        "memory_mb" => json!(whole(v, "Memory", MEMORY_RANGE.0, MEMORY_RANGE.1)?),
        "width" | "height" => {
            if v.is_null() || v.as_i64() == Some(0) || *v == json!(false) {
                json!(0)
            } else {
                let mut label = field.to_string();
                label[..1].make_ascii_uppercase();
                json!(whole(v, &label, SIZE_RANGE.0, SIZE_RANGE.1)?)
            }
        }
        "java_path" => match v.as_str() {
            Some(s) if s.chars().count() <= 1024 => json!(s.trim()),
            _ => return Err(VxError::validation("Java path must be text")),
        },
        "jvm_args" => match v.as_str() {
            Some(s) if s.chars().count() <= 4000 => {
                split_args(s)?;
                json!(s.trim())
            }
            _ => return Err(VxError::validation("JVM arguments must be text")),
        },
        "horizon_build" => match v.as_str() {
            Some(s) if s.chars().count() <= 64 => v.clone(),
            _ => return Err(VxError::validation("Horizon build must be text")),
        },
        "horizon_auto_update" => match v {
            Value::Bool(_) => v.clone(),
            _ => return Err(VxError::validation("Auto-update must be on or off")),
        },
        "icon" => json!(icons::check_key(v)?),
        // Empty means "use the global appearance". Otherwise a preset id from list_appearance_presets.
        "appearance_preset" => match v.as_str() {
            Some(s)
                if s.len() <= 64
                    && s.chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') =>
            {
                json!(s)
            }
            _ => return Err(VxError::validation("Appearance preset must be a preset id")),
        },
        _ => {
            return Err(VxError::validation(format!(
                "Unknown instance setting: {field}"
            )))
        }
    })
}

/// Any Horizon mod, on or off, or a native build recorded here (decides the channel of pre-channel instances).
pub fn horizon_has_mods(game_dir: &Path) -> bool {
    for (folder, suffix) in [
        (game_dir.join("horizon-native-mods"), "hnmod"),
        (game_dir.join("horizon-mods"), "hmod"),
    ] {
        if let Ok(rd) = std::fs::read_dir(&folder) {
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().is_some_and(|x| x == suffix)
                    || p.join("horizon-mod.toml").is_file()
                {
                    return true;
                }
            }
        }
    }
    game_dir
        .join(".vortex")
        .join("horizon-native.json")
        .is_file()
}

pub struct CreateSpec<'a> {
    pub name: &'a Value,
    pub mc_version: &'a str,
    pub memory_mb: &'a Value,
    pub kind: &'a str,
    pub loader: &'a str,
    pub loader_version: &'a str,
    pub channel: &'a str,
    pub fast: bool,
}

/// A file beside the instance folders (the list skips files), so it moves with them.
const PLAY_LOG: &str = "playtime.json";
/// A week of chart plus slack for time zones and long sessions.
const PLAY_LOG_DAYS: i64 = 15;

pub struct Instances {
    pub root: PathBuf,
    lock: Mutex<()>,
}

impl Instances {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            lock: Mutex::new(()),
        }
    }

    pub fn dir(&self, id: &str) -> VxResult<PathBuf> {
        if !valid_id(id) {
            return Err(VxError::validation("Bad instance id"));
        }
        Ok(self.root.join(id))
    }

    pub fn game_dir(&self, id: &str) -> VxResult<PathBuf> {
        Ok(self.dir(id)?.join("minecraft"))
    }

    fn write(&self, id: &str, data: &Value) -> VxResult<()> {
        write_json(&self.dir(id)?.join("instance.json"), data, true)
    }

    /// `get` without taking the lock (callers that already hold it).
    fn get_held(&self, id: &str) -> VxResult<Value> {
        let data = match read_json_backup(&self.dir(id)?.join("instance.json")) {
            Some(d) if d.is_object() && d["id"] == id => d,
            _ => return Err(VxError::not_found("That instance no longer exists")),
        };
        if data["type"] == "horizon" && !CHANNELS.iter().any(|c| data["horizon_channel"] == *c) {
            return Ok(self.settle_channel(data));
        }
        Ok(data)
    }

    pub fn get(&self, id: &str) -> VxResult<Value> {
        let _g = self.lock.lock().unwrap();
        self.get_held(id)
    }

    /// (instances, folders that could not be read), most recently played first.
    pub fn list(&self) -> (Vec<Value>, Vec<String>) {
        let (mut found, mut broken) = (Vec::new(), Vec::new());
        if let Ok(rd) = std::fs::read_dir(&self.root) {
            let mut dirs: Vec<_> = rd
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_dir())
                .collect();
            dirs.sort();
            for d in dirs {
                let name = d.file_name().unwrap().to_string_lossy().to_string();
                match self.get(&name) {
                    Ok(i) => found.push(i),
                    Err(e) if e.code == "not_found" || e.code == "validation" => broken.push(name),
                    Err(_) => {}
                }
            }
        }
        found.sort_by(|a, b| {
            number(&b["last_played"])
                .partial_cmp(&number(&a["last_played"]))
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| {
                    let n = |v: &Value| {
                        v["name"]
                            .as_str()
                            .map(str::to_lowercase)
                            .unwrap_or_default()
                    };
                    n(a).cmp(&n(b))
                })
        });
        (found, broken)
    }

    pub fn create(&self, s: CreateSpec) -> VxResult<Value> {
        let name = clean_name(s.name)?;
        let memory = clean("memory_mb", s.memory_mb)?;
        let id = new_id(&name);
        let mut data = json!({"id": id, "name": name, "type": s.kind, "mc_version": s.mc_version,
            "created": vx_core::now(), "last_played": null, "playtime_s": 0, "sessions": 0, "longest_session_s": 0,
            "memory_mb": memory, "width": 0, "height": 0, "java_path": "", "jvm_args": "",
            "loader": s.loader, "loader_version": s.loader_version});
        if s.fast {
            data["fast"] = json!(true);
        }
        if s.kind == "horizon" {
            if !CHANNELS.contains(&s.channel) {
                return Err(VxError::validation(
                    "A Horizon instance is either Nightly or Native",
                ));
            }
            data["horizon_build"] = json!("");
            data["horizon_channel"] = json!(s.channel);
            data["horizon_auto_update"] = json!(false);
        }
        let _g = self.lock.lock().unwrap();
        std::fs::create_dir_all(self.game_dir(&id)?)
            .map_err(|e| VxError::fs(format!("Could not create the instance folder: {e}")))?;
        self.write(&id, &data)?;
        Ok(data)
    }

    /// Once, for instances from before channels: with mods it is Native, otherwise Nightly.
    fn settle_channel(&self, mut data: Value) -> Value {
        let id = data["id"].as_str().unwrap_or("").to_string();
        let native = self
            .game_dir(&id)
            .map(|g| horizon_has_mods(&g))
            .unwrap_or(false);
        data["horizon_channel"] = json!(if native { "native" } else { "nightly" });
        data["horizon_auto_update"] = json!(false);
        if let Err(e) = self.write(&id, &data) {
            tracing::warn!("Could not record the channel of {id}: {}", e.message);
        }
        data
    }

    pub fn update(&self, id: &str, patch: &Map<String, Value>) -> VxResult<Value> {
        let mut cleaned = Map::new();
        for (k, v) in patch {
            cleaned.insert(k.clone(), clean(k, v)?);
        }
        let _g = self.lock.lock().unwrap();
        if cleaned.get("icon") == Some(&json!(icons::CUSTOM))
            && !self.dir(id)?.join(icons::FILE).is_file()
        {
            return Err(VxError::validation("Upload a picture first"));
        }
        let mut data = self.get_held(id)?;
        for (k, v) in cleaned {
            data[&k] = v;
        }
        self.write(id, &data)?;
        Ok(data)
    }

    /// Keep the uploaded PNG as this instance's icon and use it.
    pub fn set_icon_picture(&self, id: &str, encoded: &Value) -> VxResult<Value> {
        {
            let _g = self.lock.lock().unwrap();
            self.get_held(id)?;
            icons::save(&self.dir(id)?, encoded)?;
        }
        self.update(id, json!({"icon": icons::CUSTOM}).as_object().unwrap())
    }

    /// Keep the player's picture as this instance's card cover and use it.
    pub fn set_cover_picture(&self, id: &str, src: &Path) -> VxResult<Value> {
        let _g = self.lock.lock().unwrap();
        let mut data = self.get_held(id)?;
        cover::copy_in(&self.dir(id)?, src)?;
        data["cover"] = json!(cover::CUSTOM);
        self.write(id, &data)?;
        Ok(data)
    }

    /// Forget the player's card cover: the file goes and the instance falls back to its screenshot or none.
    pub fn clear_cover_picture(&self, id: &str) -> VxResult<Value> {
        let _g = self.lock.lock().unwrap();
        let mut data = self.get_held(id)?;
        cover::remove(&self.dir(id)?)?;
        if let Some(o) = data.as_object_mut() {
            o.remove("cover");
        }
        self.write(id, &data)?;
        Ok(data)
    }

    /// The player's card cover, when the instance uses one and the file is there.
    pub fn cover_picture_path(&self, id: &str) -> Option<PathBuf> {
        let data = self.get(id).ok()?;
        if data["cover"] != cover::CUSTOM {
            return None;
        }
        cover::path_in(&self.dir(id).ok()?)
    }

    pub fn icon_picture(&self, id: &str) -> String {
        self.dir(id)
            .map(|d| icons::data_url(&d))
            .unwrap_or_default()
    }

    pub fn set_loader(&self, id: &str, loader: &str, version: &str) -> VxResult<Value> {
        let _g = self.lock.lock().unwrap();
        let mut data = self.get_held(id)?;
        data["loader"] = json!(loader);
        data["loader_version"] = json!(version);
        self.write(id, &data)?;
        Ok(data)
    }

    /// Play statistics. Never fails: stats must not turn a clean exit into an error.
    pub fn record_play(&self, id: &str, seconds: f64) {
        let _g = self.lock.lock().unwrap();
        let r = (|| -> VxResult<()> {
            let mut d = self.get_held(id)?;
            let n = |v: &Value| v.as_f64().unwrap_or(0.0) as i64;
            d["last_played"] = json!(vx_core::now());
            d["playtime_s"] = json!(n(&d["playtime_s"]) + seconds as i64);
            d["sessions"] = json!(n(&d["sessions"]) + 1);
            d["longest_session_s"] = json!(n(&d["longest_session_s"]).max(seconds as i64));
            self.write(id, &d)?;
            self.log_session(vx_core::now() as i64, seconds as i64)
        })();
        if let Err(e) = r {
            tracing::warn!("Could not record playtime: {}", e.message);
        }
    }

    /// The finished games of the last days as `[ended, seconds]` pairs (Home's weekly chart). Kept only on this
    /// computer, counted from when the log was added.
    pub fn recent_play(&self) -> Vec<(i64, i64)> {
        std::fs::read(self.root.join(PLAY_LOG))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    fn log_session(&self, ended: i64, seconds: i64) -> VxResult<()> {
        if seconds <= 0 {
            return Ok(());
        }
        let mut log = self.recent_play();
        log.retain(|(at, _)| *at > ended - PLAY_LOG_DAYS * 86400);
        log.push((ended, seconds));
        write_json(&self.root.join(PLAY_LOG), &json!(log), false)?;
        Ok(())
    }

    pub fn delete(&self, id: &str) -> VxResult<()> {
        let path = self.dir(id)?;
        self.get(id)?;
        let _g = self.lock.lock().unwrap();
        std::fs::remove_dir_all(&path)
            .map_err(|e| VxError::fs(format!("Could not delete the instance: {e}")))
    }

    pub fn folder(&self, id: &str) -> VxResult<PathBuf> {
        self.get(id)?;
        let p = self.game_dir(id)?;
        std::fs::create_dir_all(&p)?;
        Ok(p)
    }

    /// The folder of a broken instance, for removal. Only a direct child folder that is not a good instance.
    pub fn broken_folder(&self, folder: &str) -> VxResult<PathBuf> {
        let _g = self.lock.lock().unwrap();
        self.broken_path_held(folder)
    }

    /// Rebuild a broken instance.json from what is left in the folder, then return the instance.
    pub fn repair_broken(&self, folder: &str) -> VxResult<Value> {
        let _g = self.lock.lock().unwrap();
        self.broken_path_held(folder)?;
        if !valid_id(folder) {
            return Err(VxError::validation(
                "This folder's name can't be used as an instance id. Remove it, or rename the folder.",
            ));
        }
        let path = self.dir(folder)?;
        let kept = match read_json_backup(&path.join("instance.json")) {
            Some(Value::Object(o)) => Some(o),
            _ => None,
        };
        let known = kept
            .as_ref()
            .and_then(|o| o.get("mc_version"))
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let mc_version = match known {
            Some(v) => v,
            None => guess_mc_version(&self.game_dir(folder)?).ok_or_else(|| {
                VxError::validation("Can't tell which Minecraft version this folder used.")
            })?,
        };
        let mut data = match kept {
            Some(mut o) => {
                o.insert("id".into(), json!(folder));
                if o.get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .is_empty()
                {
                    o.insert("name".into(), json!(folder));
                }
                if o.get("type")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .is_empty()
                {
                    o.insert("type".into(), json!("vanilla"));
                }
                Value::Object(o)
            }
            None => json!({"id": folder, "name": folder, "type": "vanilla",
                "created": vx_core::now(), "last_played": null, "playtime_s": 0, "sessions": 0,
                "longest_session_s": 0, "memory_mb": DEFAULT_MEMORY, "width": 0, "height": 0,
                "java_path": "", "jvm_args": "", "loader": "", "loader_version": ""}),
        };
        data["mc_version"] = json!(mc_version);
        self.write(folder, &data)?;
        self.get_held(folder)
    }

    /// The path of a broken instance folder; refuses names that are not direct children and good instances.
    fn broken_path_held(&self, folder: &str) -> VxResult<PathBuf> {
        if folder.is_empty() || folder.contains(['/', '\\']) || folder == "." || folder == ".." {
            return Err(VxError::validation("That isn't an instance folder"));
        }
        let path = self.root.join(folder);
        if !path.is_dir() {
            return Err(VxError::not_found("That instance folder no longer exists"));
        }
        if self.get_held(folder).is_ok() {
            return Err(VxError::validation(
                "That instance works, so it can't be repaired or removed here",
            ));
        }
        Ok(path)
    }
}

/// The first Minecraft version folder (by name) under `<game dir>/versions`, the best guess for a lost version.
fn guess_mc_version(game_dir: &Path) -> Option<String> {
    let rd = std::fs::read_dir(game_dir.join("versions")).ok()?;
    let mut names: Vec<String> = rd
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with(|c: char| c.is_ascii_digit()))
        .collect();
    names.sort();
    names.into_iter().next()
}

#[cfg(test)]
mod repair_tests {
    use super::Instances;
    use serde_json::json;
    use std::fs;

    fn setup() -> (tempfile::TempDir, Instances) {
        let dir = tempfile::tempdir().unwrap();
        let inst = Instances::new(dir.path());
        (dir, inst)
    }

    #[test]
    fn repair_rebuilds_garbage_json_with_version_from_folder() {
        let (dir, inst) = setup();
        fs::create_dir_all(dir.path().join("abc/minecraft/versions/1.20.1")).unwrap();
        fs::write(dir.path().join("abc/instance.json"), "{ not json").unwrap();
        let data = inst.repair_broken("abc").unwrap();
        assert_eq!(data["id"], "abc");
        assert_eq!(data["name"], "abc");
        assert_eq!(data["type"], "vanilla");
        assert_eq!(data["mc_version"], "1.20.1");
        assert!(inst.get("abc").is_ok());
    }

    #[test]
    fn repair_fixes_id_mismatch_and_keeps_fields() {
        let (dir, inst) = setup();
        fs::create_dir_all(dir.path().join("mine")).unwrap();
        let old = json!({"id": "other", "name": "Kept", "type": "vanilla", "mc_version": "1.19.4", "memory_mb": 6000});
        fs::write(dir.path().join("mine/instance.json"), old.to_string()).unwrap();
        let data = inst.repair_broken("mine").unwrap();
        assert_eq!(data["id"], "mine");
        assert_eq!(data["name"], "Kept");
        assert_eq!(data["mc_version"], "1.19.4");
        assert_eq!(data["memory_mb"], 6000);
    }

    #[test]
    fn repair_refuses_when_no_version_can_be_found() {
        let (dir, inst) = setup();
        fs::create_dir_all(dir.path().join("abc")).unwrap();
        fs::write(dir.path().join("abc/instance.json"), "garbage").unwrap();
        let err = inst.repair_broken("abc").unwrap_err();
        assert_eq!(err.code, "validation");
        assert!(err.message.contains("Minecraft version"));
    }

    #[test]
    fn repair_refuses_a_folder_name_that_is_not_an_id() {
        let (dir, inst) = setup();
        fs::create_dir_all(dir.path().join("My Folder/minecraft/versions/1.20.1")).unwrap();
        let err = inst.repair_broken("My Folder").unwrap_err();
        assert_eq!(err.code, "validation");
        assert!(err.message.contains("can't be used as an instance id"));
        assert!(inst.broken_folder("My Folder").is_ok());
    }

    #[test]
    fn repair_and_remove_refuse_paths_outside_the_root() {
        let (dir, inst) = setup();
        fs::create_dir_all(dir.path().join("a/b")).unwrap();
        fs::create_dir_all(dir.path().join("x/minecraft/versions/1.20.1")).unwrap();
        for bad in ["", ".", "..", "../x", "a/b", "a\\b", "/tmp"] {
            assert!(inst.repair_broken(bad).is_err(), "repair accepted {bad:?}");
            assert!(inst.broken_folder(bad).is_err(), "remove accepted {bad:?}");
        }
    }

    #[test]
    fn a_good_instance_is_not_repaired_or_removed() {
        let (dir, inst) = setup();
        fs::create_dir_all(dir.path().join("good")).unwrap();
        let good = json!({"id": "good", "name": "Good", "type": "vanilla", "mc_version": "1.20.1"});
        fs::write(dir.path().join("good/instance.json"), good.to_string()).unwrap();
        assert!(inst.repair_broken("good").is_err());
        assert!(inst.broken_folder("good").is_err());
    }
}

#[cfg(test)]
mod appearance_preset_tests {
    use super::clean;
    use serde_json::json;

    #[test]
    fn appearance_preset_accepts_ids_and_empty_for_global() {
        assert_eq!(
            clean("appearance_preset", &json!("night-cherry_2")).unwrap(),
            json!("night-cherry_2")
        );
        assert_eq!(clean("appearance_preset", &json!("")).unwrap(), json!(""));
    }

    #[test]
    fn appearance_preset_rejects_paths_and_long_ids() {
        assert!(clean("appearance_preset", &json!("../evil")).is_err());
        assert!(clean("appearance_preset", &json!("a b")).is_err());
        assert!(clean("appearance_preset", &json!(5)).is_err());
        assert!(clean("appearance_preset", &json!("x".repeat(65))).is_err());
    }
}
