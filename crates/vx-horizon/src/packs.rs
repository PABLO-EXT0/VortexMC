//! .hpack (horizon_packs.py): reviewing before anything happens, and exporting what an instance plays. A pack holds a
//! mod list and a few settings files, no mods: each mod comes from the index and is checked like any registry file.
//! Install goes review > confirm > install on a held handle.

use crate::browser::clean;
use crate::bundle::{members, read_file, Info, PACK};
use crate::mods::HorizonMods;
use crate::registry::Registry;
use crate::store::{read_enabled, ModStore, PACK_DIR};
use crate::trust::token_urlsafe;
use crate::{list_dir, name_of, Span};
use regex::Regex;
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};
use vx_core::audit::AuditLog;
use vx_core::security::{clean_file_name, is_executable_name};
use vx_core::{VxError, VxResult};

pub const TTL: Duration = Duration::from_secs(1800);
pub const MAX_OPEN: usize = 8;
pub const SETTINGS: &[&str] = &["options.txt", "horizon-graphics.txt", "horizon-extras.txt"];
static VERSION_TEXT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z0-9._+-]{1,32}$").unwrap());

#[derive(Clone)]
pub struct Held {
    at: Instant,
    pub instance: String,
    pub path: PathBuf,
    pub origin: String,
}

pub struct HorizonPacks {
    pub mods: Arc<HorizonMods>,
    pub audit: Arc<AuditLog>,
    pub exports: PathBuf,
    pub registry: Arc<Registry>,
    pub work: PathBuf,
    held: Mutex<Vec<(String, Held)>>,
}

impl HorizonPacks {
    pub fn new(
        paths: &vx_core::paths::Paths,
        mods: Arc<HorizonMods>,
        audit: Arc<AuditLog>,
    ) -> Arc<Self> {
        Arc::new(Self {
            registry: mods.registry.clone(),
            mods,
            audit,
            exports: paths.exports_dir(),
            work: paths.tmp_dir().join("horizon-packs"),
            held: Mutex::default(),
        })
    }

    fn hold(&self, instance_id: &str, path: &Path, origin: &str) -> VxResult<String> {
        let handle = token_urlsafe(18);
        let mut held = self.held.lock().unwrap();
        let now = Instant::now();
        let full = held.len() >= MAX_OPEN; // Python decides this once for the whole sweep: a full table is emptied
        let stale: Vec<String> = held
            .iter()
            .filter(|(_, v)| v.at + TTL < now || full)
            .map(|(k, _)| k.clone())
            .collect();
        for key in stale {
            held.retain(|(k, _)| *k != key);
            crate::rmtree(&self.work.join(&key));
        }
        let folder = self.work.join(&handle);
        std::fs::create_dir_all(&folder).map_err(|e| crate::fs_err(&e, &folder))?;
        let copy = folder.join("pack.hpack");
        std::fs::copy(path, &copy).map_err(|e| crate::fs_err(&e, path))?;
        held.push((
            handle.clone(),
            Held {
                at: now,
                instance: instance_id.into(),
                path: copy,
                origin: origin.into(),
            },
        ));
        Ok(handle)
    }

    pub fn entry(&self, handle: &Value, instance_id: &str) -> VxResult<Held> {
        let held = self.held.lock().unwrap();
        handle
            .as_str()
            .and_then(|h| held.iter().find(|(k, _)| k == h))
            .map(|(_, v)| v.clone())
            .filter(|v| v.instance == instance_id)
            .ok_or_else(|| VxError::not_found("Review the pack again"))
    }

    pub fn discard(&self, handle: &Value) {
        let mut held = self.held.lock().unwrap();
        if let Some(h) = handle.as_str() {
            if let Some(i) = held.iter().position(|(k, _)| k == h) {
                held.remove(i);
                crate::rmtree(&self.work.join(h));
            }
        }
    }

    // --- review ---
    pub fn review_file(&self, instance_id: &str, path: &Path) -> VxResult<Value> {
        self.mods.native.mod_store(instance_id)?;
        let info = read_file(path)?;
        if info.kind != "pack" {
            return Err(VxError::validation("That is not a modpack"));
        }
        self.review(instance_id, path, &info, "file")
    }

    pub fn review_registry(
        &self,
        instance_id: &str,
        project_id: &str,
        task: &Span,
    ) -> VxResult<Value> {
        self.mods.native.mod_store(instance_id)?;
        let project = self.registry.project(project_id)?;
        if project["kind"] != "modpack" {
            return Err(VxError::validation("That is not a modpack"));
        }
        let inst = self.mods.instances.get(instance_id)?;
        let game = if vx_core::bridge::truthy(&inst["mc_version"]) {
            crate::pystr(&inst["mc_version"])
        } else {
            String::new()
        };
        let Some(version) = self.registry.newest(&project, &game) else {
            return Err(VxError::error("This pack has no version for this game"));
        };
        let path = self.registry.fetch(&project, &version, task, (0.0, 1.0))?;
        let info = self.registry.verify(&path, &project, &version)?;
        self.review(instance_id, &path, &info, "registry")
    }

