//! The add-on bridge methods. Their names are listed in crate::bridge::METHODS.

use super::{optional, Addons};
use crate::services::ServerServices;
use serde_json::{json, Value};
use std::sync::Arc;
use vx_content::content::modrinth::{Modrinth, API};
use vx_content::content::types::download_host_ok;
use vx_core::bridge::{require_str, Registry};
use vx_core::VxResult;
use vx_net::apicache::ApiCache;

pub fn register(reg: &mut Registry, s: &Arc<ServerServices>) {
    let cache = Arc::new(ApiCache::new(s.ctx.paths.db_file()));
    let addons = Arc::new(Addons::new(
        s.store.clone(),
        s.downloader.clone(),
        Modrinth::new(cache, API),
        Box::new(|url: &str| download_host_ok(&json!(url))),
    ));

    let svc = addons.clone();
    reg.add("server_addon_search", move |a| -> VxResult<Value> {
        let id = a.str_max(0, "server_id", 48)?;
        let query = require_str(a.get(1), "query", 200, true)?;
        let offset = a.int(2, "offset", 0, 100_000)?;
        svc.search(&id, &query, offset)
    });

    let svc = addons.clone();
    reg.add("server_addon_versions", move |a| -> VxResult<Value> {
        let id = a.str_max(0, "server_id", 48)?;
        let project = a.str_max(1, "project_id", 64)?;
        Ok(Value::Array(svc.versions(&id, &project)?))
    });

    let svc = addons.clone();
    let ctx = s.ctx.clone();
    reg.add("server_addon_install", move |a| -> VxResult<Value> {
        let id = a.str_max(0, "server_id", 48)?;
        let project = a.str_max(1, "project_id", 64)?;
        let version = optional(a.get(2), "version_id", 64)?;
        // Refuse at once what can be refused, before a task exists.
        svc.target(&id)?;
        svc.check_stopped(&id)?;
        let worker = svc.clone();
        Ok(ctx
            .tasks
            .start("Installing an add-on", true, move |t| {
                worker.install(&id, &project, version.as_deref(), t)
            })
            .to_value())
    });

    let svc = addons.clone();
    reg.add("server_addon_list", move |a| -> VxResult<Value> {
        let id = a.str_max(0, "server_id", 48)?;
        Ok(Value::Array(svc.list(&id)?))
    });

    let svc = addons.clone();
    reg.add("server_addon_remove", move |a| -> VxResult<Value> {
        let id = a.str_max(0, "server_id", 48)?;
        let file = a.str_max(1, "file_name", 220)?;
        svc.remove(&id, &file)?;
        Ok(json!(true))
    });

    let svc = addons;
    reg.add("server_addon_toggle", move |a| -> VxResult<Value> {
        let id = a.str_max(0, "server_id", 48)?;
        let file = a.str_max(1, "file_name", 220)?;
        let enabled = a
            .get(2)
            .as_bool()
            .ok_or_else(|| vx_core::VxError::validation("enabled must be true or false"))?;
        svc.toggle(&id, &file, enabled)
    });
}
