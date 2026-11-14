//! services/perf.py: performance tuning: JVM argument presets and the memory recommendation. Presets are plain G1
//! settings every Java the launcher installs (8 to 25) accepts; they are rules of thumb, and a preset is never stored:
//! whether an instance "has" one is read from its JVM arguments.

use crate::rules::recommend_memory;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;
use vx_core::{VxError, VxResult};
use vx_game::instances::{Instances, MEMORY_RANGE};
use vx_game::launch::command::split_args;

pub const MIN_MB: i64 = 1024;
pub const SAFE_SHARE: f64 = 0.75;
const STEP: i64 = 512;
const UNQUOTED: &str = " \t\r\n\"'\\";

const G1: [&str; 2] = ["-XX:+UseG1GC", "-XX:+ParallelRefProcEnabled"];
const EXP: [&str; 1] = ["-XX:+UnlockExperimentalVMOptions"];

pub fn presets() -> Vec<(&'static str, &'static str, &'static str, Vec<&'static str>)> {
    vec![
        (
            "low",
            "Low memory",
            "For 3 GB or less: shorter pauses, small regions.",
            [
                &G1[..],
                &["-XX:MaxGCPauseMillis=150", "-XX:G1HeapRegionSize=4M"],
            ]
            .concat(),
        ),
        (
            "balanced",
            "Balanced",
            "A good default for 3 to 8 GB and most mod lists.",
            [
                &EXP[..],
                &G1[..],
                &[
                    "-XX:MaxGCPauseMillis=100",
                    "-XX:G1NewSizePercent=30",
                    "-XX:G1MaxNewSizePercent=40",
                    "-XX:G1HeapRegionSize=8M",
                    "-XX:G1ReservePercent=20",
                ],
            ]
            .concat(),
        ),
        (
            "big",
            "Big heap",
            "For 8 GB or more: larger regions and a larger young generation.",
            [
                &EXP[..],
                &G1[..],
                &[
                    "-XX:MaxGCPauseMillis=100",
                    "-XX:G1NewSizePercent=40",
                    "-XX:G1MaxNewSizePercent=50",
                    "-XX:G1HeapRegionSize=16M",
                    "-XX:G1ReservePercent=20",
                ],
            ]
            .concat(),
        ),
    ]
}

fn known() -> BTreeSet<&'static str> {
    presets().into_iter().flat_map(|p| p.3).collect()
}

pub fn preset_for_memory(mb: i64) -> &'static str {
    if mb <= 3072 {
        "low"
    } else if mb <= 8192 {
        "balanced"
    } else {
        "big"
    }
}

/// `{preset: "none" | a preset id | "custom", extra: [arguments that are not part of the preset]}`.
pub fn detect(jvm_args: &str) -> Value {
    let Ok(tokens) = split_args(jvm_args) else {
        return json!({"preset": "custom", "extra": []});
    };
    if tokens.is_empty() {
        return json!({"preset": "none", "extra": []});
    }
    let have: BTreeSet<&str> = tokens.iter().map(String::as_str).collect();
    for (id, _, _, args) in presets() {
        if args.iter().all(|a| have.contains(a)) {
            return json!({"preset": id, "extra": tokens.iter().filter(|t| !args.contains(&t.as_str())).collect::<Vec<_>>()});
        }
    }
    let k = known();
    json!({"preset": "custom", "extra": tokens.iter().filter(|t| !k.contains(t.as_str())).collect::<Vec<_>>()})
}

/// The arguments with the old preset replaced by `preset` ("none" removes it). The player's own options stay.
pub fn mix(jvm_args: &str, preset: &str) -> VxResult<String> {
    let all = presets();
    if preset != "none" && !all.iter().any(|p| p.0 == preset) {
        return Err(VxError::validation("Unknown JVM preset"));
    }
    let k = known();
    let keep: Vec<String> = split_args(jvm_args)?
        .into_iter()
        .filter(|t| !k.contains(t.as_str()))
        .collect();
    if keep.iter().any(|t| t.chars().any(|c| UNQUOTED.contains(c))) {
        return Err(VxError::validation("Your own JVM arguments contain quotes or spaces, so they cannot be mixed with a preset. Clear the JVM arguments field first, then pick a preset."));
    }
    let mut out: Vec<String> = if preset != "none" {
        all.iter()
            .find(|p| p.0 == preset)
            .unwrap()
            .3
            .iter()
            .map(|s| s.to_string())
            .collect()
    } else {
        vec![]
    };
    out.extend(keep);
    Ok(out.join(" "))
}

