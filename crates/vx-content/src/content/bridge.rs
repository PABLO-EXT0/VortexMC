//! Bridge methods of api_content.py (Discover) and api_mods.py (the mod manager).

use super::types::{check_kind, page_host_ok, SLUG, SORTS, SOURCES};
use crate::mods::checks;
use crate::services::ContentServices;
use serde_json::{json, Map, Value};
use std::sync::Arc;
use vx_core::bridge::{require_dict, require_int, require_str, Args, Registry};
use vx_core::security::external_host;
use vx_core::{VxError, VxResult};
use vx_game::loaders::meta::{check_id, LOADERS};

/// Registered for the native UI only: neither the Python app nor the web UI has them.
pub const NATIVE_ONLY: &[&str] = &[
    "duplicate_instance",
    "clear_instance_cover",
    "pick_instance_cover",
    "list_datapacks",
    "remove_datapack",
    "apply_crash_fix",
    "find_duplicate_mods",
    "get_modpack_preview",
    "keep_newest_mods",
    "preview_modpack_update",
    "retry_failed_downloads",
    "open_screenshot",
    "repair_broken_instance",
    "remove_broken_instance",
    "clear_read_notifications",
];

pub const METHODS: &[&str] = &[
    "search_content",
    "list_content_categories",
    "list_content_versions",
    "plan_content_install",
    "install_content",
    "list_installed_content",
    "list_instance_worlds",
    "open_content_page",
    "packs_view",
    "list_datapacks",
    "remove_datapack",
    "pack_thumbnail",
    "set_pack_enabled",
    "reorder_packs",
    "remove_pack",
    "undo_pack_change",
    "set_active_shader",
    "check_pack_updates",
    "update_packs",
    "switch_pack_version",
    "add_pack_file",
    "add_pack_dropped",
    "save_shader_preset",
    "apply_shader_preset",
    "restore_shader_preset",
    "delete_shader_preset",
    "shader_engine_offer",
    "install_shader_engine",
    "list_mods",
    "set_mod_enabled",
    "remove_mod",
    "undo_mod_change",
    "check_mod_updates",
    "update_mods",
    "switch_mod_version",
    "find_duplicate_mods",
    "keep_newest_mods",
];

const QUERY_MAX: usize = 100;
const MAX_DROP_TEXT: usize = 128 * 1024 * 1024 * 4 / 3 + 8; // larger packs go through the file picker

fn pack_kind(v: &Value) -> VxResult<String> {
    match v.as_str() {
        Some(k @ ("resourcepack" | "shader")) => Ok(k.to_string()),
        _ => Err(VxError::validation("kind must be resourcepack or shader")),
    }
}

fn text(p: &Map<String, Value>, key: &str, default: &str, max_len: usize) -> VxResult<String> {
    match p.get(key) {
        None => Ok(default.to_string()),
        Some(Value::String(s)) if s.chars().count() <= max_len => Ok(s.trim().to_string()),
        _ => Err(VxError::validation(format!(
            "{key} must be text of up to {max_len} characters"
        ))),
    }
}

fn version(p: &Map<String, Value>, key: &str) -> VxResult<String> {
    let v = text(p, key, "", 64)?;
    if !v.is_empty() && check_id(&json!(v), key).is_err() {
        return Err(VxError::validation(format!("Bad {key}")));
    }
    Ok(v)
}

fn known_loader(l: &str) -> VxResult<()> {
    if !l.is_empty() && !LOADERS.iter().any(|(k, _)| *k == l) {
        return Err(VxError::validation(format!("Unknown loader: {l}")));
    }
    Ok(())
}