    /// In the shape of the M17 review screen. `skipped` are mods the index cannot supply: those stop the install.
    fn review(&self, instance_id: &str, path: &Path, info: &Info, origin: &str) -> VxResult<Value> {
        let data = &info.manifest;
        let (mut skipped, mut listed, mut natives, mut total) = (vec![], 0u64, 0u64, 0u64);
        for m in data["mods"].as_array().into_iter().flatten() {
            let (id, ver, sha) = (
                crate::pystr(&m["id"]),
                crate::pystr(&m["version"]),
                crate::pystr(&m["sha256"]),
            );
            let project = match self.registry.project(&id) {
                Ok(p) => p,
                Err(e) if e.code == "not_found" => {
                    skipped.push(json!({"title": clean(&m["id"], 64), "reason": "Not in Horizon's registry", "page": ""}));
                    continue;
                }
                Err(e) => return Err(e),
            };
            let version = Registry::versions(&project)
                .into_iter()
                .find(|v| v["version"] == ver.as_str() && v["file"]["sha256"] == sha.as_str());
            let reason = self.registry.revoked(&id, &sha, false);
            if version.is_none() || reason.is_some() {
                let r = reason
                    .map(|r| clean(&json!(r), 200))
                    .filter(|r| !r.is_empty())
                    .unwrap_or_else(|| "This exact version is not listed".into());
                skipped.push(json!({"title": clean(&m["id"], 64), "reason": r, "page": ""}));
                continue;
            }
            listed += 1;
            natives += (project["kind"] == "native-mod") as u64;
            total += version.unwrap()["file"]["size"].as_u64().unwrap_or(0);
        }
        let files: Vec<(String, u64)> = members(path)?
            .into_iter()
            .filter(|(n, _)| n != PACK)
            .collect();
        let programs: Vec<String> = files
            .iter()
            .filter(|(n, _)| is_executable_name(n))
            .map(|(n, _)| crate::cut(n, 120))
            .collect();
        let problems = if natives > 0 {
            let verb = if natives != 1 { "are" } else { "is" };
            vec![
                json!({"code": "note", "level": "warning", "message": format!("{natives} of these mods {verb} native code. Nothing compiles now: you review them again before the game is prepared.")}),
            ]
        } else {
            vec![]
        };
        let overrides_bytes: u64 = files.iter().map(|(_, s)| s).sum();
        let authors = data["authors"]
            .as_array()
            .into_iter()
            .flatten()
            .take(4)
            .filter(|a| a.is_string())
            .map(|a| clean(a, 40))
            .collect::<Vec<_>>()
            .join(", ");
        Ok(json!({
            "kind": "modpack", "handle": self.hold(instance_id, path, origin)?, "name": clean(&json!(info.name), 80), "version": clean(&json!(info.version), 32),
            "author": authors, "source": if origin == "registry" { "horizon" } else { "file" }, "source_name": "", "mc_version": clean(&data["game"], 16),
            "loader": "", "loader_label": "", "loader_version": "", "files": listed, "download_bytes": total,
            "overrides": {"files": files.len(), "bytes": overrides_bytes, "jars": 0}, "total_files": listed + files.len() as u64,
            "total_bytes": total + overrides_bytes, "hosts": if listed > 0 { json!(["github.com"]) } else { json!([]) },
            "summary": clean(&data["description"], 300), "problems": problems, "server_only": 0, "skipped": skipped,
            "programs": programs.iter().take(8).collect::<Vec<_>>(), "program_count": programs.len(), "jvm_args": "", "args": [],
            "launch_commands": [], "optional": [], "needs_version": false, "fixed_name": true,
        }))
    }

    pub fn install(&self, instance_id: &str, handle: &Value, task: &Span) -> VxResult<Value> {
        let store = self.mods.native.mod_store(instance_id)?;
        let entry = self.entry(handle, instance_id)?;
        let info = read_file(&entry.path)?;
        self.registry
            .install_pack(&store, &entry.path, &info, &task.sub(0.0, 0.95))?;
        let source = if entry.origin == "registry" {
            "registry"
        } else {
            "local"
        };
        store.add(
            &entry.path,
            &json!({"source": source, "project": info.id, "version": info.version}),
            "",
        )?;
        self.mods.native.adopt_build(instance_id)?;
        self.audit.record(
            "horizon_pack_installed",
            &[
                ("instance", json!(instance_id)),
                ("pack", json!(info.id)),
                ("version", json!(info.version)),
                ("sha256", json!(crate::cut(&info.sha256, 16))),
            ],
        );
        self.discard(handle);
        Ok(
            json!({"id": info.id, "mods": info.manifest["mods"].as_array().map_or(0, |a| a.len()), "ready": self.mods.ready(&store)}),
        )
    }

    /// What each installed pack lists. The only dependency Horizon's formats declare between mods.
    pub fn requires(&self, store: &ModStore) -> Vec<Value> {
        let mut out = Vec::new();
        for path in list_dir(&store.game_dir.join(PACK_DIR)) {
            if crate::bundle::suffix(&name_of(&path)) != ".hpack" {
                continue;
            }
            let Ok(info) = read_file(&path) else { continue };
            for m in info.manifest["mods"].as_array().into_iter().flatten() {
                out.push(json!({"pack": info.name, "id": m["id"], "version": m["version"], "on": m.get("on").is_none_or(|o| *o != false)}));
            }
        }
        out
    }

