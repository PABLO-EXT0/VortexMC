//! Minimal wallpaper and appearance preset storage. Image work is bounded and cached in the data folder.

use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use vx_core::context::AppContext;
use vx_core::{VxError, VxResult};
mod accent;
use accent::accent_from_pixels;

const MAX_UPLOAD: u64 = 32 * 1024 * 1024;
const MAX_PRESET: u64 = 64 * 1024;
const MAX_IMAGE: u32 = 2560;
const BUILTINS: &[(&str, &str, &[u8])] = &[
    (
        "windmill-dusk",
        "Windmill dusk",
        include_bytes!("../assets/wallpapers/windmill-dusk.webp"),
    ),
    (
        "cherry-grove",
        "Cherry Grove",
        include_bytes!("../assets/wallpapers/cherry-grove.webp"),
    ),
    (
        "lakeside",
        "Lakeside",
        include_bytes!("../assets/wallpapers/lakeside.webp"),
    ),
    (
        "cherry-dusk",
        "Cherry dusk",
        include_bytes!("../assets/wallpapers/cherry-dusk.webp"),
    ),
    (
        "aurora",
        "Aurora",
        include_bytes!("../assets/wallpapers/aurora.webp"),
    ),
    (
        "tropical-cove",
        "Tropical cove",
        include_bytes!("../assets/wallpapers/tropical-cove.webp"),
    ),
];

pub struct Appearance {
    ctx: Arc<AppContext>,
    blur_jobs: Arc<Mutex<HashSet<String>>>,
    accents: Mutex<HashMap<String, (u64, String)>>,
    wallpapers_lock: Mutex<()>,
    presets_lock: Mutex<()>,
    launch_rotation_checked: AtomicBool,
}

