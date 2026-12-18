//! services/health.py: the compatibility checker: builds what the rules need, runs them, remembers the answer, gates
//! launches. `check` is the fast path (cached per file hash, local files only, no network); findings the person ignored
//! (with a reason) are listed apart and never count towards the badge or the launch gate.
//!
//! The crash history, repair's file state, the Modrinth lookups and the sqlite cache are attached with `attach`; without
//! them (some tests) the `files`, `crashes` and `modrinth_incompatible` rules see empty input and the caches are in memory.

use crate::base::{rank, severity_level, Ctx, Mod};
use crate::cache::HealthCache;
use crate::crash::Crashes;
use crate::remote::Remote;
use crate::repair::Repair;
use crate::rules::{per_mod_check, required_java, run_all, RULES_VERSION};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use vx_content::content::store::ContentStore;
use vx_content::mods::manager::Mods;
use vx_core::events::EventBus;
use vx_core::fsutil::{read_json, write_json};
use vx_core::security::hash_file;
use vx_core::{VxError, VxResult};
use vx_game::instances::Instances;

pub const MAX_IGNORED: usize = 200;

/// The part of an ignore record that decides whether it still applies. Records written before the severity was
/// stored have none, so they count as the lowest (blue) and come back once the problem gets worse.
#[derive(Deserialize)]
struct IgnoreRecord {
    #[serde(default = "lowest_severity")]
    severity: String,
}

fn lowest_severity() -> String {
    "blue".into()
}

/// An ignore hides a finding only while its current severity is no worse than the one it was ignored at.
pub fn ignore_hides(finding: &Value, record: &Value) -> bool {
    let stored = serde_json::from_value::<IgnoreRecord>(record.clone())
        .map_or(0, |r| severity_level(&r.severity));
    severity_level(finding["severity"].as_str().unwrap_or("")) <= stored
}

pub fn summarize(findings: &[Value], checked: f64) -> Value {
    let count = |s: &str| findings.iter().filter(|f| f["severity"] == s).count();
    let counts = json!({"red": count("red"), "amber": count("amber"), "blue": count("blue")});
    let worst = ["red", "amber", "blue"]
        .iter()
        .find(|s| count(s) > 0)
        .copied()
        .unwrap_or("");
    json!({"worst": worst, "counts": counts, "checked": checked})
}

/// (instance id, name, finding) -> the notification center
pub type OnRepair = Box<dyn Fn(&str, &str, &Value) + Send + Sync>;

/// The services `Health` reads when they exist.
pub struct Attached {
    pub crashes: Arc<Crashes>,
    pub remote: Arc<Remote>,
    pub repair: Arc<Repair>,
    pub cache: Arc<HealthCache>,
}

type VersionMeta = Box<dyn Fn(&Value) -> Option<Value> + Send + Sync>;

pub struct Health {
    instances: Arc<Instances>,
    store: Arc<ContentStore>,
    mods: Arc<Mods>,
    bus: EventBus,
    version_meta: VersionMeta,
    lock: Mutex<()>,
    last: Mutex<HashMap<String, Value>>,
    per_mod_cache: Mutex<HashMap<String, Vec<Value>>>,
    hashes: Mutex<HashMap<(PathBuf, u64, u128), String>>,
    probes: Mutex<HashMap<(String, u64, u128), Option<Value>>>,
    pub system_mb: Option<i64>,
    attached: std::sync::OnceLock<Attached>,
    pub on_repair: Mutex<Option<OnRepair>>,
    running: Mutex<std::collections::HashSet<String>>,
    /// Horizon's native mods of a game folder: [{id, horizon, hooks}] (set by the shell from vx-horizon)
    pub native_mods: std::sync::OnceLock<NativeMods>,
    /// Horizon's installed mods with what is known about them: {rows, status, requires}
    pub horizon_facts: std::sync::OnceLock<HorizonFacts>,
}

pub type NativeMods = Box<dyn Fn(&std::path::Path) -> VxResult<Vec<Value>> + Send + Sync>;
pub type HorizonFacts = Box<dyn Fn(&str) -> VxResult<Value> + Send + Sync>;

const BACKGROUND: usize = 3;

