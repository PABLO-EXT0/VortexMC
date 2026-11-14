//! repair.py: repair an instance: check every game file against the official manifests and fetch only the bad ones
//! again. `local_state` is the quick look used before every launch (exists and size only, no network, no hashing).
//! `verify` is the real check behind the Repair button: full hashes, re-download through the Downloader (staged and
//! hash-verified), natives unpacked again. A loader reinstall keeps the old profile until the new one is in place, and
//! a config reset zips the config folder first (`restore_config` brings it back).

use regex::Regex;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};
use vx_core::fsutil::{inside, read_json};
use vx_core::security::{
    check_zip, extract_member, open_zip, safe_join, ZipLimits, MAX_MEMBER_BYTES,
};
use vx_core::tasks::Task;
use vx_core::{VxError, VxResult};
use vx_game::config_backup::backup_config;
use vx_game::instances::Instances;
use vx_game::launch::launcher::Launcher;
use vx_game::launch::mojang::Mojang;
use vx_game::loaders::{merge_meta, Loaders};
use vx_net::downloader::{is_valid, Item, RunOpts};

static BACKUP: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^config-\d{8}-\d{6}-[A-Za-z0-9._-]{1,60}\.zip$").unwrap());
static SHA1: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[0-9a-f]{40}$").unwrap());
pub const MAX_LISTED: usize = 200;
const CHUNK: usize = 256;
const WORKERS: usize = 8;

