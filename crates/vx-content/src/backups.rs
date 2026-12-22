//! services/backups.py: `backups/<instance id>/<backup id>.zip` plus a `.json` note beside it. Restoring never
//! overwrites: a world comes back as "Name (restored)", an instance as a new instance. Nothing is written while the
//! game runs, and every zip is built in tmp/ and moved into place whole.

use crate::progress::Progress;
use crate::worlds::{IsActive, Worlds};
use crate::{free_bytes, fsx};
use base64::Engine;
use regex::Regex;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};
use vx_core::fsutil::{read_json, write_json};
use vx_core::paths::Paths;
use vx_core::security::{check_zip, extract_member, open_zip, safe_join, ZipLimits};
use vx_core::{VxError, VxResult};
use vx_game::instances::{CreateSpec, Instances, DEFAULT_MEMORY};

static ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d{8}-\d{6}-[a-z0-9]{4}$").unwrap());
pub const MAX_FILES: usize = 400_000;
pub const BIG: u64 = 1 << 40;
const SKIP_FILES: [&str; 1] = ["session.lock"];
const SKIP_INSTANCE_DIRS: [&str; 2] = ["logs", "crash-reports"];
const COPIED: [&str; 10] = [
    "name",
    "type",
    "mc_version",
    "loader",
    "loader_version",
    "memory_mb",
    "width",
    "height",
    "java_path",
    "jvm_args",
];

pub type Entry = (PathBuf, String, u64);

/// (file, name inside the zip, size) for every real file under root. Links are skipped, not followed.
/// Anything the backup cannot read is an error: a silently missing file would make a "good" backup.
/// Only `session.lock` (SKIP_FILES) and links are left out on purpose.
pub fn walk(root: &Path, arc: &str, skip_dirs: &[&str]) -> VxResult<Vec<Entry>> {
    let (mut out, mut stack) = (Vec::new(), vec![root.to_path_buf()]);
    while let Some(here) = stack.pop() {
        let rd = std::fs::read_dir(&here).map_err(|e| unreadable(&here, &e))?;
        let mut items = Vec::new();
        for item in rd {
            items.push(item.map_err(|e| unreadable(&here, &e))?);
        }
        items.sort_by_key(|e| e.file_name());
        for e in items {
            let ft = e.file_type().map_err(|err| unreadable(&e.path(), &err))?;
            let name = e.file_name().to_string_lossy().to_string();
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                if !(here == root && skip_dirs.contains(&name.as_str())) {
                    stack.push(e.path());
                }
                continue;
            }
            if SKIP_FILES.contains(&name.as_str()) {
                continue;
            }
            let md = e.metadata().map_err(|err| unreadable(&e.path(), &err))?;
            let rel = e
                .path()
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            out.push((e.path(), format!("{arc}/{rel}"), md.len()));
            if out.len() > MAX_FILES {
                return Err(VxError::validation(
                    "That folder has too many files to back up in one piece",
                ));
            }
        }
    }
    Ok(out)
}

/// A readable backup label: "<name> - <kind> - <local date and time>", with the name shortened so the whole
/// label fits the 80-character cap that `list` applies. Automatic backups say "(auto)" after the kind.
fn labelled(name: &str, kind: &str, auto: bool) -> String {
    let t = time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc());
    let when = format!(
        "{:04}-{:02}-{:02} {:02}:{:02}",
        t.year(),
        u8::from(t.month()),
        t.day(),
        t.hour(),
        t.minute()
    );
    let kind = if auto {
        format!("{kind} (auto)")
    } else {
        kind.to_string()
    };
    let tail = format!(" - {kind} - {when}");
    let room = 80usize.saturating_sub(tail.chars().count());
    let head: String = name.chars().take(room).collect();
    if head.trim().is_empty() {
        return format!("{kind} - {when}");
    }
    format!("{head}{tail}")
}

fn unreadable(path: &Path, e: &std::io::Error) -> VxError {
    VxError::fs(format!(
        "Could not read {} for the backup ({e}). No backup was saved.",
        path.display()
    ))
}

fn text(v: &Value, limit: usize) -> String {
    v.as_str()
        .map(|s| s.chars().take(limit).collect())
        .unwrap_or_default()
}

pub struct Backups {
    paths: Arc<Paths>,
    pub instances: Arc<Instances>,
    pub worlds: Arc<Worlds>,
    is_active: IsActive,
}