impl Health {
    pub fn new(
        instances: Arc<Instances>,
        store: Arc<ContentStore>,
        mods: Arc<Mods>,
        bus: EventBus,
        version_meta: impl Fn(&Value) -> Option<Value> + Send + Sync + 'static,
    ) -> Arc<Self> {
        Arc::new(Self {
            instances,
            store,
            mods,
            bus,
            version_meta: Box::new(version_meta),
            lock: Mutex::new(()),
            last: Mutex::new(HashMap::new()),
            per_mod_cache: Mutex::new(HashMap::new()),
            hashes: Mutex::new(HashMap::new()),
            probes: Mutex::new(HashMap::new()),
            system_mb: vx_core::osutil::total_memory_mb().map(|m| m as i64),
            attached: Default::default(),
            on_repair: Mutex::new(None),
            running: Mutex::default(),
            native_mods: Default::default(),
            horizon_facts: Default::default(),
        })
    }

    pub fn attach(&self, a: Attached) {
        let _ = self.attached.set(a);
    }

    fn file(&self, id: &str) -> VxResult<PathBuf> {
        Ok(self
            .instances
            .game_dir(id)?
            .parent()
            .unwrap()
            .join("health.json"))
    }

    fn state(&self, id: &str) -> VxResult<Value> {
        Ok(read_json(&self.file(id)?)
            .filter(Value::is_object)
            .unwrap_or_else(|| json!({"version": 1, "ignored": {}, "summary": null})))
    }

    fn save(&self, id: &str, state: &Value) {
        if let Ok(f) = self.file(id) {
            if let Err(e) = write_json(&f, state, false) {
                tracing::warn!("Could not save health state: {}", e.message)
            }
        }
    }

    fn sha1(&self, path: &Path) -> String {
        let Ok(md) = std::fs::metadata(path) else {
            return String::new();
        };
        let Some(t) = md
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        else {
            return String::new();
        };
        let key = (path.to_path_buf(), md.len(), t.as_nanos());
        if let Some(h) = self.hashes.lock().unwrap().get(&key) {
            return h.clone();
        }
        // the sqlite cache keys a file the way Python does: "<path>|<size>|<mtime in ns>"
        let ckey = format!("{}|{}|{}", path.display(), md.len(), t.as_nanos());
        if let Some(a) = self.attached.get() {
            if let Some(h) = a
                .cache
                .get_many("file_hash", std::slice::from_ref(&ckey))
                .get(&ckey)
                .and_then(Value::as_str)
            {
                self.hashes.lock().unwrap().insert(key, h.to_string());
                return h.to_string();
            }
        }
        let h = hash_file(path, "sha1").unwrap_or_default();
        if let (Some(a), false) = (self.attached.get(), h.is_empty()) {
            a.cache.put_many("file_hash", &[(ckey, json!(h))])
        }
        self.hashes.lock().unwrap().insert(key, h.clone());
        h
    }

    fn probe(&self, java: &str) -> Option<Value> {
        let md = std::fs::metadata(java).ok()?;
        let t = md
            .modified()
            .ok()?
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_nanos();
        let key = (java.to_string(), md.len(), t);
        if let Some(v) = self.probes.lock().unwrap().get(&key) {
            return v.clone();
        }
        // Python's key is the repr of the tuple (path, size, mtime_ns); a failed probe is stored as `false`
        let ckey = format!(
            "java|({}, {}, {})",
            vx_content::content::types::py_repr(java),
            md.len(),
            t
        );
        let stored = self.attached.get().and_then(|a| {
            a.cache
                .get_many("mod_checks", std::slice::from_ref(&ckey))
                .remove(&ckey)
        });
        let found = match stored {
            Some(v) => {
                if v.is_object() {
                    Some(v)
                } else {
                    None
                }
            }
            None => {
                let f = vx_game::launch::java::probe(Path::new(java));
                if let Some(a) = self.attached.get() {
                    a.cache
                        .put_many("mod_checks", &[(ckey, f.clone().unwrap_or(json!(false)))])
                }
                f
            }
        };
        self.probes.lock().unwrap().insert(key, found.clone());
        found
    }

