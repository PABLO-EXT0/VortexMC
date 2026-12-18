//! modpacks.py + modpack_update.py: review a pack (from a file or a site), install it as a new instance, keep it
//! updatable. Installs go through the shared pipeline: downloads are staged and hash-verified by `Applier`, files land
//! in the instance only when everything arrived, and what was installed is recorded in content.json (per file) and in
//! the instance's modpack record. A failed or cancelled install removes the instance it created.

pub mod bridge;
pub mod export;
pub mod files;
pub mod formats;
pub mod prune;
pub mod resolve;
pub mod state;

use crate::content::apply::Applier;
use crate::content::snapshots::Change;
use crate::content::types::{check_ref, download_host_ok};
use crate::content::Content;
use files::{PackFile, PackFiles};
use resolve::{HostOk, Lookups};
use serde_json::{json, Map, Value};
use state::{plan_update, read_record, summarize, view, write_record, RECORD};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex};
use vx_core::audit::AuditLog;
use vx_core::fsutil::inside;
use vx_core::paths::Paths;
use vx_core::security::{
    check_zip, extract_member, is_executable_name, open_zip, ZipLimits, MAX_MEMBER_BYTES,
};
use vx_core::tasks::Task;
use vx_core::{VxError, VxResult};
use vx_game::instances::{CreateSpec, Instances};
use vx_game::launch::mojang::Mojang;
use vx_game::loaders::meta::display;
use vx_game::loaders::Loaders;
use vx_net::downloader::{Downloader, Item, RunOpts};

const MAX_SHOWN: usize = 20;

type IsActive = Arc<dyn Fn(&str) -> bool + Send + Sync>;
pub type Job = Box<dyn FnOnce(&Task) -> VxResult<Value> + Send>;

