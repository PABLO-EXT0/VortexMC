//! services/loaders.py: Fabric, Quilt, Forge, NeoForge: install a profile once, then merge it onto the vanilla
//! version at launch.

pub mod bridge;
pub mod install;
pub mod meta;

use crate::config_backup::backup_config;
use crate::instances::Instances;
use crate::launch::mojang::Mojang;
use meta::{check_id, check_loader, display, LoaderMeta};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use vx_core::paths::Paths;
use vx_core::tasks::Task;
use vx_core::{VxError, VxResult};
use vx_net::downloader::{Downloader, RunOpts};

/// Python's `str(value)` for the few places a message prints whatever the page sent.
pub fn py_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "None".into(),
        Value::Bool(true) => "True".into(),
        Value::Bool(false) => "False".into(),
        other => other.to_string(),
    }
}

/// group:artifact[:classifier]: two libraries with the same key are versions of one thing.
pub fn library_key(lib: &Value) -> String {
    let name = lib["name"].as_str().unwrap_or("");
    let parts: Vec<&str> = name.split(':').collect();
    let key = parts.iter().take(2).copied().collect::<Vec<_>>().join(":");
    if parts.len() > 3 {
        format!("{key}:{}", parts[3])
    } else {
        key
    }
}

fn list(v: &Value) -> Vec<Value> {
    v.as_array().cloned().unwrap_or_default()
}

/// Vanilla version JSON plus a loader profile, the way the official launcher resolves inheritsFrom.
pub fn merge_meta(parent: &Value, child: &Value) -> VxResult<Value> {
    let mut out = parent.clone();
    let main = if vx_core::bridge::truthy(&child["mainClass"]) {
        child["mainClass"].clone()
    } else {
        parent
            .get("mainClass")
            .cloned()
            .ok_or_else(|| VxError::error("'mainClass'"))?
    };
    out["mainClass"] = main;
    // Loader libraries win: a vanilla library is dropped only when the loader supplies the same key.
    // Vanilla entries are never deduped against each other, because they often differ only by OS rules
    // (for example LWJGL for non-macOS and LWJGL for macOS); `allowed()` picks one per OS later.
    let mut libs = vec![];
    let mut loader_keys = std::collections::HashSet::new();
    for lib in list(&child["libraries"]) {
        if !lib.is_object() {
            continue;
        }
        let key = library_key(&lib);
        if loader_keys.contains(&key) && !key.is_empty() {
            continue;
        }
        loader_keys.insert(key);
        libs.push(lib);
    }
    for lib in list(&parent["libraries"]) {
        if !lib.is_object() {
            continue;
        }
        let key = library_key(&lib);
        if loader_keys.contains(&key) && !key.is_empty() {
            continue;
        }
        libs.push(lib);
    }
    out["libraries"] = json!(libs);
    let (p, c) = (&parent["arguments"], &child["arguments"]);
    if p.is_object() || c.is_object() {
        let e = json!({});
        let (p, c) = (
            if p.is_object() { p } else { &e },
            if c.is_object() { c } else { &e },
        );
        let mut args = p.as_object().cloned().unwrap_or_default();
        args.insert(
            "jvm".into(),
            json!([list(&p["jvm"]), list(&c["jvm"])].concat()),
        );
        args.insert(
            "game".into(),
            json!([list(&p["game"]), list(&c["game"])].concat()),
        );
        out["arguments"] = Value::Object(args);
    }
    if vx_core::bridge::truthy(&child["minecraftArguments"]) {
        out["minecraftArguments"] = child["minecraftArguments"].clone();
    }
    Ok(out)
}

pub struct Loaders {
    dl: Arc<Downloader>,
    pub mojang: Arc<Mojang>,
    pub meta: LoaderMeta,
    pub root: PathBuf,
    /// One lock per (loader, mc, version), so installs of different profiles do not wait on each other.
    locks: Mutex<HashMap<String, Arc<Mutex<()>>>>,
    pub installer_timeout: std::time::Duration,
}

