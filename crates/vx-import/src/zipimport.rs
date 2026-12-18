//! instance_import.py: import an instance from a .zip: review first, then install as a NEW instance. Nothing in the file
//! is trusted.
//!
//! Understood layouts: a VortexMC instance backup (`minecraft/` + `content.json`), a zip with `instance.json`, a Prism or
//! MultiMC-style export (`mmc-pack.json` + `instance.cfg`, game files in `minecraft/` or `.minecraft/`), or a bare game
//! folder (`mods/`, `saves/`, `config/`, `options.txt`).
//!
//! What is and is not carried over:
//!   game files      copied into the new instance after `check_zip` (traversal, links, bombs, size and count caps) and
//!                   `safe_join`; VortexMC's own `.vortex/` folder is refused
//!   provenance      `content.json` from the file is IGNORED: it could claim that its own files were verified
//!   JVM arguments   shown in the review; applied only when the person ticks "use these arguments"
//!   Java path, wrapper / pre-launch / post-exit commands   never applied (shown so the person knows they were left out)
//!
//! Beyond Python: the reviewed member list is checked again against the archive at install time, so a file swapped in
//! the temp folder between review and install is refused instead of unpacked.

use crate::files::PackFiles;
use crate::formats::{chars, map_mmc, parse_cfg};
use crate::importers::SAFE_VERSION;
use crate::tree::is_program;
use serde_json::{json, Map, Value};
use std::collections::HashSet;
use std::path::Path;
use std::sync::{Arc, Mutex};
use vx_core::audit::AuditLog;
use vx_core::paths::Paths;
use vx_core::security::{
    check_zip, extract_member, open_zip, read_member, risky_jvm_args, safe_join, safe_relative,
    Zip, ZipEntry, ZipLimits,
};
use vx_core::tasks::Task;
use vx_core::{VxError, VxResult};
use vx_game::instances::{CreateSpec, Instances, MEMORY_RANGE};
use vx_game::launch::command::split_args;
use vx_game::launch::mojang::Mojang;
use vx_game::loaders::meta::LOADERS;

pub const MAX_FILES: usize = 50_000;
pub const MAX_TOTAL: u64 = 6 * 1024 * 1024 * 1024;
pub const MAX_MEMBER: u64 = 1024 * 1024 * 1024;
pub const META_LIMIT: u64 = 256 * 1024;
const ROOTS: [&str; 2] = ["minecraft", ".minecraft"];
const GAME_MARKERS: [&str; 7] = [
    "mods",
    "saves",
    "config",
    "options.txt",
    "resourcepacks",
    "shaderpacks",
    "servers.dat",
];
const MAX_SHOWN: usize = 20;
const RESERVED_TOP: &str = ".vortex"; // VortexMC's own folder inside the game directory

/// modpack_formats.game_path: a path inside the game directory taken from a pack.
pub fn game_path(path: &str) -> VxResult<String> {
    let rel = safe_relative(path)?;
    if rel.split('/').next().unwrap_or("").to_lowercase() == RESERVED_TOP {
        return Err(VxError::validation(format!(
            "The pack tries to write into VortexMC's own folder: {}",
            chars(&rel, 60)
        )));
    }
    Ok(rel)
}

fn limits() -> ZipLimits {
    ZipLimits {
        max_files: MAX_FILES,
        max_total: MAX_TOTAL,
        max_member: MAX_MEMBER,
        ..ZipLimits::default()
    }
}

