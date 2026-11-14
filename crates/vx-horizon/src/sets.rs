//! Mod sets (horizon_sets.py): named lists of which mods are on, per instance, in `.vortex/horizon-sets.json`.
//! A set holds mod ids, not files, so an updated mod stays in its sets. Switching only rewrites `mod.<id>` lines and
//! never compiles. "Vanilla Horizon" is built in and empty.

use crate::bundle::ID;
use crate::native::{HorizonNative, IsActive};
use crate::store::{read_enabled, set_many, ModStore};
use regex::Regex;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, LazyLock};
use vx_core::audit::AuditLog;
use vx_core::fsutil::{read_json, write_json};
use vx_core::{VxError, VxResult};

pub const FILE: &str = ".vortex/horizon-sets.json";
pub const VANILLA: &str = "vanilla";
pub const MAX_SETS: usize = 32;
pub const MAX_NAME: usize = 48;
static SET_ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-f0-9]{8}$").unwrap());

pub struct Sets {
    pub native: Arc<HorizonNative>,
    pub is_active: IsActive,
    pub audit: Arc<AuditLog>,
}

struct Data {
    sets: Vec<Value>,
    previous: Option<Vec<String>>,
}

fn ids(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| m.as_str().filter(|m| ID.is_match(m)).map(String::from))
        .collect()
}

impl Sets {
    fn read(&self, store: &ModStore) -> Data {
        let data = read_json(&store.game_dir.join(FILE))
            .filter(Value::is_object)
            .unwrap_or(json!({}));
        // an imported instance can carry any file
        let sets: Vec<Value> = data["sets"].as_array().into_iter().flatten().filter(|s| {
            s["id"].as_str().is_some_and(|i| SET_ID.is_match(i)) && s["name"].is_string() && s["mods"].is_array()
        }).map(|s| json!({"id": s["id"], "name": crate::cutv(&s["name"], MAX_NAME), "mods": ids(&s["mods"])})).take(MAX_SETS).collect();
        let previous = data["previous"].is_array().then(|| ids(&data["previous"]));
        Data { sets, previous }
    }

    fn write(&self, store: &ModStore, data: &Data) -> VxResult<()> {
        let path = store.game_dir.join(FILE);
        if let Some(p) = path.parent() {
            std::fs::create_dir_all(p).map_err(|e| crate::fs_err(&e, p))?;
        }
        write_json(
            &path,
            &json!({"sets": data.sets, "previous": data.previous}),
            false,
        )
    }

    fn known(&self, store: &ModStore) -> BTreeSet<String> {
        store
            .rows()
            .into_iter()
            .filter(|r| vx_core::bridge::truthy(&r["id"]) && r["toggle"] == true)
            .map(|r| crate::pystr(&r["id"]))
            .collect()
    }

    pub fn list(&self, instance_id: &str) -> VxResult<Value> {
        let store = self.native.mod_store(instance_id)?;
        let (data, known) = (self.read(&store), self.known(&store));
        let on: BTreeSet<String> = read_enabled(&store.game_dir)
            .intersection(&known)
            .cloned()
            .collect();
        let mut entries =
            vec![json!({"id": VANILLA, "name": "Vanilla Horizon", "mods": [], "builtin": true})];
        entries.extend(data.sets.iter().cloned());
        for e in entries.iter_mut() {
            let mods = ids(&e["mods"]);
            let mine: BTreeSet<String> = mods
                .iter()
                .filter(|m| known.contains(*m))
                .cloned()
                .collect();
            let present: Vec<String> = mods
                .iter()
                .filter(|m| known.contains(*m))
                .cloned()
                .collect();
            e["active"] = json!(mine == on);
            e["missing"] = json!(mods
                .iter()
                .filter(|m| !known.contains(*m))
                .collect::<Vec<_>>());
            e["count"] = json!(mods.len());
            e["built"] = json!(self.native.build_ready(&store, &present));
        }
        Ok(json!({"sets": entries, "can_undo": data.previous.is_some()}))
    }

