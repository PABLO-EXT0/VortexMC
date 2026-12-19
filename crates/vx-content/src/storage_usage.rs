//! services/storage_usage.py: where the disk space goes. Read-only; links are never followed; a folder with more
//! than `FILE_LIMIT` files is reported as "at least". Names read from disk are untrusted text.

use crate::clean_text;
use crate::worlds::{read_level, MAX_WORLDS};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use vx_core::paths::Paths;
use vx_game::instances::Instances;

pub const FILE_LIMIT: usize = 400_000;
/// How long a measured report is served again before the disk is walked once more.
pub const CACHE_TTL: Duration = Duration::from_secs(60);
pub const TOP_WORLDS: usize = 30;
pub const NAME_LIMIT: usize = 80;
pub const FOLDER_KEYS: [&str; 7] = [
    "runtimes", "shared", "horizon", "backups", "cache", "tmp", "logs",
];

/// (bytes, complete) for a folder or file. Links are not followed; `skip` holds folder paths to leave out.
pub fn measure(path: &Path, limit: usize, skip: &HashSet<PathBuf>) -> (u64, bool) {
    match std::fs::symlink_metadata(path) {
        Ok(m) if m.file_type().is_symlink() => return (0, true),
        Ok(m) if m.is_file() => return (m.len(), true),
        Err(_) => return (0, true),
        _ => {}
    }
    let (mut total, mut seen, mut stack) = (0u64, 0usize, vec![path.to_path_buf()]);
    while let Some(here) = stack.pop() {
        if skip.contains(&here) {
            continue;
        }
        let Ok(rd) = std::fs::read_dir(&here) else {
            continue;
        };
        for e in rd.flatten() {
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                stack.push(e.path());
            } else if ft.is_file() {
                seen += 1;
                if seen > limit {
                    return (total, false);
                }
                total += e.metadata().map(|m| m.len()).unwrap_or(0);
            }
        }
    }
    (total, true)
}

fn text(v: &Value, fallback: &str) -> String {
    let c = v
        .as_str()
        .map(|s| clean_text(s, NAME_LIMIT).trim().to_string())
        .unwrap_or_default();
    if c.is_empty() {
        fallback.to_string()
    } else {
        c
    }
}

/// The last report and the generation it was measured in; `invalidate` bumps the generation.
#[derive(Default)]
struct Cache {
    generation: u64,
    entry: Option<(Instant, Value)>,
}

pub struct StorageUsage {
    paths: Arc<Paths>,
    instances: Arc<Instances>,
    pub limit: usize,
    cache: Mutex<Cache>,
}