/// What `prepare_restore` decided; `run_restore` carries it out.
pub struct RestorePlan {
    pub kind: String,
    pub instance_id: String,
    pub zip: PathBuf,
    pub name: String,
    pub source: String,
    pub new_id: String,
}

impl Backups {
    pub fn new(
        paths: Arc<Paths>,
        instances: Arc<Instances>,
        worlds: Arc<Worlds>,
        is_active: IsActive,
    ) -> Self {
        Self {
            paths,
            instances,
            worlds,
            is_active,
        }
    }

    pub fn folder(&self, instance_id: &str) -> VxResult<PathBuf> {
        self.instances.get(instance_id)?;
        safe_join(&self.paths.backups_dir(), instance_id)
    }

    fn meta(&self, instance_id: &str, backup_id: &Value) -> VxResult<(Value, PathBuf)> {
        let id = match backup_id.as_str() {
            Some(s) if ID.is_match(s) => s,
            _ => return Err(VxError::validation("Pick a backup from the list")),
        };
        let folder = self.folder(instance_id)?;
        let meta = read_json(&folder.join(format!("{id}.json")));
        let zip = folder.join(format!("{id}.zip"));
        match meta {
            Some(m) if m.is_object() && zip.is_file() => Ok((m, zip)),
            _ => Err(VxError::not_found("That backup is no longer there")),
        }
    }

    pub fn list(&self, instance_id: &str) -> VxResult<Vec<Value>> {
        let folder = self.folder(instance_id)?;
        let mut notes: Vec<String> = std::fs::read_dir(&folder)
            .map(|rd| {
                rd.flatten()
                    .map(|e| e.file_name().to_string_lossy().to_string())
                    .collect()
            })
            .unwrap_or_default();
        notes.sort();
        let mut found = Vec::new();
        let mut thumbnail_bytes = 0usize;
        for n in notes {
            let Some(stem) = n.strip_suffix(".json") else {
                continue;
            };
            if !ID.is_match(stem) {
                continue;
            }
            let Ok((meta, zip)) = self.meta(instance_id, &json!(stem)) else {
                continue;
            };
            let Ok(md) = std::fs::metadata(&zip) else {
                continue;
            };
            let kind = if meta["kind"] == "world" || meta["kind"] == "instance" {
                meta["kind"].clone()
            } else {
                json!("world")
            };
            let created = meta["created"].as_f64().unwrap_or(0.0);
            let thumbnail = if kind == "world" {
                backup_thumbnail(&zip, &mut thumbnail_bytes)
            } else {
                Value::Null
            };
            found.push(json!({"id": stem, "kind": kind, "auto": meta["auto"] == true, "label": text(&meta["label"], 80),
                "world": text(&meta["world"], 200), "created": created, "size": md.len(),
                "thumbnail": thumbnail, "files": meta["files"].as_i64().unwrap_or(0), "mc_version": text(&meta["mc_version"], 32)}));
        }
        found.sort_by(|a, b| {
            b["created"]
                .as_f64()
                .partial_cmp(&a["created"].as_f64())
                .unwrap()
        });
        Ok(found)
    }

    fn require_stopped(&self, id: &str) -> VxResult<()> {
        if (self.is_active)(id) {
            return Err(VxError::validation(
                "Stop the game first. It keeps writing its files while it runs, so a copy now could be broken."));
        }
        Ok(())
    }

    fn free_check(&self, folder: &Path, need: u64) -> VxResult<()> {
        std::fs::create_dir_all(folder)?;
        if (free_bytes(folder) as f64) < need as f64 * 0.9 + (64u64 * 1024 * 1024) as f64 {
            return Err(VxError::fs(
                "There is not enough free disk space for this backup.",
            ));
        }
        Ok(())
    }

