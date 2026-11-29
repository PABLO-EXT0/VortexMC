//! modpack_files.py (the part an instance zip needs): archives waiting for review, picked from disk and held under a
//! handle for a while. A picked file is copied into the temp folder first, so what was reviewed is exactly what gets
//! installed even if the original changes meanwhile. The UI only ever sees the handle and a file name, never a path.
//! The instance zip import (vx-import) and the modpack import share this store.

use regex::Regex;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant, SystemTime};
use vx_core::{VxError, VxResult};

pub const MAX_PACK_BYTES: u64 = 1024 * 1024 * 1024;
pub const TTL: Duration = Duration::from_secs(3600);
const EXTENSIONS: [&str; 2] = [".mrpack", ".zip"];
static HANDLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[0-9a-f]{16}$").unwrap());

#[derive(Clone, Debug)]
pub struct PackFile {
    pub path: PathBuf,
    pub name: String,
    /// where it came from: `{source: "file"}` or `{source, project_id, version_id, title, number}`
    pub origin: Value,
    /// parsed and resolved once per handle (modpacks only)
    pub parsed: Option<(Value, Value)>,
}

struct Item {
    file: PackFile,
    time: Instant,
}

pub struct PackFiles {
    tmp: PathBuf,
    items: Mutex<HashMap<String, Item>>,
}

impl PackFiles {
    pub fn new(tmp: impl Into<PathBuf>) -> Self {
        let tmp = tmp.into();
        sweep_disk(&tmp);
        Self {
            tmp,
            items: Mutex::new(HashMap::new()),
        }
    }

    fn purge(&self) {
        let old: Vec<String> = self
            .items
            .lock()
            .unwrap()
            .iter()
            .filter(|(_, i)| i.time.elapsed() > TTL)
            .map(|(h, _)| h.clone())
            .collect();
        for h in old {
            self.drop_handle(&h);
        }
    }

    pub fn new_handle(&self, name: &str) -> (String, PathBuf) {
        self.new_with_origin(name, json!({"source": "file"}))
    }

    pub fn new_with_origin(&self, name: &str, origin: Value) -> (String, PathBuf) {
        self.purge();
        let handle = uuid::Uuid::new_v4().simple().to_string()[..16].to_string();
        let path = self.tmp.join(format!("modpack-{handle}.zip"));
        self.items.lock().unwrap().insert(
            handle.clone(),
            Item {
                file: PackFile {
                    path: path.clone(),
                    name: name.chars().take(100).collect(),
                    origin,
                    parsed: None,
                },
                time: Instant::now(),
            },
        );
        (handle, path)
    }

    pub fn get(&self, handle: &str) -> VxResult<PackFile> {
        if !HANDLE.is_match(handle) {
            return Err(VxError::validation("Bad modpack handle"));
        }
        let item = self
            .items
            .lock()
            .unwrap()
            .get(handle)
            .map(|i| i.file.clone());
        match item {
            Some(f) if f.path.is_file() => Ok(f),
            _ => Err(VxError::not_found(
                "That modpack is no longer available. Pick or download it again.",
            )),
        }
    }

    pub fn set_origin(&self, handle: &str, extra: &[(&str, Value)]) {
        if let Some(i) = self.items.lock().unwrap().get_mut(handle) {
            for (k, v) in extra {
                i.file.origin[*k] = v.clone();
            }
        }
    }

    pub fn set_parsed(&self, handle: &str, pack: Value, resolved: Value) {
        if let Some(i) = self.items.lock().unwrap().get_mut(handle) {
            i.file.parsed = Some((pack, resolved));
        }
    }

    pub fn path_of(&self, handle: &str) -> Option<PathBuf> {
        self.items
            .lock()
            .unwrap()
            .get(handle)
            .map(|i| i.file.path.clone())
    }

    pub fn drop_handle(&self, handle: &str) {
        if let Some(i) = self.items.lock().unwrap().remove(handle) {
            let _ = std::fs::remove_file(i.file.path);
        }
    }

    pub fn from_disk(&self, src: &Path) -> VxResult<Value> {
        let md = std::fs::metadata(src)
            .map_err(|e| VxError::validation(format!("Could not read that file: {e}")))?;
        let name = src
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let low = name.to_lowercase();
        if !md.is_file() || !EXTENSIONS.iter().any(|e| low.ends_with(e)) {
            return Err(VxError::validation(
                "Pick a .mrpack (Modrinth) or .zip (CurseForge) modpack file",
            ));
        }
        if md.len() > MAX_PACK_BYTES {
            return Err(VxError::validation(
                "That file is larger than 1 GB, which is too big for a modpack",
            ));
        }
        let (handle, dest) = self.new_handle(&name);
        let copied = std::fs::create_dir_all(&self.tmp).and_then(|_| std::fs::copy(src, &dest));
        if let Err(e) = copied {
            self.drop_handle(&handle);
            return Err(VxError::fs(format!("Could not read {name}: {e}")));
        }
        Ok(json!({"handle": handle, "name": name, "size": md.len()}))
    }
}

/// Archives left behind by a crash.
fn sweep_disk(tmp: &Path) {
    let Ok(rd) = std::fs::read_dir(tmp) else {
        return;
    };
    for e in rd.flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        if n.starts_with("modpack-") && n.ends_with(".zip") {
            let old = e
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| SystemTime::now().duration_since(t).ok())
                .is_some_and(|d| d > Duration::from_secs(86400));
            if old {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}
