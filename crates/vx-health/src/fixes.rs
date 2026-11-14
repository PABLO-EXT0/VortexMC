//! services/health_fixes.py: one-click fixes for findings. The UI names (instance, finding, fix number); everything
//! else comes from the checker, so a forged request cannot reach outside the checker's own findings. Each fix answers
//! `{message, undo, task, recheck}`. Not ported yet: `repair` and `reinstall_loader` (repair.py) and the Horizon fixes.

use crate::engine::Health;
use serde_json::{json, Map, Value};
use std::sync::Arc;
use vx_content::mods::{manager::Mods, updates::ModUpdates};
use vx_core::tasks::TaskManager;
use vx_core::{VxError, VxResult};
use vx_game::instances::Instances;
use vx_game::launch::{java::JavaManager, launcher::Launcher, mojang::Mojang};
use vx_game::loaders::{meta::check_loader, Loaders};

pub const MAX_PATHS: usize = 40;

pub struct Fixes {
    pub health: Arc<Health>,
    pub instances: Arc<Instances>,
    pub mods: Arc<Mods>,
    pub updates: Arc<ModUpdates>,
    pub loaders: Arc<Loaders>,
    pub mojang: Arc<Mojang>,
    pub java: Arc<JavaManager>,
    pub launcher: Arc<Launcher>,
    pub tasks: TaskManager,
    pub repair: Option<Arc<crate::repair::Repair>>,
}

fn plural(n: usize) -> &'static str {
    if n != 1 {
        "s"
    } else {
        ""
    }
}

impl Fixes {
    pub fn apply(
        self: &Arc<Self>,
        id: &str,
        finding_id: &str,
        fix_index: &Value,
    ) -> VxResult<Value> {
        let (_, fix) = self.health.find(id, finding_id, fix_index)?;
        let kind = fix["type"].as_str().unwrap_or("");
        if kind != "find" && kind != "horizon_prepare" && self.launcher.is_active(id) {
            return Err(VxError::validation("Stop the game first"));
        }
        let out = match kind {
            "disable" => self.toggle(id, &fix, false)?,
            "enable" => self.toggle(id, &fix, true)?,
            "remove" => self.remove(id, &fix)?,
            "find" => json!({"message": "", "recheck": false}),
            "clear_java" => {
                self.patch(id, "java_path", json!(""), "VortexMC will choose the Java")?
            }
            "set_memory" => {
                let Some(mb) = fix["mb"].as_i64() else {
                    return Err(VxError::validation("Bad memory size"));
                };
                self.patch(
                    id,
                    "memory_mb",
                    json!(mb),
                    &format!("Memory set to {mb} MB"),
                )?
            }
            "remove_jvm_args" => self.remove_jvm_args(id, &fix)?,
            "update" => {
                let Some(path) = fix["path"].as_str().map(String::from) else {
                    return Err(VxError::validation("Nothing to update"));
                };
                let (u, i) = (self.updates.clone(), id.to_string());
                self.task(
                    id,
                    "Updating a mod",
                    "Updating",
                    Some(json!({"kind": "history", "instance_id": id})),
                    move |t| u.update(&i, std::slice::from_ref(&path), t),
                )?
            }
            "update_loader" | "switch_loader" => {
                let loader = check_loader(&json!(fix["loader"].as_str().unwrap_or("")))?;
                self.loader_job(
                    id,
                    &loader,
                    if kind == "update_loader" {
                        "Updating the loader"
                    } else {
                        "Switching the loader"
                    },
                )?
            }
            "set_java" => self.set_java(id, &fix)?,
            "repair" | "reinstall_loader" => {
                let Some(r) = self.repair.clone() else {
                    return Err(VxError::validation("This fix cannot be applied from here"));
                };
                let i = id.to_string();
                if kind == "repair" {
                    self.task(id, "Repairing game files", "Repairing", None, move |t| {
                        r.verify(&i, t)
                    })?
                } else {
                    self.task(
                        id,
                        "Reinstalling the loader",
                        "Reinstalling the loader",
                        None,
                        move |t| r.reinstall_loader(&i, t),
                    )?
                }
            }
            _ => return Err(VxError::validation("This fix cannot be applied from here")),
        };
        let mut base = json!({"recheck": true, "task": null, "undo": null});
        for (k, v) in out.as_object().unwrap() {
            base[k] = v.clone()
        }
        Ok(base)
    }

    fn paths(fix: &Value) -> VxResult<Vec<String>> {
        match fix["paths"].as_array() {
            Some(p) if !p.is_empty() && p.len() <= MAX_PATHS => Ok(p
                .iter()
                .filter_map(|x| x.as_str().map(String::from))
                .collect()),
            _ => Err(VxError::validation("Nothing to change")),
        }
    }

