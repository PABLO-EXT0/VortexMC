//! Bridge methods of api_game.py (instances), api_worlds.py, api_world_transfer.py, api_media.py, api_feel.py (trash and
//! disk usage) and the notification and home-server methods of api_home.py.

use crate::services::ContentServices;
use serde_json::{json, Map, Value};
use std::path::PathBuf;
use std::sync::Arc;
use vx_core::bridge::{require_dict, require_int, require_str, Args, Registry};
use vx_core::security::redact_text;
use vx_core::{VxError, VxResult};
use vx_game::instances::{icons, risky, CreateSpec, HORIZON_MINECRAFT};

pub const METHODS: &[&str] = &[
    "list_instances",
    "get_instance",
    "create_instance",
    "duplicate_instance",
    "update_instance",
    "set_instance_icon",
    "upload_instance_icon",
    "clear_instance_cover",
    "instance_delete_info",
    "delete_instance",
    "repair_broken_instance",
    "remove_broken_instance",
    "open_instance_folder",
    "list_worlds",
    "open_world_folder",
    "world_delete_info",
    "delete_world",
    "backup_world",
    "backup_instance",
    "list_backups",
    "restore_backup",
    "delete_backup",
    "open_backups_folder",
    "plan_world_transfer",
    "start_world_transfer",
    "undo_world_transfer",
    "list_world_trash",
    "restore_world_trash",
    "purge_world_trash",
    "empty_world_trash",
    "list_screenshots",
    "screenshots_signature",
    "put_screenshot_thumb",
    "delete_screenshot",
    "delete_screenshots",
    "save_screenshot_as",
    "export_screenshots",
    "open_screenshots_folder",
    "open_screenshot",
    "list_servers",
    "add_server",
    "update_server",
    "remove_server",
    "ping_servers",
    "list_trash",
    "restore_trash",
    "purge_trash",
    "empty_trash",
    "get_storage_usage",
    "list_notifications",
    "mark_notification_read",
    "mark_all_notifications_read",
    "dismiss_notification",
    "clear_notifications",
    "clear_read_notifications",
    "list_home_servers",
    "add_home_server",
    "remove_home_server",
    "ping_home_servers",
];

fn text_or(v: &Value, d: &str) -> String {
    v.as_str().unwrap_or(d).to_string()
}

fn instance_view(s: &ContentServices, data: &Value) -> Value {
    let id = data["id"].as_str().unwrap_or("");
    let mut view = data.clone();
    view["state"] = json!(s.launch.launcher.state(id));
    let busy = s.ctx.tasks.busy_instance(id);
    view["downloading"] = json!(busy.is_some());
    view["busy_task"] = json!(busy);
    if let Ok(dir) = s.launch.instances.game_dir(id) {
        if let (Some(v), Value::Object(facts)) = (
            view.as_object_mut(),
            crate::instance_media::media_facts(&dir),
        ) {
            v.extend(facts);
        }
    }
    if data["icon"] == "custom" {
        view["icon_data"] = json!(s.launch.instances.icon_picture(id));
    }
    match s.launch.instances.cover_picture_path(id) {
        Some(p) => {
            view["cover"] = json!(p.to_string_lossy());
            view["cover_custom"] = json!(true);
        }
        None => view["cover_custom"] = json!(false),
    }
    if data["type"] == "horizon" {
        if let Some(f) = s.horizon_subtitle.get() {
            view["horizon_subtitle"] = json!(f(data));
        }
    }
    view
}

/// `pick_instance_cover`: the instance is checked first, then the shell's picker runs (`pick`), then the chosen picture
/// becomes the cover. Null when the player cancelled.
pub fn choose_cover(
    s: &ContentServices,
    iid: &str,
    pick: impl FnOnce() -> VxResult<Option<PathBuf>>,
) -> VxResult<Value> {
    s.launch.instances.get(iid)?;
    match pick()? {
        Some(path) => Ok(instance_view(
            s,
            &s.launch.instances.set_cover_picture(iid, &path)?,
        )),
        None => Ok(Value::Null),
    }
}

