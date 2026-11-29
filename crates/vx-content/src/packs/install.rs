//! pack_install.py: adding a pack from a file: checked as a zip, never unpacked, staged next to its target and moved in
//! one step. Horizon's `.hshader` files go into Horizon's mod store (vx-horizon), checked like any Horizon mod file.

use super::meta::check_pack_zip;
use super::scan::{RESOURCE_DIR, SHADER_DIR};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use vx_core::audit::AuditLog;
use vx_core::fsutil::replace_file;
use vx_core::security::{clean_file_name, hash_file, safe_join};
use vx_core::{VxError, VxResult};
use vx_game::instances::Instances;

pub const MAX_FILE: u64 = 1024 * 1024 * 1024;
const HSHADER: &str = ".hshader";

fn target_dir(kind: &str) -> Option<&'static str> {
    match kind {
        "resourcepack" => Some(RESOURCE_DIR),
        "shader" => Some(SHADER_DIR),
        _ => None,
    }
}

/// `folder/name`, or `folder/stem (n).suffix` when taken.
pub fn free_name(folder: &Path, name: &str) -> VxResult<PathBuf> {
    let p = Path::new(name);
    let stem = p
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let suffix = p
        .extension()
        .map(|s| format!(".{}", s.to_string_lossy()))
        .unwrap_or_default();
    let mut target = folder.join(name);
    for n in 2..100 {
        if !target.exists() {
            return Ok(target);
        }
        target = folder.join(format!("{stem} ({n}){suffix}"));
    }
    Err(VxError::validation("Too many packs with this name"))
}

pub struct PackInstall {
    pub instances: Arc<Instances>,
    pub audit: Arc<AuditLog>,
    pub is_active: Arc<dyn Fn(&str) -> bool + Send + Sync>,
    /// (game folder, file) -> (mod id, name): Horizon's store places a checked .hshader (vx-horizon's `ModStore::add`)
    pub horizon_add: std::sync::OnceLock<HorizonAdd>,
}

pub type HorizonAdd = Box<dyn Fn(&Path, &Path) -> VxResult<(String, String)> + Send + Sync>;

impl PackInstall {
    /// `source` is a file the player chose or dropped; only the last part of `name` is used. Returns `{id, title}`.
    pub fn add(&self, instance_id: &str, kind: &str, source: &Path, name: &str) -> VxResult<Value> {
        let Some(dir) = target_dir(kind) else {
            return Err(VxError::validation("kind must be resourcepack or shader"));
        };
        if (self.is_active)(instance_id) {
            return Err(VxError::validation("Stop the game first"));
        }
        let instance = self.instances.get(instance_id)?;
        let horizon = instance["type"] == "horizon";
        let game = self.instances.game_dir(instance_id)?;
        let size = std::fs::metadata(source)
            .map_err(|e| VxError::fs(format!("Could not read the file: {e}")))?
            .len();
        if size > MAX_FILE {
            return Err(VxError::validation("Pack files can be 1 GiB at most"));
        }
        let last = name.replace('\\', "/");
        let last = last.rsplit('/').next().unwrap_or("");
        let name = clean_file_name(last, "pack.zip");
        let suffix = Path::new(&name)
            .extension()
            .map(|s| format!(".{}", s.to_string_lossy().to_lowercase()))
            .unwrap_or_default();
        if horizon && kind == "shader" {
            if suffix != HSHADER {
                return Err(VxError::validation(
                    "Horizon's shader packs are .hshader files",
                ));
            }
            let Some(add) = self.horizon_add.get() else {
                return Err(VxError::validation(
                    "Horizon shader packs cannot be added here",
                ));
            };
            let (id, title) = add(&game, source)?;
            self.audit.record(
                "pack_added",
                &[
                    ("instance", json!(instance_id)),
                    ("pack", json!(id)),
                    ("kind", json!(kind)),
                ],
            );
            return Ok(json!({"id": format!("{dir}/{id}{HSHADER}"), "title": title}));
        }
        if suffix != ".zip" {
            return Err(VxError::validation("Packs are .zip files"));
        }
        check_pack_zip(source, kind)?;
        let folder = safe_join(&game, dir)?;
        std::fs::create_dir_all(&folder).map_err(|e| VxError::fs(e.to_string()))?;
        let sha = hash_file(source, "sha1").map_err(|e| VxError::fs(e.to_string()))?;
        if let Ok(rd) = std::fs::read_dir(&folder) {
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().is_some_and(|x| x == "zip")
                    && e.metadata().map(|m| m.len()).ok() == Some(size)
                    && hash_file(&p, "sha1").ok().as_deref() == Some(&sha)
                {
                    return Err(VxError::validation(format!(
                        "This pack is already installed as {}",
                        e.file_name().to_string_lossy()
                    )));
                }
            }
        }
        let target = free_name(&folder, &name)?;
        let tname = target.file_name().unwrap().to_string_lossy().into_owned();
        let staged = target.with_file_name(format!(".{tname}.part"));
        let r = std::fs::copy(source, &staged).and_then(|_| replace_file(&staged, &target));
        let _ = std::fs::remove_file(&staged);
        r.map_err(|e| VxError::fs(format!("Could not add the pack: {e}")))?;
        self.audit.record(
            "pack_added",
            &[
                ("instance", json!(instance_id)),
                ("pack", json!(tname)),
                ("kind", json!(kind)),
            ],
        );
        Ok(
            json!({"id": format!("{dir}/{tname}"), "title": target.file_stem().unwrap().to_string_lossy()}),
        )
    }
}