/// (folder inside the zip that holds the game files, folder that holds the metadata files). "" = the zip's root.
pub fn find_layout(names: &[String]) -> VxResult<(String, String)> {
    let tops: HashSet<&str> = names
        .iter()
        .map(|n| n.split('/').next().unwrap_or(""))
        .collect();
    let mut bases: Vec<String> = vec![String::new()];
    if tops.len() == 1 {
        bases.extend(tops.iter().map(|t| t.to_string()));
    }
    for base in bases {
        let prefix = if base.is_empty() {
            String::new()
        } else {
            format!("{base}/")
        };
        for root in ROOTS {
            if names
                .iter()
                .any(|n| n.starts_with(&format!("{prefix}{root}/")))
            {
                return Ok((format!("{prefix}{root}"), base));
            }
        }
        if GAME_MARKERS.iter().any(|m| {
            names
                .iter()
                .any(|n| n.starts_with(&format!("{prefix}{m}/")) || *n == format!("{prefix}{m}"))
        }) {
            return Ok((base.clone(), base));
        }
    }
    Err(VxError::validation("This zip does not look like a Minecraft instance: it has no minecraft folder, mods, saves or config."))
}

#[derive(Clone, Default)]
pub struct Meta {
    pub name: String,
    pub mc_version: String,
    pub loader: String,
    pub loader_version: String,
    pub memory_mb: i64,
    pub jvm_args: String,
    pub java_path: String,
    pub commands: Vec<(String, String)>,
    pub unsupported: Vec<String>,
}

#[derive(Clone)]
pub struct Member {
    pub member: String,
    pub path: String,
    pub size: u64,
}

#[derive(Clone)]
pub struct Read {
    pub meta: Meta,
    pub members: Vec<Member>,
}

fn unreadable() -> VxError {
    VxError::validation("The instance description inside the zip is not readable")
}

/// What the archive says about itself.
fn read_meta(zip: &mut Zip, names: &[String], base: &str) -> VxResult<Meta> {
    let prefix = if base.is_empty() {
        String::new()
    } else {
        format!("{base}/")
    };
    let mut out = Meta::default();
    let member = |zip: &mut Zip, name: &str| -> VxResult<Option<Vec<u8>>> {
        let full = format!("{prefix}{name}");
        if names.contains(&full) {
            read_member(zip, &full, META_LIMIT).map(Some)
        } else {
            Ok(None)
        }
    };
    let parse = |raw: &[u8]| -> VxResult<Value> {
        serde_json::from_str(std::str::from_utf8(raw).map_err(|_| unreadable())?)
            .map_err(|_| unreadable())
    };
    if let Some(raw) = member(zip, "instance.json")?.filter(|r| !r.is_empty()) {
        let data = parse(&raw)?;
        if data.is_object() {
            let text = |k: &str| {
                data[k]
                    .as_str()
                    .map(|s| chars(s.trim(), 200))
                    .unwrap_or_default()
            };
            (
                out.name,
                out.mc_version,
                out.loader,
                out.loader_version,
                out.jvm_args,
                out.java_path,
            ) = (
                text("name"),
                text("mc_version"),
                text("loader"),
                text("loader_version"),
                text("jvm_args"),
                text("java_path"),
            );
            out.memory_mb = match &data["memory_mb"] {
                Value::Number(n) if !n.is_f64() => n.as_i64().unwrap_or(0),
                Value::Bool(b) => *b as i64,
                _ => 0,
            };
        }
    }
    let (pack, cfg) = (
        member(zip, "mmc-pack.json")?.filter(|r| !r.is_empty()),
        member(zip, "instance.cfg")?.filter(|r| !r.is_empty()),
    );
    if pack.is_some() || cfg.is_some() {
        // the same reading as a Prism or MultiMC folder on disk
        let pack_v = match &pack {
            Some(p) => parse(p)?,
            None => Value::Null,
        };
        let cfg_m = cfg
            .as_ref()
            .map(|c| parse_cfg(&String::from_utf8_lossy(c)))
            .unwrap_or_default();
        let mapped = map_mmc(&pack_v, &cfg_m);
        let pick = |a: &str, b: &str| {
            if b.is_empty() {
                a.to_string()
            } else {
                b.to_string()
            }
        };
        out.mc_version = pick(&out.mc_version, &mapped.mc_version);
        out.loader = pick(&out.loader, &mapped.loader);
        out.loader_version = pick(&out.loader_version, &mapped.loader_version);
        if out.name.is_empty() {
            out.name = mapped.name.clone()
        }
        if out.jvm_args.is_empty() {
            out.jvm_args = mapped.jvm_args.clone()
        }
        if out.java_path.is_empty() {
            out.java_path = mapped.java_path.clone()
        }
        if out.memory_mb == 0 {
            out.memory_mb = mapped.memory_mb
        }
        out.commands = mapped.commands;
        out.unsupported = mapped.unsupported;
    }
    Ok(out)
}

