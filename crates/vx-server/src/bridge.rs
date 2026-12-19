//! Bridge methods for hosted servers. Named `server_*` so they do not clash with the multiplayer server list
//! (list_servers, add_server).

use crate::create::{self, CreateRequest};
use crate::kind::ServerKind;
use crate::lifecycle::{self, Entry};
use crate::services::ServerServices;
use crate::sources;
use crate::store::Settings;
use crate::validate;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;
use vx_core::bridge::Registry;
use vx_core::{VxError, VxResult};

pub const METHODS: &[&str] = &[
    "server_kinds",
    "server_versions",
    "server_list",
    "server_create",
    "server_delete",
    "server_update_settings",
    "server_start",
    "server_stop",
    "server_kill",
    "server_status",
    "server_console",
    "server_command",
    "server_join_address",
    "server_accept_eula",
    "server_addon_search",
    "server_addon_versions",
    "server_addon_install",
    "server_addon_list",
    "server_addon_remove",
    "server_addon_toggle",
];

pub fn register(reg: &mut Registry, s: &Arc<ServerServices>) {
    reg.add("server_kinds", |_a| {
        Ok(Value::Array(
            ServerKind::ALL
                .iter()
                .map(|k| json!({"id": k.as_str(), "label": k.label()}))
                .collect(),
        ))
    });
    reg.add("server_versions", |a| -> VxResult<Value> {
        let kind = ServerKind::parse(&a.str_max(0, "kind", 16)?)?;
        Ok(json!({"versions": sources::list_versions(kind)?}))
    });
    let svc = s.clone();
    reg.add("server_list", move |_a| {
        Ok(Value::Array(
            svc.store
                .list()
                .iter()
                .map(|m| {
                    let mut v = m.to_listing();
                    v["eula_accepted"] = json!(svc.store.eula_accepted(&m.id));
                    v
                })
                .collect(),
        ))
    });
    let svc = s.clone();
    reg.add("server_create", move |a| -> VxResult<Value> {
        let req = CreateRequest {
            name: a.str_max(0, "name", 64)?,
            kind: ServerKind::parse(&a.str_max(1, "kind", 16)?)?,
            mc_version: a.str_max(2, "mc_version", 32)?,
            build: None,
            port: validate::port(a.int(3, "port", 1, 65535)?)?,
            ram_mb: validate::ram_mb(a.int(4, "ram_mb", 512, 131_072)?)?,
            offline: a.truthy(5),
            accept_eula: a.truthy(6),
        };
        let id = create::prepare(&svc.store, &req)?;
        let worker = svc.clone();
        let name = validate::name(&req.name)?;
        Ok(svc
            .ctx
            .tasks
            .start(&format!("Creating {name}"), true, move |t| {
                create::run(
                    &worker.store,
                    &worker.downloader,
                    &worker.java,
                    &req,
                    &id,
                    t,
                )
            })
            .to_value())
    });
    let svc = s.clone();
    reg.add("server_delete", move |a| -> VxResult<Value> {
        let id = a.str_max(0, "server_id", 48)?;
        svc.store.delete(&id, a.truthy(1), &svc.trash)
    });
    let svc = s.clone();
    reg.add("server_update_settings", move |a| -> VxResult<Value> {
        let id = a.str_max(0, "server_id", 48)?;
        let settings = Settings::from_map(&a.dict(1, "changes")?)?;
        Ok(svc.store.update(&id, &settings)?.to_json())
    });
    let svc = s.clone();
    reg.add("server_start", move |a| -> VxResult<Value> {
        let id = a.str_max(0, "server_id", 48)?;
        // the checks come first, so a server that cannot start says why at once, before any Java is installed
        let m = svc.supervisor.check_start(&svc.store, &id)?;
        let (name, port, major) = (m.name.clone(), m.port, m.java_major);
        let worker = svc.clone();
        Ok(svc
            .ctx
            .tasks
            .start(&format!("Starting {name}"), false, move |t| {
                let java = worker
                    .java
                    .ensure(major, &Value::Null, Some(t), (0.1, 0.9))?;
                let program = PathBuf::from(java["path"].as_str().unwrap_or_default());
                let status = worker.supervisor.start_with(&worker.store, &id, |m| {
                    Ok(lifecycle::java_plan(&program, &worker.store.dir(&m.id)?, m))
                })?;
                Ok(status.to_json(&id, port))
            })
            .to_value())
    });
    let svc = s.clone();
    reg.add("server_stop", move |a| -> VxResult<Value> {
        let id = a.str_max(0, "server_id", 48)?;
        let port = svc.store.get(&id)?.port;
        let worker = svc.clone();
        Ok(svc
            .ctx
            .tasks
            .start("Stopping server", false, move |_t| {
                Ok(worker
                    .supervisor
                    .stop(&id, lifecycle::STOP_GRACE)
                    .to_json(&id, port))
            })
            .to_value())
    });
    let svc = s.clone();
    reg.add("server_kill", move |a| -> VxResult<Value> {
        let id = a.str_max(0, "server_id", 48)?;
        let port = svc.store.get(&id)?.port;
        Ok(svc.supervisor.kill(&id).to_json(&id, port))
    });
    let svc = s.clone();
    reg.add("server_status", move |a| -> VxResult<Value> {
        let id = a.str_max(0, "server_id", 48)?;
        let port = svc.store.get(&id)?.port;
        Ok(svc.supervisor.status(&id).to_json(&id, port))
    });
    let svc = s.clone();
    reg.add("server_console", move |a| -> VxResult<Value> {
        let id = a.str_max(0, "server_id", 48)?;
        svc.store.get(&id)?;
        let since = a.int(1, "since_seq", 0, i64::MAX)? as u64;
        let (lines, seq) = svc.supervisor.console(&id, since);
        Ok(json!({
            "lines": lines.iter().map(Entry::to_json).collect::<Vec<_>>(),
            "seq": seq,
        }))
    });
    let svc = s.clone();
    reg.add("server_command", move |a| -> VxResult<Value> {
        let id = a.str_max(0, "server_id", 48)?;
        svc.store.get(&id)?;
        let line = a.str_max(1, "line", 512)?;
        if line.trim().is_empty() || line.chars().any(char::is_control) {
            return Err(VxError::validation("A command is one line of text"));
        }
        svc.supervisor.command(&id, &line)?;
        Ok(json!(true))
    });
    let svc = s.clone();
    reg.add("server_join_address", move |a| -> VxResult<Value> {
        let id = a.str_max(0, "server_id", 48)?;
        Ok(lifecycle::join_address(svc.store.get(&id)?.port))
    });
    let svc = s.clone();
    reg.add("server_accept_eula", move |a| -> VxResult<Value> {
        svc.store.accept_eula(&a.str_max(0, "server_id", 48)?)?;
        Ok(json!(true))
    });
    crate::addons::bridge::register(reg, s);
}
