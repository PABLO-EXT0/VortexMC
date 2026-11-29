//! pack_presets.py: named shader presets: a pack plus a copy of its settings file, kept per instance in
//! `.vortex/shader-presets/`. Applying one first keeps what was there in `_previous.json`, so one step puts the old pack
//! and settings back. The files are on disk, so they are checked when read: a preset can only name a pack that a listing
//! of shaderpacks/ still finds.

use super::manager::{Packs, BACKUPS};
use super::meta::clean_text;
use crate::textconfig::{read_text, write_text, Enc};
use regex::Regex;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use vx_core::fsutil::{read_json, write_json};
use vx_core::security::safe_join;
use vx_core::{VxError, VxResult};

pub const FOLDER: &str = ".vortex/shader-presets";
pub const PREVIOUS: &str = "_previous.json";
pub const MAX_PRESETS: usize = 40;
pub const MAX_SETTINGS: u64 = 256 * 1024;
pub const MAX_NAME: usize = 60;
static ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[0-9a-f]{12}$").unwrap());

fn valid(data: Option<Value>) -> Option<Value> {
    let d = data?;
    let (pack, settings) = (d["pack"].as_str()?, d["settings"].as_str()?);
    (settings.chars().count() as u64 <= MAX_SETTINGS && !pack.contains('/') && !pack.contains('\\'))
        .then_some(d)
}

impl Packs {
    fn preset_root(game: &Path) -> VxResult<PathBuf> {
        safe_join(game, FOLDER)
    }

    fn settings_file(game: &Path, pack: &str) -> VxResult<PathBuf> {
        safe_join(game, &format!("shaderpacks/{pack}.txt"))
    }