/// The unpacking work of an install, run on the task's thread.
pub type ZipJob = Box<dyn FnOnce(&Task) -> VxResult<Value> + Send>;

pub struct InstanceImport {
    pub paths: Arc<Paths>,
    pub instances: Arc<Instances>,
    pub mojang: Arc<Mojang>,
    pub files: Arc<PackFiles>,
    pub audit: Option<Arc<AuditLog>>,
    cache: Mutex<std::collections::HashMap<String, Read>>,
}

fn open(path: &Path) -> VxResult<Zip> {
    open_zip(path).map_err(|_| VxError::validation("That file is not a readable zip"))
}

impl InstanceImport {
    pub fn new(
        paths: Arc<Paths>,
        instances: Arc<Instances>,
        mojang: Arc<Mojang>,
        files: Arc<PackFiles>,
    ) -> Self {
        Self {
            paths,
            instances,
            mojang,
            files,
            audit: None,
            cache: Mutex::new(Default::default()),
        }
    }

    /// Read and vet the archive. Never cached: callers cache the result.
    fn scan(&self, path: &Path) -> VxResult<Read> {
        let mut zip = open(path)?;
        let entries = check_zip(&mut zip, &limits())?;
        let names: Vec<String> = entries.iter().map(|e| e.raw_name.clone()).collect();
        let (game, base) = find_layout(&names)?;
        let meta = read_meta(&mut zip, &names, &base)?;
        let prefix = if game.is_empty() {
            String::new()
        } else {
            format!("{game}/")
        };
        let mut members = vec![];
        for (e, name) in entries.iter().zip(&names) {
            if name.starts_with(&prefix) && *name != prefix.trim_end_matches('/') {
                members.push(Member {
                    member: name.clone(),
                    path: game_path(&name[prefix.len()..])?,
                    size: e.size,
                });
            }
        }
        if members.is_empty() {
            return Err(VxError::validation(
                "The instance in this zip has no game files",
            ));
        }
        Ok(Read { meta, members })
    }

    fn read(&self, handle: &str) -> VxResult<Read> {
        let file = self.files.get(handle)?;
        if let Some(r) = self.cache.lock().unwrap().get(handle) {
            return Ok(r.clone());
        }
        let r = self.scan(&file.path)?;
        self.cache
            .lock()
            .unwrap()
            .insert(handle.to_string(), r.clone());
        Ok(r)
    }

