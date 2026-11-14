//! services/health.py: the compatibility checker: builds what the rules need, runs them, remembers the answer, gates
//! launches. `check` is the fast path (cached per file hash, local files only, no network); findings the person ignored
//! (with a reason) are listed apart and never count towards the badge or the launch gate.
//!
//! Not wired yet (their services arrive with the rest of phase 7): the crash history, repair's file state and the
//! background Modrinth lookups, so the `files`, `crashes` and `modrinth_incompatible` rules see empty input here.

use crate::base::{rank, Ctx, Mod};
use crate::rules::{per_mod_check, required_java, run_all, RULES_VERSION};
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

pub fn summarize(findings: &[Value], checked: f64) -> Value {
    let count = |s: &str| findings.iter().filter(|f| f["severity"] == s).count();
    let counts = json!({"red": count("red"), "amber": count("amber"), "blue": count("blue")});
    let worst = ["red", "amber", "blue"].iter().find(|s| count(s) > 0).copied().unwrap_or("");
    json!({"worst": worst, "counts": counts, "checked": checked})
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
}

impl Health {
    pub fn new(instances: Arc<Instances>, store: Arc<ContentStore>, mods: Arc<Mods>, bus: EventBus, version_meta: impl Fn(&Value) -> Option<Value> + Send + Sync + 'static) -> Arc<Self> {
        Arc::new(Self { instances, store, mods, bus, version_meta: Box::new(version_meta), lock: Mutex::new(()), last: Mutex::new(HashMap::new()),
            per_mod_cache: Mutex::new(HashMap::new()), hashes: Mutex::new(HashMap::new()), probes: Mutex::new(HashMap::new()),
            system_mb: vx_core::osutil::total_memory_mb().map(|m| m as i64) })
    }

    fn file(&self, id: &str) -> VxResult<PathBuf> {
        Ok(self.instances.game_dir(id)?.parent().unwrap().join("health.json"))
    }

    fn state(&self, id: &str) -> VxResult<Value> {
        Ok(read_json(&self.file(id)?).filter(Value::is_object).unwrap_or_else(|| json!({"version": 1, "ignored": {}, "summary": null})))
    }

    fn save(&self, id: &str, state: &Value) {
        if let Ok(f) = self.file(id) {
            if let Err(e) = write_json(&f, state, false) { tracing::warn!("Could not save health state: {}", e.message) }
        }
    }

