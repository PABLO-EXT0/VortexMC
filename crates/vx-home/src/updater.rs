//! Launcher self-update: check, verify, download, apply (updater.py). See manifest.rs for what is trusted and why.
//!
//! Nothing is installed unless: the manifest's Ed25519 signature verifies against the key built into the launcher, the
//! version is newer than the running one (downgrades are refused), and the downloaded file matches the signed size and
//! sha256. The check is the only network call made on its own (at most every 6 hours, and only if the player kept
//! "check for updates" on); installing always waits for a click.

use crate::apply;
use crate::fetch::Fetcher;
use crate::manifest::{
    is_newer, parse_manifest, this_platform, update_error, MAX_ASSET_BYTES, MAX_MANIFEST,
};
use regex::Regex;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use vx_core::events::EventBus;
use vx_core::release_info::{UPDATE_PUBLIC_KEY, UPDATE_REPO, VERSION};
use vx_core::tasks::Task;
use vx_core::{VxError, VxResult};

const MANAGED: &str = "This copy is a Flatpak, so VortexMC does not update itself. Update it with Flatpak (your software app or \"flatpak update\"), or install the newer bundle.";
pub const AUTO_INTERVAL: f64 = 6.0 * 3600.0;
/// A failed check is retried sooner than a successful one (offline start, GitHub blip).
pub const ERROR_RETRY_INTERVAL: f64 = 15.0 * 60.0;
pub(crate) static REPO: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z0-9_.-]{1,39}/[A-Za-z0-9_.-]{1,100}$").unwrap());

/// (repo, public key). A development build may override both from the environment; a release build never does.
pub fn release_identity(env: &dyn Fn(&str) -> Option<String>, shipped: bool) -> (String, String) {
    if shipped {
        return (UPDATE_REPO.into(), UPDATE_PUBLIC_KEY.into());
    }
    let get = |k: &str, d: &str| env(k).unwrap_or_else(|| d.into()).trim().to_string();
    (
        get("VORTEX_UPDATE_REPO", UPDATE_REPO),
        get("VORTEX_UPDATE_KEY", UPDATE_PUBLIC_KEY),
    )
}

/// Python's `is_frozen()`: a release build is the shipped one.
pub fn shipped() -> bool {
    !cfg!(debug_assertions)
}

pub fn default_identity() -> (String, String) {
    release_identity(&|k| std::env::var(k).ok(), shipped())
}

/// What starts the Windows installer (a parameter so a test never runs one).
pub type Spawner = Box<dyn Fn(&Path, &[&str]) -> std::io::Result<()> + Send + Sync>;

pub struct Updater {
    pub dir: PathBuf,
    pub bus: EventBus,
    pub identity: Box<dyn Fn() -> (String, String) + Send + Sync>,
    pub fetch: Fetcher,
    pub platform: Option<String>,
    pub busy: Box<dyn Fn() -> bool + Send + Sync>,
    pub now: Box<dyn Fn() -> f64 + Send + Sync>,
    pub version: Mutex<String>,
    /// `$APPIMAGE`, read through here so a test sets it without touching the process environment.
    pub appimage: Box<dyn Fn() -> Option<String> + Send + Sync>,
    pub windows: bool,
    /// Flatpak owns the installed files: no check, no download, no install.
    pub flatpak: bool,
    pub spawn: Spawner,
    last: Mutex<Option<Value>>,
    /// Serialises `check`, so two concurrent callers do not both hit the network.
    check_lock: Mutex<()>,
}

impl Updater {
    pub fn new(dir: &Path, bus: EventBus) -> Self {
        Self {
            dir: dir.to_path_buf(),
            bus,
            identity: Box::new(default_identity),
            fetch: Fetcher::default(),
            platform: None,
            busy: Box::new(|| false),
            now: Box::new(vx_core::now),
            version: Mutex::new(VERSION.into()),
            appimage: Box::new(|| std::env::var("APPIMAGE").ok()),
            windows: cfg!(windows),
            flatpak: vx_core::osutil::in_flatpak(),
            spawn: Box::new(apply::spawn_installer),
            last: Mutex::new(None),
            check_lock: Mutex::new(()),
        }
    }

    fn version(&self) -> String {
        self.version.lock().unwrap().clone()
    }

