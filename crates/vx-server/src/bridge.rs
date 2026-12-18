//! Bridge methods for hosted servers. Named `server_*` so they do not clash with the multiplayer server list
//! (list_servers, add_server).

use crate::create::{self, CreateRequest};
use crate::kind::ServerKind;
use crate::services::ServerServices;
use crate::sources;
use crate::store::Settings;
use crate::validate;
use serde_json::{json, Value};
use std::sync::Arc;
use vx_core::bridge::Registry;
use vx_core::VxResult;

pub const METHODS: &[&str] = &[
    "server_kinds",
    "server_versions",
    "server_list",
    "server_create",
    "server_delete",
    "server_update_settings",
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
            svc.store.list().iter().map(|m| m.to_json()).collect(),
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
    reg.add("server_delete", move |a| {
        svc.store.delete(&a.str_max(0, "server_id", 48)?)?;
        Ok(json!(true))
    });
    let svc = s.clone();
    reg.add("server_update_settings", move |a| -> VxResult<Value> {
        let id = a.str_max(0, "server_id", 48)?;
        let settings = Settings::from_map(&a.dict(1, "changes")?)?;
        Ok(svc.store.update(&id, &settings)?.to_json())
    });
    crate::addons::bridge::register(reg, s);
}
