//! importers.py: bring instances over from other launchers. Sources are found, reviewed, then copied into a NEW instance.
//!
//! The UI only ever holds source ids. A folder path never comes back from the page; the one way in is the native picker.
//! An install needs a plan made by `review` for that id, so nothing is imported that was not on the review screen.
//! Libraries, assets and versions are never taken: the normal Mojang pipeline builds them at the first launch.

use crate::detect::{self, Detected};
use crate::formats::{chars, Mapped};
use crate::identify::HOST;
use crate::run::{Job, Prepare};
use crate::sources::{self, path_str, Places, Source};
use crate::tree::{self, SrcFile};
use regex::Regex;
use serde_json::{json, Map, Value};
use std::path::Path;
use std::sync::{Arc, LazyLock, Mutex};
use vx_content::content::modrinth::Modrinth;
use vx_content::content::store::ContentStore;
use vx_core::audit::AuditLog;
use vx_core::paths::Paths;
use vx_core::security::{resolve, risky_jvm_args};
use vx_core::{VxError, VxResult};
use vx_game::instances::{CreateSpec, Instances, DEFAULT_MEMORY};
use vx_game::launch::command::split_args;
use vx_game::launch::mojang::Mojang;
use vx_game::loaders::meta::{display, LOADERS};
use vx_game::loaders::Loaders;

pub const MAX_SOURCES: usize = 1000;
pub const DISK_MARGIN: i64 = 256 * 1024 * 1024;
pub const MAX_SHOWN: usize = 20;
pub const MAX_ARGS: usize = 4000;
const JAVA_NAMES: [&str; 4] = ["java", "javaw", "java.exe", "javaw.exe"];

pub static SAFE_VERSION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z0-9][A-Za-z0-9._+-]{0,63}$").unwrap());

fn loader_label(l: &str) -> &'static str {
    LOADERS
        .iter()
        .find(|(id, _)| *id == l)
        .map(|(_, n)| *n)
        .unwrap_or("")
}

fn known_loader(l: &str) -> bool {
    LOADERS.iter().any(|(id, _)| *id == l)
}

/// {path, ok, reason}: a Java path from another launcher. It runs with the user's rights, so it must be an absolute path
/// to a real program named java, and never a file that lives inside the folder being imported.
pub fn check_java(path: &str, source_root: Option<&Path>) -> Value {
    if path.is_empty() {
        return json!({"path": "", "ok": false, "reason": ""});
    }
    let p = Path::new(path);
    let name = p
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let reason = if !p.is_absolute() {
        "It is not a full path."
    } else if !JAVA_NAMES.contains(&name.as_str()) {
        "It does not point at a Java program."
    } else {
        let real = resolve(p);
        if !real.is_file() {
            "That file does not exist on this computer."
        } else if source_root.is_some_and(|r| real.starts_with(resolve(r))) {
            "It lives inside the folder being imported."
        } else {
            ""
        }
    };
    json!({"path": chars(path, 300), "ok": reason.is_empty(), "reason": reason})
}

pub fn public_source(s: &Source) -> Value {
    let m = &s.mapped;
    let loader = if known_loader(&m.loader) {
        m.loader.as_str()
    } else {
        ""
    };
    let mc = if !m.mc_version.is_empty() {
        m.mc_version.clone()
    } else if !m.latest.is_empty() {
        format!("latest {}", m.latest)
    } else {
        String::new()
    };
    json!({"id": s.id, "kind": s.kind, "launcher": s.launcher, "name": s.name, "path": chars(&s.root.as_deref().map(path_str).unwrap_or_default(), 400),
        "mc_version": mc, "loader": loader, "loader_label": loader_label(loader), "loader_version": if loader.is_empty() { "" } else { &m.loader_version },
        "unsupported": m.unsupported.iter().take(4).collect::<Vec<_>>(), "problem": s.problem})
}

#[derive(Clone)]
struct Plan {
    files: Vec<SrcFile>,
    args_ok: bool,
}

#[derive(Clone)]
struct Entry {
    src: Source,
    plan: Option<Plan>,
    review: Option<Value>,
}

/// free bytes on the disk holding a path
pub type FreeBytes = Box<dyn Fn(&Path) -> Option<u64> + Send + Sync>;