impl Appearance {
    pub fn new(ctx: Arc<AppContext>) -> Self {
        let cache_path = ctx.paths.root.join("appearance").join("accent-cache.json");
        let accents = read_regular_json(&cache_path)
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(id, v)| {
                let accent = v["accent"].as_str().filter(|s| valid_accent(s))?;
                Some((id, (v["modified"].as_u64()?, accent.to_string())))
            })
            .collect();
        Self {
            ctx,
            blur_jobs: Arc::default(),
            accents: Mutex::new(accents),
            wallpapers_lock: Mutex::new(()),
            presets_lock: Mutex::new(()),
            launch_rotation_checked: AtomicBool::new(false),
        }
    }

    fn root(&self) -> PathBuf {
        self.ctx.paths.root.join("appearance")
    }
    fn wallpaper_dir(&self) -> PathBuf {
        self.root().join("wallpapers")
    }
    fn users_file(&self) -> PathBuf {
        self.root().join("user-wallpapers.json")
    }
    fn accent_file(&self) -> PathBuf {
        self.root().join("accent-cache.json")
    }
    fn presets_dir(&self) -> PathBuf {
        self.ctx.paths.themes_dir().join("appearance-presets")
    }

    pub fn start_rotation(self: &Arc<Self>) {
        let service = Arc::downgrade(self);
        std::thread::spawn(move || loop {
            std::thread::sleep(std::time::Duration::from_secs(60));
            let Some(service) = service.upgrade() else {
                break;
            };
            if let Err(error) = service.rotate_if_due() {
                tracing::warn!("Could not rotate wallpaper: {}", error.message);
            }
        });
    }

    fn ensure_builtins(&self) -> VxResult<()> {
        std::fs::create_dir_all(self.wallpaper_dir()).map_err(fs_error)?;
        for (id, _, bytes) in BUILTINS {
            let path = self.wallpaper_dir().join(format!("{id}.webp"));
            if !regular_file(&path) {
                vx_core::fsutil::write_bytes(&path, bytes)?;
            }
        }
        Ok(())
    }

    fn user_wallpapers(&self) -> Vec<Value> {
        read_regular_json(&self.users_file())
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default()
            .into_iter()
            .filter(|v| {
                v["id"].as_str().is_some_and(valid_id)
                    && v["name"]
                        .as_str()
                        .is_some_and(|s| !s.is_empty() && s.len() <= 64)
                    && v["file"].as_str().is_some_and(|s| {
                        s.ends_with(".jpg")
                            && s.chars()
                                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
                    })
            })
            .collect()
    }

    fn file_for(&self, id: &str) -> Option<(PathBuf, String)> {
        if !valid_id(id) {
            return None;
        }
        if let Some((_, _, _)) = BUILTINS.iter().find(|(builtin, _, _)| *builtin == id) {
            return Some((
                self.wallpaper_dir().join(format!("{id}.webp")),
                id.to_string(),
            ));
        }
        self.user_wallpapers()
            .into_iter()
            .find(|w| w["id"] == id)
            .and_then(|w| {
                let file = w["file"].as_str()?.to_string();
                let path = self.wallpaper_dir().join(&file);
                regular_file(&path).then_some((path, id.to_string()))
            })
    }

    fn cached_accent(&self, path: &Path, key: &str) -> VxResult<String> {
        let modified = std::fs::metadata(path)
            .map_err(fs_error)?
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs());
        if let Some((time, color)) = self.accents.lock().unwrap().get(key) {
            if *time == modified {
                return Ok(color.clone());
            }
        }
        let image = decode_small(path)?;
        let color = accent_from_pixels(&image.thumbnail(96, 96).to_rgb8());
        self.accents
            .lock()
            .unwrap()
            .insert(key.to_string(), (modified, color.clone()));
        let data = self
            .accents
            .lock()
            .unwrap()
            .iter()
            .map(|(k, (t, c))| (k.clone(), json!({"modified": t, "accent": c})))
            .collect::<serde_json::Map<String, Value>>();
        let _ = vx_core::fsutil::write_json(&self.accent_file(), &Value::Object(data), false);
        Ok(color)
    }

    /// One undecodable wallpaper must not hide the rest of the list: fall back
    /// to the default accent so the row can still be selected or removed.
    fn accent_or_default(&self, path: &Path, key: &str) -> String {
        self.cached_accent(path, key).unwrap_or_else(|error| {
            tracing::warn!(
                "Could not read the accent of a wallpaper: {}",
                error.message
            );
            vx_core::config::DEFAULT_ACCENT.to_string()
        })
    }

    pub fn list_wallpapers(&self) -> VxResult<Value> {
        self.ensure_builtins()?;
        let mut rows = Vec::new();
        for (id, name, _) in BUILTINS {
            let path = self.wallpaper_dir().join(format!("{id}.webp"));
            let accent = self.accent_or_default(&path, id);
            rows.push(json!({"id":id,"name":name,"path":path.to_string_lossy(),"accent":accent,"builtin":true}));
        }
        for w in self.user_wallpapers() {
            let id = w["id"].as_str().unwrap_or("");
            let path = self.wallpaper_dir().join(w["file"].as_str().unwrap_or(""));
            if regular_file(&path) {
                let accent = self.accent_or_default(&path, id);
                rows.push(json!({"id":id,"name":w["name"],"path":path.to_string_lossy(),"accent":accent,"builtin":false}));
            }
        }
        Ok(json!({"wallpapers":rows,"selected":self.ctx.config.section("appearance")["wallpaper"]}))
    }

    pub fn add_wallpaper(&self, source: &Path) -> VxResult<Value> {
        let _guard = self.wallpapers_lock.lock().unwrap();
        self.ensure_builtins()?;
        let meta = std::fs::metadata(source).map_err(fs_error)?;
        if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_UPLOAD {
            return Err(VxError::validation("Choose an image smaller than 32 MB."));
        }
        let facts = vx_core::imagecheck::image_facts(source, Some(meta.len()))
            .filter(|f| f.complete && matches!(f.kind, "png" | "jpeg"))
            .ok_or_else(|| VxError::validation("Choose a complete PNG or JPEG image."))?;
        if facts.width > 16384 || facts.height > 16384 {
            return Err(VxError::validation("Image dimensions are too large."));
        }
        let image = decode_small(source)?;
        let mut jpeg = Vec::new();
        image
            .to_rgb8()
            .write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(
                &mut jpeg, 86,
            ))
            .map_err(|e| VxError::validation(format!("Could not encode image: {e}")))?;
        let suffix = hex::encode(rand::random::<[u8; 8]>());
        let id = format!("user-{suffix}");
        let file = format!("{id}.jpg");
        let path = self.wallpaper_dir().join(&file);
        vx_core::fsutil::write_bytes(&path, &jpeg)?;
        let mut title = source
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .chars()
            .take(64)
            .collect::<String>();
        while title.len() > 64 {
            title.pop();
        }
        let name = if title.is_empty() {
            "My wallpaper".to_string()
        } else {
            title
        };
        let mut users = self.user_wallpapers();
        users.push(json!({"id":id,"name":name,"file":file}));
        vx_core::fsutil::write_json(&self.users_file(), &Value::Array(users), false)?;
        let accent = self.cached_accent(&path, &id)?;
        Ok(
            json!({"id":id,"name":name,"path":path.to_string_lossy(),"accent":accent,"builtin":false}),
        )
    }

    pub fn remove_wallpaper(&self, id: &str) -> VxResult<Value> {
        let _guard = self.wallpapers_lock.lock().unwrap();
        let mut users = self.user_wallpapers();
        let owned_file = users
            .iter()
            .find(|w| w["id"] == id)
            .and_then(|w| w["file"].as_str())
            .map(str::to_string);
        let before = users.len();
        users.retain(|w| w["id"] != id);
        if users.len() == before {
            return Err(VxError::validation("Only user wallpapers can be removed."));
        }
        if let Some(file) = owned_file {
            let _ = std::fs::remove_file(self.wallpaper_dir().join(file));
        }
        self.accents.lock().unwrap().remove(id);
        let cached = self
            .accents
            .lock()
            .unwrap()
            .iter()
            .map(|(key, (modified, accent))| {
                (key.clone(), json!({"modified":modified,"accent":accent}))
            })
            .collect::<serde_json::Map<String, Value>>();
        let _ = vx_core::fsutil::write_json(&self.accent_file(), &Value::Object(cached), false);
        if let Ok(entries) = std::fs::read_dir(self.wallpaper_dir()) {
            for entry in entries.flatten() {
                if entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with(&format!("blur-{id}-"))
                {
                    let _ = std::fs::remove_file(entry.path());
                }
            }
        }
        vx_core::fsutil::write_json(&self.users_file(), &Value::Array(users), false)?;
        if self.ctx.config.section("appearance")["wallpaper"] == id {
            self.apply_config_patch(json!({"appearance":{"wallpaper":"lakeside"}}))?;
        }
        Ok(json!({"removed":id}))
    }

    pub fn next_wallpaper(&self) -> VxResult<Value> {
        let all = self.list_wallpapers()?;
        let rows = all["wallpapers"].as_array().cloned().unwrap_or_default();
        if rows.is_empty() {
            return Err(VxError::validation("No wallpapers are available."));
        }
        let current = all["selected"].as_str().unwrap_or("lakeside");
        let index = rows.iter().position(|w| w["id"] == current).unwrap_or(0);
        let next = rows[(index + 1) % rows.len()]["id"]
            .as_str()
            .unwrap_or("lakeside");
        let config = self.apply_config_patch(json!({"appearance":{"wallpaper":next}}))?;
        Ok(json!({"wallpaper":next,"config":config["appearance"]}))
    }

    pub fn apply_config_patch(&self, patch: Value) -> VxResult<Value> {
        let before = self.ctx.config.section("appearance")["wallpaper"]
            .as_str()
            .unwrap_or("lakeside")
            .to_string();
        let patch = self.validate_config_patch(patch)?;
        let after = patch
            .pointer("/appearance/wallpaper")
            .and_then(Value::as_str)
            .unwrap_or(&before)
            .to_string();
        let updated = self.ctx.config.update(&patch)?;
        if after != before {
            self.record_rotation();
            self.ctx
                .bus
                .emit("wallpaper_changed", json!({"wallpaper":after}));
        }
        Ok(updated)
    }

    fn rotation_state(&self) -> PathBuf {
        self.root().join("wallpaper-rotation.json")
    }

    fn record_rotation(&self) {
        let _ = vx_core::fsutil::write_json(
            &self.rotation_state(),
            &json!({"rotated_at":now_seconds()}),
            false,
        );
    }

    fn rotate_if_due(&self) -> VxResult<()> {
        let mode = self.ctx.config.section("appearance")["wallpaper_rotate"]
            .as_str()
            .unwrap_or("off")
            .to_string();
        let now = now_seconds();
        let due = match (mode.as_str(), rotation_interval_secs(&mode)) {
            ("on_launch", _) => !self.launch_rotation_checked.swap(true, Ordering::Relaxed),
            (_, Some(interval)) => {
                let last = read_regular_json(&self.rotation_state())
                    .and_then(|v| v["rotated_at"].as_i64());
                match last {
                    Some(t) => now.saturating_sub(t) >= interval,
                    None => {
                        self.record_rotation();
                        false
                    }
                }
            }
            _ => false,
        };
        if due {
            self.next_wallpaper()?;
        }
        Ok(())
    }

    pub fn validate_config_patch(&self, patch: Value) -> VxResult<Value> {
        let requested = patch.get("appearance").and_then(Value::as_object);
        let Some(requested) = requested else {
            return Ok(patch);
        };
        let current = self.ctx.config.section("appearance");
        if let Some(accent) = requested.get("accent") {
            vx_core::config::merge(
                &current,
                &json!({"accent":accent}),
                vx_core::config::APPEARANCE,
                "appearance.",
            )?;
        }
        if let Some(id) = requested.get("wallpaper").and_then(Value::as_str) {
            self.ensure_builtins()?;
            if self.file_for(id).is_none() {
                return Err(VxError::validation("Selected wallpaper was not found."));
            }
        }
        Ok(patch)
    }

    pub fn current_wallpaper(&self) -> VxResult<Value> {
        self.rotate_if_due()?;
        self.ensure_builtins()?;
        let settings = self.ctx.config.section("appearance");
        let id = settings["wallpaper"].as_str().unwrap_or("lakeside");
        let Some((path, file_key)) = self.file_for(id) else {
            return Err(VxError::validation("Selected wallpaper was not found."));
        };
        if !regular_file(&path) {
            return Err(VxError::validation("Selected wallpaper was not found."));
        }
        let image_accent = self.cached_accent(&path, &file_key)?;
        let accent = if settings["wallpaper_match_accent"] == true {
            image_accent
        } else {
            settings["accent"]
                .as_str()
                .unwrap_or(vx_core::config::DEFAULT_ACCENT)
                .to_string()
        };
        let level = settings["blur"].as_str().unwrap_or("medium");
        let blurred = if level == "off" {
            None
        } else {
            let cache = self.wallpaper_dir().join(format!("blur-{id}-{level}.jpg"));
            if !cache.is_file() {
                self.queue_blur(path.clone(), cache.clone(), level);
            }
            cache
                .is_file()
                .then(|| cache.to_string_lossy().into_owned())
        };
        Ok(json!({"id":id,"path":path.to_string_lossy(),"accent":accent,"blurred_path":blurred}))
    }

    fn queue_blur(&self, source: PathBuf, target: PathBuf, level: &str) {
        let key = target.to_string_lossy().to_string();
        let mut jobs = self.blur_jobs.lock().unwrap();
        if !jobs.insert(key.clone()) {
            return;
        }
        drop(jobs);
        let jobs = self.blur_jobs.clone();
        let bus = self.ctx.bus.clone();
        let sigma = match level {
            "low" => 3.0,
            "high" => 14.0,
            _ => 7.0,
        };
        std::thread::spawn(move || {
            let result = (|| -> Result<(), String> {
                let image = decode_small(&source).map_err(|e| e.message)?;
                let blurred = image::imageops::blur(&image, sigma);
                let mut out = Vec::new();
                image::DynamicImage::ImageRgba8(blurred)
                    .to_rgb8()
                    .write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(
                        &mut out, 82,
                    ))
                    .map_err(|e| e.to_string())?;
                vx_core::fsutil::write_bytes(&target, &out).map_err(|e| e.message)
            })();
            match result {
                Ok(()) => bus.emit(
                    "wallpaper_blur_ready",
                    json!({"path":target.to_string_lossy()}),
                ),
                Err(e) => tracing::warn!("Could not create blurred wallpaper: {e}"),
            }
            jobs.lock().unwrap().remove(&key);
        });
    }

    pub fn reset(&self) -> VxResult<Value> {
        let before = self.ctx.config.section("appearance")["wallpaper"]
            .as_str()
            .unwrap_or("lakeside")
            .to_string();
        let defaults = &vx_core::config::DEFAULTS["appearance"];
        let updated = self.ctx.config.update(&json!({"appearance":defaults}))?;
        let after = updated["appearance"]["wallpaper"]
            .as_str()
            .unwrap_or("lakeside");
        if before != after {
            self.record_rotation();
            self.ctx
                .bus
                .emit("wallpaper_changed", json!({"wallpaper":after}));
        }
        Ok(updated)
    }

    pub fn list_presets(&self) -> VxResult<Value> {
        std::fs::create_dir_all(self.presets_dir()).map_err(fs_error)?;
        let mut presets = Vec::new();
        for entry in std::fs::read_dir(self.presets_dir()).map_err(fs_error)? {
            let entry = entry.map_err(fs_error)?;
            if entry.path().extension().is_some_and(|x| x == "json") && regular_file(&entry.path())
            {
                if let Some(v) = vx_core::fsutil::read_json(&entry.path()) {
                    if valid_preset(&v) {
                        presets
                            .push(json!({"name":v["name"],"file":entry.path().to_string_lossy()}));
                    }
                }
            }
        }
        presets.sort_by_key(|v| v["name"].as_str().unwrap_or("").to_lowercase());
        Ok(json!({"presets":presets}))
    }

    pub fn save_preset(&self, name: &str) -> VxResult<Value> {
        let _guard = self.presets_lock.lock().unwrap();
        let name = clean_name(name)?;
        let path = self
            .presets_dir()
            .join(format!("{}.json", safe_slug(&name)));
        std::fs::create_dir_all(self.presets_dir()).map_err(fs_error)?;
        ensure_preset_target(&path, &name)?;
        let mut appearance = self.ctx.config.section("appearance");
        appearance["theme"] = json!(safe_slug(&name));
        appearance["theme_name"] = json!(name);
        let data = json!({"version":1,"name":name,"appearance":appearance});
        vx_core::fsutil::write_json(&path, &data, false)?;
        self.ctx
            .config
            .update(&json!({"appearance":{"theme":safe_slug(&name),"theme_name":name}}))?;
        Ok(json!({"name":name,"path":path.to_string_lossy()}))
    }

    pub fn apply_preset(&self, name: &str) -> VxResult<Value> {
        let path = self.preset_path(name)?;
        let value = vx_core::fsutil::read_json(&path)
            .ok_or_else(|| VxError::validation("Preset could not be read."))?;
        if !valid_preset(&value) {
            return Err(VxError::validation("Preset file is invalid."));
        }
        let mut appearance = value["appearance"].clone();
        self.ensure_builtins()?;
        drop_missing_wallpaper(&mut appearance, |id| self.file_for(id).is_some());
        appearance["theme"] = json!(safe_slug(value["name"].as_str().unwrap_or("custom")));
        appearance["theme_name"] = value["name"].clone();
        let updated = self.apply_config_patch(json!({"appearance":appearance}))?;
        Ok(updated["appearance"].clone())
    }

    pub fn delete_preset(&self, name: &str) -> VxResult<Value> {
        let _guard = self.presets_lock.lock().unwrap();
        let path = self.preset_path(name)?;
        std::fs::remove_file(&path).map_err(fs_error)?;
        Ok(json!({"deleted":name}))
    }

    fn preset_path(&self, name: &str) -> VxResult<PathBuf> {
        let name = clean_name(name)?;
        let path = self
            .presets_dir()
            .join(format!("{}.json", safe_slug(&name)));
        if !regular_file(&path) {
            return Err(VxError::validation("Preset was not found."));
        }
        let value = vx_core::fsutil::read_json(&path)
            .ok_or_else(|| VxError::validation("Preset was not found."))?;
        if !valid_preset(&value) || value["name"] != name {
            return Err(VxError::validation("Preset was not found."));
        }
        Ok(path)
    }

    pub fn import_preset(&self, source: &Path) -> VxResult<Value> {
        let meta = std::fs::metadata(source).map_err(fs_error)?;
        if !meta.is_file() || meta.len() > MAX_PRESET {
            return Err(VxError::validation(
                "Theme files must be smaller than 64 KB.",
            ));
        }
        let value = vx_core::fsutil::read_json(source)
            .ok_or_else(|| VxError::validation("Theme file is not valid JSON."))?;
        if !valid_preset(&value) {
            return Err(VxError::validation(
                "Theme file has unsupported or invalid settings.",
            ));
        }
        let name = clean_name(value["name"].as_str().unwrap_or(""))?;
        let appearance = vx_core::config::merge(
            &vx_core::config::DEFAULTS["appearance"],
            &value["appearance"],
            vx_core::config::APPEARANCE,
            "appearance.",
        )?;
        let path = self
            .presets_dir()
            .join(format!("{}.json", safe_slug(&name)));
        let _guard = self.presets_lock.lock().unwrap();
        std::fs::create_dir_all(self.presets_dir()).map_err(fs_error)?;
        ensure_preset_target(&path, &name)?;
        vx_core::fsutil::write_json(
            &path,
            &json!({"version":1,"name":name,"appearance":appearance}),
            false,
        )?;
        Ok(json!({"name":name}))
    }

    pub fn export_preset(&self, name: &str, target: &Path) -> VxResult<Value> {
        let path = self.preset_path(name)?;
        let value = vx_core::fsutil::read_json(&path)
            .ok_or_else(|| VxError::validation("Preset could not be read."))?;
        vx_core::fsutil::write_json(target, &value, false)?;
        Ok(json!({"path":target.to_string_lossy()}))
    }

    pub fn open_presets_folder(&self) -> VxResult<Value> {
        std::fs::create_dir_all(self.presets_dir()).map_err(fs_error)?;
        vx_core::osutil::open_path(&self.presets_dir())?;
        Ok(json!({"path":self.presets_dir().to_string_lossy()}))
    }
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