/// `_wid`: the instance id from the page, checked to exist.
fn wid(s: &ContentServices, a: &Args, i: usize) -> VxResult<String> {
    let id = a.str_max(i, "instance_id", 64)?;
    s.launch.instances.get(&id)?;
    Ok(id)
}

fn list_of(v: &Value, name: &str, limit: usize, max_len: usize) -> VxResult<Vec<String>> {
    match v.as_array() {
        Some(a) if !a.is_empty() && a.len() <= limit => a
            .iter()
            .map(|x| require_str(x, name, max_len, false))
            .collect(),
        _ => Err(VxError::validation(format!(
            "{name} must be a list of 1 to {limit} items"
        ))),
    }
}

fn options(v: &Value) -> VxResult<Value> {
    let empty = Value::Object(Map::new());
    let o = require_dict(if v.is_null() { &empty } else { v }, "options")?;
    let conflict = require_str(
        o.get("conflict").unwrap_or(&json!("rename")),
        "conflict",
        16,
        false,
    )?;
    for k in ["backup_first", "accept_risk"] {
        if o.get(k).is_some_and(|x| !x.is_boolean()) {
            return Err(VxError::validation(format!("{k} must be true or false")));
        }
    }
    Ok(
        json!({"conflict": conflict, "backup_first": o.get("backup_first") == Some(&json!(true)), "accept_risk": o.get("accept_risk") == Some(&json!(true))}),
    )
}