    /// What the review screen shows. The archive is only read: nothing is unpacked and no instance exists yet.
    pub fn review(&self, handle: &str) -> VxResult<Value> {
        let file = self.files.get(handle)?;
        let Read { meta, members } = self.read(handle)?;
        let programs: Vec<&str> = members
            .iter()
            .filter(|m| is_program(&m.path))
            .map(|m| m.path.as_str())
            .collect();
        let mods = members
            .iter()
            .filter(|m| m.path.starts_with("mods/") && m.path.to_lowercase().ends_with(".jar"))
            .count();
        let args = if meta.jvm_args.is_empty() {
            vec![]
        } else {
            risky_jvm_args(
                split_args(&meta.jvm_args)?
                    .iter()
                    .map(String::as_str)
                    .collect::<Vec<_>>(),
            )
        };
        let note = |level: &str, message: String| json!({"level": level, "code": "note", "message": message});
        let mut problems = vec![];
        if !programs.is_empty() {
            problems.push(json!({"level": "warning", "code": "programs", "message": format!("The zip holds {} program or script file{} that run outside the game.", programs.len(), if programs.len() != 1 { "s" } else { "" })}));
        }
        let mut notes = vec![];
        if !meta.java_path.is_empty() {
            notes.push(
                "It sets its own Java program. VortexMC ignores that and uses its own Java."
                    .to_string(),
            );
        }
        if !meta.commands.is_empty() {
            notes.push(
                "It runs commands before or after the game. VortexMC never runs them.".to_string(),
            );
        }
        for label in &meta.unsupported {
            notes.push(format!("It uses {label}, which VortexMC does not support. It imports without it, and mods made for it will not load."));
        }
        problems.extend(notes.into_iter().map(|n| note("info", n)));
        problems.push(note("info", "Records of where files came from are not imported: every mod here will show as added by hand.".into()));
        let loader = if LOADERS.iter().any(|(id, _)| *id == meta.loader) {
            meta.loader.clone()
        } else {
            String::new()
        };
        let label = LOADERS
            .iter()
            .find(|(id, _)| *id == loader)
            .map(|(_, n)| *n)
            .unwrap_or("Vanilla");
        let stem = Path::new(&file.name)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let total: u64 = members.iter().map(|m| m.size).sum();
        Ok(
            json!({"handle": handle, "kind": "instance", "format": "instance", "name": chars(if meta.name.is_empty() { &stem } else { &meta.name }, 64), "version": "", "summary": "",
            "author": "", "mc_version": meta.mc_version, "needs_version": meta.mc_version.is_empty(), "loader": loader,
            "loader_label": label, "loader_version": if loader.is_empty() { "" } else { &meta.loader_version },
            "source": "file", "source_name": file.name, "files": 0, "download_bytes": 0, "hosts": [], "optional": [], "skipped": [],
            "server_only": 0, "overrides": {"files": members.len(), "bytes": total, "jars": mods},
            "total_files": members.len(), "total_bytes": total,
            "programs": programs.iter().take(MAX_SHOWN).collect::<Vec<_>>(), "program_count": programs.len(),
            "args": args, "jvm_args": meta.jvm_args, "launch_commands": meta.commands.iter().map(|(n, v)| json!({"name": n, "value": v})).collect::<Vec<_>>(), "problems": problems}),
        )
    }

    /// Validates, creates the NEW instance (only now does anything appear under the instances folder) and returns the job.
    pub fn prepare_install(
        self: &Arc<Self>,
        handle: &str,
        options: &Map<String, Value>,
    ) -> VxResult<(Value, ZipJob)> {
        let review = self.review(handle)?;
        let file = self.files.get(handle)?;
        let data = self.read(handle)?;
        let flag = |k: &str| options.get(k).is_some_and(vx_core::bridge::truthy);
        if review["program_count"].as_u64().unwrap_or(0) > 0 && !flag("accept_programs") {
            return Err(VxError::validation(
                "This zip contains programs or scripts. Confirm that you trust it first.",
            )
            .with_details(json!({"needs": "accept_programs"})));
        }
        let given = review["mc_version"].as_str().unwrap_or("");
        let mc = if given.is_empty() {
            options
                .get("mc_version")
                .filter(|v| vx_core::bridge::truthy(v))
                .map(|v| vx_game::loaders::py_str(v).trim().to_string())
                .unwrap_or_default()
        } else {
            given.to_string()
        };
        if !SAFE_VERSION.is_match(&mc) {
            return Err(
                VxError::validation("Say which Minecraft version this instance uses")
                    .with_details(json!({"needs": "mc_version"})),
            );
        }
        self.mojang.entry(&mc)?; // an unknown version fails here, readably
        let (loader, lv) = (
            review["loader"].as_str().unwrap_or("").to_string(),
            review["loader_version"].as_str().unwrap_or("").to_string(),
        );
        if !loader.is_empty() && !SAFE_VERSION.is_match(&lv) {
            return Err(VxError::validation(
                "The zip names an invalid loader version",
            ));
        }
        let memory = data.meta.memory_mb;
        let memory = if (MEMORY_RANGE.0..=MEMORY_RANGE.1).contains(&memory) {
            memory
        } else {
            4096
        };
        let name = options
            .get("name")
            .filter(|v| vx_core::bridge::truthy(v))
            .cloned()
            .unwrap_or_else(|| review["name"].clone());
        let instance = self.instances.create(CreateSpec {
            name: &name,
            mc_version: &mc,
            memory_mb: &json!(memory),
            kind: "vanilla",
            loader: &loader,
            loader_version: &lv,
            channel: "nightly",
            fast: false,
        })?;
        let iid = instance["id"].as_str().unwrap_or("").to_string();
        if flag("use_args") && !data.meta.jvm_args.is_empty() {
            let mut patch = Map::new();
            patch.insert("jvm_args".into(), json!(data.meta.jvm_args));
            if self.instances.update(&iid, &patch).is_err() {
                tracing::info!("The imported JVM arguments were not valid and were left out");
            }
        }
        let me = self.clone();
        let (handle, path, inst) = (handle.to_string(), file.path.clone(), instance.clone());
        let use_args = flag("use_args");
        let job = move |task: &Task| me.run(task, &handle, &path, &inst, &data, use_args);
        Ok((instance, Box::new(job)))
    }