pub struct Importers {
    pub paths: Arc<Paths>,
    pub instances: Arc<Instances>,
    pub mojang: Arc<Mojang>,
    pub store: Arc<ContentStore>,
    pub modrinth: Arc<Modrinth>,
    pub loaders: Option<Arc<Loaders>>,
    pub places: Box<dyn Fn() -> Places + Send + Sync>,
    pub prepare: Option<Prepare>,
    /// free bytes on the disk holding a path (replaceable in tests)
    pub free_bytes: FreeBytes,
    pub audit: Option<Arc<AuditLog>>,
    sources: Mutex<Vec<Entry>>,
}

impl Importers {
    pub fn new(
        paths: Arc<Paths>,
        instances: Arc<Instances>,
        mojang: Arc<Mojang>,
        store: Arc<ContentStore>,
        modrinth: Arc<Modrinth>,
        loaders: Option<Arc<Loaders>>,
    ) -> Self {
        Self {
            paths,
            instances,
            mojang,
            store,
            modrinth,
            loaders,
            places: Box::new(sources::system_candidates),
            prepare: None,
            free_bytes: Box::new(|p| vx_content::disk_usage(p).map(|(f, _)| f)),
            audit: None,
            sources: Mutex::new(vec![]),
        }
    }

    fn remember(&self, found: Vec<Source>) -> Vec<Source> {
        let own = resolve(&self.paths.root);
        let mut held = self.sources.lock().unwrap();
        let mut out = vec![];
        for s in found {
            if s.root
                .as_deref()
                .is_some_and(|r| resolve(r).starts_with(&own))
            {
                continue; // VortexMC's own instances are not a source
            }
            let kept = held
                .iter()
                .find(|e| e.src.id == s.id)
                .filter(|e| e.plan.is_some() && e.src.root == s.root)
                .cloned();
            let entry = Entry {
                src: s.clone(),
                plan: kept.as_ref().and_then(|k| k.plan.clone()),
                review: kept.and_then(|k| k.review),
            };
            match held.iter_mut().find(|e| e.src.id == s.id) {
                Some(slot) => *slot = entry,
                None => held.push(entry),
            }
            out.push(s);
        }
        while held.len() > MAX_SOURCES {
            held.remove(0);
        }
        out
    }

    /// What is on this computer in the standard places. Metadata only: no folder is walked.
    pub fn sources(&self) -> Value {
        let found = self.remember(sources::detect(&(self.places)()));
        json!({"sources": found.iter().map(public_source).collect::<Vec<_>>()})
    }

    /// A folder from the native picker: whatever it turns out to hold.
    pub fn add_folder(&self, folder: &Path) -> VxResult<Value> {
        if !folder.is_dir() {
            return Err(VxError::validation("That folder is not available."));
        }
        let found = self.remember(sources::classify(&resolve(folder), ""));
        if found.is_empty() {
            return Err(VxError::validation("No Minecraft data here: this folder has no instances, launcher profiles, mods, saves or options.txt."));
        }
        Ok(json!({"sources": found.iter().map(public_source).collect::<Vec<_>>()}))
    }

    fn entry(&self, id: &str) -> VxResult<Entry> {
        self.sources
            .lock()
            .unwrap()
            .iter()
            .find(|e| e.src.id == id)
            .cloned()
            .ok_or_else(|| VxError::not_found("That source is gone. Look for sources again."))
    }

    pub fn discard(&self, id: &str) {
        if let Some(e) = self
            .sources
            .lock()
            .unwrap()
            .iter_mut()
            .find(|e| e.src.id == id)
        {
            e.plan = None;
            e.review = None;
        }
    }

    /// Does this source hold a review the person has not confirmed? (test and bridge support)
    pub fn has_review(&self, id: &str) -> bool {
        self.sources
            .lock()
            .unwrap()
            .iter()
            .any(|e| e.src.id == id && e.plan.is_some())
    }

    /// (Minecraft version, why it cannot be used). Never a crash; offline only means "not checked yet".
    fn resolve_version(&self, m: &Mapped) -> (String, String) {
        let mut mc = m.mc_version.clone();
        let run = |mc: &mut String| -> VxResult<Option<String>> {
            if !m.latest.is_empty() {
                let v = self.mojang.list_versions(false)?;
                *mc = v["latest"][&m.latest].as_str().unwrap_or("").to_string();
            }
            if !mc.is_empty() && !SAFE_VERSION.is_match(mc) {
                return Ok(Some(
                    "The source names a Minecraft version that cannot be used.".into(),
                ));
            }
            if !mc.is_empty() {
                self.mojang.entry(mc)?;
            }
            Ok(None)
        };
        match run(&mut mc) {
            Ok(Some(why)) => (String::new(), why),
            Ok(None) => (mc, String::new()),
            Err(e) if e.is_network() => (mc, String::new()),
            Err(e) => (
                mc,
                format!("{} VortexMC cannot install this version.", e.message),
            ),
        }
    }

