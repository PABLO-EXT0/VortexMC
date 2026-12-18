//! Bridge methods of api_import.py and the instance-zip methods of api_security.py. The page holds source ids and
//! handles and never sends a path.

use crate::files::PackFiles;
use crate::importers::Importers;
use crate::zipimport::InstanceImport;
use serde_json::{json, Map, Value};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use vx_content::services::ContentServices;
use vx_core::bridge::{require_dict, Args, Registry};
use vx_core::context::AppContext;
use vx_core::{VxError, VxResult};

pub const METHODS: &[&str] = &[
    "list_import_sources",
    "pick_import_folder",
    "review_source_import",
    "install_source_import",
    "discard_source_import",
    "pick_instance_zip",
    "review_instance_import",
    "install_instance_import",
];

const FLAGS: [&str; 7] = [
    "confirmed",
    "accept_programs",
    "use_args",
    "use_java",
    "identify",
    "move",
    "prepare",
];

/// A system dialog: chosen path, or None when cancelled.
pub type Picker = Arc<dyn Fn() -> VxResult<Option<PathBuf>> + Send + Sync>;

pub struct ImportServices {
    pub ctx: Arc<AppContext>,
    pub importers: Arc<Importers>,
    pub zip: Arc<InstanceImport>,
    pub files: Arc<PackFiles>,
    pub launcher: Arc<vx_game::launch::launcher::Launcher>,
    /// set by the shell once a window exists (Python's `_window`); without it a picker is "not available here"
    pub pick_folder: Mutex<Option<Picker>>,
    pub pick_zip: Mutex<Option<Picker>>,
}

impl ImportServices {
    pub fn new(
        ctx: &Arc<AppContext>,
        content: &Arc<ContentServices>,
        net: &Arc<vx_net::Net>,
    ) -> Arc<Self> {
        let paths = Arc::new(ctx.paths.clone());
        let launch = &content.launch;
        let files = content.pack_files.clone();
        let mut zip = InstanceImport::new(
            paths.clone(),
            launch.instances.clone(),
            launch.mojang.clone(),
            files.clone(),
        );
        zip.audit = Some(content.audit.clone());
        let mut importers = Importers::new(
            paths,
            launch.instances.clone(),
            launch.mojang.clone(),
            content.content.store.clone(),
            Arc::new(vx_content::content::modrinth::Modrinth::new(
                net.api_cache.clone(),
                vx_content::content::modrinth::API,
            )),
            Some(launch.loaders.clone()),
        );
        importers.audit = Some(content.audit.clone());
        // "download the game and its loader after the import" is Python's `prepare=self.repair.verify`
        let repair = Arc::new(vx_health::repair::Repair {
            instances: launch.instances.clone(),
            mojang: launch.mojang.clone(),
            loaders: launch.loaders.clone(),
            launcher: launch.launcher.clone(),
        });
        importers.prepare = Some(Arc::new(move |iid, sub| {
            repair.verify_span(iid, sub.task, (sub.lo, sub.hi))
        }));
        Arc::new(Self {
            ctx: ctx.clone(),
            importers: Arc::new(importers),
            zip: Arc::new(zip),
            files,
            launcher: launch.launcher.clone(),
            pick_folder: Mutex::new(None),
            pick_zip: Mutex::new(None),
        })
    }
}

fn text_field(o: &Map<String, Value>, key: &str) -> VxResult<String> {
    match o.get(key) {
        None => Ok(String::new()),
        Some(Value::String(s)) if s.chars().count() <= 64 => Ok(s.clone()),
        _ => Err(VxError::validation(format!(
            "{key} must be text of up to 64 characters"
        ))),
    }
}

/// api_import.install_source_import's option checks.
pub fn clean_source_options(options: &Value) -> VxResult<Map<String, Value>> {
    let o = require_dict(options, "options")?;
    let (name, mc) = (text_field(&o, "name")?, text_field(&o, "mc_version")?);
    let cats = match o.get("categories") {
        Some(Value::Array(c))
            if c.len() <= 16
                && c.iter()
                    .all(|x| x.as_str().is_some_and(|s| s.chars().count() <= 32)) =>
        {
            Value::Array(c.clone())
        }
        _ => {
            return Err(VxError::validation(
                "categories must be a short list of names",
            ))
        }
    };
    let mut clean = Map::new();
    clean.insert("name".into(), json!(name.trim()));
    clean.insert("mc_version".into(), json!(mc.trim()));
    clean.insert("categories".into(), cats);
    for k in FLAGS {
        clean.insert(k.into(), json!(o.get(k) == Some(&json!(true))));
    }
    if o.contains_key("loader") {
        // "" = vanilla, so "absent" and "empty" mean different things
        let (l, lv) = (text_field(&o, "loader")?, text_field(&o, "loader_version")?);
        clean.insert("loader".into(), json!(l));
        clean.insert("loader_version".into(), json!(lv));
    }
    Ok(clean)
}