/// Install-plan shaped groups (one per content kind) for `Applier`.
pub fn plans(items: &[Value]) -> Vec<Value> {
    let mut out: Vec<Value> = vec![];
    for i in items {
        let kind = i["kind"].clone();
        match out.iter_mut().find(|p| p["kind"] == kind) {
            Some(p) => p["items"].as_array_mut().unwrap().push(i.clone()),
            None => out.push(json!({"kind": kind, "items": [i]})),
        }
    }
    out
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// What a pack needs to know about the game: is a Minecraft version real, and which loader build to use.
pub trait GameMeta: Send + Sync {
    fn mc_known(&self, mc: &str) -> VxResult<()>;
    fn resolve_loader(&self, loader: &str, mc: &str, version: &str) -> VxResult<Value>;
}

/// The real thing: Mojang's manifest and the loader lists.
pub struct RealMeta {
    pub mojang: Arc<Mojang>,
    pub loaders: Arc<Loaders>,
}

impl GameMeta for RealMeta {
    fn mc_known(&self, mc: &str) -> VxResult<()> {
        self.mojang.entry(mc).map(|_| ())
    }
    fn resolve_loader(&self, loader: &str, mc: &str, version: &str) -> VxResult<Value> {
        self.loaders.meta.resolve(loader, mc, version)
    }
}

pub struct Modpacks {
    pub paths: Arc<Paths>,
    pub instances: Arc<Instances>,
    pub content: Arc<Content>,
    pub meta: Arc<dyn GameMeta>,
    pub is_active: IsActive,
    pub files: Arc<PackFiles>,
    pub audit: Option<Arc<AuditLog>>,
    dl: Arc<Downloader>,
    look: Arc<dyn Lookups>,
    archive_host_ok: Box<dyn Fn(&str) -> bool + Send + Sync>,
    pack_host_ok: Arc<HostOk>,
    applier: Applier,
    /// The last update preview per instance id, for `get_modpack_preview`.
    previews: Mutex<HashMap<String, Value>>,
}

pub struct Parsed {
    pub pack: Value,
    pub res: Value,
    pub entry: PackFile,
}

/// An update's downloaded pack and its plan, before anything in the game folder changes.
struct Prepared {
    pack: Value,
    res: Value,
    entry: PackFile,
    version: String,
    staged: Vec<Value>,
    plan: Value,
}

impl Modpacks {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        paths: Arc<Paths>,
        dl: Arc<Downloader>,
        instances: Arc<Instances>,
        content: Arc<Content>,
        meta: Arc<dyn GameMeta>,
        is_active: IsActive,
        look: Arc<dyn Lookups>,
        files: Arc<PackFiles>,
    ) -> Self {
        let ph: Arc<HostOk> = Arc::new(resolve::default_host_ok);
        Self::with_hosts(
            paths,
            dl,
            instances,
            content,
            meta,
            is_active,
            look,
            files,
            Box::new(|u| download_host_ok(&json!(u))),
            ph,
        )
    }

    /// Tests point the trusted-host checks at a local fake site.
    #[allow(clippy::too_many_arguments)]
    pub fn with_hosts(
        paths: Arc<Paths>,
        dl: Arc<Downloader>,
        instances: Arc<Instances>,
        content: Arc<Content>,
        meta: Arc<dyn GameMeta>,
        is_active: IsActive,
        look: Arc<dyn Lookups>,
        files: Arc<PackFiles>,
        archive_host_ok: Box<dyn Fn(&str) -> bool + Send + Sync>,
        pack_host_ok: Arc<HostOk>,
    ) -> Self {
        let h = pack_host_ok.clone();
        let applier = Applier {
            paths: paths.clone(),
            dl: dl.clone(),
            instances: instances.clone(),
            store: content.store.clone(),
            snaps: content.snapshots.clone(),
            host_ok: Box::new(move |u| h("mrpack", u) || h("curseforge", u)),
            audit: None,
        };
        Self {
            paths,
            instances,
            content,
            meta,
            is_active,
            files,
            audit: None,
            dl,
            look,
            archive_host_ok,
            pack_host_ok,
            applier,
            previews: Mutex::new(HashMap::new()),
        }
    }

    pub fn set_audit(&mut self, a: Arc<AuditLog>) {
        self.applier.audit = Some(a.clone());
        self.audit = Some(a);
    }

    pub fn applier(&self) -> &Applier {
        &self.applier
    }

    // --- getting an archive ---
    pub fn pick(&self, src: &Path) -> VxResult<Value> {
        self.files.from_disk(src)
    }

    /// Reserve a handle for a modpack version from Modrinth/CurseForge; the returned job downloads it.
    pub fn fetch(
        self: &Arc<Self>,
        source: &str,
        project_id: &str,
        version_id: &str,
    ) -> VxResult<(String, Job)> {
        self.content.client(source)?;
        let (pid, vid) = (
            check_ref(&json!(project_id), "project id")?,
            check_ref(&json!(version_id), "version id")?,
        );
        let (handle, _) = self.files.new_with_origin(
            "modpack",
            json!({"source": source, "project_id": pid, "version_id": vid}),
        );
        let (me, h, source) = (self.clone(), handle.clone(), source.to_string());
        Ok((
            handle,
            Box::new(move |task| {
                me.run_fetch(&h, &source, &pid, &vid, task, (0.0, 1.0))
                    .map(|_| Value::Null)
            }),
        ))
    }

    pub fn run_fetch(
        &self,
        handle: &str,
        source: &str,
        pid: &str,
        vid: &str,
        task: &Task,
        span: (f64, f64),
    ) -> VxResult<()> {
        let r = (|| -> VxResult<()> {
            task.update(Some(span.0), Some("Looking up the modpack"), None);
            let ver = self.content.client(source)?.version(pid, vid)?;
            let f = &ver["file"];
            if f.is_null() {
                return Err(VxError::validation(format!(
                    "{} can only be downloaded from its website.",
                    vx_core_str(&ver["name"])
                )));
            }
            let url = f["url"].as_str().unwrap_or("");
            if !(self.archive_host_ok)(url) {
                return Err(VxError::validation("The modpack is hosted outside the trusted download sites, so it was not downloaded."));
            }
            let name = vx_core_str(&f["name"]);
            if !(name.to_lowercase().ends_with(".mrpack") || name.to_lowercase().ends_with(".zip"))
            {
                return Err(VxError::validation(format!(
                    "Unexpected modpack file type: {name}"
                )));
            }
            self.files.set_origin(
                handle,
                &[
                    ("title", ver["name"].clone()),
                    ("number", ver["number"].clone()),
                ],
            );
            let dest = self.files.path_of(handle).ok_or_else(|| {
                VxError::not_found(
                    "That modpack is no longer available. Pick or download it again.",
                )
            })?;
            let mut item = Item::new(url, dest);
            item.size = f["size"].as_u64();
            item.sha1 = f["sha1"].as_str().map(String::from);
            self.dl.run(
                &[item],
                Some(task),
                RunOpts {
                    label: "Downloading the modpack",
                    span,
                    thorough: true,
                    owner: "",
                },
            )?;
            Ok(())
        })();
        if r.is_err() {
            self.files.drop_handle(handle);
        }
        r
    }

    pub fn discard(&self, handle: &str) -> VxResult<()> {
        self.files.get(handle)?;
        self.files.drop_handle(handle);
        Ok(())
    }

    // --- reading ---
    /// The pack, its resolved items and the file entry, parsed and looked up once per handle.
    pub fn parsed(&self, handle: &str) -> VxResult<Parsed> {
        let entry = self.files.get(handle)?;
        if let Some((pack, res)) = entry.parsed.clone() {
            return Ok(Parsed { pack, res, entry });
        }
        let pack = formats::read_pack(&entry.path)?;
        self.meta
            .mc_known(pack["mc_version"].as_str().unwrap_or(""))?; // unknown Minecraft versions fail here, readably
        let ph = self.pack_host_ok.clone();
        let res = resolve::resolve(&pack, self.look.as_ref(), &move |f, u| ph(f, u))?;
        self.files.set_parsed(handle, pack.clone(), res.clone());
        Ok(Parsed { pack, res, entry })
    }

    /// (version to install, note): the pinned build when it exists, else the recommended one with a note.
    pub fn loader_version(&self, pack: &Value) -> VxResult<(String, String)> {
        let loader = pack["loader"].as_str().unwrap_or("");
        if loader.is_empty() {
            return Ok((String::new(), String::new()));
        }
        let (mc, want) = (
            pack["mc_version"].as_str().unwrap_or(""),
            pack["loader_version"].as_str().unwrap_or(""),
        );
        match self.meta.resolve_loader(loader, mc, want) {
            Ok(v) => Ok((
                v["version"].as_str().unwrap_or("").to_string(),
                String::new(),
            )),
            Err(e) if e.code == "not_found" => {
                let best = self.meta.resolve_loader(loader, mc, "")?["version"]
                    .as_str()
                    .unwrap_or("")
                    .to_string();
                Ok((
                    best.clone(),
                    format!(
                        "{} {want} is not listed for Minecraft {mc}. {best} will be used instead.",
                        display(loader)
                    ),
                ))
            }
            Err(e) => Err(e),
        }
    }

    /// Files that would run outside the game: programs and scripts, and jar files that are not mods. Downloaded
    /// items are checked the same way as the pack's own files, whatever folder they go to.
    pub fn programs(pack: &Value, res: &Value) -> Vec<String> {
        let ov = || {
            pack["overrides"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|o| o["path"].as_str())
        };
        let items = || {
            res["items"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|i| i["path"].as_str())
        };
        let mut exe: Vec<String> = ov()
            .filter(|p| is_executable_name(p))
            .map(String::from)
            .collect();
        exe.extend(items().filter(|p| is_executable_name(p)).map(String::from));
        // a program file hidden among the game's own files, or a jar outside mods/ (in any case)
        exe.extend(
            ov().filter(|p| is_loose_jar(p) && !is_executable_name(p))
                .map(String::from),
        );
        exe.extend(items().filter(|p| is_loose_jar(p)).map(String::from));
        exe
    }

    pub fn review(&self, handle: &str) -> VxResult<Value> {
        let Parsed { pack, res, entry } = self.parsed(handle)?;
        let exe = Self::programs(&pack, &res);
        let (_, loader_note) = self.loader_version(&pack)?;
        let skipped = res["skipped"].as_array().cloned().unwrap_or_default();
        let items = res["items"].as_array().cloned().unwrap_or_default();
        let mut problems: Vec<Value> = vec![];
        if !skipped.is_empty() {
            problems.push(json!({"level": "warning", "code": "skipped", "message": format!("{} cannot be installed automatically.", plural(skipped.len(), "file", "files"))}));
        }
        if !exe.is_empty() {
            problems.push(json!({"level": "warning", "code": "programs", "message": format!("The pack ships {} that run outside the game.", plural(exe.len(), "program or script file", "program or script files"))}));
        }
        if !loader_note.is_empty() {
            problems.push(json!({"level": "warning", "code": "loader", "message": loader_note}));
        }
        for n in pack["notes"].as_array().into_iter().flatten() {
            problems.push(json!({"level": "info", "code": "note", "message": n}));
        }
        let ov: Vec<Value> = pack["overrides"].as_array().cloned().unwrap_or_default();
        let ov_bytes: u64 = ov.iter().filter_map(|o| o["size"].as_u64()).sum();
        let required = items.iter().filter(|i| i["optional"] != true).count();
        let origin = &entry.origin;
        let from_file = origin["source"].as_str().unwrap_or("file") == "file";
        let loader = pack["loader"].as_str().unwrap_or("");
        Ok(
            json!({"handle": handle, "kind": "modpack", "args": [], "jvm_args": "", "launch_commands": [], "needs_version": false,
            "total_files": required + ov.len(), "total_bytes": res["bytes"].as_u64().unwrap_or(0) + ov_bytes,
            "format": pack["format"], "name": pack["name"], "version": pack["version"], "summary": pack["summary"], "author": pack["author"],
            "mc_version": pack["mc_version"], "loader": pack["loader"], "loader_label": if loader.is_empty() { "Vanilla" } else { display(loader) },
            "loader_version": pack["loader_version"],
            "source": origin.get("source").cloned().unwrap_or(json!("file")),
            "source_name": if from_file { json!(entry.name) } else { origin.get("title").cloned().unwrap_or(json!("")) },
            "files": required, "download_bytes": res["bytes"], "hosts": res["hosts"],
            "optional": items.iter().filter(|i| i["optional"] == true).map(|i| json!({"path": i["path"], "title": i["title"], "size": i["file"]["size"]})).collect::<Vec<_>>(),
            "skipped": skipped.iter().take(200).collect::<Vec<_>>(), "server_only": res["server_only"],
            "overrides": {"files": ov.len(), "bytes": ov_bytes, "jars": ov.iter().filter(|o| o["path"].as_str().is_some_and(|p| p.to_lowercase().ends_with(".jar"))).count()},
            "programs": exe.iter().take(MAX_SHOWN).collect::<Vec<_>>(), "program_count": exe.len(), "problems": problems}),
        )
    }

    // --- overrides ---
    /// Unpack the pack's own files into `stage` (checked, size-capped). Returns them with their sha1.
    pub fn stage_overrides(
        &self,
        archive: &Path,
        overrides: &[Value],
        stage: &Path,
        task: &Task,
        span: (f64, f64),
    ) -> VxResult<Vec<Value>> {
        let mut zip = open_zip(archive).map_err(|e| {
            VxError::validation(format!("Could not unpack the modpack: {}", e.message))
        })?;
        let infos = check_zip(&mut zip, &ZipLimits::default())?;
        let by_name: std::collections::HashMap<&str, _> =
            infos.iter().map(|i| (i.raw_name.as_str(), i)).collect();
        let mut out = vec![];
        for (n, o) in overrides.iter().enumerate() {
            if n % 50 == 0 {
                task.check_cancelled()?;
                task.update(
                    Some(span.0 + (span.1 - span.0) * n as f64 / overrides.len().max(1) as f64),
                    Some("Unpacking the pack's own files"),
                    None,
                );
            }
            let member = o["member"].as_str().unwrap_or("");
            let info = by_name.get(member).ok_or_else(|| {
                VxError::validation(format!("Could not unpack the modpack: '{member}'"))
            })?;
            let dest = stage.join(n.to_string());
            let sha1 = extract_member(&mut zip, info, &dest, MAX_MEMBER_BYTES)?;
            let mut staged = o.clone();
            staged["staged"] = json!(dest.to_string_lossy());
            staged["sha1"] = json!(sha1);
            out.push(staged);
        }
        Ok(out)
    }

    /// Move staged override files into the game folder. A `change` keeps the old copies so they can be undone.
    pub fn merge_overrides(
        &self,
        instance_id: &str,
        staged: &[Value],
        mut change: Option<&mut Change>,
    ) -> VxResult<usize> {
        let game = self.instances.game_dir(instance_id)?;
        let mut count = 0;
        for o in staged {
            let path = o["path"].as_str().unwrap_or("");
            let final_path = inside(&game, path)?;
            let fs = |e: std::io::Error| VxError::fs(format!("Could not write {path}: {e}"));
            if let Some(c) = change.as_deref_mut() {
                c.save(path)?;
                // recorded before the move, so a failed move still lets undo remove the half-placed file
                c.added.push(path.to_string());
            }
            if let Some(p) = final_path.parent() {
                std::fs::create_dir_all(p).map_err(fs)?;
            }
            // temp name then rename: `final_path` is never half-written (see content::apply::move_file)
            crate::content::apply::move_file(
                Path::new(o["staged"].as_str().unwrap_or("")),
                &final_path,
            )
            .map_err(fs)?;
            count += 1;
        }
        Ok(count)
    }

    // --- install as a new instance ---
    /// Check the choices and create the instance. The returned job does the (slow) work and removes the instance
    /// again if it fails or is cancelled.
    pub fn prepare_install(
        self: &Arc<Self>,
        handle: &str,
        options: &Map<String, Value>,
    ) -> VxResult<(Value, Job)> {
        let Parsed { pack, res, entry } = self.parsed(handle)?;
        let items = res["items"].as_array().cloned().unwrap_or_default();
        let optional: HashSet<&str> = items
            .iter()
            .filter(|i| i["optional"] == true)
            .filter_map(|i| i["path"].as_str())
            .collect();
        let chosen: HashSet<String> = options
            .get("optional")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|p| optional.contains(p))
            .map(String::from)
            .collect();
        let flag = |k: &str| options.get(k) == Some(&json!(true));
        if res["skipped"].as_array().is_some_and(|s| !s.is_empty()) && !flag("accept_skipped") {
            return Err(VxError::validation("Some files in this pack cannot be installed automatically. Confirm to install without them.").with_details(json!({"needs": "accept_skipped"})));
        }
        if !Self::programs(&pack, &res).is_empty() && !flag("accept_programs") {
            return Err(VxError::validation(
                "This pack contains programs or scripts. Confirm that you trust it first.",
            )
            .with_details(json!({"needs": "accept_programs"})));
        }
        let picked: Vec<Value> = items
            .iter()
            .filter(|i| i["optional"] != true || chosen.contains(i["path"].as_str().unwrap_or("")))
            .cloned()
            .collect();
        let (version, _) = self.loader_version(&pack)?;
        let name = options
            .get("name")
            .filter(|v| vx_core::bridge::truthy(v))
            .cloned()
            .unwrap_or_else(|| pack["name"].clone());
        let instance = self.instances.create(CreateSpec {
            name: &name,
            mc_version: pack["mc_version"].as_str().unwrap_or(""),
            memory_mb: &json!(vx_game::instances::DEFAULT_MEMORY),
            kind: "vanilla",
            loader: pack["loader"].as_str().unwrap_or(""),
            loader_version: &version,
            channel: "nightly",
            fast: false,
        })?;
        let iid = instance["id"].as_str().unwrap_or("").to_string();
        let (me, handle) = (self.clone(), handle.to_string());
        let job: Job = Box::new(move |task| {
            let stage = me.paths.tmp_dir().join(format!(
                "modpack-{}",
                &uuid::Uuid::new_v4().simple().to_string()[..10]
            ));
            let r = (|| -> VxResult<Value> {
                let game = me.instances.game_dir(&iid)?;
                let staged = me.stage_overrides(
                    &entry.path,
                    pack["overrides"].as_array().map_or(&[][..], |v| v),
                    &stage,
                    task,
                    (0.02, 0.12),
                )?;
                me.merge_overrides(&iid, &staged, None)?;
                me.applier
                    .apply(&iid, &plans(&picked), task, "", None, (0.12, 0.97))?;
                write_record(
                    &game,
                    &pack,
                    &entry.origin,
                    &picked,
                    &staged,
                    &chosen,
                    &version,
                )?;
                task.update(
                    Some(1.0),
                    Some(&format!(
                        "Installed {}",
                        pack["name"].as_str().unwrap_or("")
                    )),
                    None,
                );
                if let Some(a) = &me.audit {
                    a.record(
                        "import",
                        &[
                            ("kind", json!("modpack")),
                            ("label", pack["name"].clone()),
                            ("instance", json!(iid)),
                            ("files", json!(picked.len() + staged.len())),
                            (
                                "source",
                                entry.origin.get("source").cloned().unwrap_or(json!("file")),
                            ),
                        ],
                    );
                }
                Ok(json!({"instance_id": iid}))
            })();
            if r.is_err() && me.instances.delete(&iid).is_err() {
                tracing::warn!("Could not remove the unfinished instance {iid}");
            }
            let _ = std::fs::remove_dir_all(&stage);
            me.files.drop_handle(&handle);
            r
        });
        Ok((instance, job))
    }

    // --- installed pack ---
    pub fn info(&self, instance_id: &str) -> VxResult<Value> {
        self.instances.get(instance_id)?;
        Ok(view(
            read_record(&self.instances.game_dir(instance_id)?).as_ref(),
        ))
    }

    // --- updates (modpack_update.py) ---
    fn installed(&self, instance_id: &str) -> VxResult<(Value, Value)> {
        let instance = self.instances.get(instance_id)?;
        if instance["type"] == "horizon" {
            return Err(VxError::validation(
                "Horizon instances do not use modpacks from Modrinth or CurseForge.",
            ));
        }
        let record = read_record(&self.instances.game_dir(instance_id)?).ok_or_else(|| {
            VxError::validation("This instance was not installed from a modpack.")
        })?;
        let src = record["source"].as_str().unwrap_or("");
        if !(src == "modrinth" || src == "curseforge")
            || record["project_id"].as_str().is_none_or(str::is_empty)
        {
            return Err(VxError::validation("This pack was installed from a file, so it cannot be updated automatically. Install the newer file as a new instance."));
        }
        Ok((instance, record))
    }

    pub fn check_update(&self, instance_id: &str) -> VxResult<Value> {
        let (_, record) = self.installed(instance_id)?;
        let versions = self.content.versions(
            record["source"].as_str().unwrap_or(""),
            record["project_id"].as_str().unwrap_or(""),
            "modpack",
            "",
            "",
            true,
        )?;
        let ready: Vec<&Value> = versions
            .iter()
            .filter(|v| v["downloadable"] == true)
            .collect();
        let latest = ready
            .iter()
            .find(|v| v["channel"] == "release")
            .or(ready.first())
            .copied();
        let cur = &record["version_id"];
        let mine = versions.iter().find(|v| &v["id"] == cur);
        let date = |v: &Value| v["date"].as_str().unwrap_or("").to_string();
        let newer =
            latest.is_some_and(|l| &l["id"] != cur && mine.is_none_or(|m| date(l) > date(m)));
        Ok(
            json!({"current": {"id": cur.as_str().unwrap_or(""), "version": record["pack_version"].as_str().unwrap_or("")},
            "latest": latest.map(|l| json!({"id": l["id"], "name": l["name"], "number": l["number"], "channel": l["channel"], "date": l["date"]})),
            "available": newer}),
        )
    }

    /// The checks and the download shared by the preview and the update: the new version's pack, its checked
    /// loader, the staged override files and the plan against what is installed. Nothing in the game folder changes.
    #[allow(clippy::too_many_arguments)]
    fn prepare_update(
        &self,
        version_id: &str,
        task: &Task,
        instance: &Value,
        record: &Value,
        game: &Path,
        handle: &str,
        stage: &Path,
    ) -> VxResult<Prepared> {
        self.run_fetch(
            handle,
            record["source"].as_str().unwrap_or(""),
            record["project_id"].as_str().unwrap_or(""),
            version_id,
            task,
            (0.0, 0.2),
        )?;
        task.update(Some(0.2), Some("Reading the new version"), None);
        let Parsed { pack, res, entry } = self.parsed(handle)?;
        let (loader, inst_loader) = (
            pack["loader"].as_str().unwrap_or(""),
            instance["loader"].as_str().unwrap_or(""),
        );
        if pack["mc_version"] != instance["mc_version"] || loader != inst_loader {
            let with = if loader.is_empty() {
                String::new()
            } else {
                format!(" with {}", title_case(loader))
            };
            return Err(VxError::validation(format!("That version needs Minecraft {}{with}. Install it as a new instance instead; this one keeps its worlds and settings.", pack["mc_version"].as_str().unwrap_or(""))));
        }
        let (version, _) = self.loader_version(&pack)?;
        let staged = self.stage_overrides(
            &entry.path,
            pack["overrides"].as_array().map_or(&[][..], |v| v),
            stage,
            task,
            (0.2, 0.3),
        )?;
        let items = res["items"].as_array().cloned().unwrap_or_default();
        let plan = plan_update(record, &items, &staged, game)?;
        Ok(Prepared {
            pack,
            res,
            entry,
            version,
            staged,
            plan,
        })
    }

    fn update_handle(&self, record: &Value, version_id: &str) -> VxResult<String> {
        let source = record["source"].as_str().unwrap_or("").to_string();
        let (pid, vid) = (
            check_ref(&record["project_id"], "project id")?,
            check_ref(&json!(version_id), "version id")?,
        );
        self.content.client(&source)?;
        let (handle, _) = self.files.new_with_origin(
            "modpack",
            json!({"source": source, "project_id": pid, "version_id": vid}),
        );
        Ok(handle)
    }

    fn scratch_dir(&self) -> std::path::PathBuf {
        self.paths.tmp_dir().join(format!(
            "modpack-{}",
            &uuid::Uuid::new_v4().simple().to_string()[..10]
        ))
    }

    /// What updating to `version_id` would change, for the person to confirm first. Downloads the pack like an
    /// update does, but changes nothing in the instance. The result is kept for `get_modpack_preview`.
    pub fn preview(&self, instance_id: &str, version_id: &str, task: &Task) -> VxResult<Value> {
        let (instance, record) = self.installed(instance_id)?;
        if record["version_id"] == version_id {
            return Err(VxError::validation(
                "The instance is already on that version.",
            ));
        }
        let game = self.instances.game_dir(instance_id)?;
        let handle = self.update_handle(&record, version_id)?;
        let stage = self.scratch_dir();
        let r = self.prepare_update(version_id, task, &instance, &record, &game, &handle, &stage);
        let _ = std::fs::remove_dir_all(&stage);
        self.files.drop_handle(&handle);
        let p = r?;
        let mut out = summarize(&p.plan);
        out["instance_id"] = json!(instance_id);
        out["version_id"] = json!(version_id);
        out["from_version"] = record["pack_version"].clone();
        out["to_version"] = p.pack["version"].clone();
        task.update(Some(1.0), Some(out["line"].as_str().unwrap_or("")), None);
        self.previews
            .lock()
            .unwrap()
            .insert(instance_id.to_string(), out.clone());
        Ok(out)
    }

    /// The last preview made for an instance, or null. Only the newest one is kept.
    pub fn last_preview(&self, instance_id: &str) -> Value {
        self.previews
            .lock()
            .unwrap()
            .get(instance_id)
            .cloned()
            .unwrap_or(Value::Null)
    }

    /// Move the instance to `version_id` of its pack (newer or older), as one undoable change.
    pub fn update(
        self: &Arc<Self>,
        instance_id: &str,
        version_id: &str,
        task: &Task,
    ) -> VxResult<Value> {
        if (self.is_active)(instance_id) {
            return Err(VxError::validation("Stop the game first"));
        }
        let (instance, record) = self.installed(instance_id)?;
        if record["version_id"] == version_id {
            return Err(VxError::validation(
                "The instance is already on that version.",
            ));
        }
        let game = self.instances.game_dir(instance_id)?;
        let handle = self.update_handle(&record, version_id)?;
        let stage = self.scratch_dir();
        let r = self.update_inner(
            instance_id,
            version_id,
            task,
            &instance,
            &record,
            &game,
            &handle,
            &stage,
        );
        let _ = std::fs::remove_dir_all(&stage);
        self.files.drop_handle(&handle);
        if r.is_ok() {
            self.previews.lock().unwrap().remove(instance_id);
        }
        r
    }

    #[allow(clippy::too_many_arguments)]
    fn update_inner(
        &self,
        instance_id: &str,
        version_id: &str,
        task: &Task,
        instance: &Value,
        record: &Value,
        game: &Path,
        handle: &str,
        stage: &Path,
    ) -> VxResult<Value> {
        let Prepared {
            pack,
            res,
            entry,
            version,
            staged,
            plan,
        } = self.prepare_update(version_id, task, instance, record, game, handle, stage)?;
        let loader = pack["loader"].as_str().unwrap_or("");
        let pack_version = pack["version"]
            .as_str()
            .filter(|v| !v.is_empty())
            .unwrap_or("a new version");
        let label = format!(
            "Updated {} to {pack_version}",
            pack["name"].as_str().unwrap_or("")
        );
        let mut change = self.content.snapshots.begin(instance_id, &label)?;
        change.save(RECORD)?; // first, so even a failure right away restores the old record
        change.added.push(RECORD.to_string());
        let arr = |k: &str| plan[k].as_array().cloned().unwrap_or_default();
        let old_loader = instance["loader"].as_str().unwrap_or("").to_string();
        let old_loader_version = instance["loader_version"]
            .as_str()
            .unwrap_or("")
            .to_string();
        let switch_loader =
            !loader.is_empty() && Some(version.as_str()) != instance["loader_version"].as_str();
        let switched = std::cell::Cell::new(false);
        let applied = (|| -> VxResult<()> {
            self.merge_overrides(instance_id, &arr("write"), Some(&mut change))?;
            self.applier.apply(
                instance_id,
                &plans(&arr("install")),
                task,
                "",
                Some(&mut change),
                (0.3, 0.9),
            )?;
            let remove: Vec<String> = arr("remove")
                .iter()
                .filter_map(|p| p.as_str().map(String::from))
                .collect();
            for path in &remove {
                change.save(path)?;
                let plain = inside(game, path)?;
                let _ = std::fs::remove_file(&plain);
                let _ = std::fs::remove_file(crate::content::store::with_disabled(&plain));
            }
            self.content.store.put(instance_id, &Map::new(), &remove)?;
            let dropped: Vec<String> = arr("remove_overrides")
                .iter()
                .filter_map(|p| p.as_str().map(String::from))
                .collect();
            prune::remove_files(&mut change, game, &dropped)?;
            let written: HashSet<String> = arr("write")
                .iter()
                .filter_map(|o| o["path"].as_str().map(String::from))
                .collect();
            let ov_old = record["overrides"].as_object().cloned().unwrap_or_default();
            let mut ov: Vec<Value> = staged
                .iter()
                .map(|o| {
                    let p = o["path"].as_str().unwrap_or("");
                    let sha = if written.contains(p) || !ov_old.contains_key(p) {
                        o["sha1"].clone()
                    } else {
                        ov_old[p].clone()
                    };
                    json!({"path": p, "sha1": sha})
                })
                .collect();
            ov.extend(arr("keep_overrides")); // edited by the player and not in the new pack: still theirs, still tracked
            let kept_items = arr("items");
            let chosen: HashSet<String> = kept_items
                .iter()
                .filter(|i| i["optional"] == true)
                .filter_map(|i| i["path"].as_str().map(String::from))
                .collect();
            write_record(
                game,
                &pack,
                &entry.origin,
                &kept_items,
                &ov,
                &chosen,
                &version,
            )?;
            // the loader goes before the history entry, so a failed switch is never recorded as a success
            if switch_loader {
                self.instances.set_loader(instance_id, loader, &version)?;
                switched.set(true);
            }
            change.commit(&[])
        })();
        if let Err(e) = applied {
            if switched.get() {
                // the loader was switched but the history entry was not written: put the old build back
                let _ = self
                    .instances
                    .set_loader(instance_id, &old_loader, &old_loader_version);
            }
            self.roll_back(instance_id, &change);
            return Err(e);
        }
        let (n_install, n_remove) = (
            arr("install").len(),
            arr("remove").len() + arr("remove_overrides").len(),
        );
        let kept = plan["kept_changed"].as_u64().unwrap_or(0)
            + plan["kept_overrides"].as_u64().unwrap_or(0);
        let manual = res["skipped"].as_array().map_or(0, Vec::len);
        let summary = format!(
            "{label}: {n_install} changed, {n_remove} removed{}{}",
            if kept > 0 {
                format!(", {kept} of your edits kept")
            } else {
                String::new()
            },
            if manual > 0 {
                format!(", {manual} need a manual download")
            } else {
                String::new()
            }
        );
        task.update(Some(1.0), Some(&summary), None);
        Ok(json!({"changed": n_install, "removed": n_remove, "kept": kept, "label": label}))
    }

    /// A half-applied update is undone so the instance is never left between two versions.
    fn roll_back(&self, instance_id: &str, change: &Change) {
        let r = change
            .commit(&[])
            .and_then(|_| self.content.snapshots.undo(instance_id, &change.id));
        if let Err(e) = r {
            tracing::warn!("Could not roll back the failed update: {}", e.message);
        }
    }
}

fn vx_core_str(v: &Value) -> String {
    crate::pystr(v)
}

fn title_case(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

/// A `.jar` that is not under `mods/`: it would load as a program, not as a mod.
fn is_loose_jar(path: &str) -> bool {
    path.to_lowercase().ends_with(".jar") && !path.starts_with("mods/")
}