fn valid_accent(accent: &str) -> bool {
    accent.len() == 7
        && accent.starts_with('#')
        && accent[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

fn clean_name(name: &str) -> VxResult<String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 32 || name.chars().any(char::is_control) {
        return Err(VxError::validation(
            "Theme name must contain 1 to 32 printable characters.",
        ));
    }
    Ok(name.to_string())
}

fn safe_slug(name: &str) -> String {
    let slug = name
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>();
    let mut parts = slug
        .split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if parts.is_empty() {
        parts = "theme".into();
    }
    parts
}

fn ensure_preset_target(path: &Path, name: &str) -> VxResult<()> {
    match std::fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_file() => {
            let existing = vx_core::fsutil::read_json(path)
                .ok_or_else(|| VxError::validation("Existing preset file is invalid."))?;
            if existing["name"] != name {
                return Err(VxError::validation(
                    "Another preset uses a conflicting file name.",
                ));
            }
            Ok(())
        }
        Ok(_) => Err(VxError::validation("Preset target is not a regular file.")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(fs_error(e)),
    }
}

pub fn safe_slug_for_export(name: &str) -> String {
    safe_slug(name)
}

fn valid_preset(value: &Value) -> bool {
    let Some(name) = value["name"].as_str().filter(|n| clean_name(n).is_ok()) else {
        return false;
    };
    if value["version"] != 1 || name.trim().is_empty() || !value["appearance"].is_object() {
        return false;
    }
    let defaults = &vx_core::config::DEFAULTS["appearance"];
    vx_core::config::merge(
        defaults,
        &value["appearance"],
        vx_core::config::APPEARANCE,
        "appearance.",
    )
    .is_ok()
}

fn fs_error(e: std::io::Error) -> VxError {
    VxError::fs(e.to_string())
}

fn regular_file(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_file())
}