pub fn register(reg: &mut Registry, s: &Arc<ContentServices>) {
    crate::content::bridge::register(reg, s);
    macro_rules! add {
        ($name:literal, |$s:ident, $a:ident| $body:expr) => {{
            let $s = s.clone();
            reg.add($name, move |$a: &Args| -> VxResult<Value> { $body });
        }};
    }
    // a method that adds or removes files under the data folder: the cached storage report is forgotten after it
    macro_rules! changes {
        ($name:literal, |$s:ident, $a:ident| $body:expr) => {{
            let $s = s.clone();
            reg.add($name, move |$a: &Args| -> VxResult<Value> {
                let out = (|| -> VxResult<Value> { $body })();
                $s.storage_usage.invalidate();
                out
            });
        }};
    }
    // --- api_game.py: instances ---
    add!("list_instances", |s, _a| {
        let (found, broken) = s.launch.instances.list();
        Ok(
            json!({"instances": found.iter().map(|i| instance_view(&s, i)).collect::<Vec<_>>(), "broken": broken}),
        )
    });
    add!("get_instance", |s, a| Ok(instance_view(
        &s,
        &s.launch.instances.get(&a.str_max(0, "instance_id", 64)?)?
    )));
    changes!("create_instance", |s, a| {
        let spec = a.dict(0, "spec")?;
        let kind = spec.get("type").cloned().unwrap_or(json!("vanilla"));
        let truthy_or = |k: &str, d: Value| {
            spec.get(k)
                .filter(|v| vx_core::bridge::truthy(v))
                .cloned()
                .unwrap_or(d)
        };
        if kind == "horizon" {
            // phase 9 supplies the newest build's Minecraft version; until then the pinned label is used
            let name = truthy_or("name", json!("Horizon"));
            let channel = spec.get("channel").cloned().unwrap_or(json!("nightly"));
            let data = s.launch.instances.create(CreateSpec {
                name: &name,
                mc_version: HORIZON_MINECRAFT,
                memory_mb: &json!(4096),
                kind: "horizon",
                loader: "",
                loader_version: "",
                channel: channel.as_str().unwrap_or(""),
                fast: false,
            })?;
            return Ok(instance_view(&s, &data));
        }
        let version = require_str(
            spec.get("mc_version").unwrap_or(&Value::Null),
            "mc_version",
            64,
            false,
        )?;
        s.launch.mojang.entry(&version)?;
        let name = truthy_or("name", json!(version));
        let loader = text_or(&truthy_or("loader", json!("")), "");
        let mut build = String::new();
        if !loader.is_empty() {
            let l = vx_game::loaders::meta::check_loader(&json!(loader))?;
            let lv = text_or(&truthy_or("loader_version", json!("")), "");
            build = s.launch.loaders.meta.resolve(&l, &version, &lv)?["version"]
                .as_str()
                .unwrap_or("")
                .to_string();
        }
        let memory = spec.get("memory_mb").cloned().unwrap_or(json!(4096));
        let data = s.launch.instances.create(CreateSpec {
            name: &name,
            mc_version: &version,
            memory_mb: &memory,
            kind: "vanilla",
            loader: &loader,
            loader_version: &build,
            channel: "nightly",
            fast: false,
        })?;
        Ok(instance_view(&s, &data))
    });
    changes!("duplicate_instance", |s, a| {
        let iid = a.str_max(0, "instance_id", 64)?;
        let name = a.get(1).clone();
        // a copy of a running instance would catch its live files, so it waits for the game too
        let data = s.guard_op(&iid, true, || s.launch.instances.duplicate(&iid, &name))?;
        Ok(instance_view(&s, &data))
    });
    add!("update_instance", |s, a| {
        let iid = a.str_max(0, "instance_id", 64)?;
        let patch = a.dict(1, "patch")?;
        let current = s.launch.instances.get(&iid)?;
        let risks = risky::require_confirmed(&patch, &current, a.get(2) == &json!(true))?;
        if let (Some(v), Some(check)) = (patch.get("horizon_build"), s.horizon_build_check.get()) {
            check(&iid, v)?;
        }
        // a rename is a change to the instance's own folder record, so it waits for the busy lock like other work
        let data = if patch.contains_key("name") {
            s.guard_op(&iid, false, || s.launch.instances.update(&iid, &patch))?
        } else {
            s.launch.instances.update(&iid, &patch)?
        };
        for r in risks {
            if let Some(au) = &s.launch.launcher.audit {
                au.record(
                    &format!("{}_change", r["field"].as_str().unwrap_or("")),
                    &[
                        ("instance", json!(iid)),
                        (
                            "value",
                            json!(redact_text(r["value"].as_str().unwrap_or(""), &[])
                                .chars()
                                .take(120)
                                .collect::<String>()),
                        ),
                        ("risky", json!(r["level"] == "red")),
                    ],
                );
            }
        }
        Ok(instance_view(&s, &data))
    });
    add!("set_instance_icon", |s, a| {
        let iid = a.str_max(0, "instance_id", 64)?;
        let mut p = Map::new();
        p.insert("icon".into(), a.get(1).clone());
        Ok(instance_view(&s, &s.launch.instances.update(&iid, &p)?))
    });
    add!("clear_instance_cover", |s, a| {
        let iid = a.str_max(0, "instance_id", 64)?;
        Ok(instance_view(
            &s,
            &s.launch.instances.clear_cover_picture(&iid)?,
        ))
    });
    add!("upload_instance_icon", |s, a| {
        let iid = a.str_max(0, "instance_id", 64)?;
        Ok(instance_view(
            &s,
            &s.launch.instances.set_icon_picture(&iid, a.get(1))?,
        ))
    });
    add!("instance_delete_info", |s, a| s
        .removal
        .instance_info(&a.str_max(0, "instance_id", 64)?));
    changes!("delete_instance", |s, a| {
        let iid = a.str_max(0, "instance_id", 64)?;
        if s.is_active(&iid) {
            return Err(VxError::validation("Stop the game first"));
        }
        let mode = require_str(a.get(1), "mode", 16, false)?;
        s.guard_op(&iid, true, || s.removal.remove_instance(&iid, &mode))
    });
    changes!("repair_broken_instance", |s, a| {
        let folder = a.str_max(0, "folder", 255)?;
        Ok(instance_view(
            &s,
            &s.launch.instances.repair_broken(&folder)?,
        ))
    });
    changes!("remove_broken_instance", |s, a| {
        let folder = a.str_max(0, "folder", 255)?;
        s.removal.remove_broken_instance(&folder)
    });
    add!("open_instance_folder", |s, a| {
        let path = s
            .launch
            .instances
            .folder(&a.str_max(0, "instance_id", 64)?)?;
        vx_core::osutil::open_path(&path)?;
        Ok(json!(path.to_string_lossy()))
    });
    let _ = icons::CUSTOM;

    // --- api_worlds.py ---
    add!("list_worlds", |s, a| Ok(json!(s
        .worlds
        .list(&wid(&s, a, 0)?)?)));
    add!("open_world_folder", |s, a| {
        let path = s.worlds.path(&wid(&s, a, 0)?, a.get(1))?;
        vx_core::osutil::open_path(&path)?;
        Ok(json!(path.file_name().unwrap().to_string_lossy()))
    });
    add!("world_delete_info", |s, a| s
        .removal
        .world_info(&wid(&s, a, 0)?, a.get(1)));
    changes!("delete_world", |s, a| {
        let iid = wid(&s, a, 0)?;
        let mode = if a.get(2).is_null() {
            "trash".to_string()
        } else {
            require_str(a.get(2), "mode", 16, false)?
        };
        s.guard_op(&iid, true, || s.removal.remove_world(&iid, a.get(1), &mode))
    });
    let st = s.clone();
    reg.add("backup_world", move |a: &Args| {
        let iid = wid(&st, a, 0)?;
        let world = a.get(1).clone();
        let folder = st
            .worlds
            .path(&iid, &world)?
            .file_name()
            .unwrap()
            .to_string_lossy()
            .to_string();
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
                &format!("Backing up {folder}"),
                true,
                None,
                move |t| {
                    let r = s2.backups.create_world(&iid, &json!(folder), t);
                    s2.storage_usage.invalidate();
                    r
                },
            )?
            .to_value())
    });
    let st = s.clone();
    reg.add("backup_instance", move |a: &Args| {
        let iid = wid(&st, a, 0)?;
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
                &format!("Backing up {name}"),
                true,
                None,
                move |t| {
                    let r = s2.backups.create_instance(&iid, t);
                    s2.storage_usage.invalidate();
                    r
                },
            )?
            .to_value())
    });
    add!("list_backups", |s, a| Ok(json!(s
        .backups
        .list(&wid(&s, a, 0)?)?)));
    let st = s.clone();
    reg.add("restore_backup", move |a: &Args| {
        let iid = wid(&st, a, 0)?;
        let plan = st.backups.prepare_restore(&iid, &json!(a.str_max(1, "backup_id", 40)?))?;
        let (kind, name, new_id) = (plan.kind.clone(), plan.name.clone(), plan.new_id.clone());
        let s2 = st.clone();
        let game = |i: &str| st.is_active(i);
        let started = st.ctx.tasks.try_start_instance(iid.clone(), &name, &format!("Restoring {name}"), true, Some(&game), move |t| { let r = s2.backups.run_restore(&plan, t); s2.storage_usage.invalidate(); r?; Ok(Value::Null) });
        let task = match started {
            Ok(task) => task,
            Err(e) => {
                // The restore never started, so the copy prepared for it must not stay behind as an empty instance.
                if !new_id.is_empty() {
                    let _ = st.launch.instances.delete(&new_id);
                }
                return Err(e);
            }
        };
        Ok(json!({"kind": kind, "name": name, "new_instance_id": if new_id.is_empty() { Value::Null } else { json!(new_id) }, "task": task.to_value()}))
    });
    changes!("delete_backup", |s, a| {
        let iid = wid(&s, a, 0)?;
        let backup = json!(a.str_max(1, "backup_id", 40)?);
        s.guard_op(&iid, false, || s.backups.delete(&iid, &backup))?;
        Ok(json!(true))
    });
    add!("open_backups_folder", |s, a| {
        let folder = s.backups.folder(&wid(&s, a, 0)?)?;
        std::fs::create_dir_all(&folder)?;
        vx_core::osutil::open_path(&folder)?;
        Ok(json!(folder.to_string_lossy()))
    });

    // --- api_world_transfer.py ---
    add!("plan_world_transfer", |s, a| {
        let sid = a.str_max(0, "source_id", 64)?;
        let worlds = list_of(a.get(1), "worlds", 50, 200)?;
        let targets = list_of(a.get(2), "target_ids", 10, 64)?;
        let mode = if a.get(3).is_null() {
            "copy".to_string()
        } else {
            require_str(a.get(3), "mode", 8, false)?
        };
        s.world_transfer
            .plan(&sid, &json!(worlds), &json!(targets), &mode)
    });
    let st = s.clone();
    reg.add("start_world_transfer", move |a: &Args| {
        let sid = a.str_max(0, "source_id", 64)?;
        let names = json!(list_of(a.get(1), "worlds", 50, 200)?);
        let targets = json!(list_of(a.get(2), "target_ids", 10, 64)?);
        let mode = if a.get(3).is_null() {
            "copy".to_string()
        } else {
            require_str(a.get(3), "mode", 8, false)?
        };
        let opts = options(a.get(4))?;
        st.world_transfer.plan(&sid, &names, &targets, &mode)?; // refuse bad input now, not inside the task
        let n = names.as_array().unwrap().len();
        let label = format!(
            "{} {n} world{}",
            if mode == "copy" { "Copying" } else { "Moving" },
            if n != 1 { "s" } else { "" }
        );
        // a move changes the source and each target, so both must be stopped; a copy only writes to the targets
        let moving = mode == "move";
        let game = |i: &str| st.is_active(i);
        let game_check: Option<&dyn Fn(&str) -> bool> = if moving { Some(&game) } else { None };
        for target in targets
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            st.guard_op(target, moving, || Ok(()))?;
        }
        let source_name = st.launch.instances.get(&sid)?["name"]
            .as_str()
            .unwrap_or("")
            .to_string();
        let s2 = st.clone();
        Ok(st
            .ctx
            .tasks
            .try_start_instance(
                sid.clone(),
                &source_name,
                &label,
                true,
                game_check,
                move |t| {
                    let r = s2
                        .world_transfer
                        .run(&sid, &names, &targets, &mode, &opts, t);
                    s2.storage_usage.invalidate();
                    let r = r?;
                    t.set_public(r.clone());
                    Ok(r)
                },
            )?
            .to_value())
    });
    let st = s.clone();
    reg.add("undo_world_transfer", move |a: &Args| {
        let id = a.str_max(0, "undo_id", 24)?;
        let s2 = st.clone();
        Ok(st
            .ctx
            .tasks
            .start("Undoing the world transfer", false, move |t| {
                let r = s2.world_transfer.undo(&id, t);
                s2.storage_usage.invalidate();
                r
            })
            .to_value())
    });
    add!("list_world_trash", |s, _a| Ok(
        json!({"items": s.world_trash.list(), "stats": s.world_trash.stats()})
    ));
    changes!("restore_world_trash", |s, a| {
        let target = if a.get(1).is_null() {
            String::new()
        } else {
            require_str(a.get(1), "instance_id", 64, true)?
        };
        let mode = if a.get(2).is_null() {
            "ask".to_string()
        } else {
            require_str(a.get(2), "on_conflict", 8, false)?
        };
        if !["ask", "rename", "replace"].contains(&mode.as_str()) {
            return Err(VxError::validation(
                "on_conflict must be ask, rename or replace",
            ));
        }
        // the world goes back into the target (or its own instance), so that instance must be stopped and idle
        let item = json!(a.str_max(0, "item_id", 24)?);
        let owner = s
            .world_trash
            .list()
            .into_iter()
            .find(|i| i["id"] == item)
            .and_then(|i| i["instance_id"].as_str().map(str::to_string))
            .unwrap_or_default();
        let guarded = if target.is_empty() {
            owner
        } else {
            target.clone()
        };
        s.guard_op(&guarded, true, || {
            s.world_trash.restore(&item, &target, &mode)
        })
    });
    changes!("purge_world_trash", |s, a| Ok(json!(s
        .world_trash
        .purge(&list_of(a.get(0), "item_ids", 500, 24)?, "user")?)));
    changes!("empty_world_trash", |s, _a| Ok(json!(s
        .world_trash
        .empty()?)));

    // --- api_media.py ---
    fn shot_urls(s: &ContentServices, iid: &str, mut row: Value) -> Value {
        let token = s.shots_token.lock().unwrap().clone();
        if token.is_empty() {
            row["url"] = json!("");
            row["thumb_url"] = json!("");
        } else {
            let base = format!("/shots/{token}/{iid}/{}", row["id"].as_str().unwrap_or(""));
            row["thumb_url"] = json!(if row["thumb"] == true {
                format!("{base}.thumb")
            } else {
                String::new()
            });
            row["url"] = json!(base);
        }
        row
    }
    add!("list_screenshots", |s, a| {
        let iid = wid(&s, a, 0)?;
        let limit = if a.get(1).is_null() {
            0
        } else {
            require_int(a.get(1), "limit", 0, 5000)?
        };
        let folder = s.screenshots.folder(&iid)?;
        Ok(json!(s
            .screenshots
            .list(&iid, limit as usize)?
            .into_iter()
            .map(|r| {
                let mut row = shot_urls(&s, &iid, r);
                // The full-size file: the UI draws its thumbnail from it and opens it for View.
                row["path"] = json!(folder
                    .join(row["name"].as_str().unwrap_or(""))
                    .to_string_lossy());
                row
            })
            .collect::<Vec<_>>()))
    });
    add!("screenshots_signature", |s, a| Ok(json!(s
        .screenshots
        .signature(&wid(&s, a, 0)?)?)));
    add!("put_screenshot_thumb", |s, a| Ok(json!(s
        .screenshots
        .put_thumb(&wid(&s, a, 0)?, a.get(1), a.get(2))?)));
    changes!("delete_screenshot", |s, a| Ok(json!(s
        .screenshots
        .delete(&wid(&s, a, 0)?, a.get(1))?)));
    changes!("delete_screenshots", |s, a| Ok(json!(s
        .screenshots
        .delete_many(&wid(&s, a, 0)?, a.get(1))?)));
    fn save_dialog(
        s: &ContentServices,
        name: &str,
        kind: &str,
    ) -> VxResult<Option<std::path::PathBuf>> {
        match s.save_dialog.lock().unwrap().as_ref() {
            Some(d) => d(name, kind),
            None => Err(VxError::validation("Saving a file is not available here.")),
        }
    }
    add!("save_screenshot_as", |s, a| {
        let iid = wid(&s, a, 0)?;
        let path = s.screenshots.file(&iid, a.get(1))?;
        let ext = path
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy()))
            .unwrap_or_default();
        match save_dialog(
            &s,
            &path.file_name().unwrap().to_string_lossy(),
            &format!("Image (*{ext})"),
        )? {
            None => Ok(Value::Null),
            Some(t) => {
                s.screenshots.save_copy(&iid, a.get(1), &t)?;
                Ok(json!(true))
            }
        }
    });
    add!("export_screenshots", |s, a| {
        let iid = wid(&s, a, 0)?;
        match save_dialog(&s, "screenshots.zip", "Zip archive (*.zip)")? {
            None => Ok(Value::Null),
            Some(t) => Ok(json!(s.screenshots.export_zip(&iid, a.get(1), &t)?)),
        }
    });
    add!("open_screenshot", |s, a| {
        let path = s.screenshots.file(&wid(&s, a, 0)?, a.get(1))?;
        vx_core::osutil::open_path(&path)?;
        Ok(json!(path.to_string_lossy()))
    });
    add!("open_screenshots_folder", |s, a| {
        let folder = s.screenshots.folder(&wid(&s, a, 0)?)?;
        std::fs::create_dir_all(&folder)?;
        vx_core::osutil::open_path(&folder)?;
        Ok(json!(folder.to_string_lossy()))
    });
    add!("list_servers", |s, a| Ok(json!(s
        .servers
        .list(&wid(&s, a, 0)?)?)));
    add!("add_server", |s, a| Ok(json!(s.servers.add(
        &wid(&s, a, 0)?,
        a.get(1),
        a.get(2)
    )?)));
    add!("update_server", |s, a| {
        let iid = wid(&s, a, 0)?;
        Ok(json!(s.servers.update(
            &iid,
            require_int(a.get(1), "index", 0, 10_000)?,
            a.get(2),
            a.get(3)
        )?))
    });
    add!("remove_server", |s, a| {
        let iid = wid(&s, a, 0)?;
        Ok(json!(s.servers.remove(
            &iid,
            require_int(a.get(1), "index", 0, 10_000)?
        )?))
    });
    add!("ping_servers", |s, a| {
        let iid = wid(&s, a, 0)?;
        let idx: Option<Vec<i64>> = match a.get(1) {
            Value::Null => None,
            Value::Array(l) if l.len() <= 64 => Some(
                l.iter()
                    .map(|i| require_int(i, "index", 0, 10_000))
                    .collect::<VxResult<_>>()?,
            ),
            _ => return Err(VxError::validation("indices must be a short list")),
        };
        let mut out = Map::new();
        for (k, v) in s.servers.ping(&iid, idx.as_deref())? {
            out.insert(k.to_string(), v);
        }
        Ok(Value::Object(out))
    });

    // --- api_feel.py: trash and disk usage ---
    add!("list_trash", |s, _a| Ok(
        json!({"items": s.trash.list(), "stats": s.trash.stats()})
    ));
    changes!("restore_trash", |s, a| {
        let mode = if a.get(1).is_null() {
            "ask".to_string()
        } else {
            require_str(a.get(1), "on_conflict", 8, false)?
        };
        s.trash.restore(&json!(a.str_max(0, "item_id", 24)?), &mode)
    });
    changes!("purge_trash", |s, a| {
        s.trash.purge(&json!(a.str_max(0, "item_id", 24)?))?;
        Ok(json!(true))
    });
    changes!("empty_trash", |s, _a| Ok(json!(s.trash.empty()?)));
    add!("get_storage_usage", |s, a| Ok(s
        .storage_usage
        .cached(vx_core::bridge::truthy(a.get(0)))));

    // --- api_home.py: notifications and home servers ---
    add!("list_notifications", |s, _a| Ok(s.notifications.view()));
    add!("mark_notification_read", |s, a| {
        s.notifications
            .mark_read(&a.str_max(0, "notification_id", 64)?);
        Ok(s.notifications.view())
    });
    add!("mark_all_notifications_read", |s, _a| {
        s.notifications.mark_all_read();
        Ok(s.notifications.view())
    });
    add!("dismiss_notification", |s, a| {
        s.notifications
            .dismiss(&a.str_max(0, "notification_id", 64)?);
        Ok(s.notifications.view())
    });
    add!("clear_notifications", |s, _a| {
        s.notifications.clear();
        Ok(s.notifications.view())
    });
    add!("clear_read_notifications", |s, _a| {
        s.notifications.clear_read();
        Ok(s.notifications.view())
    });
    add!("list_home_servers", |s, _a| Ok(json!(s
        .home_servers
        .list())));
    add!("add_home_server", |s, a| Ok(json!(s
        .home_servers
        .add(a.get(0), a.get(1))?)));
    add!("remove_home_server", |s, a| Ok(json!(s
        .home_servers
        .remove(&a.str_max(0, "server_id", 16)?)?)));
    add!("ping_home_servers", |s, _a| Ok(s.home_servers.ping()));
}