    // --- export ---
    /// Only mods the index holds at exactly these bytes can go in a pack: the rest have no download to point at.
    pub fn export_plan(&self, instance_id: &str) -> VxResult<Value> {
        let (instance, store) = self.mods.native.instance(instance_id)?;
        let on = read_enabled(&store.game_dir);
        let (mut take, mut left) = (vec![], vec![]);
        for row in store.rows() {
            if !(row["kind"] == "native" || row["kind"] == "content") || !row["error"].is_null() {
                continue;
            }
            let (id, sha) = (crate::pystr(&row["id"]), crate::pystr(&row["sha256"]));
            let found = !sha.is_empty() && self.registry.find_file(&id, &sha).is_some();
            let entry = json!({"id": row["id"], "name": row["name"], "version": row["version"], "sha256": row["sha256"], "on": on.contains(&id)});
            if found {
                take.push(entry)
            } else {
                left.push(entry)
            }
        }
        let game = if vx_core::bridge::truthy(&instance["mc_version"]) {
            crate::pystr(&instance["mc_version"])
        } else {
            String::new()
        };
        Ok(
            json!({"mods": take, "left_out": left, "game": game, "name": clean(&instance["name"], 64)}),
        )
    }

    pub fn export(&self, instance_id: &str, version: &str, with_settings: bool) -> VxResult<Value> {
        let plan = self.export_plan(instance_id)?;
        let mods = plan["mods"].as_array().cloned().unwrap_or_default();
        if mods.is_empty() {
            return Err(VxError::validation(
                "None of these mods are in Horizon's registry, so a pack could not list them",
            ));
        }
        if !VERSION_TEXT.is_match(version) {
            return Err(VxError::validation(
                "Use letters, digits, dots and dashes for the version",
            ));
        }
        let name = crate::pystr(&plan["name"]);
        let slug: String = name
            .to_lowercase()
            .chars()
            .map(|c| {
                if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let pack_id = match crate::cut(slug.trim_matches('_'), 64) {
            s if s.is_empty() => "pack".to_string(),
            s => s,
        };
        let q = |s: &str| vx_core::pyjson::dumps(&json!(s), vx_core::pyjson::Style::Default);
        let mut lines = vec![
            "format = 1".to_string(),
            format!("id = {}", q(&pack_id)),
            format!(
                "name = {}",
                q(if name.is_empty() { &pack_id } else { &name })
            ),
            format!("version = {}", q(version)),
            "description = \"\"".into(),
            "authors = []".into(),
            format!("game = {}", q(&crate::pystr(&plan["game"]))),
            String::new(),
        ];
        for m in &mods {
            lines.extend([
                "[[mods]]".to_string(),
                format!("id = {}", q(&crate::pystr(&m["id"]))),
                format!("version = {}", q(&crate::pystr(&m["version"]))),
                format!("sha256 = {}", q(&crate::pystr(&m["sha256"]))),
                format!("on = {}", if m["on"] == true { "true" } else { "false" }),
                String::new(),
            ]);
        }
        let target = self.exports.join(clean_file_name(
            &format!("{pack_id}-{version}.hpack"),
            "pack.hpack",
        ));
        let game = self.mods.instances.game_dir(instance_id)?;
        let part = target.with_file_name(format!(".{}.part", name_of(&target)));
        std::fs::create_dir_all(&self.exports).map_err(|e| crate::fs_err(&e, &self.exports))?;
        let io = |e: std::io::Error| crate::fs_err(&e, &part);
        {
            let f = std::fs::File::create(&part).map_err(io)?;
            let mut w = zip::ZipWriter::new(f);
            let opts = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            w.start_file(PACK, opts)
                .map_err(|e| VxError::fs(e.to_string()))?;
            w.write_all(lines.join("\n").as_bytes()).map_err(io)?;
            for s in if with_settings {
                SETTINGS
            } else {
                &[] as &[&str]
            } {
                let source = game.join(s);
                if source.is_file() && !crate::is_link(&source) {
                    w.start_file(format!("overrides/{s}"), opts)
                        .map_err(|e| VxError::fs(e.to_string()))?;
                    w.write_all(&std::fs::read(&source).map_err(|e| crate::fs_err(&e, &source))?)
                        .map_err(io)?;
                }
            }
            w.finish().map_err(|e| VxError::fs(e.to_string()))?;
        }
        std::fs::rename(&part, &target).map_err(|e| crate::fs_err(&e, &part))?;
        read_file(&target)?; // what was written must read back as a valid pack
        self.audit.record(
            "horizon_pack_exported",
            &[
                ("instance", json!(instance_id)),
                ("pack", json!(pack_id)),
                ("mods", json!(mods.len())),
            ],
        );
        let left: Vec<Value> = plan["left_out"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|m| m["name"].clone())
            .collect();
        Ok(json!({"file": name_of(&target), "mods": mods.len(), "left_out": left}))
    }
}