pub fn register(reg: &mut Registry, s: &Arc<ContentServices>) {
    macro_rules! add {
        ($name:literal, |$s:ident, $a:ident| $body:expr) => {{
            let $s = s.clone();
            reg.add($name, move |$a: &Args| -> VxResult<Value> { $body });
        }};
    }
    add!("search_content", |s, a| {
        let p = a.dict(0, "params")?;
        let sources: Vec<String> = match p.get("sources") {
            None => SOURCES.iter().map(|s| s.to_string()).collect(),
            Some(Value::Array(l))
                if l.iter()
                    .all(|x| x.as_str().is_some_and(|x| SOURCES.contains(&x))) =>
            {
                l.iter().map(|x| x.as_str().unwrap().to_string()).collect()
            }
            _ => {
                return Err(VxError::validation(
                    "sources must be a list of modrinth and/or curseforge",
                ))
            }
        };
        let loader = text(&p, "loader", "", 64)?;
        known_loader(&loader)?;
        let category = text(&p, "category", "", 64)?;
        if !category.is_empty() && !SLUG.is_match(&category) {
            return Err(VxError::validation("Bad category"));
        }
        let sort = text(&p, "sort", "relevance", 64)?;
        if !SORTS.contains(&sort.as_str()) {
            return Err(VxError::validation(format!("Unknown sort order: {sort}")));
        }
        let kind = check_kind(p.get("kind").unwrap_or(&json!("mod")))?;
        let query = text(&p, "query", "", QUERY_MAX)?;
        let mc = version(&p, "mc_version")?;
        let page = require_int(p.get("page").unwrap_or(&json!(0)), "page", 0, 200)?;
        let mut result = s.content.search(&super::SearchArgs {
            query: &query,
            kind: &kind,
            sources: &sources,
            mc: &mc,
            loader: &loader,
            category: &category,
            sort: &sort,
            page,
            show_incompatible: p.get("show_incompatible") == Some(&json!(true)),
        })?;
        if let Some(instance_id) = p
            .get("instance_id")
            .and_then(Value::as_str)
            .filter(|x| !x.is_empty())
        {
            s.launch.instances.get(instance_id)?;
            if let Some(hits) = result["hits"].as_array_mut() {
                let tasks = s.ctx.tasks.list();
                for hit in hits {
                    // owned copies: `hit` is mutated below while these are still used
                    let source = hit["source"].as_str().unwrap_or("").to_owned();
                    let project = hit["project_id"].as_str().unwrap_or("").to_owned();
                    hit["installed"] = json!(s
                        .content
                        .store
                        .find(instance_id, &source, &project)
                        .is_ok_and(|found| found.is_some()));
                    hit["installing"] = json!(tasks.iter().any(|t| t["state"] == "running"
                        && t["public"]["discover_install"] == true
                        && t["public"]["instance_id"] == instance_id
                        && t["public"]["source"] == source
                        && t["public"]["project_id"] == project));
                }
            }
        }
        Ok(result)
    });
    add!("list_content_categories", |s, a| Ok(json!(s
        .content
        .categories(&check_kind(a.get(0))?)?)));
    add!("list_content_versions", |s, a| {
        let source = a.str_max(0, "source", 16)?;
        let loader = a.get(4).as_str().unwrap_or("").to_string();
        known_loader(&loader)?;
        let kind = check_kind(a.get(2))?;
        let mc = version(
            &[("v".to_string(), a.get(3).clone())].into_iter().collect(),
            "v",
        )?;
        let project = crate::pystr(a.get(1));
        Ok(json!(s.content.versions(
            &source,
            &project,
            &kind,
            &mc,
            &loader,
            a.get(5) == &json!(true)
        )?))
    });
    fn install_args(a: &Args) -> VxResult<(String, String, String, String, String, String)> {
        require_str(a.get(1), "source", 16, false)?;
        if !a.get(4).is_string() || !a.get(5).is_string() {
            return Err(VxError::validation("version_id and world must be text"));
        }
        Ok((
            a.str_max(0, "instance_id", 64)?,
            a.get(1).as_str().unwrap().to_string(),
            crate::pystr(a.get(2)),
            check_kind(a.get(3))?,
            a.get(4).as_str().unwrap().to_string(),
            a.get(5).as_str().unwrap().chars().take(128).collect(),
        ))
    }
    add!("plan_content_install", |s, a| {
        let (i, src, pid, kind, vid, world) = install_args(a)?;
        let anyway = a.get(6) == &json!(true);
        s.content
            .plan_with(&i, &src, &pid, &kind, &vid, &world, anyway)
    });
    let st = s.clone();
    reg.add("install_content", move |a: &Args| {
        let (i, src, pid, kind, vid, world) = install_args(a)?;
        let name = st.launch.instances.get(&i)?["name"]
            .as_str()
            .unwrap_or("")
            .to_string();
        let (s2, force) = (st.clone(), a.get(6) == &json!(true));
        let anyway = a.get(7) == &json!(true);
        let (source_tag, project_tag, instance_tag) = (src.clone(), pid.clone(), i.clone());
        Ok(st
            .ctx
            .tasks
            .try_start_instance(i.clone(), &name, &format!("Adding to {name}"), true, None, move |t| {
                t.set_public(json!({"discover_install":true,"source":source_tag,"project_id":project_tag,"instance_id":instance_tag}));
                s2.content
                    .install_with(&i, &src, &pid, &kind, &vid, &world, force, t, "", anyway)
            })?
            .to_value())
    });
    add!("list_installed_content", |s, a| {
        let id = a.str_max(0, "instance_id", 64)?;
        s.launch.instances.get(&id)?;
        Ok(json!(s.content.store.listing(&id)?))
    });
    add!("list_instance_worlds", |s, a| {
        let id = a.str_max(0, "instance_id", 64)?;
        s.launch.instances.get(&id)?;
        Ok(json!(s.content.store.worlds(&id)?))
    });
    add!("open_content_page", |s, a| {
        let url = a.str_max(0, "url", 500)?;
        let known = page_host_ok(&json!(url));
        let mut host = String::new();
        if !known {
            host = external_host(&url)?;
            if a.get(1) != &json!(true) {
                return Err(VxError::confirm_required(format!(
                    "This opens {host} in your browser, a site VortexMC does not know."
                ))
                .with_details(json!({"host": host})));
            }
        }
        vx_core::osutil::open_url(&url)?;
        if !known {
            s.audit
                .record("open_external_url", &[("host", json!(host))]);
        }
        Ok(json!(true))
    });

    // --- api_packs.py (the parts ported so far: lists, order, enabling, removal, active shader) ---
    add!("packs_view", |s, a| {
        let iid = a.str_max(0, "instance_id", 64)?;
        let mut view = s.packs.view(&iid)?;
        // Each resource and shader row gets its cached picture on disk (pack.png or a shader logo), like a mod row.
        for key in ["resource", "shader"] {
            for row in view[key].as_array_mut().into_iter().flatten() {
                let rel = row["id"].as_str().unwrap_or("").to_string();
                let icon_path = s
                    .mod_icons
                    .served_pack(&iid, &rel)
                    .map(|(path, _)| path.to_string_lossy().into_owned())
                    .unwrap_or_default();
                row["icon_path"] = json!(icon_path);
            }
        }
        Ok(view)
    });
    // data packs live in a world's folder (no Python counterpart)
    add!("list_datapacks", |s, a| Ok(json!(s
        .content
        .store
        .datapacks(&a.str_max(0, "instance_id", 64)?)?)));
    add!("remove_datapack", |s, a| {
        let iid = a.str_max(0, "instance_id", 64)?;
        let (world, file) = (a.str_max(1, "world", 255)?, a.str_max(2, "file", 255)?);
        if s.is_active(&iid) {
            return Err(VxError::validation(
                "Stop the game before removing data packs.",
            ));
        }
        s.guard_op(&iid, true, || {
            let path = s.content.store.datapack(&iid, &world, &file)?;
            s.trash.put("file", &path, &file, &iid, None)
        })
    });
    add!("pack_thumbnail", |s, a| s.pack_scan.thumbnail(
        &a.str_max(0, "instance_id", 64)?,
        &json!(a.str_max(1, "pack", 275)?)
    ));
    add!("set_pack_enabled", |s, a| {
        let on = match a.get(2) {
            Value::Bool(b) => *b,
            _ => return Err(VxError::validation("enabled must be true or false")),
        };
        let iid = a.str_max(0, "instance_id", 64)?;
        let pack = a.str_max(1, "pack", 275)?;
        Ok(json!(s.guard_op(&iid, false, || s.packs.set_enabled(
            &iid,
            &json!(pack),
            on
        ))?))
    });
    add!("reorder_packs", |s, a| {
        let iid = a.str_max(0, "instance_id", 64)?;
        let ids: Vec<String> = match a.get(1) {
            Value::Array(l) if l.len() <= 1000 && l.iter().all(Value::is_string) => {
                l.iter().map(|x| x.as_str().unwrap().to_string()).collect()
            }
            _ => return Err(VxError::validation("packs must be a list of pack ids")),
        };
        s.guard_op(&iid, false, || s.packs.reorder(&iid, &ids))?;
        Ok(json!(true))
    });
    add!("remove_pack", |s, a| {
        let iid = a.str_max(0, "instance_id", 64)?;
        let pack = json!(a.str_max(1, "pack", 275)?);
        Ok(json!(
            s.guard_op(&iid, true, || s.packs.remove(&iid, &pack))?
        ))
    });
    add!("undo_pack_change", |s, a| {
        let iid = a.str_max(0, "instance_id", 64)?;
        let change = a.str_max(1, "change_id", 48)?;
        Ok(json!(
            s.guard_op(&iid, true, || s.packs.undo(&iid, &change))?
        ))
    });
    add!("set_active_shader", |s, a| {
        let iid = a.str_max(0, "instance_id", 64)?;
        let pack = require_str(a.get(1), "pack", 275, true)?;
        Ok(json!(s.guard_op(&iid, true, || s
            .packs
            .set_active_shader(&iid, &pack))?))
    });

    // --- api_packs.py: updates, adding files, shader presets ---
    add!("check_pack_updates", |s, a| s
        .pack_updates
        .check(&a.str_max(0, "instance_id", 64)?));
    add!("update_packs", |s, a| {
        let ids: Vec<String> = match a.get(1) {
            Value::Null => vec![],
            Value::Array(l) if l.len() <= 1000 && l.iter().all(Value::is_string) => {
                l.iter().map(|x| x.as_str().unwrap().to_string()).collect()
            }
            _ => return Err(VxError::validation("packs must be a list of pack ids")),
        };
        let iid = a.str_max(0, "instance_id", 64)?;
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
                &format!("Updating packs in {name}"),
                true,
                None,
                move |t| s2.pack_updates.update(&iid, &ids, t),
            )?
            .to_value())
    });
    add!("switch_pack_version", |s, a| {
        let (iid, pack) = (a.str_max(0, "instance_id", 64)?, a.str_max(1, "pack", 275)?);
        let vid = a.str_max(2, "version_id", 64)?;
        let name = s.launch.instances.get(&iid)?["name"]
            .as_str()
            .unwrap_or("")
            .to_string();
        let force = a.get(3) == &json!(true);
        let s2 = s.clone();
        Ok(s.ctx
            .tasks
            .try_start_instance(
                iid.clone(),
                &name,
                &format!("Changing version in {name}"),
                true,
                Some(&|i: &str| s.is_active(i)),
                move |t| s2.pack_updates.switch(&iid, &pack, &vid, force, t),
            )?
            .to_value())
    });
    add!("add_pack_file", |s, a| {
        let iid = a.str_max(0, "instance_id", 64)?;
        let kind = pack_kind(a.get(1))?;
        s.launch.instances.get(&iid)?;
        let Some(pick) = s.pick_pack.lock().unwrap().clone() else {
            return Err(VxError::validation(
                "Choosing a file is not available here.",
            ));
        };
        match pick(&kind)? {
            Some(path) => {
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                s.guard_op(&iid, true, || s.pack_install.add(&iid, &kind, &path, &name))
            }
            None => Ok(Value::Null),
        }
    });
    add!("add_pack_dropped", |s, a| {
        let iid = a.str_max(0, "instance_id", 64)?;
        let kind = pack_kind(a.get(1))?;
        let name = a.str_max(2, "name", 255)?;
        let data = match a.get(3) {
            Value::String(d) if d.len() <= MAX_DROP_TEXT => d.clone(),
            _ => {
                return Err(VxError::validation(
                    "Dropped packs can be 128 MiB at most. Use Add file for a larger one.",
                ))
            }
        };
        use base64::Engine;
        let raw = base64::engine::general_purpose::STANDARD
            .decode(data.as_bytes())
            .map_err(|_| VxError::validation("The file could not be read"))?;
        let work = s.ctx.paths.tmp_dir().join(format!(
            "content-drop-{}",
            &uuid::Uuid::new_v4().simple().to_string()[..8]
        ));
        std::fs::create_dir_all(&work).map_err(|e| VxError::fs(e.to_string()))?;
        let suffix = std::path::Path::new(&name.replace('\\', "/"))
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy().to_lowercase()))
            .unwrap_or_default();
        let path = work.join(format!(
            "dropped{}",
            if suffix == ".zip" || suffix == ".hshader" {
                suffix.as_str()
            } else {
                ""
            }
        )); // the name decides nothing else
        let r = std::fs::write(&path, raw)
            .map_err(|e| VxError::fs(e.to_string()))
            .and_then(|_| s.guard_op(&iid, true, || s.pack_install.add(&iid, &kind, &path, &name)));
        let _ = std::fs::remove_dir_all(&work);
        r
    });
    add!("save_shader_preset", |s, a| {
        let iid = a.str_max(0, "instance_id", 64)?;
        let name = a.str_max(1, "name", 120)?;
        s.guard_op(&iid, false, || s.packs.save_preset(&iid, &name))
    });
    add!("apply_shader_preset", |s, a| {
        let iid = a.str_max(0, "instance_id", 64)?;
        let preset = a.str_max(1, "preset_id", 32)?;
        s.guard_op(&iid, true, || s.packs.apply_preset(&iid, &preset))
    });
    add!("restore_shader_preset", |s, a| {
        let iid = a.str_max(0, "instance_id", 64)?;
        s.guard_op(&iid, true, || s.packs.restore_preset(&iid))
    });
    add!("delete_shader_preset", |s, a| {
        let iid = a.str_max(0, "instance_id", 64)?;
        s.launch.instances.get(&iid)?; // Python looks the instance up before it checks the preset id
        let preset = a.str_max(1, "preset_id", 32)?;
        s.guard_op(&iid, false, || s.packs.delete_preset(&iid, &preset))?;
        Ok(json!(true))
    });
    add!("shader_engine_offer", |s, a| {
        let instance = s.launch.instances.get(&a.str_max(0, "instance_id", 64)?)?;
        let mut v = s.pack_updates.lookup(&instance)?;
        v["optifine_url"] = json!(crate::packs::updates::OPTIFINE_URL);
        Ok(v)
    });
    add!("install_shader_engine", |s, a| {
        let iid = a.str_max(0, "instance_id", 64)?;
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
                &format!("Adding Iris to {name}"),
                true,
                None,
                move |t| s2.pack_updates.install_engine(&iid, t),
            )?
            .to_value())
    });

    // --- api_mods.py ---
    add!("list_mods", |s, a| {
        let iid = a.str_max(0, "instance_id", 64)?;
        // Existing clients get the complete report. The native page already calls check_health.
        let mut data = s
            .mods
            .list_with_problems(&iid, a.get(1) != &Value::Bool(false))?;
        for row in data["mods"].as_array_mut().unwrap() {
            // The cached picture on disk (extracted from the jar once, then reused), for the UI to decode directly.
            let file = row["file"].as_str().unwrap_or("").to_string();
            let icon_path = s
                .mod_icons
                .served(&iid, &file)
                .map(|(path, _)| path.to_string_lossy().into_owned())
                .unwrap_or_default();
            row["icon_path"] = json!(icon_path);
        }
        Ok(data)
    });
    add!("set_mod_enabled", |s, a| {
        let enabled = match a.get(2) {
            Value::Bool(b) => *b,
            _ => return Err(VxError::validation("enabled must be true or false")),
        };
        let iid = a.str_max(0, "instance_id", 64)?;
        let path = json!(a.str_max(1, "path", 200)?);
        Ok(json!(s.guard_op(&iid, false, || s
            .mods
            .toggle(&iid, &path, enabled))?))
    });
    add!("remove_mod", |s, a| {
        let iid = a.str_max(0, "instance_id", 64)?;
        let path = json!(a.str_max(1, "path", 200)?);
        Ok(json!(s.guard_op(&iid, true, || s.mods.delete(&iid, &path))?))
    });
    add!("undo_mod_change", |s, a| {
        let iid = a.str_max(0, "instance_id", 64)?;
        let change = a.str_max(1, "change_id", 40)?;
        Ok(json!(s.guard_op(&iid, true, || s.mods.undo(&iid, &change))?))
    });
    add!("find_duplicate_mods", |s, a| {
        let groups = checks::find(&s.mods, &a.str_max(0, "instance_id", 64)?)?;
        Ok(json!({"groups": groups.iter().map(checks::DupGroup::to_value).collect::<Vec<_>>()}))
    });
    add!("keep_newest_mods", |s, a| {
        let iid = a.str_max(0, "instance_id", 64)?;
        s.guard_op(&iid, true, || checks::keep_newest(&s.mods, &iid))
    });
    add!("check_mod_updates", |s, a| s
        .mod_updates
        .check(&a.str_max(0, "instance_id", 64)?, &["mod"]));
    let st = s.clone();
    reg.add("update_mods", move |a: &Args| {
        let paths: Vec<String> = match a.get(1) {
            Value::Null => vec![],
            Value::Array(l) if l.len() <= 500 && l.iter().all(Value::is_string) => {
                l.iter().map(|x| x.as_str().unwrap().to_string()).collect()
            }
            _ => return Err(VxError::validation("paths must be a list of mod paths")),
        };
        let iid = a.str_max(0, "instance_id", 64)?;
        let name = st.launch.instances.get(&iid)?["name"]
            .as_str()
            .unwrap_or("")
            .to_string();
        let s2 = st.clone();
        Ok(st
            .ctx
            .tasks
            .try_start_instance(
                iid.clone(),
                &name,
                &format!("Updating mods in {name}"),
                true,
                None,
                move |t| s2.mod_updates.update(&iid, &paths, t),
            )?
            .to_value())
    });
    let st = s.clone();
    reg.add("switch_mod_version", move |a: &Args| {
        let iid = a.str_max(0, "instance_id", 64)?;
        let path = a.str_max(1, "path", 200)?;
        let vid = a.str_max(2, "version_id", 64)?;
        let entry = st
            .content
            .store
            .read(&iid)?
            .get(&path)
            .cloned()
            .filter(|e| vx_core::bridge::truthy(&e["project_id"]));
        let Some(entry) = entry else {
            return Err(VxError::validation(
                "Only mods installed through VortexMC can switch version",
            ));
        };
        st.mods.instance(&iid)?;
        let (source, project) = (
            entry["source"].as_str().unwrap_or("").to_string(),
            entry["project_id"].as_str().unwrap_or("").to_string(),
        );
        if a.get(3) != &json!(true) {
            // The install checks run inside the task, which keeps only the message of a failure. Check here, so the
            // confirmation comes back as this call's error with its problems, as the Change version picker needs.
            let plan = st.content.plan(&iid, &source, &project, "mod", &vid, "")?;
            let problems = plan["problems"].as_array().cloned().unwrap_or_default();
            let blocked = problems.iter().any(|p| p["level"] == "blocking");
            if !blocked && problems.iter().any(|p| p["level"] == "warning") {
                return Err(VxError::validation(super::facade::NEEDS_CONFIRMATION)
                    .with_details(json!({"problems": problems})));
            }
        }
        let title = entry["title"]
            .as_str()
            .filter(|t| !t.is_empty())
            .unwrap_or(&path)
            .to_string();
        let label = format!("Changed version of {title}");
        let (s2, force) = (st.clone(), a.get(3) == &json!(true));
        let name = st.launch.instances.get(&iid)?["name"]
            .as_str()
            .unwrap_or("")
            .to_string();
        Ok(st
            .ctx
            .tasks
            .try_start_instance(
                iid.clone(),
                &name,
                &format!("Changing version in {name}"),
                true,
                Some(&|i: &str| st.is_active(i)),
                move |t| {
                    s2.content
                        .install(&iid, &source, &project, "mod", &vid, "", force, t, &label)
                },
            )?
            .to_value())
    });
    let _ = require_dict;
}