    fn write(
        &self,
        instance_id: &str,
        kind: &str,
        entries: &[Entry],
        meta: Value,
        task: &dyn Progress,
    ) -> VxResult<Value> {
        let folder = self.folder(instance_id)?;
        let bid = format!(
            "{}-{}",
            crate::local_stamp(),
            &uuid::Uuid::new_v4().simple().to_string()[..4]
        );
        let total: u64 = entries.iter().map(|e| e.2).sum();
        self.free_check(&folder, total)?;
        let part = self.paths.tmp_dir().join(format!("backup-{bid}.zip.part"));
        std::fs::create_dir_all(part.parent().unwrap())?;
        let run = || -> VxResult<()> {
            let io = |e: std::io::Error| VxError::fs(format!("Could not write the backup: {e}"));
            let mut z = zip::ZipWriter::new(std::fs::File::create(&part).map_err(io)?);
            let opts = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated)
                .compression_level(Some(6))
                .large_file(true);
            let mut done = 0u64;
            for (src, arc, size) in entries {
                task.check()?;
                let mut f = std::fs::File::open(src).map_err(|e| {
                    VxError::fs(format!(
                        "Could not read {} for the backup ({e}). No backup was saved.",
                        src.display()
                    ))
                })?;
                z.start_file(arc.as_str(), opts).map_err(|e| io(e.into()))?;
                let mut buf = vec![0u8; 256 * 1024];
                loop {
                    let n = f.read(&mut buf).map_err(io)?;
                    if n == 0 {
                        break;
                    }
                    z.write_all(&buf[..n]).map_err(io)?;
                }
                done += size;
                let name = src.file_name().unwrap().to_string_lossy();
                task.update(
                    Some(0.97 * done as f64 / total.max(1) as f64),
                    Some(&format!("Saving {name}")),
                    None,
                );
            }
            z.finish().map_err(|e| io(e.into()))?;
            task.check()?;
            fsx::mv(&part, &folder.join(format!("{bid}.zip"))).map_err(io)?;
            let mut note = meta.clone();
            note["id"] = json!(bid);
            note["kind"] = json!(kind);
            note["created"] = json!(vx_core::now());
            note["files"] = json!(entries.len());
            // without its note the zip is invisible in the list, so a failed note takes the zip back out
            write_json(&folder.join(format!("{bid}.json")), &note, false).inspect_err(|_| {
                let _ = std::fs::remove_file(folder.join(format!("{bid}.zip")));
            })
        };
        let r = run();
        let _ = std::fs::remove_file(&part);
        r?;
        let size = std::fs::metadata(folder.join(format!("{bid}.zip")))?.len();
        Ok(json!({"id": bid, "size": size}))
    }

    pub fn create_world(
        &self,
        instance_id: &str,
        world: &Value,
        task: &dyn Progress,
    ) -> VxResult<Value> {
        self.require_stopped(instance_id)?;
        let src = self.worlds.path(instance_id, world)?;
        task.update(None, Some("Counting files"), None);
        let name = src.file_name().unwrap().to_string_lossy().to_string();
        let entries = walk(&src, &name, &[])?;
        let mc = self.instances.get(instance_id)?["mc_version"].clone();
        self.write(
            instance_id,
            "world",
            &entries,
            json!({"world": name, "label": labelled(&name, "world", false), "mc_version": mc}),
            task,
        )
    }

    pub fn create_instance(&self, instance_id: &str, task: &dyn Progress) -> VxResult<Value> {
        self.require_stopped(instance_id)?;
        let inst = self.instances.get(instance_id)?;
        if inst["type"] == "horizon" {
            return Err(VxError::validation(
                "Horizon instances cannot be backed up here yet.",
            ));
        }
        let game = self.instances.game_dir(instance_id)?;
        task.update(None, Some("Counting files"), None);
        let mut entries = if game.is_dir() {
            walk(&game, "minecraft", &SKIP_INSTANCE_DIRS)?
        } else {
            vec![]
        };
        let store = game.parent().unwrap().join("content.json");
        if let Ok(md) = std::fs::symlink_metadata(&store) {
            if md.is_file() {
                entries.push((store, "content.json".into(), md.len()));
            }
        }
        let note: serde_json::Map<String, Value> = COPIED
            .iter()
            .map(|k| (k.to_string(), inst.get(*k).cloned().unwrap_or(json!(""))))
            .collect();
        let meta = json!({"label": labelled(inst["name"].as_str().unwrap_or("Instance"), "instance", false), "mc_version": inst["mc_version"], "instance": note});
        self.write(instance_id, "instance", &entries, meta, task)
    }

    pub fn prepare_restore(&self, instance_id: &str, backup_id: &Value) -> VxResult<RestorePlan> {
        let (meta, zip) = self.meta(instance_id, backup_id)?;
        if meta["kind"] == "world" {
            let saves = self.worlds.saves(instance_id)?;
            let base = {
                let b = text(&meta["world"], 120);
                if b.is_empty() {
                    "World".to_string()
                } else {
                    b
                }
            };
            let (mut name, mut n) = (format!("{base} (restored)"), 1);
            while saves.join(&name).exists() {
                n += 1;
                name = format!("{base} (restored {n})");
            }
            let name = safe_join(&saves, &name)?
                .file_name()
                .unwrap()
                .to_string_lossy()
                .to_string();
            return Ok(RestorePlan {
                kind: "world".into(),
                instance_id: instance_id.into(),
                zip,
                source: base,
                name,
                new_id: String::new(),
            });
        }
        let note = if meta["instance"].is_object() {
            meta["instance"].clone()
        } else {
            json!({})
        };
        let pick = |a: &Value, b: &Value, d: &str| -> String {
            [a, b]
                .iter()
                .filter_map(|v| v.as_str())
                .find(|s| !s.is_empty())
                .unwrap_or(d)
                .to_string()
        };
        let label = format!(
            "{} (restored)",
            pick(&note["name"], &meta["label"], "Instance")
                .chars()
                .take(50)
                .collect::<String>()
        );
        let mc = pick(&note["mc_version"], &meta["mc_version"], "");
        let kind = pick(&note["type"], &Value::Null, "vanilla");
        let loader = pick(&note["loader"], &Value::Null, "");
        let lv = pick(&note["loader_version"], &Value::Null, "");
        let fresh = self.instances.create(CreateSpec {
            name: &json!(label),
            mc_version: &mc,
            memory_mb: &json!(DEFAULT_MEMORY),
            kind: &kind,
            loader: &loader,
            loader_version: &lv,
            channel: "nightly",
            fast: false,
        })?;
        let patch: serde_json::Map<String, Value> =
            ["memory_mb", "width", "height", "java_path", "jvm_args"]
                .iter()
                .filter_map(|k| note.get(*k).map(|v| (k.to_string(), v.clone())))
                .collect();
        let id = fresh["id"].as_str().unwrap().to_string();
        if self.instances.update(&id, &patch).is_err() {
            tracing::info!(
                "Some settings in the backup were not valid and were left at their defaults"
            );
        }
        Ok(RestorePlan {
            kind: "instance".into(),
            instance_id: instance_id.into(),
            zip,
            source: String::new(),
            name: label,
            new_id: id,
        })
    }

    pub fn run_restore(&self, plan: &RestorePlan, task: &dyn Progress) -> VxResult<()> {
        let stage = self.paths.tmp_dir().join(format!(
            "restore-{}",
            &uuid::Uuid::new_v4().simple().to_string()[..8]
        ));
        let r = (|| -> VxResult<()> {
            self.extract(plan, &stage, task)?;
            task.check()?;
            let io = |e: std::io::Error| VxError::fs(format!("Could not restore the backup: {e}"));
            if plan.kind == "world" {
                let saves = self.worlds.saves(&plan.instance_id)?;
                std::fs::create_dir_all(&saves).map_err(io)?;
                let target = safe_join(&saves, &plan.name)?;
                if target.exists() {
                    return Err(VxError::validation(
                        "A world with that name appeared meanwhile. Try again.",
                    ));
                }
                let first = std::fs::read_dir(&stage)
                    .map_err(io)?
                    .flatten()
                    .next()
                    .unwrap()
                    .path();
                if std::fs::rename(&first, &target).is_err() {
                    // Another disk: copy into saves/ (a name crash recovery sweeps), then rename into place.
                    let staged = saves.join(format!(
                        ".vortex-transfer-{}",
                        &uuid::Uuid::new_v4().simple().to_string()[..8]
                    ));
                    let copied = fsx::copy_tree(&first, &staged)
                        .and_then(|_| std::fs::rename(&staged, &target));
                    if let Err(e) = copied {
                        let _ = std::fs::remove_dir_all(&staged);
                        return Err(io(e));
                    }
                }
            } else {
                let game = self.instances.game_dir(&plan.new_id)?;
                let _ = std::fs::remove_dir_all(&game);
                fsx::mv(&stage.join("minecraft"), &game).map_err(io)?;
                if stage.join("content.json").is_file() {
                    fsx::mv(
                        &stage.join("content.json"),
                        &game.parent().unwrap().join("content.json"),
                    )
                    .map_err(io)?;
                }
            }
            task.update(Some(1.0), Some("Done"), None);
            Ok(())
        })();
        if r.is_err() && plan.kind == "instance" {
            let _ = self.instances.delete(&plan.new_id);
        }
        let _ = std::fs::remove_dir_all(&stage);
        r
    }

    fn extract(&self, plan: &RestorePlan, stage: &Path, task: &dyn Progress) -> VxResult<()> {
        let damaged = || VxError::validation("That backup is damaged and cannot be restored.");
        let mut zf = open_zip(&plan.zip).map_err(|_| damaged())?;
        let lim = ZipLimits {
            max_files: MAX_FILES,
            max_total: BIG,
            max_member: BIG,
            max_ratio: BIG,
        };
        let infos = check_zip(&mut zf, &lim)?;
        let total: u64 = infos.iter().map(|i| i.size).sum();
        std::fs::create_dir_all(stage)?;
        self.free_check(stage, total)?;
        let roots: std::collections::BTreeSet<&str> = infos
            .iter()
            .map(|i| i.name.split('/').next().unwrap())
            .collect();
        if plan.kind == "world" && roots.len() != 1 {
            return Err(VxError::validation(
                "That backup does not hold a single world.",
            ));
        }
        if plan.kind == "instance"
            && !roots
                .iter()
                .all(|r| *r == "minecraft" || *r == "content.json")
        {
            return Err(VxError::validation(
                "That backup does not look like an instance.",
            ));
        }
        let mut done = 0u64;
        for info in &infos {
            task.check()?;
            extract_member(&mut zf, info, &safe_join(stage, &info.name)?, BIG)?;
            done += info.size;
            let leaf = info.name.rsplit('/').next().unwrap();
            task.update(
                Some(0.97 * done as f64 / total.max(1) as f64),
                Some(&format!("Restoring {leaf}")),
                None,
            );
        }
        Ok(())
    }

    pub fn delete(&self, instance_id: &str, backup_id: &Value) -> VxResult<()> {
        let (_, zip) = self.meta(instance_id, backup_id)?;
        let r = std::fs::remove_file(&zip).and_then(|_| {
            match std::fs::remove_file(zip.with_extension("json")) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            }
        });
        r.map_err(|e| VxError::fs(format!("Could not delete the backup: {e}")))
    }
}