    /// Loader and Minecraft version from the mods themselves, for what the launcher did not write down.
    fn detect(&self, root: &Path, files: &[SrcFile], m: &Mapped) -> Detected {
        let mut releases: Vec<String> = vec![];
        if m.mc_version.is_empty() && m.latest.is_empty() {
            if let Ok(v) = self.mojang.list_versions(false) {
                releases = v["versions"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|x| x["type"] == "release")
                    .filter_map(|x| x["id"].as_str().map(String::from))
                    .collect();
            }
        }
        detect::detect(root, files, m, &releases, &|p| {
            vx_content::mods::meta::read_mod(p)
        })
    }

    /// (version, a note). The stated version if the loader has it, otherwise its recommended one. Offline: no version yet.
    fn loader_version(&self, loader: &str, mc: &str, stated: &str) -> VxResult<(String, String)> {
        let Some(loaders) = self
            .loaders
            .as_ref()
            .filter(|_| !loader.is_empty() && !mc.is_empty())
        else {
            return Ok((stated.into(), String::new()));
        };
        let label = display(loader);
        let offline = format!("{label}'s version list could not be reached, so its version is chosen when you import.");
        match loaders.meta.resolve(loader, mc, stated) {
            Ok(r) => return Ok((r["version"].as_str().unwrap_or("").into(), String::new())),
            Err(e) if e.code == "not_found" => {}
            Err(e) if e.is_network() => return Ok((stated.into(), offline)),
            Err(e) => return Err(e),
        }
        match loaders.meta.resolve(loader, mc, "") {
            Ok(r) => Ok((r["version"].as_str().unwrap_or("").into(), String::new())),
            Err(e) if e.code == "not_found" => Ok((String::new(), format!("{label} has no version for Minecraft {mc}. Pick another loader or version below."))),
            Err(e) if e.is_network() => Ok((String::new(), offline)),
            Err(e) => Err(e),
        }
    }

    fn checked_loader_version(&self, loader: &str, mc: &str, version: &str) -> VxResult<String> {
        let label = display(loader);
        let Some(loaders) = &self.loaders else {
            if !SAFE_VERSION.is_match(version) {
                return Err(VxError::validation(format!(
                    "The source does not name a usable {label} version."
                )));
            }
            return Ok(version.into());
        };
        if !version.is_empty() && !SAFE_VERSION.is_match(version) {
            return Err(VxError::validation(format!(
                "{} is not a usable {label} version.",
                chars(version, 40)
            )));
        }
        match loaders.meta.resolve(loader, mc, version) {
            Ok(r) => Ok(r["version"].as_str().unwrap_or("").into()),
            Err(e) if e.code == "not_found" => Err(VxError::validation(e.message)),
            Err(e) if e.is_network() => Err(VxError::validation(format!(
                "{label}'s version list could not be reached. Check your connection and try again."
            ))),
            Err(e) => Err(e),
        }
    }

