//! Bridge methods of api_game.py owned by phase 4b: versions, launching, console, Java.

use super::LaunchServices;
use serde_json::{json, Value};
use std::sync::Arc;
use vx_core::bridge::{require_dict, Args, Registry};
use vx_core::{VxError, VxResult};

pub const METHODS: &[&str] = &[
    "list_versions",
    "launch_instance",
    "stop_instance",
    "get_console",
    "export_console",
    "list_java",
    "install_java",
    "remove_java",
];

pub fn register(
    reg: &mut Registry,
    s: &Arc<LaunchServices>,
    ctx: &Arc<vx_core::context::AppContext>,
) {
    macro_rules! add {
        ($name:literal, |$s:ident, $a:ident| $body:expr) => {{
            let $s = s.clone();
            reg.add($name, move |$a: &Args| -> VxResult<Value> { $body });
        }};
    }
    add!("list_versions", |s, a| s.mojang.list_versions(a.truthy(0)));
    add!("launch_instance", |s, a| {
        let iid = a.str_max(0, "instance_id", 64)?;
        let mut resolved = None;
        let address = if a.get(3).is_null() {
            None
        } else {
            Some(a.str_max(3, "server_address", 255)?)
        };
        if !a.get(2).is_null() || address.is_some() {
            let quick = if let Some(address) = &address {
                json!({"kind":"server","address":address})
            } else {
                a.get(2).clone()
            };
            let q = require_dict(&quick, "quick")?;
            let mut req: serde_json::Map<String, Value> =
                ["kind", "folder", "index", "id", "address"]
                    .iter()
                    .map(|k| (k.to_string(), q.get(*k).cloned().unwrap_or(Value::Null)))
                    .collect();
            let Some(resolve) = s.quickplay.get() else {
                return Err(VxError::validation(
                    "Quick play is not available in this build yet",
                ));
            };
            resolved = Some(resolve(&iid, &req)?);
        }
        s.launcher.launch(&iid, *a.get(1) == json!(true), resolved)
    });
    add!("stop_instance", |s, a| {
        s.launcher.stop(&a.str_max(0, "instance_id", 64)?);
        Ok(json!(true))
    });
    add!("get_console", |s, a| {
        let iid = a.str_max(0, "instance_id", 64)?;
        Ok(json!(s
            .launcher
            .console(&iid, a.int(1, "after", 0, 1i64 << 53)? as u64)))
    });
    add!("export_console", |s, a| Ok(json!(s
        .launcher
        .export_console(&a.str_max(0, "instance_id", 64)?)?)));
    add!("list_java", |s, _a| Ok(json!(s.java.list())));
    let (s2, c) = (s.clone(), ctx.clone());
    reg.add("install_java", move |a: &Args| {
        let n = a.int(0, "major", 8, 99)?;
        let j = s2.java.clone();
        Ok(c.tasks
            .start(&format!("Installing Java {n}"), true, move |t| {
                j.install(n, Some(t), None, (0.0, 1.0))
            })
            .to_value())
    });
    add!("remove_java", |s, a| {
        s.java.remove(&a.str_max(0, "runtime_id", 128)?)?;
        Ok(json!(true))
    });
}