impl Loaders {
    pub fn new(paths: &Paths, dl: Arc<Downloader>, mojang: Arc<Mojang>) -> Self {
        Self {
            dl,
            mojang,
            meta: LoaderMeta::new(paths.cache_dir()),
            root: paths.shared_dir().join("loaders"),
            locks: Mutex::new(HashMap::new()),
            installer_timeout: install::INSTALLER_TIMEOUT,
        }
    }

    pub fn profile_file(&self, loader: &str, mc: &str, version: &str) -> VxResult<PathBuf> {
        let l = check_loader(&json!(loader))?;
        Ok(self.root.join(l).join(format!(
            "{}-{}.json",
            check_id(&json!(mc), "Minecraft version")?,
            check_id(&json!(version), "loader version")?
        )))
    }

    pub fn read_profile(&self, loader: &str, mc: &str, version: &str) -> VxResult<Option<Value>> {
        let data = vx_core::fsutil::read_json(&self.profile_file(loader, mc, version)?);
        Ok(data.filter(|d| {
            d.is_object() && vx_core::bridge::truthy(&d["mainClass"]) && d["libraries"].is_array()
        }))
    }

    pub fn installed(&self, loader: &str, mc: &str, version: &str) -> bool {
        self.read_profile(loader, mc, version)
            .ok()
            .flatten()
            .is_some()
    }

    /// Make (loader, mc, version) usable. Reinstalls nothing that is already there.
    #[allow(clippy::too_many_arguments)]
    pub fn install(
        &self,
        loader: &str,
        mc: &str,
        version: &str,
        vanilla_meta: &Value,
        java: &str,
        task: &Task,
        span: (f64, f64),
    ) -> VxResult<Value> {
        let name = display(&check_loader(&json!(loader))?);
        // Already installed: return without touching any lock.
        if let Some(have) = self.read_profile(loader, mc, version)? {
            return Ok(have);
        }
        let slot = {
            let mut map = self.locks.lock().unwrap_or_else(PoisonError::into_inner);
            map.entry(format!("{loader}\u{0}{mc}\u{0}{version}"))
                .or_insert_with(|| Arc::new(Mutex::new(())))
                .clone()
        };
        let _g = slot.lock().unwrap_or_else(PoisonError::into_inner);
        // Another caller may have finished this same install while we waited for the lock.
        if let Some(have) = self.read_profile(loader, mc, version)? {
            return Ok(have);
        }
        let (lo, hi) = span;
        let (profile, raw) = if loader == "fabric" || loader == "quilt" {
            task.update(Some(lo), Some(&format!("Getting the {name} profile")), None);
            install::fetch_profile(&self.meta.ep, loader, mc, version)?
        } else {
            let entry = self.meta.resolve(loader, mc, version)?;
            self.dl.run_urgent(
                &[self.mojang.client_item(vanilla_meta)?],
                Some(task),
                RunOpts {
                    label: "Minecraft",
                    span: (lo, lo + (hi - lo) * 0.1),
                    ..Default::default()
                },
            )?;
            install::run_installer(
                install::InstallerArgs {
                    ep: &self.meta.ep,
                    loader,
                    entry: &entry,
                    mc,
                    work: self
                        .root
                        .join("work")
                        .join(format!("{loader}-{mc}-{version}")),
                    installers: self.root.join("installers"),
                    libraries: self.mojang.libraries_dir.clone(),
                    vanilla_json: self.mojang.version_dir(mc)?.join(format!("{mc}.json")),
                    vanilla_jar: self.mojang.client_jar(mc)?,
                    java,
                    dl: &self.dl,
                    span: (lo + (hi - lo) * 0.1, hi),
                    timeout: self.installer_timeout,
                },
                task,
            )?
        };
        if let Some(inh) = profile
            .get("inheritsFrom")
            .filter(|v| !v.is_null() && **v != json!(mc))
        {
            return Err(VxError::error(format!(
                "That {name} build is for Minecraft {}, not {mc}",
                py_str(inh)
            )));
        }
        vx_core::fsutil::write_bytes(&self.profile_file(loader, mc, version)?, &raw)?;
        Ok(profile)
    }