impl StorageUsage {
    pub fn new(paths: Arc<Paths>, instances: Arc<Instances>) -> Self {
        Self {
            paths,
            instances,
            limit: FILE_LIMIT,
            cache: Mutex::new(Cache::default()),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Cache> {
        self.cache.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The report, served from the last measurement for up to `CACHE_TTL`. `fresh` measures again regardless.
    pub fn cached(&self, fresh: bool) -> Value {
        let generation = {
            let c = self.lock();
            if !fresh {
                if let Some((at, v)) = &c.entry {
                    if at.elapsed() < CACHE_TTL {
                        return v.clone();
                    }
                }
            }
            c.generation
        };
        let v = self.report();
        let mut c = self.lock();
        // a change that landed while the walk ran makes this answer stale: keep it out of the cache
        if c.generation == generation {
            c.entry = Some((Instant::now(), v.clone()));
        }
        v
    }

    /// Forget the cached report: call after anything that adds or removes files under the data folder.
    pub fn invalidate(&self) {
        let mut c = self.lock();
        c.generation += 1;
        c.entry = None;
    }

    fn folder(&self, key: &str) -> PathBuf {
        let p = &self.paths;
        match key {
            "runtimes" => p.runtimes_dir(),
            "shared" => p.shared_dir(),
            "horizon" => p.root.join("horizon"),
            "backups" => p.backups_dir(),
            "cache" => p.cache_dir(),
            "tmp" => p.tmp_dir(),
            _ => p.logs_dir(),
        }
    }

    fn instance(
        &self,
        folder: &Path,
        names: &std::collections::HashMap<String, String>,
    ) -> (Value, Vec<Value>) {
        let id = folder.file_name().unwrap().to_string_lossy().to_string();
        let name = names.get(&id).cloned().unwrap_or(id.clone());
        let saves = folder.join("minecraft").join("saves");
        let mut worlds = Vec::<Value>::new();
        let linked = std::fs::symlink_metadata(&saves).is_ok_and(|m| m.file_type().is_symlink());
        if saves.is_dir() && !linked {
            let mut kids: Vec<_> = std::fs::read_dir(&saves)
                .map(|rd| rd.flatten().map(|e| e.path()).collect())
                .unwrap_or_default();
            kids.sort();
            for d in kids.into_iter().take(MAX_WORLDS) {
                let link = std::fs::symlink_metadata(&d).is_ok_and(|m| m.file_type().is_symlink());
                if link || !d.is_dir() || !d.join("level.dat").is_file() {
                    continue;
                }
                let (size, exact) = measure(&d, self.limit, &HashSet::new());
                let info = read_level(&d);
                let dn = d.file_name().unwrap().to_string_lossy().to_string();
                worlds.push(json!({"instance_id": id, "instance_name": name, "folder": text(&json!(dn), "?"),
                    "title": text(&info["title"], &text(&json!(dn), "?")), "size": size, "exact": exact,
                    "last_played": info["last_played"], "damaged": info["damaged"] == true}));
            }
        }
        // Screenshots are reported as their own category, so they are left out of the instance's other files.
        let shots = folder.join("minecraft").join("screenshots");
        let (shots_size, shots_exact) = measure(&shots, self.limit, &HashSet::new());
        let skip: HashSet<PathBuf> = [saves, shots].into_iter().collect();
        let (other, other_exact) = measure(folder, self.limit, &skip);
        let w_size: u64 = worlds.iter().map(|w| w["size"].as_u64().unwrap()).sum();
        let horizon = self
            .instances
            .get(&id)
            .is_ok_and(|i| i["type"] == "horizon");
        let row = json!({"id": id, "name": name, "horizon": horizon, "size": other + w_size + shots_size, "worlds_size": w_size, "world_count": worlds.len(),
            "screenshots_size": shots_size, "screenshots_exact": shots_exact,
            "exact": other_exact && shots_exact && worlds.iter().all(|w| w["exact"] == true)});
        (row, worlds)
    }

    /// Splits the Horizon folder (total `all`) into builds, tools and server jars; the rest is `other`.
    fn horizon_parts(&self, all: u64) -> Value {
        // Folder names follow vx-horizon: runtime.rs (builds, prepared, server-jars, server) and native.rs (native pipeline root).
        let (h, none) = (self.folder("horizon"), HashSet::new());
        let size = |ns: &[&str]| -> u64 {
            ns.iter()
                .map(|n| measure(&h.join(n), self.limit, &none).0)
                .sum()
        };
        let (builds, tools, server) = (
            size(&["builds", "prepared"]),
            size(&["native"]),
            size(&["server-jars", "server"]),
        );
        json!({"builds": builds, "tools": tools, "server": server,
            "other": all.saturating_sub(builds + tools + server)})
    }

    /// The numbers behind Settings > Storage > Disk usage.
    pub fn report(&self) -> Value {
        let started = Instant::now();
        let p = &self.paths;
        let (listed, _) = self.instances.list();
        let names: std::collections::HashMap<String, String> = listed
            .iter()
            .filter_map(|i| {
                i["id"]
                    .as_str()
                    .map(|id| (id.to_string(), text(&i["name"], id)))
            })
            .collect();
        let (mut rows, mut worlds) = (Vec::<Value>::new(), Vec::<Value>::new());
        let mut dirs: Vec<PathBuf> = std::fs::read_dir(p.instances_dir())
            .map(|rd| rd.flatten().map(|e| e.path()).collect())
            .unwrap_or_default();
        dirs.sort();
        for d in dirs {
            let link = std::fs::symlink_metadata(&d).is_ok_and(|m| m.file_type().is_symlink());
            if link || !d.is_dir() {
                continue;
            }
            let (row, found) = self.instance(&d, &names);
            rows.push(row);
            worlds.extend(found);
        }
        rows.sort_by(|a, b| b["size"].as_u64().cmp(&a["size"].as_u64()));
        worlds.sort_by(|a, b| b["size"].as_u64().cmp(&a["size"].as_u64()));
        let none = HashSet::new();
        let parts: Vec<(u64, bool)> = FOLDER_KEYS
            .iter()
            .map(|k| measure(&self.folder(k), self.limit, &none))
            .collect();
        let (trash_all, trash_exact) = measure(&p.trash_dir(), self.limit, &none);
        let (world_trash, wt_exact) = measure(&p.trash_dir().join("worlds"), self.limit, &none);
        let mut known: HashSet<String> = FOLDER_KEYS
            .iter()
            .map(|k| {
                self.folder(k)
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .to_string()
            })
            .collect();
        known.insert(
            p.instances_dir()
                .file_name()
                .unwrap()
                .to_string_lossy()
                .to_string(),
        );
        known.insert(
            p.trash_dir()
                .file_name()
                .unwrap()
                .to_string_lossy()
                .to_string(),
        );
        let (mut other, mut other_exact) = (0u64, true);
        if let Ok(rd) = std::fs::read_dir(&p.root) {
            for e in rd.flatten() {
                if known.contains(&e.file_name().to_string_lossy().to_string()) {
                    continue;
                }
                let (s, x) = measure(&e.path(), self.limit, &none);
                other += s;
                other_exact &= x;
            }
        }
        let worlds_total: u64 = rows
            .iter()
            .map(|r| r["worlds_size"].as_u64().unwrap())
            .sum();
        let screenshots_total: u64 = rows
            .iter()
            .map(|r| r["screenshots_size"].as_u64().unwrap())
            .sum();
        let instances_total = rows
            .iter()
            .map(|r| r["size"].as_u64().unwrap())
            .sum::<u64>()
            - worlds_total
            - screenshots_total;
        let rows_exact = rows.iter().all(|r| r["exact"] == true);
        let screenshots_exact = rows.iter().all(|r| r["screenshots_exact"] == true);
        let mut cats: Vec<(String, u64, bool)> = vec![
            ("worlds".into(), worlds_total, rows_exact),
            ("instances".into(), instances_total, rows_exact),
            ("screenshots".into(), screenshots_total, screenshots_exact),
        ];
        for (k, (s, x)) in FOLDER_KEYS.iter().zip(&parts) {
            cats.push((k.to_string(), *s, *x));
        }
        cats.push((
            "trash".into(),
            trash_all.saturating_sub(world_trash),
            trash_exact,
        ));
        cats.push(("world_trash".into(), world_trash, wt_exact));
        cats.push(("other".into(), other, other_exact));
        let categories: Vec<Value> = cats
            .iter()
            .map(|(k, s, x)| json!({"key": k, "size": s, "exact": x}))
            .collect();
        let horizon_parts = self.horizon_parts(parts[2].0);
        let disk = crate::disk_usage(&p.root);
        let more = worlds.len().saturating_sub(TOP_WORLDS);
        let count = worlds.len();
        worlds.truncate(TOP_WORLDS);
        json!({"total": cats.iter().map(|c| c.1).sum::<u64>(), "exact": cats.iter().all(|c| c.2),
            "free": disk.map(|d| json!(d.0)).unwrap_or(Value::Null), "disk_total": disk.map(|d| json!(d.1)).unwrap_or(Value::Null),
            "categories": categories, "horizon_parts": horizon_parts, "instances": rows, "worlds": worlds, "world_count": count, "more_worlds": more,
            "seconds": (started.elapsed().as_secs_f64() * 100.0).round() / 100.0, "scanned_at": vx_core::now()})
    }
}