/// Turned-on mod files, a cheap stand-in for how big the pack is.
pub fn pack_count(game_dir: &Path) -> i64 {
    std::fs::read_dir(game_dir.join("mods"))
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.path().extension().is_some_and(|x| x == "jar") && e.path().is_file())
                .count() as i64
        })
        .unwrap_or(0)
}

pub struct Perf {
    instances: Arc<Instances>,
    is_active: Arc<dyn Fn(&str) -> bool + Send + Sync>,
}

impl Perf {
    pub fn new(
        instances: Arc<Instances>,
        is_active: Arc<dyn Fn(&str) -> bool + Send + Sync>,
    ) -> Self {
        Self {
            instances,
            is_active,
        }
    }

    pub fn recommend(&self, mc: &str, mods: i64, system_mb: Option<i64>) -> i64 {
        let system = system_mb.or_else(|| vx_core::osutil::total_memory_mb().map(|m| m as i64));
        recommend_memory(mc, mods, system)
            .max(MIN_MB)
            .min(MEMORY_RANGE.1)
    }

    pub fn view(&self, id: &str) -> VxResult<Value> {
        let inst = self.instances.get(id)?;
        if inst["type"] == "horizon" {
            return Err(VxError::validation(
                "Horizon is a native game: it has no Java heap or JVM arguments to tune.",
            ));
        }
        let system = vx_core::osutil::total_memory_mb().map(|m| m as i64);
        let mods = pack_count(&self.instances.game_dir(id)?);
        let rec = self.recommend(inst["mc_version"].as_str().unwrap_or(""), mods, system);
        let now = detect(inst["jvm_args"].as_str().unwrap_or(""));
        let cap = MIN_MB.max(
            ((system.filter(|s| *s != 0).unwrap_or(16384) as f64 * SAFE_SHARE) as i64) / STEP
                * STEP,
        );
        Ok(
            json!({"memory_mb": inst["memory_mb"].as_i64().unwrap_or(4096), "recommended_mb": rec, "system_mb": system, "max_mb": cap.min(MEMORY_RANGE.1),
            "mod_count": mods, "preset": now["preset"], "extra_args": now["extra"], "recommended_preset": preset_for_memory(rec),
            "presets": presets().into_iter().map(|(k, l, h, a)| json!({"id": k, "label": l, "hint": h, "args": a})).collect::<Vec<_>>()}),
        )
    }

    pub fn apply_preset(&self, id: &str, preset: &str) -> VxResult<Value> {
        let inst = self.instances.get(id)?;
        if inst["type"] == "horizon" {
            return Err(VxError::validation("Horizon has no JVM arguments"));
        }
        if (self.is_active)(id) {
            return Err(VxError::validation("Stop the game first"));
        }
        let mut p = serde_json::Map::new();
        p.insert(
            "jvm_args".into(),
            json!(mix(inst["jvm_args"].as_str().unwrap_or(""), preset)?),
        );
        self.instances.update(id, &p)?;
        self.view(id)
    }

    /// The one-click setup used for new Fast instances: recommended memory and the preset that fits it.
    pub fn tune(&self, id: &str, mods: i64) -> VxResult<Value> {
        let inst = self.instances.get(id)?;
        let rec = self.recommend(inst["mc_version"].as_str().unwrap_or(""), mods, None);
        let mut p = serde_json::Map::new();
        p.insert("memory_mb".into(), json!(rec));
        p.insert(
            "jvm_args".into(),
            json!(mix(
                inst["jvm_args"].as_str().unwrap_or(""),
                preset_for_memory(rec)
            )?),
        );
        self.instances.update(id, &p)?;
        self.view(id)
    }
}