    fn read_settings(game: &Path, pack: &str) -> VxResult<String> {
        let path = Self::settings_file(game, pack)?;
        if path.is_file() && std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0) > MAX_SETTINGS {
            return Err(VxError::validation(
                "This pack's settings file is too large to keep in a preset",
            ));
        }
        read_text(&path, Enc::Latin1) // latin-1 keeps every byte, whatever the file's encoding is
    }

    fn write_settings(game: &Path, pack: &str, text: &str) -> VxResult<()> {
        let path = Self::settings_file(game, pack)?;
        if !text.is_empty() {
            write_text(&path, text, &safe_join(game, BACKUPS)?, Enc::Latin1)
        } else {
            let _ = std::fs::remove_file(path); // the game reads a missing file as all defaults
            Ok(())
        }
    }

    pub fn preset_list(game: &Path) -> VxResult<Vec<Value>> {
        let root = Self::preset_root(game)?;
        let mut rows = vec![];
        let Ok(rd) = std::fs::read_dir(&root) else {
            return Ok(rows);
        };
        for e in rd.flatten() {
            let p = e.path();
            let (Some(stem), Some("json")) = (
                p.file_stem().and_then(|s| s.to_str()),
                p.extension().and_then(|s| s.to_str()),
            ) else {
                continue;
            };
            if !ID.is_match(stem) {
                continue;
            }
            if let Some(d) = valid(read_json(&p)) {
                let name = clean_text(&d["name"], MAX_NAME);
                rows.push(json!({"id": stem, "name": if name.is_empty() { stem.to_string() } else { name }, "pack": clean_text(&d["pack"], 200),
                    "time": if d["time"].is_number() { d["time"].clone() } else { json!(0) }}));
            }
        }
        rows.sort_by_key(|r| r["name"].as_str().unwrap_or("").to_lowercase());
        Ok(rows)
    }

    /// "" nothing to go back to, "off" when what was there was no shader, else the pack's name.
    pub fn can_restore(game: &Path) -> VxResult<String> {
        Ok(
            match valid(read_json(&Self::preset_root(game)?.join(PREVIOUS))) {
                Some(d) if !d["pack"].as_str().unwrap_or("").is_empty() => {
                    clean_text(&d["pack"], 200)
                }
                Some(_) => "off".into(),
                None => String::new(),
            },
        )
    }

    fn engine_of(&self, instance: &Value) -> VxResult<String> {
        Ok(self.detect(instance)?["engine"]
            .as_str()
            .unwrap_or("")
            .to_string())
    }

    /// What is active now, under `name`. The same name again replaces that preset.
    pub fn save_preset(&self, instance_id: &str, name: &str) -> VxResult<Value> {
        let instance = self.instances.get(instance_id)?;
        let engine = self.engine_of(&instance)?;
        let game = self.scan.game(instance_id)?;
        let pack = self.active(&instance, &engine)?;
        if pack.is_empty() {
            return Err(VxError::validation(
                "Pick a shader pack first: a preset keeps the active pack and its settings",
            ));
        }
        let name = clean_text(&json!(name), MAX_NAME);
        if name.is_empty() {
            return Err(VxError::validation("Give the preset a name"));
        }
        let rows = Self::preset_list(&game)?;
        let same = rows
            .iter()
            .find(|r| r["name"].as_str().unwrap_or("").to_lowercase() == name.to_lowercase());
        if same.is_none() && rows.len() >= MAX_PRESETS {
            return Err(VxError::validation(format!(
                "An instance can keep {MAX_PRESETS} presets. Delete one first."
            )));
        }
        let id = same
            .and_then(|r| r["id"].as_str().map(String::from))
            .unwrap_or_else(|| uuid::Uuid::new_v4().simple().to_string()[..12].to_string());
        let root = Self::preset_root(&game)?;
        std::fs::create_dir_all(&root).map_err(|e| VxError::fs(e.to_string()))?;
        write_json(
            &root.join(format!("{id}.json")),
            &json!({"name": name, "pack": pack, "settings": Self::read_settings(&game, &pack)?, "time": vx_core::now()}),
            false,
        )?;
        Ok(json!({"id": id, "name": name, "pack": pack}))
    }

    fn load_preset(game: &Path, id: &str) -> VxResult<Value> {
        if !ID.is_match(id) {
            return Err(VxError::validation("Bad preset id"));
        }
        valid(read_json(
            &Self::preset_root(game)?.join(format!("{id}.json")),
        ))
        .ok_or_else(|| VxError::not_found("That preset is gone"))
    }

    fn shader_exists(&self, instance: &Value, name: &str) -> bool {
        self.scan
            .shaders(instance)
            .map(|rows| rows.iter().any(|s| s["file"] == name))
            .unwrap_or(false)
    }

    pub fn apply_preset(&self, instance_id: &str, preset_id: &str) -> VxResult<Value> {
        let instance = self.instances.get(instance_id)?;
        self.idle(instance_id)?;
        let engine = self.engine_of(&instance)?;
        let game = self.scan.game(instance_id)?;
        let data = Self::load_preset(&game, preset_id)?;
        let pack = data["pack"].as_str().unwrap_or("").to_string();
        if !self.shader_exists(&instance, &pack) {
            return Err(VxError::not_found(format!(
                "{} is no longer installed",
                clean_text(&json!(pack), 120)
            )));
        }
        // keep what is there now
        let current = self.active(&instance, &engine)?;
        let root = Self::preset_root(&game)?;
        std::fs::create_dir_all(&root).map_err(|e| VxError::fs(e.to_string()))?;
        let settings = if current.is_empty() {
            String::new()
        } else {
            Self::read_settings(&game, &current)?
        };
        write_json(
            &root.join(PREVIOUS),
            &json!({"pack": current, "settings": settings, "time": vx_core::now()}),
            false,
        )?;
        Self::write_settings(&game, &pack, data["settings"].as_str().unwrap_or(""))?;
        self.set_active(&instance, &engine, &pack)?;
        Ok(json!({"pack": pack}))
    }

    /// Back to what was there before the last preset. Works once.
    pub fn restore_preset(&self, instance_id: &str) -> VxResult<Value> {
        let instance = self.instances.get(instance_id)?;
        self.idle(instance_id)?;
        let engine = self.engine_of(&instance)?;
        let game = self.scan.game(instance_id)?;
        let path = Self::preset_root(&game)?.join(PREVIOUS);
        let data = valid(read_json(&path))
            .ok_or_else(|| VxError::not_found("There is nothing to go back to"))?;
        let pack = data["pack"].as_str().unwrap_or("").to_string();
        if !pack.is_empty() && !self.shader_exists(&instance, &pack) {
            return Err(VxError::not_found(format!(
                "{} is no longer installed",
                clean_text(&json!(pack), 120)
            )));
        }
        if !pack.is_empty() {
            Self::write_settings(&game, &pack, data["settings"].as_str().unwrap_or(""))?;
        }
        self.set_active(&instance, &engine, &pack)?;
        let _ = std::fs::remove_file(path);
        Ok(json!({"pack": pack}))
    }

    pub fn delete_preset(&self, instance_id: &str, preset_id: &str) -> VxResult<()> {
        let instance = self.instances.get(instance_id)?;
        let game = self.scan.game(instance["id"].as_str().unwrap_or(""))?;
        Self::load_preset(&game, preset_id)?;
        let _ = std::fs::remove_file(Self::preset_root(&game)?.join(format!("{preset_id}.json")));
        Ok(())
    }

    /// A pack update changed the file's name: presets follow it.
    pub fn presets_renamed(game: &Path, old: &str, new: &str) -> VxResult<()> {
        for row in Self::preset_list(game)? {
            let path =
                Self::preset_root(game)?.join(format!("{}.json", row["id"].as_str().unwrap_or("")));
            if let Some(mut d) = read_json(&path).filter(Value::is_object) {
                if d["pack"] == old {
                    d["pack"] = json!(new);
                    write_json(&path, &d, false)?;
                }
            }
        }
        Ok(())
    }
}