    /// Everything the review screen shows. Same shape as the zip review, plus what only a folder has. Nothing is copied
    /// and nothing under the instances folder is touched: the plan only lives in memory until the person confirms.
    pub fn review(&self, id: &str) -> VxResult<Value> {
        let s = self.entry(id)?.src;
        let Some(root_raw) = s.root.as_ref().filter(|_| s.problem.is_empty()) else {
            return Err(VxError::validation(if s.problem.is_empty() {
                "This source has no game files."
            } else {
                &s.problem
            }));
        };
        let root = resolve(root_raw);
        let mut m = s.mapped.clone();
        let tree = tree::scan(&root)?;
        if tree.files.is_empty() {
            return Err(VxError::validation(
                "This source has no mods, saves or settings to import.",
            ));
        }
        let files = tree.files.clone();
        let found = self.detect(&root, &files, &m);
        if !found.mc_version.is_empty() {
            m.mc_version = found.mc_version.clone();
        }
        if !found.loader.is_empty() {
            m.loader = found.loader.clone();
        }
        let (mc, blocked) = self.resolve_version(&m);
        let (loader_version, loader_note) = self.loader_version(
            &m.loader,
            &mc,
            if found.loader_from == "stated" {
                &m.loader_version
            } else {
                ""
            },
        )?;
        let programs: Vec<&str> = files
            .iter()
            .filter(|f| tree::is_program(&f.path))
            .map(|f| f.path.as_str())
            .collect();
        let jars = files.iter().filter(|f| tree::is_mod_jar(&f.path)).count();
        let (mut words, mut args_error) = (vec![], String::new());
        if !m.jvm_args.is_empty() {
            match split_args(&m.jvm_args) {
                Ok(w) => words = w,
                Err(_) => {
                    args_error = "Its JVM arguments cannot be read, so they are left out.".into()
                }
            }
        }
        let args_ok = !m.jvm_args.is_empty()
            && args_error.is_empty()
            && m.jvm_args.chars().count() <= MAX_ARGS;
        if !m.jvm_args.is_empty() && !args_ok && args_error.is_empty() {
            args_error = "Its JVM arguments are too long, so they are left out.".into();
        }
        let java = check_java(&m.java_path, Some(&root));
        let loader = if known_loader(&m.loader) {
            m.loader.clone()
        } else {
            String::new()
        };
        let note = |level: &str, message: String| json!({"level": level, "code": "note", "message": message});
        let mut problems = vec![];
        if !loader_note.is_empty() {
            problems.push(note("warning", loader_note));
        }
        for label in &m.unsupported {
            problems.push(note("warning", format!("It uses {label}, which VortexMC does not support. It imports without it, and mods made for it will not load.")));
        }
        if !m.commands.is_empty() {
            problems.push(note(
                "info",
                "It runs commands before or after the game. VortexMC never runs them.".into(),
            ));
        }
        if !args_error.is_empty() {
            problems.push(note("warning", args_error));
        }
        if loader.is_empty() && jars > 0 {
            problems.push(note("info", "VortexMC could not tell which loader these mods need. Choose one below, or the mods will not load.".into()));
        }
        if s.kind == "lunar" {
            problems.push(note("info", "Lunar Client's own built-in mods are part of Lunar and are not brought over; only the extra mods in this folder are.".into()));
        }
        if !tree.links.is_empty() {
            problems.push(note(
                "warning",
                format!(
                    "{} linked items are left out: links are never followed.",
                    tree.links.len()
                ),
            ));
        }
        if tree.secrets > 0 {
            problems.push(note(
                "info",
                "Files that look like sign-in data were left out and not opened.".into(),
            ));
        }
        if !tree.odd.is_empty() {
            problems.push(note(
                "info",
                format!(
                    "{} items cannot be imported (unusual names or special files).",
                    tree.odd.len()
                ),
            ));
        }
        problems.push(note("info", "Libraries, assets and game versions are not copied: they download the first time you press Play. Accounts are never read.".into()));
        let free = (self.free_bytes)(&self.paths.root)
            .map(|f| f as i64)
            .unwrap_or(-1);
        let selected: i64 = tree
            .categories
            .iter()
            .filter(|c| c["on"] == true)
            .map(|c| c["bytes"].as_i64().unwrap_or(0))
            .sum();
        let total_bytes: u64 = files.iter().map(|f| f.size).sum();
        let review = json!({"handle": id, "kind": "instance", "format": "launcher", "launcher_kind": s.kind, "launcher": s.launcher, "name": s.name, "version": "",
            "summary": "", "author": "", "mc_version": mc, "needs_version": mc.is_empty() && blocked.is_empty(), "loader": loader, "loader_label": if loader.is_empty() { "Vanilla" } else { loader_label(&loader) },
            "loader_version": if loader.is_empty() { "" } else { &loader_version }, "loader_from": found.loader_from, "mc_from": found.mc_from,
            "detected": {"mods_read": found.mods_read, "counts": found.counts}, "can_choose": true, "source": "launcher", "source_name": s.launcher, "source_path": chars(&path_str(&root), 400),
            "files": 0, "download_bytes": 0, "hosts": [], "optional": [], "skipped": [], "server_only": 0,
            "overrides": {"files": files.len(), "bytes": total_bytes, "jars": jars}, "total_files": files.len(), "total_bytes": total_bytes,
            "programs": programs.iter().take(MAX_SHOWN).collect::<Vec<_>>(), "program_count": programs.len(),
            "args": risky_jvm_args(words.iter().map(String::as_str)), "jvm_args": if args_ok { &m.jvm_args } else { "" }, "launch_commands": m.commands.iter().map(|(n, v)| json!({"name": n, "value": v})).collect::<Vec<_>>(),
            "problems": problems, "categories": tree.categories, "left_out": tree.left_out, "links": tree.links.iter().take(MAX_SHOWN).collect::<Vec<_>>(), "link_count": tree.links.len(),
            "java": java, "memory_mb": if m.memory_mb != 0 { m.memory_mb } else { DEFAULT_MEMORY }, "memory_stated": m.memory_mb != 0, "width": m.width, "height": m.height,
            "disk": {"free": free, "margin": DISK_MARGIN, "ok": free < 0 || free >= selected + DISK_MARGIN},
            "identify": {"host": HOST, "mods": jars}, "blocked": blocked});
        let mut held = self.sources.lock().unwrap();
        if let Some(e) = held.iter_mut().find(|e| e.src.id == id) {
            e.src.root = Some(root);
            e.plan = Some(Plan { files, args_ok });
            e.review = Some(review.clone());
        }
        Ok(review)
    }