    fn toggle(&self, id: &str, fix: &Value, enabled: bool) -> VxResult<Value> {
        let mut done: Vec<String> = vec![];
        for path in Self::paths(fix)? {
            if let Err(e) = self.mods.toggle(id, &json!(path), enabled) {
                for p in &done {
                    let _ = self.mods.toggle(id, &json!(p), !enabled);
                } // all or nothing
                return Err(e);
            }
            done.push(path);
        }
        Ok(
            json!({"message": format!("Turned {} mod{} {}", done.len(), plural(done.len()), if enabled { "on" } else { "off" }),
            "undo": {"kind": if enabled { "disable" } else { "enable" }, "instance_id": id, "paths": done}}),
        )
    }

    fn remove(&self, id: &str, fix: &Value) -> VxResult<Value> {
        let mut changes = vec![];
        for p in Self::paths(fix)? {
            changes.push(self.mods.delete(id, &json!(p))?)
        }
        Ok(
            json!({"message": format!("Removed {} mod{}", changes.len(), plural(changes.len())), "undo": {"kind": "change", "instance_id": id, "change_ids": changes}}),
        )
    }

    fn patch(&self, id: &str, field: &str, value: Value, message: &str) -> VxResult<Value> {
        let old = self
            .instances
            .get(id)?
            .get(field)
            .cloned()
            .unwrap_or(Value::Null);
        let mut p = Map::new();
        p.insert(field.into(), value);
        self.instances.update(id, &p)?;
        Ok(
            json!({"message": message, "undo": {"kind": "patch", "instance_id": id, "patch": {field: old}}}),
        )
    }

    fn remove_jvm_args(&self, id: &str, fix: &Value) -> VxResult<Value> {
        let tokens: Vec<&str> = fix["tokens"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|t| !t.is_empty())
            .collect();
        let mut text = self.instances.get(id)?["jvm_args"]
            .as_str()
            .unwrap_or("")
            .to_string();
        for t in tokens {
            // re.sub(r"(?<!\S)token(?!\S)", " ", text): only whole words
            let (mut out, mut rest) = (String::new(), text.as_str());
            while let Some(i) = rest.find(t) {
                let before_ok = out
                    .chars()
                    .chain(rest[..i].chars())
                    .last()
                    .is_none_or(char::is_whitespace);
                let after_ok = rest[i + t.len()..]
                    .chars()
                    .next()
                    .is_none_or(char::is_whitespace);
                out.push_str(&rest[..i]);
                if before_ok && after_ok {
                    out.push(' ')
                } else {
                    out.push_str(t)
                }
                rest = &rest[i + t.len()..];
            }
            out.push_str(rest);
            text = out;
        }
        self.patch(
            id,
            "jvm_args",
            json!(text.split_whitespace().collect::<Vec<_>>().join(" ")),
            "Removed from the Java arguments",
        )
    }

    fn task(
        &self,
        id: &str,
        title: &str,
        message: &str,
        undo: Option<Value>,
        work: impl FnOnce(&vx_core::tasks::Task) -> VxResult<Value> + Send + 'static,
    ) -> VxResult<Value> {
        let name = self.instances.get(id)?["name"]
            .as_str()
            .unwrap_or("")
            .to_string();
        let task = self.tasks.start(&format!("{title} ({name})"), true, work);
        Ok(json!({"message": message, "task": task.to_value(), "undo": undo}))
    }

    fn loader_job(self: &Arc<Self>, id: &str, loader: &str, title: &str) -> VxResult<Value> {
        let instance = self.instances.get(id)?;
        let (me, loader) = (self.clone(), loader.to_string());
        self.task(
            id,
            title,
            "Changing the loader. Your config folder is backed up first.",
            None,
            move |t| {
                let vanilla = me
                    .mojang
                    .meta(instance["mc_version"].as_str().unwrap_or(""))?;
                let java = if loader == "forge" || loader == "neoforge" {
                    me.launcher
                        .java_for(&instance, &vanilla, t, (0.0, 0.05), None)?
                } else {
                    String::new()
                };
                me.loaders
                    .switch(&me.instances, &instance, &loader, "", &java, t)
            },
        )
    }

    fn set_java(self: &Arc<Self>, id: &str, fix: &Value) -> VxResult<Value> {
        let major = match fix["major"].as_i64() {
            Some(m) if (8..=40).contains(&m) => m,
            _ => return Err(VxError::validation("Bad Java version")),
        };
        let inst = self.instances.get(id)?;
        let old = inst["java_path"].as_str().unwrap_or("").to_string();
        let mc = inst["mc_version"].as_str().unwrap_or("").to_string();
        let (me, iid) = (self.clone(), id.to_string());
        self.task(
            id,
            &format!("Getting Java {major}"),
            &format!("Switching to Java {major}"),
            Some(json!({"kind": "patch", "instance_id": id, "patch": {"java_path": old}})),
            move |t| {
                let found = me
                    .java
                    .ensure(major, &me.mojang.meta(&mc)?, Some(t), (0.0, 1.0))?;
                let mut p = Map::new();
                p.insert("java_path".into(), found["path"].clone());
                me.instances.update(&iid, &p)?;
                Ok(Value::Null)
            },
        )
    }
}