    fn context(&self, id: &str) -> VxResult<Ctx> {
        let instance = self.instances.get(id)?;
        let game = self.instances.game_dir(id)?;
        let tracked = self.store.read(id)?;
        let s = |k: &str| instance[k].as_str().unwrap_or("").to_string();
        let (mc, loader, lv) = (s("mc_version"), s("loader"), s("loader_version"));
        let mut mods = vec![];
        for row in self.mods.scan(id, &loader)? {
            let file = row["file"].as_str().unwrap_or("");
            let path = row["path"].as_str().unwrap_or("");
            mods.push(Mod {
                path: path.into(),
                file: file.into(),
                enabled: row["enabled"] == true,
                size: row["size"].as_u64().unwrap_or(0),
                mtime: row["mtime"].as_f64().unwrap_or(0.0),
                sha1: self.sha1(&game.join("mods").join(file)),
                variants: row["variants"].clone(),
                error: row["error"].as_str().map(String::from),
                entry: tracked.get(path).cloned().unwrap_or(json!({})),
            });
        }
        let horizon = instance["type"] == "horizon";
        let mut ctx = Ctx {
            instance: instance.clone(),
            mc: mc.clone(),
            loader: loader.clone(),
            loader_version: lv.clone(),
            mods,
            system_mb: self.system_mb,
            horizon,
            ..Default::default()
        };
        if let Some(a) = self.attached.get() {
            ctx.crashes = a.crashes.history(id);
            ctx.remote = a.remote.cached(&tracked);
        }
        if horizon {
            if let Some(f) = self.native_mods.get() {
                match f(&self.instances.game_dir(id)?) {
                    Ok(n) => ctx.native_mods = n,
                    Err(e) => ctx.native_error = e.message,
                }
            }
            if let Some(f) = self.horizon_facts.get() {
                match f(id) {
                    Ok(v) => ctx.horizon_facts = v,
                    Err(e) => tracing::info!("No Horizon mod facts for {id}: {}", e.message),
                }
            }
            return Ok(ctx);
        }
        ctx.version_meta = match self.attached.get() {
            Some(a) => a.repair.local_meta(&instance).0,
            None => (self.version_meta)(&instance),
        };
        if let Some(a) = self.attached.get() {
            ctx.files = Some(a.repair.local_state(&instance))
        }
        ctx.java_required = required_java(&mc, ctx.version_meta.as_ref());
        let over = s("java_path");
        if !over.is_empty() {
            ctx.java_info = self.probe(&over);
            ctx.java_failed = ctx.java_info.is_none();
        }
        let acc = ctx.accepted();
        let keys: Vec<(String, String)> = ctx
            .mods
            .iter()
            .filter(|m| m.enabled && !m.sha1.is_empty())
            .map(|m| {
                (
                    m.path.clone(),
                    format!("{}|{mc}|{loader}|{lv}|{RULES_VERSION}", m.sha1),
                )
            })
            .collect();
        let stored = self
            .attached
            .get()
            .map(|a| {
                a.cache.get_many(
                    "mod_checks",
                    &keys.iter().map(|k| k.1.clone()).collect::<Vec<_>>(),
                )
            })
            .unwrap_or_default();
        let mut fresh: Vec<(String, Value)> = vec![];
        for m in ctx.mods.iter().filter(|m| m.enabled) {
            let key = keys.iter().find(|k| k.0 == m.path).map(|k| k.1.clone());
            let cached = key.as_ref().and_then(|k| {
                stored
                    .get(k)
                    .and_then(|v| v.as_array().cloned())
                    .or_else(|| self.per_mod_cache.lock().unwrap().get(k).cloned())
            });
            let found = cached.unwrap_or_else(|| {
                let f = per_mod_check(m, &mc, &loader, &lv, &acc);
                if let Some(k) = &key {
                    self.per_mod_cache
                        .lock()
                        .unwrap()
                        .insert(k.clone(), f.clone());
                    fresh.push((k.clone(), Value::Array(f.clone())));
                }
                f
            });
            ctx.per_mod.insert(m.path.clone(), found);
        }
        if let Some(a) = self.attached.get() {
            a.cache.put_many("mod_checks", &fresh)
        }
        Ok(ctx)
    }