    fn chosen(plan: &Plan, review: &Value, wanted: Option<&Value>) -> VxResult<Vec<SrcFile>> {
        let cats = review["categories"].as_array().cloned().unwrap_or_default();
        let known: Vec<&str> = cats.iter().filter_map(|c| c["id"].as_str()).collect();
        let ids: Vec<String> = match wanted {
            None => cats
                .iter()
                .filter(|c| c["on"] == true)
                .filter_map(|c| c["id"].as_str().map(String::from))
                .collect(),
            Some(v) => v
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|x| x.as_str().map(String::from))
                .collect(),
        };
        if !ids.iter().all(|i| known.contains(&i.as_str())) {
            return Err(VxError::validation("Unknown import category"));
        }
        let files: Vec<SrcFile> = plan
            .files
            .iter()
            .filter(|f| ids.contains(&f.category))
            .cloned()
            .collect();
        if files.is_empty() {
            return Err(VxError::validation(
                "Choose at least one kind of file to import.",
            ));
        }
        Ok(files)
    }

    /// Validates everything, creates the NEW instance and returns it with the job that fills it. Nothing is created
    /// until a review exists, the person confirmed, and every check passed.
    pub fn prepare_install(
        self: &Arc<Self>,
        id: &str,
        options: &Map<String, Value>,
    ) -> VxResult<(Value, Job)> {
        let e = self.entry(id)?;
        let (Some(plan), Some(review)) = (e.plan.as_ref(), e.review.as_ref()) else {
            return Err(VxError::validation("Review this import first."));
        };
        if let Some(b) = review["blocked"].as_str().filter(|b| !b.is_empty()) {
            return Err(VxError::validation(b));
        }
        let flag = |k: &str| options.get(k).is_some_and(vx_core::bridge::truthy);
        if !flag("confirmed") {
            return Err(VxError::confirm_required("Confirm the import first.")
                .with_details(json!({"needs": "confirmed"})));
        }
        let files = Self::chosen(
            plan,
            review,
            options.get("categories").filter(|v| !v.is_null()),
        )?;
        if files.iter().any(|f| tree::is_program(&f.path)) && !flag("accept_programs") {
            return Err(VxError::validation(
                "This source contains programs or scripts. Confirm that you trust it first.",
            )
            .with_details(json!({"needs": "accept_programs"})));
        }
        let given = options
            .get("mc_version")
            .filter(|v| vx_core::bridge::truthy(v))
            .map(|v| vx_game::loaders::py_str(v).trim().to_string())
            .unwrap_or_default();
        let mc = if given.is_empty() {
            review["mc_version"].as_str().unwrap_or("").to_string()
        } else {
            given
        };
        if !SAFE_VERSION.is_match(&mc) {
            return Err(
                VxError::validation("Say which Minecraft version this instance uses")
                    .with_details(json!({"needs": "mc_version"})),
            );
        }
        self.mojang.entry(&mc)?; // an unknown version fails here, readably
        let (mut loader, mut lv) = (
            review["loader"].as_str().unwrap_or("").to_string(),
            review["loader_version"].as_str().unwrap_or("").to_string(),
        );
        if options.contains_key("loader") {
            // the person picked: "" is a real answer (vanilla)
            let pick = |k: &str| {
                options
                    .get(k)
                    .filter(|v| vx_core::bridge::truthy(v))
                    .map(vx_game::loaders::py_str)
                    .unwrap_or_default()
            };
            loader = pick("loader");
            lv = pick("loader_version");
            if !loader.is_empty() && !known_loader(&loader) {
                return Err(VxError::validation(
                    "That loader is not one VortexMC supports.",
                ));
            }
        } else if mc != review["mc_version"].as_str().unwrap_or("") {
            lv.clear();
        }
        if !loader.is_empty() {
            lv = self.checked_loader_version(&loader, &mc, &lv)?;
        }
        let need = files.iter().map(|f| f.size as i64).sum::<i64>() + DISK_MARGIN;
        if let Some(free) = (self.free_bytes)(&self.paths.root) {
            if (free as i64) < need {
                return Err(VxError::validation(
                    "There is not enough free disk space for this import.",
                )
                .with_details(json!({"needs": "disk", "free": free, "required": need})));
            }
        }
        let root = e.src.root.clone().unwrap_or_default();
        let java = if flag("use_java") {
            Some(check_java(
                review["java"]["path"].as_str().unwrap_or(""),
                Some(&root),
            ))
        } else {
            None
        };
        if let Some(j) = java.as_ref().filter(|j| j["ok"] != true) {
            return Err(VxError::validation(format!(
                "That Java path cannot be used. {}",
                j["reason"].as_str().unwrap_or("")
            )));
        }
        let name_opt = options
            .get("name")
            .filter(|v| vx_core::bridge::truthy(v))
            .cloned()
            .unwrap_or_else(|| review["name"].clone());
        let mut instance = self.instances.create(CreateSpec {
            name: &name_opt,
            mc_version: &mc,
            memory_mb: &review["memory_mb"],
            kind: "vanilla",
            loader: &loader,
            loader_version: &lv,
            channel: "nightly",
            fast: false,
        })?;
        let iid = instance["id"].as_str().unwrap_or("").to_string();
        let mut patch = Map::new();
        if review["width"].as_i64().unwrap_or(0) != 0 && review["height"].as_i64().unwrap_or(0) != 0
        {
            patch.insert("width".into(), review["width"].clone());
            patch.insert("height".into(), review["height"].clone());
        }
        if flag("use_args") && plan.args_ok {
            patch.insert("jvm_args".into(), json!(e.src.mapped.jvm_args));
        }
        if java.is_some() {
            patch.insert("java_path".into(), review["java"]["path"].clone());
        }
        if !patch.is_empty() {
            match self.instances.update(&iid, &patch) {
                Ok(v) => instance = v,
                Err(err) => {
                    let _ = self.instances.delete(&iid);
                    return Err(err);
                }
            }
        }
        if let Some(a) = &self.audit {
            for field in ["jvm_args", "java_path"] {
                if let Some(v) = patch.get(field).and_then(Value::as_str) {
                    let shown: String = if field == "java_path" {
                        v.rsplit(['/', '\\'])
                            .next()
                            .unwrap_or(v)
                            .chars()
                            .take(120)
                            .collect()
                    } else {
                        v.chars().take(120).collect()
                    };
                    let risky = field == "jvm_args"
                        && review["args"]
                            .as_array()
                            .is_some_and(|x| x.iter().any(|a| a["level"] == "red"));
                    a.record(
                        &format!("{field}_change"),
                        &[
                            ("instance", json!(iid)),
                            ("value", json!(shown)),
                            ("risky", json!(risky)),
                        ],
                    );
                }
            }
        }
        let job = Job {
            paths: self.paths.clone(),
            instances: self.instances.clone(),
            kind: e.src.kind.clone(),
            root,
            instance: instance.clone(),
            files,
            identify: flag("identify"),
            move_files: flag("move"),
            use_args: flag("use_args"),
            use_java: flag("use_java"),
            modrinth: Some(self.modrinth.clone()),
            store: Some(self.store.clone()),
            audit: self.audit.clone(),
            prepare: if flag("prepare") {
                self.prepare.clone()
            } else {
                None
            },
        };
        Ok((instance, job))
    }

    /// The review is done with whatever way the import ended: the plan is forgotten.
    pub fn finish(&self, id: &str) {
        self.discard(id);
    }
}