    /// The version JSON to launch an instance with: vanilla, or vanilla merged with its loader.
    pub fn prepare(
        &self,
        instance: &Value,
        vanilla_meta: &Value,
        java: &str,
        task: &Task,
        span: (f64, f64),
    ) -> VxResult<Value> {
        let loader = instance["loader"].as_str().unwrap_or("");
        let version = instance["loader_version"].as_str().unwrap_or("");
        if loader.is_empty() {
            return Ok(vanilla_meta.clone());
        }
        if version.is_empty() {
            return Err(VxError::validation("This instance has a loader but no loader version. Choose one on the instance page."));
        }
        let profile = self.install(
            loader,
            instance["mc_version"].as_str().unwrap_or(""),
            version,
            vanilla_meta,
            java,
            task,
            span,
        )?;
        merge_meta(vanilla_meta, &profile)
    }

    /// Back up config, install, then record the choice. Nothing changes if the install fails.
    #[allow(clippy::too_many_arguments)]
    pub fn switch(
        &self,
        instances: &Instances,
        instance: &Value,
        loader: &str,
        version: &str,
        java: &str,
        task: &Task,
    ) -> VxResult<Value> {
        if !loader.is_empty() {
            check_loader(&json!(loader))?;
        }
        let mc = instance["mc_version"].as_str().unwrap_or("");
        if instance["type"] == "horizon" {
            return Err(VxError::validation(
                "Horizon instances do not use mod loaders",
            ));
        }
        let entry = if loader.is_empty() {
            None
        } else {
            Some(self.meta.resolve(loader, mc, version)?)
        };
        let chosen = entry
            .as_ref()
            .map(|e| e["version"].as_str().unwrap_or("").to_string())
            .unwrap_or_default();
        let cur = (
            instance["loader"].as_str().unwrap_or(""),
            instance["loader_version"].as_str().unwrap_or(""),
        );
        if cur == (loader, chosen.as_str()) {
            return Ok(instance.clone());
        }
        task.update(Some(0.0), Some("Backing up the config folder"), None);
        let id = instance["id"].as_str().unwrap_or("");
        let was = format!(
            "{}-{}",
            if cur.0.is_empty() { "vanilla" } else { cur.0 },
            if cur.1.is_empty() { mc } else { cur.1 }
        );
        backup_config(&instances.root.join(id), &instances.folder(id)?, &was)?;
        task.check_cancelled()?;
        if !loader.is_empty() {
            self.install(
                loader,
                mc,
                &chosen,
                &self.mojang.meta(mc)?,
                java,
                task,
                (0.05, 0.98),
            )?;
        }
        instances.set_loader(id, loader, &chosen)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vanilla_libraries_split_by_os_rules_all_survive_merge() {
        let parent = json!({
            "mainClass": "net.minecraft.client.main.Main",
            "libraries": [
                {"name": "org.lwjgl.lwjgl:lwjgl:2.9.4", "rules": [{"action": "allow"}, {"action": "disallow", "os": {"name": "osx"}}]},
                {"name": "org.lwjgl.lwjgl:lwjgl:2.9.2", "rules": [{"action": "allow", "os": {"name": "osx"}}]},
                {"name": "com.mojang:brigadier:1.0.18"}
            ]
        });
        let child = json!({
            "mainClass": "net.minecraftforge.bootstrap.ForgeBootstrap",
            "libraries": [
                {"name": "net.minecraftforge:forge:1.12.2-14.23.5.2860"},
                {"name": "com.mojang:brigadier:1.0.19"}
            ]
        });
        let merged = merge_meta(&parent, &child).unwrap();
        let names: Vec<&str> = merged["libraries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| l["name"].as_str().unwrap())
            .collect();
        // Both OS-split LWJGL entries are kept; rules are evaluated later by Mojang::libraries.
        assert_eq!(
            names,
            vec![
                "net.minecraftforge:forge:1.12.2-14.23.5.2860",
                "com.mojang:brigadier:1.0.19",
                "org.lwjgl.lwjgl:lwjgl:2.9.4",
                "org.lwjgl.lwjgl:lwjgl:2.9.2",
            ]
        );
        assert_eq!(
            merged["mainClass"],
            "net.minecraftforge.bootstrap.ForgeBootstrap"
        );
    }
}