fn short(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn py(v: &Value) -> String {
    vx_core::config::rules::py_str(v)
}

pub struct Repair {
    pub instances: Arc<Instances>,
    pub mojang: Arc<Mojang>,
    pub loaders: Arc<Loaders>,
    pub launcher: Arc<Launcher>,
}

impl Repair {
    // --- the quick look ---
    /// (version JSON merged with the loader's profile, loader profile present). Local files only.
    pub fn local_meta(&self, instance: &Value) -> (Option<Value>, bool) {
        let version = instance["mc_version"].as_str().unwrap_or("");
        let Ok(dir) = self.mojang.version_dir(version) else {
            return (None, false);
        };
        let Some(meta) = read_json(&dir.join(format!("{version}.json")))
            .filter(|m| m.get("mainClass").is_some())
        else {
            return (None, false);
        };
        let (loader, build) = (
            instance["loader"].as_str().unwrap_or(""),
            instance["loader_version"].as_str().unwrap_or(""),
        );
        if loader.is_empty() {
            return (Some(meta), true);
        }
        let profile = if build.is_empty() {
            None
        } else {
            self.loaders
                .read_profile(loader, version, build)
                .ok()
                .flatten()
        };
        match profile {
            Some(p) => match merge_meta(&meta, &p) {
                Ok(m) => (Some(m), true),
                Err(_) => (Some(meta), false),
            },
            None => (Some(meta), false),
        }
    }

    /// `{installed, problems [{kind, name, reason}], counts}`. Nothing installed yet is not a problem.
    pub fn local_state(&self, instance: &Value) -> Value {
        let (meta, loader_ok) = self.local_meta(instance);
        let Some(meta) =
            meta.filter(|_| instance["loader"].as_str().is_none_or(str::is_empty) || loader_ok)
        else {
            return json!({"installed": false, "problems": [], "counts": {"problems": 0}});
        };
        let mut problems: Vec<Value> = vec![];
        fn check(problems: &mut Vec<Value>, kind: &str, path: &Path, size: Option<u64>) {
            match std::fs::metadata(path) {
                Err(_) => {
                    problems.push(json!({"kind": kind, "name": short(path), "reason": "missing"}))
                }
                Ok(m) if size.is_some_and(|s| s != m.len()) => {
                    problems.push(json!({"kind": kind, "name": short(path), "reason": "size"}))
                }
                Ok(_) => {}
            }
        }
        let r = (|| -> VxResult<()> {
            let client = self.mojang.client_item(&meta)?;
            check(&mut problems, "client", &client.dest, client.size);
            let libs = self.mojang.libraries(&meta)?;
            for item in &libs.items {
                check(&mut problems, "library", &item.dest, item.size);
            }
            for path in &libs.local {
                if !path.is_file() {
                    problems
                        .push(json!({"kind": "loader", "name": short(path), "reason": "missing"}));
                }
            }
            let natives = self.mojang.natives_dir(&py(&meta["id"]))?;
            let any = std::fs::read_dir(&natives)
                .map(|mut r| r.next().is_some())
                .unwrap_or(false);
            if !libs.natives.is_empty() && !(natives.is_dir() && any) {
                problems.push(json!({"kind": "natives", "name": "natives", "reason": "missing"}));
            }
            let spec = &meta["assetIndex"];
            let index_file = inside(
                &self.mojang.assets_dir.join("indexes"),
                &format!("{}.json", py(&spec["id"])),
            )?;
            match read_json(&index_file)
                .as_ref()
                .and_then(|i| i["objects"].as_object())
            {
                None => problems
                    .push(json!({"kind": "asset", "name": "asset index", "reason": "missing"})),
                Some(objects) => {
                    let root = self.mojang.assets_dir.join("objects");
                    for entry in objects.values() {
                        let digest = entry["hash"].as_str().unwrap_or("");
                        if SHA1.is_match(digest) {
                            check(
                                &mut problems,
                                "asset",
                                &root.join(&digest[..2]).join(digest),
                                entry["size"].as_u64(),
                            );
                        }
                    }
                }
            }
            Ok(())
        })();
        if let Err(e) = r {
            tracing::info!("Local game file check could not finish: {}", e.message);
            problems.push(json!({"kind": "client", "name": "version data", "reason": "damaged"}));
        }
        let n = problems.len();
        problems.truncate(MAX_LISTED);
        json!({"installed": true, "problems": problems, "counts": {"problems": n}})
    }

    // --- the real check ---
    fn idle(&self, id: &str) -> VxResult<Value> {
        let instance = self.instances.get(id)?;
        if instance["type"] == "horizon" {
            return Err(VxError::validation(
                "Horizon repairs itself: use Prepare on the Horizon page.",
            ));
        }
        if self.launcher.is_active(id) {
            return Err(VxError::validation("Stop the game first"));
        }
        Ok(instance)
    }

    fn find_bad(items: &[Item], task: &Task, lo: f64, hi: f64) -> VxResult<Vec<Item>> {
        let mut bad = vec![];
        let mut done = 0usize;
        for part in items.chunks(CHUNK) {
            task.check_cancelled()?;
            let per = part.len().div_ceil(WORKERS);
            let flags: Vec<bool> = std::thread::scope(|s| {
                let handles: Vec<_> = part
                    .chunks(per.max(1))
                    .map(|c| {
                        s.spawn(move || c.iter().map(|i| is_valid(i, true)).collect::<Vec<_>>())
                    })
                    .collect();
                handles
                    .into_iter()
                    .flat_map(|h| h.join().unwrap_or_default())
                    .collect()
            });
            bad.extend(
                part.iter()
                    .zip(flags)
                    .filter(|(_, ok)| !ok)
                    .map(|(i, _)| i.clone()),
            );
            done += part.len();
            task.update(
                Some(lo + (hi - lo) * done as f64 / items.len().max(1) as f64),
                Some(&format!("Checking files: {done}/{}", items.len())),
                None,
            );
        }
        Ok(bad)
    }

    fn asset_items(&self, objects: &serde_json::Map<String, Value>) -> VxResult<Vec<Item>> {
        let mut out = vec![];
        for entry in objects.values() {
            let digest = entry["hash"].as_str().unwrap_or("");
            if SHA1.is_match(digest) {
                let rel = format!("{}/{digest}", &digest[..2]);
                let mut it = Item::new(
                    format!("{}/{rel}", self.mojang.resources_url),
                    inside(&self.mojang.assets_dir.join("objects"), &rel)?,
                );
                it.size = entry["size"].as_u64();
                it.sha1 = Some(digest.to_string());
                out.push(it);
            }
        }
        Ok(out)
    }

    fn java_for(
        &self,
        instance: &Value,
        meta: &Value,
        task: &Task,
        span: (f64, f64),
    ) -> VxResult<String> {
        self.launcher.java_for(instance, meta, task, span, None)
    }

    pub fn verify(&self, id: &str, task: &Task) -> VxResult<Value> {
        self.verify_span(id, task, (0.0, 1.0))
    }

    /// `verify`, reporting progress only inside `span` of the task (the import's "download the game" step).
    pub fn verify_span(&self, id: &str, task: &Task, span: (f64, f64)) -> VxResult<Value> {
        let m = |p: f64| span.0 + (span.1 - span.0) * p;
        let ms = |(a, b): (f64, f64)| (m(a), m(b));
        let instance = self.idle(id)?;
        let version = instance["mc_version"].as_str().unwrap_or("").to_string();
        task.update(Some(m(0.0)), Some("Reading version data"), None);
        let mut meta = self.mojang.meta(&version)?;
        let loader = instance["loader"].as_str().unwrap_or("");
        if !loader.is_empty() {
            let java = if loader == "forge" || loader == "neoforge" {
                self.java_for(&instance, &meta, task, ms((0.0, 0.05)))?
            } else {
                String::new()
            };
            meta = self.loader_meta(&instance, &meta, &java, task, ms((0.05, 0.25)))?;
        }
        let libs = self.mojang.libraries(&meta)?;
        let mut items = vec![self.mojang.client_item(&meta)?];
        items.extend(libs.items.iter().cloned());
        let spec = &meta["assetIndex"];
        if !spec.is_object() || spec.get("url").is_none() || spec.get("id").is_none() {
            return Err(VxError::error(format!(
                "The metadata for {version} has no asset index"
            )));
        }
        let index_file = inside(
            &self.mojang.assets_dir.join("indexes"),
            &format!("{}.json", py(&spec["id"])),
        )?;
        if let Some((item, _)) = self.mojang.logging_item(&meta)? {
            items.push(item);
        }
        let mut idx = Item::new(py(&spec["url"]), &index_file);
        idx.size = spec["size"].as_u64();
        idx.sha1 = spec["sha1"].as_str().map(String::from);
        self.mojang.dl.run(
            &[idx],
            Some(task),
            RunOpts {
                label: "Asset index",
                span: ms((0.25, 0.25)),
                thorough: true,
                owner: "",
            },
        )?;
        let index = read_json(&index_file);
        let Some(objects) = index.as_ref().and_then(|i| i["objects"].as_object()) else {
            return Err(VxError::error(
                "The asset index is damaged and could not be replaced",
            ));
        };
        items.extend(self.asset_items(objects)?);
        let bad = Self::find_bad(&items, task, m(0.25), m(0.65))?;
        if !bad.is_empty() {
            task.update(
                Some(m(0.65)),
                Some(&format!(
                    "Downloading {} file{} again",
                    bad.len(),
                    if bad.len() != 1 { "s" } else { "" }
                )),
                None,
            );
            self.mojang.dl.run(
                &bad,
                Some(task),
                RunOpts {
                    label: "Repairing",
                    span: ms((0.65, 0.92)),
                    thorough: true,
                    owner: "",
                },
            )?;
        }
        task.check_cancelled()?;
        task.update(Some(m(0.93)), Some("Unpacking native libraries"), None);
        let _ = std::fs::remove_dir_all(self.mojang.natives_dir(&version)?);
        self.mojang.extract_natives(&version, &libs.natives)?;
        if libs.local.iter().any(|p| !p.is_file()) {
            return Err(VxError::error(
                "The loader's own files are still missing. Use Reinstall loader.",
            ));
        }
        let message = if bad.is_empty() {
            format!("All {} files are fine", items.len())
        } else {
            format!("Checked {} files, repaired {}", items.len(), bad.len())
        };
        task.update(Some(m(1.0)), Some(&message), None);
        Ok(
            json!({"checked": items.len(), "repaired": bad.len(), "names": bad.iter().take(10).map(|i| short(&i.dest)).collect::<Vec<_>>()}),
        )
    }

    /// Read-only integrity check (the "Verify files" button): hashes everything `verify` would, changes nothing and
    /// downloads nothing. `{installed, checked, damaged: [{name, kind, reason}], damaged_count}`.
    pub fn check_files(&self, id: &str, task: &Task) -> VxResult<Value> {
        let instance = self.idle(id)?;
        let (meta, loader_ok) = self.local_meta(&instance);
        let Some(meta) =
            meta.filter(|_| instance["loader"].as_str().is_none_or(str::is_empty) || loader_ok)
        else {
            return Ok(
                json!({"installed": false, "checked": 0, "damaged": [], "damaged_count": 0}),
            );
        };
        task.update(Some(0.0), Some("Reading version data"), None);
        let libs = self.mojang.libraries(&meta)?;
        let client = self.mojang.client_item(&meta)?;
        let mut kinds: HashMap<PathBuf, &str> = HashMap::new();
        kinds.insert(client.dest.clone(), "client");
        let mut items = vec![client];
        for it in &libs.items {
            kinds.insert(it.dest.clone(), "library");
            items.push(it.clone());
        }
        if let Some((item, _)) = self.mojang.logging_item(&meta)? {
            items.push(item);
        }
        let index = read_json(&inside(
            &self.mojang.assets_dir.join("indexes"),
            &format!("{}.json", py(&meta["assetIndex"]["id"])),
        )?);
        let mut damaged: Vec<Value> = vec![];
        match index.as_ref().and_then(|i| i["objects"].as_object()) {
            None => {
                damaged.push(json!({"name": "asset index", "kind": "asset", "reason": "missing"}))
            }
            Some(objects) => {
                for it in self.asset_items(objects)? {
                    kinds.insert(it.dest.clone(), "asset");
                    items.push(it);
                }
            }
        }
        let bad = Self::find_bad(&items, task, 0.05, 0.95)?;
        for i in &bad {
            damaged.push(json!({"name": short(&i.dest), "kind": kinds.get(&i.dest).copied().unwrap_or("other"), "reason": if i.dest.exists() { "changed" } else { "missing" }}));
        }
        for p in libs.local.iter().filter(|p| !p.is_file()) {
            damaged.push(json!({"name": short(p), "kind": "loader", "reason": "missing"}));
        }
        let n = damaged.len();
        damaged.truncate(MAX_LISTED);
        Ok(
            json!({"installed": true, "checked": items.len(), "damaged": damaged, "damaged_count": n}),
        )
    }

    // --- loader ---
    /// Merged version JSON; a loader whose profile is gone or whose local files are missing is installed again.
    fn loader_meta(
        &self,
        instance: &Value,
        vanilla: &Value,
        java: &str,
        task: &Task,
        span: (f64, f64),
    ) -> VxResult<Value> {
        let meta = self.loaders.prepare(instance, vanilla, java, task, span)?;
        if self
            .mojang
            .libraries(&meta)?
            .local
            .iter()
            .any(|p| !p.is_file())
        {
            self.reinstall(instance, vanilla, java, task, span)?;
            return self.loaders.prepare(instance, vanilla, java, task, span);
        }
        Ok(meta)
    }

    fn reinstall(
        &self,
        instance: &Value,
        vanilla: &Value,
        java: &str,
        task: &Task,
        span: (f64, f64),
    ) -> VxResult<()> {
        let s = |k: &str| instance[k].as_str().unwrap_or("").to_string();
        let (loader, build, mc) = (s("loader"), s("loader_version"), s("mc_version"));
        let profile = self.loaders.profile_file(&loader, &mc, &build)?;
        let old = PathBuf::from(format!("{}.bak", profile.display()));
        if profile.exists() {
            vx_core::fsutil::replace_file(&profile, &old)
                .map_err(|e| VxError::fs(e.to_string()))?;
        }
        if let Err(e) = self
            .loaders
            .install(&loader, &mc, &build, vanilla, java, task, span)
        {
            if old.exists() {
                let _ = vx_core::fsutil::replace_file(&old, &profile);
            }
            return Err(e);
        }
        let _ = std::fs::remove_file(old);
        Ok(())
    }

    pub fn reinstall_loader(&self, id: &str, task: &Task) -> VxResult<Value> {
        let instance = self.idle(id)?;
        let loader = instance["loader"].as_str().unwrap_or("");
        if loader.is_empty() {
            return Err(VxError::validation(
                "This instance has no mod loader to reinstall",
            ));
        }
        task.update(Some(0.0), Some("Reading version data"), None);
        let vanilla = self
            .mojang
            .meta(instance["mc_version"].as_str().unwrap_or(""))?;
        let java = if loader == "forge" || loader == "neoforge" {
            self.java_for(&instance, &vanilla, task, (0.0, 0.05))?
        } else {
            String::new()
        };
        self.reinstall(&instance, &vanilla, &java, task, (0.05, 1.0))?;
        task.update(Some(1.0), Some("Loader reinstalled"), None);
        Ok(json!({"loader": instance["loader"], "version": instance["loader_version"]}))
    }

    // --- config ---
    /// Zip the config folder, then empty it. Returns the backup's name (for `restore_config`).
    pub fn reset_config(&self, id: &str) -> VxResult<Value> {
        let instance = self.idle(id)?;
        let game = self.instances.folder(id)?;
        let Some(backup) = backup_config(&self.instances.root.join(id), &game, "reset")? else {
            return Err(VxError::validation("There is no config to reset yet"));
        };
        let _ = std::fs::remove_dir_all(game.join("config"));
        Ok(json!({"backup": short(&backup), "name": instance["name"]}))
    }

    pub fn restore_config(&self, id: &str, backup: &Value) -> VxResult<Value> {
        let instance = self.idle(id)?;
        let name = backup
            .as_str()
            .filter(|b| BACKUP.is_match(b))
            .ok_or_else(|| VxError::validation("Bad backup name"))?;
        let archive = self.instances.root.join(id).join("backups").join(name);
        if !archive.is_file() {
            return Err(VxError::not_found("That backup is gone"));
        }
        let game = self.instances.folder(id)?;
        let cfg = game.join("config");
        if cfg.is_dir()
            && std::fs::read_dir(&cfg)
                .map(|mut r| r.next().is_some())
                .unwrap_or(false)
        {
            backup_config(&self.instances.root.join(id), &game, "before-restore")?;
            // never lose what is there now
        }
        let _ = std::fs::remove_dir_all(&cfg);
        let r = (|| -> VxResult<()> {
            let mut zip = open_zip(&archive)?;
            for info in check_zip(&mut zip, &ZipLimits::default())? {
                if info.raw_name.split('/').next() == Some("config") {
                    extract_member(
                        &mut zip,
                        &info,
                        &safe_join(&game, &info.raw_name)?,
                        MAX_MEMBER_BYTES,
                    )?;
                }
            }
            Ok(())
        })();
        r.map_err(|e| VxError::error(format!("Could not restore the config: {}", e.message)))?;
        Ok(json!({"name": instance["name"]}))
    }
}