    pub fn check(&self, id: &str, announce: bool) -> VxResult<Value> {
        let ctx = self.context(id)?;
        let found = run_all(&ctx);
        let now = vx_core::now();
        let (shown, hidden, summary, old);
        {
            let _g = self.lock.lock().unwrap();
            let mut state = self.state(id)?;
            let ignored = state["ignored"].as_object().cloned().unwrap_or_default();
            let ignore_for = |f: &Value| {
                ignored
                    .get(f["id"].as_str().unwrap_or(""))
                    .filter(|i| ignore_hides(f, i))
            };
            shown = found
                .iter()
                .filter(|f| ignore_for(f).is_none())
                .cloned()
                .collect::<Vec<_>>();
            hidden = found
                .iter()
                .filter_map(|f| {
                    ignore_for(f).map(|i| {
                        let mut f = f.clone();
                        f["reason"] = json!(i["reason"].as_str().unwrap_or(""));
                        f
                    })
                })
                .collect::<Vec<_>>();
            summary = summarize(&shown, now);
            old = self
                .last
                .lock()
                .unwrap()
                .get(id)
                .cloned()
                .filter(|v| v.is_object())
                .or_else(|| {
                    state["summary"]
                        .as_object()
                        .map(|_| state["summary"].clone())
                })
                .unwrap_or(json!({}));
            state["summary"] = summary.clone();
            self.save(id, &state);
            self.last.lock().unwrap().insert(id.into(), summary.clone());
        }
        if announce
            && (
                old["worst"].as_str().map(String::from),
                old["counts"].clone(),
            ) != (
                summary["worst"].as_str().map(String::from),
                summary["counts"].clone(),
            )
        {
            self.bus
                .emit("health", json!({"instance_id": id, "summary": summary}));
            self.suggest_repair(id, &shown);
        }
        let mut projects: serde_json::Map<String, Value> = serde_json::Map::new();
        for f in &shown {
            for m in f["mods_involved"].as_array().into_iter().flatten() {
                let entry = ctx
                    .mods
                    .iter()
                    .find(|x| x.path == m["path"].as_str().unwrap_or(""))
                    .map(|x| x.entry.clone())
                    .unwrap_or(json!({}));
                if let Some(pid) = entry["project_id"].as_str().filter(|p| !p.is_empty()) {
                    let key = format!("{}:{pid}", entry["source"].as_str().unwrap_or("None"));
                    let better = projects.get(&key).is_none_or(|cur| {
                        rank(f["severity"].as_str().unwrap_or(""))
                            < rank(cur.as_str().unwrap_or(""))
                    });
                    if better {
                        projects.insert(key, f["severity"].clone());
                    }
                }
            }
        }
        Ok(
            json!({"instance_id": id, "findings": shown, "ignored": hidden, "summary": summary, "mods": ctx.enabled().len(), "projects": projects, "last_crash": self.attached.get().map_or(Value::Null, |a| a.crashes.last(id))}),
        )
    }

    fn suggest_repair(&self, id: &str, shown: &[Value]) {
        let Some(damaged) = shown.iter().find(|f| {
            matches!(
                f["rule_id"].as_str(),
                Some("files_damaged" | "files_loader")
            )
        }) else {
            return;
        };
        if let Some(f) = self.on_repair.lock().unwrap().as_ref() {
            let name = self
                .instances
                .get(id)
                .ok()
                .and_then(|i| i["name"].as_str().map(String::from))
                .unwrap_or_default();
            f(id, &name, damaged);
        }
    }

    /// Background scan: look up what needs the network, re-check, tell the UI if the answer changed.
    pub fn refresh_async(self: &Arc<Self>, id: &str) {
        {
            let mut r = self.running.lock().unwrap();
            if r.contains(id) || r.len() >= BACKGROUND {
                return;
            }
            r.insert(id.to_string());
        }
        let (me, id) = (self.clone(), id.to_string());
        let spawned = std::thread::Builder::new()
            .name(format!(
                "health-{}",
                id.chars().take(12).collect::<String>()
            ))
            .spawn({
                let (me, id) = (me.clone(), id.clone());
                move || {
                    let r = (|| -> VxResult<()> {
                        if let Some(a) = me.attached.get() {
                            let entries = me.store.read(&id)?;
                            if !a.remote.missing(&entries).is_empty() {
                                a.remote.fill(&entries, &|| false);
                            }
                        }
                        me.check(&id, true).map(|_| ())
                    })();
                    if let Err(e) = r {
                        tracing::info!("Background health scan of {id} stopped: {}", e.message)
                    }
                    me.running.lock().unwrap().remove(&id);
                }
            });
        if spawned.is_err() {
            me.running.lock().unwrap().remove(&id);
        }
    }