fn read_regular_json(path: &Path) -> Option<Value> {
    regular_file(path)
        .then(|| vx_core::fsutil::read_json(path))
        .flatten()
}

/// Seconds between wallpaper rotations for a timed `wallpaper_rotate` mode; None for modes that never rotate on a timer.
fn rotation_interval_secs(mode: &str) -> Option<i64> {
    match mode {
        "hourly" => Some(3600),
        "daily" => Some(86400),
        "weekly" => Some(7 * 86400),
        _ => None,
    }
}

fn now_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

fn decode_small(path: &Path) -> VxResult<image::DynamicImage> {
    let file = std::fs::File::open(path).map_err(fs_error)?;
    let mut reader = image::ImageReader::new(std::io::BufReader::new(file))
        .with_guessed_format()
        .map_err(|e| VxError::validation(format!("Invalid image: {e}")))?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(16384);
    limits.max_image_height = Some(16384);
    limits.max_alloc = Some(512 * 1024 * 1024);
    reader.limits(limits);
    let image = reader
        .decode()
        .map_err(|e| VxError::validation(format!("Could not decode image: {e}")))?;
    Ok(if image.width().max(image.height()) > MAX_IMAGE {
        image.thumbnail(MAX_IMAGE, MAX_IMAGE)
    } else {
        image
    })
}