    fn sha1(&self, path: &Path) -> String {
        let Ok(md) = std::fs::metadata(path) else { return String::new() };
        let Some(t) = md.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()) else { return String::new() };
        let key = (path.to_path_buf(), md.len(), t.as_nanos());
        if let Some(h) = self.hashes.lock().unwrap().get(&key) { return h.clone() }
        let h = hash_file(path, "sha1").unwrap_or_default();
        self.hashes.lock().unwrap().insert(key, h.clone());
        h
    }

    fn probe(&self, java: &str) -> Option<Value> {
        let md = std::fs::metadata(java).ok()?;
        let t = md.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos();
        let key = (java.to_string(), md.len(), t);
        self.probes.lock().unwrap().entry(key).or_insert_with(|| vx_game::launch::java::probe(Path::new(java))).clone()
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
            mods.push(Mod { path: path.into(), file: file.into(), enabled: row["enabled"] == true, size: row["size"].as_u64().unwrap_or(0), mtime: row["mtime"].as_f64().unwrap_or(0.0),
                sha1: self.sha1(&game.join("mods").join(file)), variants: row["variants"].clone(), error: row["error"].as_str().map(String::from),
                entry: tracked.get(path).cloned().unwrap_or(json!({})) });
        }
        let horizon = instance["type"] == "horizon";
        let mut ctx = Ctx { instance: instance.clone(), mc: mc.clone(), loader: loader.clone(), loader_version: lv.clone(), mods, system_mb: self.system_mb, horizon, ..Default::default() };
        if horizon { return Ok(ctx) } // Horizon's rules arrive with phase 9
        ctx.version_meta = (self.version_meta)(&instance);
        ctx.java_required = required_java(&mc, ctx.version_meta.as_ref());
        let over = s("java_path");
        if !over.is_empty() {
            ctx.java_info = self.probe(&over);
            ctx.java_failed = ctx.java_info.is_none();
        }
        let acc = ctx.accepted();
        for m in ctx.mods.iter().filter(|m| m.enabled) {
            let key = if m.sha1.is_empty() { None } else { Some(format!("{}|{mc}|{loader}|{lv}|{RULES_VERSION}", m.sha1)) };
            let cached = key.as_ref().and_then(|k| self.per_mod_cache.lock().unwrap().get(k).cloned());
            let found = cached.unwrap_or_else(|| {
                let f = per_mod_check(m, &mc, &loader, &lv, &acc);
                if let Some(k) = &key { self.per_mod_cache.lock().unwrap().insert(k.clone(), f.clone()); }
                f
            });
            ctx.per_mod.insert(m.path.clone(), found);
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
            shown = found.iter().filter(|f| !ignored.contains_key(f["id"].as_str().unwrap_or(""))).cloned().collect::<Vec<_>>();
            hidden = found.iter().filter_map(|f| ignored.get(f["id"].as_str().unwrap_or("")).map(|i| { let mut f = f.clone(); f["reason"] = json!(i["reason"].as_str().unwrap_or("")); f })).collect::<Vec<_>>();
            summary = summarize(&shown, now);
            old = self.last.lock().unwrap().get(id).cloned().filter(|v| v.is_object()).or_else(|| state["summary"].as_object().map(|_| state["summary"].clone())).unwrap_or(json!({}));
            state["summary"] = summary.clone();
            self.save(id, &state);
            self.last.lock().unwrap().insert(id.into(), summary.clone());
        }
        if announce && (old["worst"].as_str().map(String::from), old["counts"].clone()) != (summary["worst"].as_str().map(String::from), summary["counts"].clone()) {
            self.bus.emit("health", json!({"instance_id": id, "summary": summary}));
        }
        let mut projects: serde_json::Map<String, Value> = serde_json::Map::new();
        for f in &shown {
            for m in f["mods_involved"].as_array().into_iter().flatten() {
                let entry = ctx.mods.iter().find(|x| x.path == m["path"].as_str().unwrap_or("")).map(|x| x.entry.clone()).unwrap_or(json!({}));
                if let Some(pid) = entry["project_id"].as_str().filter(|p| !p.is_empty()) {
                    let key = format!("{}:{pid}", entry["source"].as_str().unwrap_or("None"));
                    let better = projects.get(&key).is_none_or(|cur| rank(f["severity"].as_str().unwrap_or("")) < rank(cur.as_str().unwrap_or("")));
                    if better { projects.insert(key, f["severity"].clone()); }
                }
            }
        }
        Ok(json!({"instance_id": id, "findings": shown, "ignored": hidden, "summary": summary, "mods": ctx.enabled().len(), "projects": projects, "last_crash": null}))
    }

    /// `{mod path: [{id, severity, title}]}`, worst first, for the marks in the mod list.
    pub fn problems_by_mod(&self, id: &str) -> VxResult<HashMap<String, Vec<Value>>> {
        let mut out: HashMap<String, Vec<Value>> = HashMap::new();
        for f in self.check(id, false)?["findings"].as_array().unwrap() {
            for m in f["mods_involved"].as_array().into_iter().flatten() {
                out.entry(m["path"].as_str().unwrap_or("").into()).or_default().push(json!({"id": f["id"], "severity": f["severity"], "title": f["title"]}));
            }
        }
        for rows in out.values_mut() { rows.sort_by_key(|r| rank(r["severity"].as_str().unwrap_or(""))) }
        Ok(out)
    }

    /// Called before every launch. Red findings stop it until the person confirms; returns the summary otherwise.
    pub fn gate(&self, id: &str, confirmed: bool) -> VxResult<Value> {
        let report = self.check(id, true)?;
        let red: Vec<&Value> = report["findings"].as_array().unwrap().iter().filter(|f| f["severity"] == "red").collect();
        if !red.is_empty() && !confirmed {
            let top: Vec<Value> = red.iter().take(6).map(|f| json!({"id": f["id"], "title": f["title"], "detail": f["detail"], "evidence": f["evidence"]})).collect();
            let n = red.len();
            return Err(VxError::new("launch_blocked", format!("{n} problem{} will probably stop the game from starting", if n != 1 { "s" } else { "" }))
                .with_details(json!({"findings": top, "total": n, "type": self.instances.get(id)?["type"].as_str().unwrap_or("")})));
        }
        if !red.is_empty() { tracing::info!("Launching {id} despite {} red findings (confirmed)", red.len()) }
        Ok(report["summary"].clone())
    }

    /// Last known summary per instance, at once.
    pub fn summaries(&self, ids: &[String]) -> Value {
        let mut out = serde_json::Map::new();
        for id in ids {
            let Ok(state) = self.state(id) else { continue };
            let s = self.last.lock().unwrap().get(id).cloned().or_else(|| state["summary"].as_object().map(|_| state["summary"].clone()));
            let missing = s.is_none();
            out.insert(id.clone(), s.unwrap_or(Value::Null));
            if missing { let _ = self.check(id, true); } // the background scan arrives with the network lookups
        }
        Value::Object(out)
    }

    pub fn ignore(&self, id: &str, finding_id: &str, reason: &Value) -> VxResult<Value> {
        let Some(reason) = reason.as_str().map(str::trim).filter(|r| !r.is_empty()) else {
            return Err(VxError::validation("Say why you are ignoring it, so you remember later"));
        };
        let report = self.check(id, false)?;
        let Some(found) = report["findings"].as_array().unwrap().iter().find(|f| f["id"] == finding_id) else { return Err(VxError::not_found("That problem is already gone")) };
        {
            let _g = self.lock.lock().unwrap();
            let mut state = self.state(id)?;
            if state["ignored"].as_object().map_or(0, |o| o.len()) >= MAX_IGNORED {
                return Err(VxError::validation("Too many ignored warnings. Un-ignore some first."));
            }
            if !state["ignored"].is_object() { state["ignored"] = json!({}) }
            state["ignored"][finding_id] = json!({"reason": reason.chars().take(200).collect::<String>(), "time": vx_core::now(), "title": found["title"].as_str().unwrap_or("").chars().take(120).collect::<String>()});
            self.save(id, &state);
        }
        self.check(id, true)
    }

    pub fn unignore(&self, id: &str, finding_id: &str) -> VxResult<Value> {
        {
            let _g = self.lock.lock().unwrap();
            let mut state = self.state(id)?;
            if let Some(o) = state["ignored"].as_object_mut() { o.shift_remove(finding_id); }
            self.save(id, &state);
        }
        self.check(id, true)
    }

    /// (finding, fix) as the checker sees them now. The UI only ever names a finding and a fix number.
    pub fn find(&self, id: &str, finding_id: &str, fix_index: &Value) -> VxResult<(Value, Value)> {
        let report = self.check(id, false)?;
        let Some(found) = report["findings"].as_array().unwrap().iter().find(|f| f["id"] == finding_id) else {
            return Err(VxError::not_found("That problem is already gone. Check again."));
        };
        let fixes = found["fixes"].as_array().unwrap();
        match fix_index.as_u64() {
            Some(i) if (i as usize) < fixes.len() => Ok((found.clone(), fixes[i as usize].clone())),
            _ => Err(VxError::validation("Unknown fix")),
        }
    }
}
