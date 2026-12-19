//! The data folder setting behind the first-run step and Settings (data_folder.py). See paths.rs for the pointer.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use vx_core::paths;
use vx_core::{VxError, VxResult};

/// `/run/user/<uid>/doc/...`: a folder the Flatpak file picker only lends through the document portal (FUSE). Instances
/// and the databases must not live there.
fn portal_only(p: &Path) -> bool {
    p.strip_prefix("/run/user").is_ok_and(|rest| {
        rest.components()
            .nth(1)
            .is_some_and(|c| c.as_os_str() == "doc")
    })
}

#[derive(Clone)]
pub struct DataFolder {
    pub root: PathBuf,
    pub base: PathBuf,
}

fn same(a: &Path, b: &Path) -> bool {
    vx_core::security::resolve(a) == vx_core::security::resolve(b)
}

impl DataFolder {
    pub fn new(root: &Path, base: Option<&Path>) -> Self {
        Self {
            root: root.to_path_buf(),
            base: base
                .map(Path::to_path_buf)
                .unwrap_or_else(paths::os_default_dir),
        }
    }

    /// --home and VORTEXMC_HOME decide the folder; the app cannot change it.
    pub fn locked() -> bool {
        std::env::var_os("VORTEXMC_HOME").is_some_and(|v| !v.is_empty())
    }

    pub fn view(&self) -> Value {
        let locked = Self::locked();
        let chosen = if locked {
            None
        } else {
            paths::read_pointer(&self.base)
        };
        let is_same = chosen.as_ref().is_some_and(|c| same(c, &self.root));
        let pending = chosen
            .filter(|_| !is_same)
            .map(|c| c.to_string_lossy().to_string());
        // while a switch is pending, the folder the data is still in (it stays as a backup)
        let previous = pending
            .as_ref()
            .map(|_| self.root.to_string_lossy().to_string());
        json!({"path": self.root.to_string_lossy(), "default_path": self.base.to_string_lossy(), "locked": locked,
            "is_default": same(&self.root, &self.base), "pending": pending, "previous": previous})
    }

    fn refuse() -> VxError {
        VxError::validation(
            "The data folder was set when VortexMC was started and cannot be changed here.",
        )
    }

    /// Check a picked folder (refused when locked, in the portal, or unusable). Returns the folder to move to.
    pub fn check_pick(&self, picked: &Path) -> VxResult<PathBuf> {
        if Self::locked() {
            return Err(Self::refuse());
        }
        if portal_only(picked) {
            return Err(VxError::validation(
                "VortexMC cannot keep its data there: the sandbox has no direct access to that folder. Allow it first (flatpak override --user --filesystem=/the/folder space.vortexmc.VortexMC), restart VortexMC, then pick it again.",
            ));
        }
        paths::choose_target(&picked.to_string_lossy(), &self.root)
    }

    /// Copy the data to `target` (when it has no settings yet), then point the next start there. The pointer is
    /// written only after a successful copy, so a failed move leaves the setting as it was. The old folder is kept.
    pub fn switch(&self, target: &Path, progress: &mut dyn FnMut(u64, u64)) -> VxResult<Value> {
        if Self::locked() {
            return Err(Self::refuse());
        }
        self.copy_in(target, progress)?;
        paths::write_pointer(&self.base, target)?;
        Ok(self.view())
    }

    /// True when going back to the default folder has to copy the data first (the data is not in the default folder).
    pub fn reset_needs_copy(&self) -> VxResult<bool> {
        if Self::locked() {
            return Err(Self::refuse());
        }
        Ok(!same(&self.root, &self.base))
    }

    /// Go back to the default folder from the next start. The current data is always copied over the default folder
    /// (same-named files are replaced): after a move the default folder is only an old backup.
    pub fn reset(&self, progress: &mut dyn FnMut(u64, u64)) -> VxResult<Value> {
        if Self::locked() {
            return Err(Self::refuse());
        }
        if !same(&self.root, &self.base) {
            std::fs::create_dir_all(&self.base).map_err(|e| VxError::fs(e.to_string()))?;
            paths::copy_data_tree(&self.root, &self.base, progress)?;
        }
        paths::clear_pointer(&self.base)?;
        Ok(self.view())
    }

    /// Copy the data into `target` unless it already has settings there (then only the settings are carried over).
    fn copy_in(&self, target: &Path, progress: &mut dyn FnMut(u64, u64)) -> VxResult<()> {
        if !target.join("config.json").is_file() {
            paths::copy_data_tree(&self.root, target, progress)?;
        }
        paths::carry_config(&self.root, target)
    }
}