/// Removes the preset's wallpaper when `exists` says it is gone, so the rest of the preset still applies.
fn drop_missing_wallpaper(appearance: &mut Value, exists: impl Fn(&str) -> bool) {
    let missing = appearance["wallpaper"]
        .as_str()
        .is_some_and(|id| !exists(id));
    if missing {
        if let Some(fields) = appearance.as_object_mut() {
            fields.remove("wallpaper");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_with_a_missing_wallpaper_keeps_the_rest() {
        let mut gone = json!({"wallpaper":"user-deadbeef","accent":"#FFBC79","blur":12});
        drop_missing_wallpaper(&mut gone, |_| false);
        assert!(gone.get("wallpaper").is_none());
        assert_eq!(gone["blur"], json!(12));

        let mut present = json!({"wallpaper":"lakeside"});
        drop_missing_wallpaper(&mut present, |id| id == "lakeside");
        assert_eq!(present["wallpaper"], json!("lakeside"));
    }

    #[test]
    fn timed_rotation_modes_have_real_intervals() {
        assert_eq!(rotation_interval_secs("hourly"), Some(3600));
        assert_eq!(rotation_interval_secs("daily"), Some(86400));
        assert_eq!(rotation_interval_secs("weekly"), Some(7 * 86400));
        assert_eq!(rotation_interval_secs("on_launch"), None);
        assert_eq!(rotation_interval_secs("off"), None);
    }

    #[test]
    fn preset_names_do_not_escape_the_presets_folder() {
        assert!(clean_name("../outside").is_ok());
        assert_eq!(safe_slug("../outside"), "outside");
        assert!(clean_name(" ").is_err());
        assert!(clean_name(&"a".repeat(33)).is_err());
    }

    #[test]
    fn imported_preset_values_use_the_config_validator() {
        let valid = json!({"version":1,"name":"Evening","appearance":vx_core::config::DEFAULTS["appearance"]});
        assert!(valid_preset(&valid));
        let mut invalid = valid;
        invalid["appearance"]["accent"] = json!("orange");
        assert!(!valid_preset(&invalid));
        assert!(!valid_id("../wallpaper"));
        assert!(valid_id("user-0123abcd"));
    }

    #[test]
    fn distinct_preset_names_cannot_overwrite_a_shared_slug() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("night-sky.json");
        vx_core::fsutil::write_json(
            &path,
            &json!({"version":1,"name":"Night Sky","appearance":vx_core::config::DEFAULTS["appearance"]}),
            false,
        ).unwrap();
        assert!(ensure_preset_target(&path, "Night Sky").is_ok());
        assert!(ensure_preset_target(&path, "Night-Sky").is_err());
    }
}