    pub fn save(&self, instance_id: &str, name: &Value) -> VxResult<Value> {
        let store = self.native.mod_store(instance_id)?;
        let name = name
            .as_str()
            .map(|n| crate::cut(n.trim(), MAX_NAME))
            .unwrap_or_default();
        if name.is_empty() {
            return Err(VxError::validation("Give the set a name"));
        }
        let mut data = self.read(&store);
        if data.sets.len() >= MAX_SETS {
            return Err(VxError::validation(format!(
                "An instance can keep {MAX_SETS} sets"
            )));
        }
        let taken: BTreeSet<String> = data
            .sets
            .iter()
            .map(|s| crate::pystr(&s["name"]).to_lowercase())
            .chain(["vanilla horizon".to_string()])
            .collect();
        if taken.contains(&name.to_lowercase()) {
            return Err(VxError::validation("There is already a set with that name"));
        }
        let known = self.known(&store);
        let mods: Vec<String> = read_enabled(&store.game_dir)
            .intersection(&known)
            .cloned()
            .collect();
        let mut raw = [0u8; 4];
        rand::RngCore::fill_bytes(&mut rand::thread_rng(), &mut raw);
        let entry = json!({"id": hex::encode(raw), "name": name, "mods": mods});
        data.sets.push(entry.clone());
        self.write(&store, &data)?;
        Ok(entry)
    }

    pub fn remove(&self, instance_id: &str, set_id: &str) -> VxResult<()> {
        let store = self.native.mod_store(instance_id)?;
        let mut data = self.read(&store);
        data.sets.retain(|s| s["id"] != set_id);
        self.write(&store, &data)
    }

    fn apply(
        &self,
        instance_id: &str,
        store: &ModStore,
        wanted: &BTreeSet<String>,
        label: &str,
    ) -> VxResult<(Vec<String>, bool, Vec<String>)> {
        if (self.is_active)(instance_id) {
            return Err(VxError::validation("Stop the game before switching mods"));
        }
        let known = self.known(store);
        let before: Vec<String> = read_enabled(&store.game_dir)
            .intersection(&known)
            .cloned()
            .collect();
        let switches: BTreeMap<String, bool> = known
            .iter()
            .map(|m| (m.clone(), wanted.contains(m)))
            .collect();
        set_many(&store.game_dir, &switches)?;
        let built = self.native.adopt_build(instance_id)?;
        self.audit.record(
            "horizon_set_switched",
            &[
                ("instance", json!(instance_id)),
                ("set", json!(crate::cut(label, 48))),
                ("mods", json!(wanted.intersection(&known).count())),
            ],
        );
        Ok((before, built, wanted.difference(&known).cloned().collect()))
    }

    pub fn switch(&self, instance_id: &str, set_id: &str) -> VxResult<Value> {
        let store = self.native.mod_store(instance_id)?;
        let mut data = self.read(&store);
        let (target, label) = if set_id == VANILLA {
            (vec![], "Vanilla Horizon".to_string())
        } else {
            let found = data
                .sets
                .iter()
                .find(|s| s["id"] == set_id)
                .ok_or_else(|| VxError::not_found("That set is no longer there"))?;
            (ids(&found["mods"]), crate::pystr(&found["name"]))
        };
        let (before, built, missing) =
            self.apply(instance_id, &store, &target.into_iter().collect(), &label)?;
        data.previous = Some(before);
        self.write(&store, &data)?;
        Ok(json!({"built": built, "missing": missing, "name": label}))
    }

    pub fn undo(&self, instance_id: &str) -> VxResult<Value> {
        let store = self.native.mod_store(instance_id)?;
        let mut data = self.read(&store);
        let Some(previous) = data.previous.clone() else {
            return Err(VxError::not_found("There is no switch to undo"));
        };
        let (_, built, missing) = self.apply(
            instance_id,
            &store,
            &previous.into_iter().collect(),
            "previous",
        )?;
        data.previous = None;
        self.write(&store, &data)?;
        Ok(json!({"built": built, "missing": missing}))
    }

    /// The native mod ids of each saved set: their builds survive pruning, so switching back costs nothing.
    pub fn keep_builds(&self, instance_id: &str) -> Vec<BTreeSet<String>> {
        let Ok(game) = self.native.instances.game_dir(instance_id) else {
            return vec![];
        };
        self.read(&ModStore::new(game))
            .sets
            .iter()
            .map(|s| ids(&s["mods"]).into_iter().collect())
            .collect()
    }
}