    fn run(
        &self,
        task: &Task,
        handle: &str,
        path: &Path,
        instance: &Value,
        data: &Read,
        use_args: bool,
    ) -> VxResult<Value> {
        let iid = instance["id"].as_str().unwrap_or("").to_string();
        let stage = self.paths.tmp_dir().join(format!(
            "import-{}",
            &uuid::Uuid::new_v4().simple().to_string()[..10]
        ));
        let result = (|| -> VxResult<Value> {
            let mut zip = open(path)?;
            // the archive is vetted again: the reviewed list must still be exactly what is in it
            let entries = check_zip(&mut zip, &limits())?;
            let names: Vec<String> = entries.iter().map(|e| e.raw_name.clone()).collect();
            let by_name: std::collections::HashMap<&str, &ZipEntry> = names
                .iter()
                .map(String::as_str)
                .zip(entries.iter())
                .collect();
            for m in &data.members {
                if by_name
                    .get(m.member.as_str())
                    .is_none_or(|e| e.size != m.size)
                {
                    return Err(VxError::validation("The zip changed after it was reviewed, so it was not unpacked. Pick it again."));
                }
            }
            for (n, m) in data.members.iter().enumerate() {
                if n % 50 == 0 {
                    task.check_cancelled()?;
                    task.update(
                        Some(0.95 * n as f64 / data.members.len().max(1) as f64),
                        Some("Unpacking the instance"),
                        None,
                    );
                }
                extract_member(
                    &mut zip,
                    by_name[m.member.as_str()],
                    &safe_join(&stage, &m.path)?,
                    MAX_MEMBER,
                )?;
            }
            let game = self.instances.game_dir(&iid)?;
            let _ = std::fs::remove_dir_all(&game);
            std::fs::rename(&stage, &game)
                .or_else(|_| crate::run::move_tree(&stage, &game))
                .map_err(|e| VxError::fs(format!("Could not import the instance: {e}")))?;
            if let Some(a) = &self.audit {
                a.record(
                    "import",
                    &[
                        ("kind", json!("instance")),
                        ("label", instance["name"].clone()),
                        ("instance", json!(iid)),
                        ("files", json!(data.members.len())),
                        ("args", json!(use_args)),
                    ],
                );
            }
            task.update(
                Some(1.0),
                Some(&format!(
                    "Imported {}",
                    instance["name"].as_str().unwrap_or("")
                )),
                None,
            );
            Ok(json!({"instance_id": iid}))
        })();
        if result.is_err() && self.instances.delete(&iid).is_err() {
            tracing::warn!("Could not remove the unfinished instance {iid}");
        }
        let _ = std::fs::remove_dir_all(&stage);
        self.cache.lock().unwrap().remove(handle);
        self.files.drop_handle(handle);
        result
    }

    /// The person walked away: forget the archive.
    pub fn discard(&self, handle: &str) {
        self.cache.lock().unwrap().remove(handle);
        self.files.drop_handle(handle);
    }
}