/// api_security.install_instance_import's option checks.
pub fn clean_zip_options(options: &Value) -> VxResult<Map<String, Value>> {
    let o = require_dict(options, "options")?;
    let (name, mc) = (text_field(&o, "name")?, text_field(&o, "mc_version")?);
    let mut clean = Map::new();
    clean.insert("name".into(), json!(name.trim()));
    clean.insert("mc_version".into(), json!(mc.trim()));
    for k in ["accept_programs", "use_args"] {
        clean.insert(k.into(), json!(o.get(k) == Some(&json!(true))));
    }
    Ok(clean)
}

pub fn register(reg: &mut Registry, s: &Arc<ImportServices>) {
    macro_rules! add {
        ($name:literal, |$s:ident, $a:ident| $body:expr) => {{
            let $s = s.clone();
            reg.add($name, move |$a: &Args| -> VxResult<Value> { $body });
        }};
    }
    fn instance_view(s: &ImportServices, instance: &Value) -> Value {
        let mut v = instance.clone();
        v["state"] = json!(s.launcher.state(instance["id"].as_str().unwrap_or("")));
        v
    }
    add!("list_import_sources", |s, _a| Ok(s.importers.sources()));
    add!("pick_import_folder", |s, _a| {
        let Some(pick) = s.pick_folder.lock().unwrap().clone() else {
            return Err(VxError::validation(
                "Choosing a folder is not available here.",
            ));
        };
        match pick()? {
            Some(folder) => s.importers.add_folder(&folder),
            None => Ok(Value::Null),
        }
    });
    add!("review_source_import", |s, a| s
        .importers
        .review(&a.str_max(0, "source_id", 32)?));
    add!("install_source_import", |s, a| {
        let sid = a.str_max(0, "source_id", 32)?;
        let clean = clean_source_options(a.get(1))?;
        let (instance, job) = s.importers.prepare_install(&sid, &clean)?;
        let (iid, name) = (
            instance["id"].as_str().unwrap_or("").to_string(),
            instance["name"].as_str().unwrap_or("").to_string(),
        );
        let label = format!("Importing {name}");
        let s2 = s.clone();
        let task = s
            .ctx
            .tasks
            .try_start_instance(iid, &name, &label, true, None, move |t| {
                let r = job.run(t);
                s2.importers.finish(&sid);
                r
            })?;
        Ok(json!({"instance": instance_view(&s, &instance), "task": task.to_value()}))
    });
    add!("discard_source_import", |s, a| {
        s.importers.discard(&a.str_max(0, "source_id", 32)?);
        Ok(json!(true))
    });
    add!("pick_instance_zip", |s, _a| {
        let Some(pick) = s.pick_zip.lock().unwrap().clone() else {
            return Err(VxError::validation(
                "Choosing a file is not available here.",
            ));
        };
        match pick()? {
            Some(file) => s.files.from_disk(&file),
            None => Ok(Value::Null),
        }
    });
    add!("review_instance_import", |s, a| s
        .zip
        .review(&a.str_max(0, "handle", 32)?));
    add!("install_instance_import", |s, a| {
        let handle = a.str_max(0, "handle", 32)?;
        let clean = clean_zip_options(a.get(1))?;
        let (instance, job) = s.zip.prepare_install(&handle, &clean)?;
        let (iid, name) = (
            instance["id"].as_str().unwrap_or("").to_string(),
            instance["name"].as_str().unwrap_or("").to_string(),
        );
        let label = format!("Importing {name}");
        let task = s
            .ctx
            .tasks
            .try_start_instance(iid, &name, &label, true, None, job)?;
        Ok(json!({"instance": instance_view(&s, &instance), "task": task.to_value()}))
    });
}