fn backup_thumbnail(path: &Path, total_bytes: &mut usize) -> Value {
    const THUMBNAIL_LIMIT: usize = 256 * 1024;
    const LISTING_LIMIT: usize = 4 * 1024 * 1024;
    if *total_bytes >= LISTING_LIMIT {
        return Value::Null;
    }
    let Ok(file) = std::fs::File::open(path) else {
        return Value::Null;
    };
    let Ok(mut zip) = zip::ZipArchive::new(file) else {
        return Value::Null;
    };
    for i in 0..zip.len() {
        let Ok(mut entry) = zip.by_index(i) else {
            continue;
        };
        let Ok(name) = entry.name().map(|n| n.into_owned()) else {
            continue;
        };
        if !name.ends_with("/icon.png") && name != "icon.png" {
            continue;
        }
        if entry.size() > THUMBNAIL_LIMIT as u64
            || *total_bytes + entry.size() as usize > LISTING_LIMIT
        {
            continue;
        }
        let mut bytes = Vec::with_capacity(entry.size() as usize);
        if entry.read_to_end(&mut bytes).is_ok() && bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            *total_bytes += bytes.len();
            return json!(base64::engine::general_purpose::STANDARD.encode(bytes));
        }
    }
    Value::Null
}

impl Backups {
    /// An automatic world backup (written when a game closes): the same zip as `create_world`, with `auto: true`
    /// in its note so pruning and the list can tell it from a manual one.
    pub fn create_world_auto(
        &self,
        instance_id: &str,
        world: &Value,
        task: &dyn Progress,
    ) -> VxResult<Value> {
        self.require_stopped(instance_id)?;
        let src = self.worlds.path(instance_id, world)?;
        task.update(None, Some("Counting files"), None);
        let name = src.file_name().unwrap().to_string_lossy().to_string();
        let entries = walk(&src, &name, &[])?;
        let mc = self.instances.get(instance_id)?["mc_version"].clone();
        self.write(
            instance_id,
            "world",
            &entries,
            json!({"world": name, "label": labelled(&name, "world", true), "mc_version": mc, "auto": true}),
            task,
        )
    }
}