    /// `{mod path: [{id, severity, title}]}`, worst first, for the marks in the mod list.
    pub fn problems_by_mod(&self, id: &str) -> VxResult<HashMap<String, Vec<Value>>> {
        let mut out: HashMap<String, Vec<Value>> = HashMap::new();
        for f in self.check(id, false)?["findings"].as_array().unwrap() {
            for m in f["mods_involved"].as_array().into_iter().flatten() {
                out.entry(m["path"].as_str().unwrap_or("").into())
                    .or_default()
                    .push(json!({"id": f["id"], "severity": f["severity"], "title": f["title"]}));
            }
        }
        for rows in out.values_mut() {
            rows.sort_by_key(|r| rank(r["severity"].as_str().unwrap_or("")))
        }
        Ok(out)
    }

    /// Called before every launch. Red findings stop it until the person confirms; returns the summary otherwise.
    pub fn gate(&self, id: &str, confirmed: bool) -> VxResult<Value> {
        let report = self.check(id, true)?;
        let red: Vec<&Value> = report["findings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|f| f["severity"] == "red")
            .collect();
        if !red.is_empty() && !confirmed {
            let top: Vec<Value> = red
                .iter()
                .take(6)
                .map(|f| {
                    json!({
                        "id": f["id"],
                        "title": f["title"],
                        "detail": f["detail"],
                        "evidence": f["evidence"],
                        "severity": f["severity"],
                        "fixes": f["fixes"].as_array().cloned().unwrap_or_default(),
                        "mods_involved": f["mods_involved"].as_array().cloned().unwrap_or_default(),
                    })
                })
                .collect();
            let n = red.len();
            return Err(VxError::new("launch_blocked", format!("{n} problem{} will probably stop the game from starting", if n != 1 { "s" } else { "" }))
                .with_details(json!({"findings": top, "total": n, "type": self.instances.get(id)?["type"].as_str().unwrap_or("")})));
        }
        if !red.is_empty() {
            tracing::info!(
                "Launching {id} despite {} red findings (confirmed)",
                red.len()
            )
        }
        Ok(report["summary"].clone())
    }

    /// Last known summary per instance, at once.
    pub fn summaries(self: &Arc<Self>, ids: &[String]) -> Value {
        let mut out = serde_json::Map::new();
        for id in ids {
            let Ok(state) = self.state(id) else { continue };
            let s = self.last.lock().unwrap().get(id).cloned().or_else(|| {
                state["summary"]
                    .as_object()
                    .map(|_| state["summary"].clone())
            });
            let missing = s.is_none();
            out.insert(id.clone(), s.unwrap_or(Value::Null));
            if missing {
                self.refresh_async(id)
            }
        }
        Value::Object(out)
    }

    pub fn ignore(&self, id: &str, finding_id: &str, reason: &Value) -> VxResult<Value> {
        let Some(reason) = reason.as_str().map(str::trim).filter(|r| !r.is_empty()) else {
            return Err(VxError::validation(
                "Say why you are ignoring it, so you remember later",
            ));
        };
        let report = self.check(id, false)?;
        let Some(found) = report["findings"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["id"] == finding_id)
        else {
            return Err(VxError::not_found("That problem is already gone"));
        };
        {
            let _g = self.lock.lock().unwrap();
            let mut state = self.state(id)?;
            if state["ignored"].as_object().map_or(0, |o| o.len()) >= MAX_IGNORED {
                return Err(VxError::validation(
                    "Too many ignored warnings. Un-ignore some first.",
                ));
            }
            if !state["ignored"].is_object() {
                state["ignored"] = json!({})
            }
            state["ignored"][finding_id] = json!({"reason": reason.chars().take(200).collect::<String>(), "time": vx_core::now(), "title": found["title"].as_str().unwrap_or("").chars().take(120).collect::<String>(), "severity": found["severity"].as_str().unwrap_or("blue")});
            self.save(id, &state);
        }
        self.check(id, true)
    }

    pub fn unignore(&self, id: &str, finding_id: &str) -> VxResult<Value> {
        {
            let _g = self.lock.lock().unwrap();
            let mut state = self.state(id)?;
            if let Some(o) = state["ignored"].as_object_mut() {
                o.shift_remove(finding_id);
            }
            self.save(id, &state);
        }
        self.check(id, true)
    }

    /// Opens the Modrinth page of the first mod a finding names. The UI only sends the finding id.
    pub fn open_finding_content(&self, id: &str, finding_id: &str) -> VxResult<Value> {
        let report = self.check(id, false)?;
        let found = report["findings"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|f| f["id"] == finding_id)
            .ok_or_else(|| VxError::not_found("That problem is already gone. Check again."))?;
        let ctx = self.context(id)?;
        let urls = found["mods_involved"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|m| {
                let path = m["path"].as_str().unwrap_or("");
                let entry = &ctx.mods.iter().find(|x| x.path == path)?.entry;
                modrinth_project_url(entry)
            });
        let Some(url) = urls.into_iter().next() else {
            return Err(VxError::not_found(
                "No project page for this problem. It is not from Modrinth.",
            ));
        };
        vx_core::osutil::open_url(&url)?;
        Ok(json!({"url": url}))
    }

    /// (finding, fix) as the checker sees them now. The UI only ever names a finding and a fix number.
    pub fn find(&self, id: &str, finding_id: &str, fix_index: &Value) -> VxResult<(Value, Value)> {
        let report = self.check(id, false)?;
        let Some(found) = report["findings"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["id"] == finding_id)
        else {
            return Err(VxError::not_found(
                "That problem is already gone. Check again.",
            ));
        };
        let fixes = found["fixes"].as_array().unwrap();
        match fix_index.as_u64() {
            Some(i) if (i as usize) < fixes.len() => Ok((found.clone(), fixes[i as usize].clone())),
            _ => Err(VxError::validation("Unknown fix")),
        }
    }
}

/// Modrinth project page for a mod entry that came from Modrinth. Other sources have no link here.
fn modrinth_project_url(entry: &Value) -> Option<String> {
    let pid = entry["project_id"].as_str()?;
    let from_modrinth = entry["source"]
        .as_str()
        .is_some_and(|s| s.eq_ignore_ascii_case("modrinth"));
    let plain = !pid.is_empty() && pid.chars().all(|c| c.is_ascii_alphanumeric());
    (from_modrinth && plain).then(|| format!("https://modrinth.com/project/{pid}"))
}

#[cfg(test)]
mod tests {
    use super::{ignore_hides, modrinth_project_url};
    use serde_json::json;