    fn state_file(&self) -> PathBuf {
        self.dir.join("state.json")
    }

    fn ident(&self) -> Option<(String, String)> {
        let (repo, key) = (self.identity)();
        (REPO.is_match(&repo) && !key.is_empty()).then_some((repo, key))
    }

    fn plat(&self) -> Option<String> {
        self.platform
            .clone()
            .or_else(|| this_platform().map(String::from))
    }

    fn status_of(&self, state: &str, extra: Value) -> Value {
        let mut s = json!({"state": state, "current": self.version(), "latest": null, "released": "",
            "notes": "", "asset": null, "can_install": false, "checked_at": null, "message": ""});
        if let (Some(m), Some(e)) = (s.as_object_mut(), extra.as_object()) {
            m.extend(e.clone());
        }
        s
    }

    /// The last result, without touching the network. Re-judged against the running version every time.
    pub fn status(&self) -> Value {
        if self.flatpak {
            return self.status_of("managed", json!({"message": MANAGED}));
        }
        if self.ident().is_none() {
            return self.status_of(
                "unconfigured",
                json!({"message": "Updates are not set up in this copy of VortexMC."}),
            );
        }
        let mut last = self.last.lock().unwrap();
        if last.is_none() {
            // a damaged state file only means the next check runs sooner
            *last = std::fs::read_to_string(self.state_file())
                .ok()
                .and_then(|t| serde_json::from_str(&t).ok());
        }
        let Some(l) = last.as_ref().filter(|l| l.is_object()) else {
            return self.status_of("unknown", json!({}));
        };
        if l["state"] == "available"
            && !is_newer(l["latest"].as_str().unwrap_or("None"), &self.version())
        {
            return self.status_of("current", json!({"checked_at": l["checked_at"]}));
        }
        let mut out = self.status_of("unknown", json!({}));
        out.as_object_mut()
            .unwrap()
            .extend(l.as_object().unwrap().clone());
        out["current"] = json!(self.version());
        out
    }

    fn remember(&self, status: Value) -> Value {
        *self.last.lock().unwrap() = Some(status.clone());
        let save = || -> std::io::Result<()> {
            std::fs::create_dir_all(&self.dir)?;
            vx_core::fsutil::write_json(&self.state_file(), &status, false)
                .map_err(|e| std::io::Error::other(e.message))
        };
        if save().is_err() {
            tracing::warn!("Could not save the update state");
        }
        status
    }

    fn manifest(&self) -> VxResult<Value> {
        // nothing is requested from a copy with no update source set up (Python would ask github.com for an empty repo)
        let (repo, key) = self
            .ident()
            .ok_or_else(|| update_error("Updates are not set up in this copy of VortexMC."))?;
        let base = format!("https://github.com/{repo}/releases/latest/download");
        let data = self.fetch.get(
            &format!("{base}/update.json"),
            MAX_MANIFEST as u64,
            None,
            None,
        )?;
        let sig = self
            .fetch
            .get(&format!("{base}/update.json.sig"), 1024, None, None)?;
        parse_manifest(&data, &key, &sig)
    }

    pub fn check(&self, force: bool) -> Value {
        if self.flatpak || self.ident().is_none() {
            return self.status();
        }
        let _check = self.check_lock.lock().unwrap();
        if !force {
            let last = self.status();
            if let Some(when) = last["checked_at"].as_f64() {
                let age = (self.now)() - when;
                let interval = if last["state"] == "error" {
                    ERROR_RETRY_INTERVAL
                } else {
                    AUTO_INTERVAL
                };
                if (0.0..interval).contains(&age) {
                    return last; // the file is not trusted to be sane
                }
            }
        }
        let checked = (self.now)();
        let m = match self.manifest() {
            Ok(m) => m,
            Err(e) => {
                return self.remember(self.status_of(
                    "error",
                    json!({"message": e.message, "checked_at": checked}),
                ))
            }
        };
        let version = m["version"].as_str().unwrap_or("");
        let asset = self.plat().and_then(|p| m["assets"].get(&p).cloned());
        if !is_newer(version, &self.version()) {
            return self.remember(
                self.status_of("current", json!({"latest": version, "checked_at": checked})),
            );
        }
        let status = self.status_of(
            "available",
            json!({"latest": version, "released": m["released"], "notes": m["notes"],
                "checked_at": checked, "can_install": asset.is_some(),
                "asset": asset.as_ref().map(|a| json!({"name": a["name"], "size": a["size"], "kind": a["kind"]})),
                "message": if asset.is_some() { "" } else { "This version has no download for your system yet." }}),
        );
        self.remember(status.clone());
        self.bus.emit("update", status.clone());
        status
    }

