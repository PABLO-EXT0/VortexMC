//! api_modpacks.py: pick or download, review, install as a new instance, update, export. The page only ever holds a
//! handle for an archive and an instance id; it never supplies a file path or a download URL.

use crate::services::ContentServices;
use serde_json::{json, Map, Value};
use std::sync::Arc;
use vx_core::bridge::{require_dict, Args, Registry};
use vx_core::{VxError, VxResult};

pub const METHODS: &[&str] = &[
    "pick_modpack_file",
    "fetch_modpack",
    "review_modpack",
    "discard_modpack",
    "install_modpack",
    "get_modpack_info",
    "check_modpack_update",
    "preview_modpack_update",
    "get_modpack_preview",
    "update_modpack",
    "preview_modpack_export",
    "export_modpack",
];
const MAX_OPTIONAL: usize = 500;

fn text(d: &Map<String, Value>, key: &str, n: usize) -> VxResult<String> {
    match d.get(key) {
        None => Ok(String::new()),
        Some(Value::String(s)) if s.chars().count() <= n => Ok(s.trim().to_string()),
        _ => Err(VxError::validation(format!(
            "{key} must be text of up to {n} characters"
        ))),
    }
}

fn export_options(options: &Value) -> VxResult<Value> {
    // The page sends null when it has no options to set: export with the defaults.
    let empty = json!({});
    let o = require_dict(if options.is_null() { &empty } else { options }, "options")?;
    Ok(
        json!({"format": o.get("format").cloned().unwrap_or(json!("mrpack")), "name": text(&o, "name", 64)?, "version": text(&o, "version", 32)?,
        "summary": text(&o, "summary", 300)?, "author": text(&o, "author", 64)?,
        "include_other": o.get("include_other") == Some(&json!(true)), "include_configs": o.get("include_configs") != Some(&json!(false))}),
    )
}

pub fn clean_install_options(options: &Value) -> VxResult<Map<String, Value>> {
    let o = require_dict(options, "options")?;
    let optional = match o.get("optional") {
        None => json!([]),
        Some(Value::Array(l)) if l.len() <= MAX_OPTIONAL && l.iter().all(Value::is_string) => {
            Value::Array(l.clone())
        }
        _ => return Err(VxError::validation("optional must be a list of file paths")),
    };
    let mut clean = Map::new();
    clean.insert("name".into(), json!(text(&o, "name", 64)?));
    clean.insert("optional".into(), optional);
    clean.insert(
        "accept_skipped".into(),
        json!(o.get("accept_skipped") == Some(&json!(true))),
    );
    clean.insert(
        "accept_programs".into(),
        json!(o.get("accept_programs") == Some(&json!(true))),
    );
    Ok(clean)
}

pub fn register(reg: &mut Registry, s: &Arc<ContentServices>) {
    macro_rules! add {
        ($name:literal, |$s:ident, $a:ident| $body:expr) => {{
            let $s = s.clone();
            reg.add($name, move |$a: &Args| -> VxResult<Value> { $body });
        }};
    }
    add!("pick_modpack_file", |s, _a| {
        let Some(pick) = s.pick_modpack.lock().unwrap().clone() else {
            return Err(VxError::validation(
                "Choosing a file is not available here.",
            ));
        };
        match pick()? {
            Some(file) => s.modpacks.pick(&file),
            None => Ok(Value::Null),
        }
    });
    add!("fetch_modpack", |s, a| {
        let (source, pid, vid) = (
            a.str_max(0, "source", 16)?,
            a.str_max(1, "project_id", 64)?,
            a.str_max(2, "version_id", 64)?,
        );
        let (handle, job) = s.modpacks.fetch(&source, &pid, &vid)?;
        let task = s.ctx.tasks.start("Downloading the modpack", true, job);
        Ok(json!({"handle": handle, "task": task.to_value()}))
    });
    add!("review_modpack", |s, a| s
        .modpacks
        .review(&a.str_max(0, "handle", 32)?));
    add!("discard_modpack", |s, a| {
        s.modpacks.discard(&a.str_max(0, "handle", 32)?)?;
        Ok(json!(true))
    });
    add!("install_modpack", |s, a| {
        let handle = a.str_max(0, "handle", 32)?;
        let clean = clean_install_options(a.get(1))?;
        let (instance, job) = s.modpacks.prepare_install(&handle, &clean)?;
        let iid = instance["id"].as_str().unwrap_or("").to_string();
        let name = instance["name"].as_str().unwrap_or("").to_string();
        let task = s.ctx.tasks.try_start_instance(
            iid,
            &name,
            &format!("Installing {name}"),
            true,
            None,
            job,
        )?;
        let mut view = instance.clone();
        view["state"] = json!(s
            .launch
            .launcher
            .state(instance["id"].as_str().unwrap_or("")));
        Ok(json!({"instance": view, "task": task.to_value()}))
    });
    add!("get_modpack_info", |s, a| s.modpacks.info(&a.str_max(
        0,
        "instance_id",
        64
    )?));
    add!("check_modpack_update", |s, a| s
        .modpacks
        .check_update(&a.str_max(0, "instance_id", 64)?));
    add!("preview_modpack_update", |s, a| {
        let (iid, vid) = (
            a.str_max(0, "instance_id", 64)?,
            a.str_max(1, "version_id", 64)?,
        );
        let name = s.launch.instances.get(&iid)?["name"]
            .as_str()
            .unwrap_or("")
            .to_string();
        let m = s.modpacks.clone();
        Ok(s.ctx
            .tasks
            .try_start_instance(
                iid.clone(),
                &name,
                "Checking what changes",
                true,
                None,
                move |t| m.preview(&iid, &vid, t),
            )?
            .to_value())
    });
    add!("get_modpack_preview", |s, a| Ok(s
        .modpacks
        .last_preview(&a.str_max(0, "instance_id", 64)?)));
    add!("update_modpack", |s, a| {
        let (iid, vid) = (
            a.str_max(0, "instance_id", 64)?,
            a.str_max(1, "version_id", 64)?,
        );
        let name = s.launch.instances.get(&iid)?["name"]
            .as_str()
            .unwrap_or("")
            .to_string();
        let m = s.modpacks.clone();
        Ok(s.ctx
            .tasks
            .try_start_instance(
                iid.clone(),
                &name,
                &format!("Updating {name}"),
                true,
                None,
                move |t| m.update(&iid, &vid, t),
            )?
            .to_value())
    });
    add!("preview_modpack_export", |s, a| {
        let iid = a.str_max(0, "instance_id", 64)?;
        s.exporter.preview(&iid, &export_options(a.get(1))?)
    });
    add!("export_modpack", |s, a| {
        let (iid, opts) = (a.str_max(0, "instance_id", 64)?, export_options(a.get(1))?);
        let name = s.launch.instances.get(&iid)?["name"]
            .as_str()
            .unwrap_or("")
            .to_string();
        let s2 = s.clone();
        Ok(s.ctx
            .tasks
            .try_start_instance(
                iid.clone(),
                &name,
                &format!("Exporting {name}"),
                true,
                None,
                move |t| s2.exporter.write(&iid, &opts, t),
            )?
            .to_value())
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_without_options_uses_the_defaults() {
        let o = export_options(&Value::Null).unwrap();
        assert_eq!(o["format"], json!("mrpack"));
        assert_eq!(o["include_configs"], json!(true));
        assert!(export_options(&json!("nope")).is_err());
    }
}