    #[test]
    fn an_ignored_amber_comes_back_when_it_turns_red() {
        let record = json!({"reason": "later", "severity": "amber"});
        assert!(ignore_hides(&json!({"severity": "amber"}), &record));
        assert!(ignore_hides(&json!({"severity": "blue"}), &record));
        assert!(
            !ignore_hides(&json!({"severity": "red"}), &record),
            "amber ignored, now red: must be shown again"
        );
    }

    #[test]
    fn an_ignored_red_stays_hidden_while_red() {
        let record = json!({"reason": "duplicate id, known", "severity": "red"});
        assert!(ignore_hides(&json!({"severity": "red"}), &record));
        assert!(ignore_hides(&json!({"severity": "amber"}), &record));
        assert!(ignore_hides(&json!({"severity": "blue"}), &record));
    }

    #[test]
    fn old_records_without_a_severity_count_as_the_lowest() {
        let old = json!({"reason": "from before", "time": 1, "title": "x"});
        assert!(ignore_hides(&json!({"severity": "blue"}), &old));
        assert!(
            !ignore_hides(&json!({"severity": "amber"}), &old),
            "an old record must not hide a finding that is worse than blue"
        );
        assert!(!ignore_hides(&json!({"severity": "red"}), &old));
    }

    #[test]
    fn an_unknown_severity_is_never_hidden() {
        let record = json!({"severity": "red"});
        assert!(!ignore_hides(&json!({"severity": "purple"}), &record));
        assert!(!ignore_hides(&json!({}), &record));
    }

    #[test]
    fn only_modrinth_projects_get_a_page_link() {
        let modrinth = json!({"source": "Modrinth", "project_id": "AANobbMI"});
        assert_eq!(
            modrinth_project_url(&modrinth).as_deref(),
            Some("https://modrinth.com/project/AANobbMI")
        );
        assert_eq!(
            modrinth_project_url(&json!({"source": "CurseForge", "project_id": "123"})),
            None
        );
        assert_eq!(
            modrinth_project_url(&json!({"source": "Modrinth", "project_id": "x/../y"})),
            None
        );
    }
}