    /// Download, verify, apply. Re-fetches and re-verifies the manifest instead of trusting the last check.
    pub fn install(&self, task: &Task) -> VxResult<Value> {
        if self.flatpak {
            return Err(update_error(MANAGED));
        }
        if (self.busy)() {
            return Err(VxError::validation(
                "Close the game first. Updating restarts VortexMC.",
            ));
        }
        let (repo, _) = self.ident().unwrap_or_default();
        task.update(Some(0.02), Some("Checking the update signature"), None);
        let m = self.manifest()?;
        let version = m["version"].as_str().unwrap_or("").to_string();
        if !is_newer(&version, &self.version()) {
            return Err(update_error(
                "Already up to date (VortexMC never installs an older version)",
            ));
        }
        let asset = self
            .plat()
            .and_then(|p| m["assets"].get(&p).cloned())
            .ok_or_else(|| update_error("This version has no download for your system yet"))?;
        self.cleanup(86400.0);
        let stage = self
            .dir
            .join(format!("stage-{}", hex::encode(rand::random::<[u8; 6]>())));
        let name = asset["name"].as_str().unwrap_or("");
        let staged = stage.join(name);
        let size = asset["size"].as_u64().unwrap_or(0);
        let outcome = (|| -> VxResult<Value> {
            std::fs::create_dir_all(&stage)
                .map_err(|e| VxError::fs(format!("Could not stage the update: {e}")))?;
            let url = format!("https://github.com/{repo}/releases/download/v{version}/{name}");
            let mut progress = |done: u64, total: u64| -> VxResult<()> {
                task.check_cancelled()?;
                let frac = (done as f64 / total.max(1) as f64).min(1.0);
                task.update(
                    Some(0.05 + 0.85 * frac),
                    Some("Downloading the update"),
                    None,
                );
                Ok(())
            };
            self.fetch.get(
                &url,
                size.min(MAX_ASSET_BYTES),
                Some(&staged),
                Some(&mut progress),
            )?;
            task.update(Some(0.92), Some("Verifying the download"), None);
            let sha = vx_core::security::hash_file(&staged, "sha256")
                .map_err(|e| VxError::fs(format!("Could not stage the update: {e}")))?;
            let len = std::fs::metadata(&staged).map(|m| m.len()).unwrap_or(0);
            if len != size || Some(sha.as_str()) != asset["sha256"].as_str() {
                return Err(update_error(
                    "The download does not match the signed update, so it was deleted",
                ));
            }
            // The game may have started during the download, which can take minutes.
            if (self.busy)() {
                return Err(VxError::validation(
                    "Close the game first. Updating restarts VortexMC.",
                ));
            }
            task.update(Some(0.97), Some("Applying the update"), None);
            apply::apply(
                asset["kind"].as_str().unwrap_or(""),
                &staged,
                (self.appimage)().as_deref(),
                self.windows,
                &*self.spawn,
            )
        })();
        let mut result = match outcome {
            Ok(r) => r,
            Err(e) => {
                let _ = std::fs::remove_dir_all(&stage);
                return Err(e);
            }
        };
        if result["result"] == "replaced" {
            let _ = std::fs::remove_dir_all(&stage);
        }
        task.update(Some(1.0), Some("Done"), None);
        result["version"] = json!(version);
        Ok(result)
    }

    /// Remove staging folders left behind by earlier attempts.
    pub fn cleanup(&self, max_age: f64) {
        let Ok(rd) = std::fs::read_dir(&self.dir) else {
            return;
        };
        for e in rd.flatten() {
            let p = e.path();
            if !e.file_name().to_string_lossy().starts_with("stage-") || !p.is_dir() {
                continue;
            }
            let mtime = e
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0.0, |d| d.as_secs_f64());
            if (self.now)() - mtime > max_age {
                let _ = std::fs::remove_dir_all(p);
            }
        }
    }
}
