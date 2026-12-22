//! What api_health.py (repair methods), api_perf.py (fast mode) and api_security.py (security page, diagnostics, audit log,
//! safe mode, verification) put on the bridge, with the services they use.

use crate::diagnostics::Diagnostics;
use crate::engine::Health;
use crate::fast_mode::{check_slugs, slugs, FastMode};
use crate::perf::{preset_for_memory, Perf};
use crate::repair::Repair;
use crate::security_center::SecurityCenter;
use crate::verify::Verifier;
use serde_json::{json, Value};
use std::sync::Arc;
use vx_core::bridge::{require_dict, require_int, require_str, Args, Registry};
use vx_core::context::AppContext;
use vx_core::{VxError, VxResult};
use vx_game::instances::{CreateSpec, Instances};
use vx_game::launch::launcher::Launcher;
use vx_game::launch::mojang::Mojang;
use vx_game::loaders::meta::check_loader;
use vx_game::loaders::Loaders;

pub const METHODS: &[&str] = &[
    "repair_instance",
    "reinstall_loader",
    "reset_instance_config",
    "restore_instance_config",
    "fast_mode_catalog",
    "install_fast_mods",
    "create_fast_instance",
    "get_security_status",
    "clear_caches",
    "clear_stored_tokens",
    "preview_diagnostics",
    "save_diagnostics",
    "list_audit_log",
    "clear_audit_log",
    "launch_safe_mode",
    "verify_instance_files",
    "get_verify_report",
];
const MAX_AUDIT: i64 = 1000;

pub struct HealthServices {
    pub ctx: Arc<AppContext>,
    pub health: Arc<Health>,
    pub repair: Arc<Repair>,
    pub verifier: Arc<Verifier>,
    pub fast: Arc<FastMode>,
    pub perf: Arc<Perf>,
    pub security: Arc<SecurityCenter>,
    pub diagnostics: Arc<Diagnostics>,
    pub audit: Arc<vx_core::audit::AuditLog>,
    pub instances: Arc<Instances>,
    pub launcher: Arc<Launcher>,
    pub mojang: Arc<Mojang>,
    pub loaders: Arc<Loaders>,
}

impl HealthServices {
    fn recheck(&self, id: &str) {
        let _ = self.health.check(id, true);
    }
}

/// Runs a quick synchronous change under the busy lock: a task on the instance (or a running game) refuses it.
fn guard_quick<R>(s: &HealthServices, iid: &str, op: impl FnOnce() -> VxResult<R>) -> VxResult<R> {
    let name = s
        .instances
        .get(iid)
        .ok()
        .and_then(|i| i["name"].as_str().map(str::to_string))
        .unwrap_or_else(|| iid.to_string());
    let running = |i: &str| s.launcher.is_active(i);
    s.ctx.tasks.guard_instance(iid, &name, Some(&running), op)
}

/// File-changing jobs must not run while the game is open on the same instance.
fn ensure_stopped(s: &HealthServices, iid: &str) -> VxResult<()> {
    if s.launcher.is_active(iid) {
        return Err(VxError::validation("Stop the game first"));
    }
    Ok(())
}

pub fn register(reg: &mut Registry, s: &Arc<HealthServices>) {
    macro_rules! add {
        ($name:literal, |$s:ident, $a:ident| $body:expr) => {{
            let $s = s.clone();
            reg.add($name, move |$a: &Args| -> VxResult<Value> { $body });
        }};
    }
    add!("repair_instance", |s, a| {
        let iid = a.str_max(0, "instance_id", 64)?;
        let name = s.instances.get(&iid)?["name"]
            .as_str()
            .unwrap_or("")
            .to_string();
        ensure_stopped(&s, &iid)?;
        let s2 = s.clone();
        Ok(s.ctx
            .tasks
            .try_start_instance(
                iid.clone(),
                &name,
                &format!("Repairing {name}"),
                true,
                Some(&|i: &str| s.launcher.is_active(i)),
                move |t| {
                    let r = s2.repair.verify(&iid, t);
                    s2.recheck(&iid); // also after a stop half way: whatever was fixed so far counts
                    r
                },
            )?
            .to_value())
    });
    add!("reinstall_loader", |s, a| {
        let iid = a.str_max(0, "instance_id", 64)?;
        let name = s.instances.get(&iid)?["name"]
            .as_str()
            .unwrap_or("")
            .to_string();
        let s2 = s.clone();
        Ok(s.ctx
            .tasks
            .try_start_instance(
                iid.clone(),
                &name,
                &format!("Reinstalling the loader in {name}"),
                true,
                Some(&|i: &str| s.launcher.is_active(i)),
                move |t| {
                    let r = s2.repair.reinstall_loader(&iid, t);
                    s2.recheck(&iid);
                    r
                },
            )?
            .to_value())
    });
    add!("reset_instance_config", |s, a| {
        let iid = a.str_max(0, "instance_id", 64)?;
        let r = guard_quick(&s, &iid, || s.repair.reset_config(&iid))?;
        s.recheck(&iid);
        Ok(r)
    });
    add!("restore_instance_config", |s, a| {
        let iid = a.str_max(0, "instance_id", 64)?;
        let backup = require_str(a.get(1), "backup", 120, false)?;
        let r = guard_quick(&s, &iid, || s.repair.restore_config(&iid, &json!(backup)))?;
        s.recheck(&iid);
        Ok(r)
    });
    add!("fast_mode_catalog", |s, a| {
        let mc = a.str_max(0, "mc_version", 64)?;
        s.mojang.entry(&mc)?;
        let iid = match a.get(1) {
            Value::String(i) if !i.is_empty() => {
                let i = require_str(a.get(1), "instance_id", 64, false)?;
                s.instances.get(&i)?;
                i
            }
            _ => String::new(),
        };
        let rows = s.fast.catalog(&mc, &iid)?;
        let count = rows.iter().filter(|r| r["available"] == true).count() as i64;
        let rec = s.perf.recommend(&mc, count, s.health.system_mb);
        Ok(json!({"mods": rows, "memory_mb": rec, "jvm_preset": preset_for_memory(rec)}))
    });
    add!("install_fast_mods", |s, a| {
        let iid = a.str_max(0, "instance_id", 64)?;
        s.instances.get(&iid)?;
        let chosen = check_slugs(a.get(1))?;
        let name = s.instances.get(&iid)?["name"]
            .as_str()
            .unwrap_or("")
            .to_string();
        let f = s.fast.clone();
        Ok(s.ctx
            .tasks
            .try_start_instance(
                iid.clone(),
                &name,
                &format!("Adding performance mods to {name}"),
                true,
                None,
                move |t| f.install(&iid, chosen.as_deref(), t),
            )?
            .to_value())
    });
    add!("create_fast_instance", |s, a| {
        let spec = require_dict(a.get(0), "spec")?;
        let mc = require_str(
            spec.get("mc_version").unwrap_or(&Value::Null),
            "mc_version",
            64,
            false,
        )?;
        s.mojang.entry(&mc)?;
        let chosen = check_slugs(spec.get("mods").unwrap_or(&Value::Null))?;
        let tune = spec.get("tune").is_none_or(|t| *t == json!(true));
        let lv = spec
            .get("loader_version")
            .and_then(Value::as_str)
            .unwrap_or("");
        let build = s
            .loaders
            .meta
            .resolve(&check_loader(&json!("fabric"))?, &mc, lv)?["version"]
            .as_str()
            .unwrap_or("")
            .to_string();
        let name = match spec.get("name").and_then(Value::as_str) {
            Some(n) if !n.trim().is_empty() => n.to_string(),
            _ => format!("{mc} Fast"),
        };
        let inst = s.instances.create(CreateSpec {
            name: &json!(name),
            mc_version: &mc,
            memory_mb: &json!(vx_game::instances::DEFAULT_MEMORY),
            kind: "vanilla",
            loader: "fabric",
            loader_version: &build,
            channel: "nightly",
            fast: true,
        })?;
        let iid = inst["id"].as_str().unwrap_or("").to_string();
        let count = chosen.as_ref().map_or(slugs().len(), Vec::len) as i64;
        if tune {
            s.perf.tune(&iid, count)?;
        }
        let f = s.fast.clone();
        let (i2, c2) = (iid.clone(), chosen);
        let inst_name = inst["name"].as_str().unwrap_or("").to_string();
        let task = s.ctx.tasks.try_start_instance(
            iid.clone(),
            &inst_name,
            &format!("Setting up {inst_name}"),
            true,
            None,
            move |t| f.install(&i2, c2.as_deref(), t),
        )?;
        Ok(json!({"instance": s.instances.get(&iid)?, "task": task.to_value()}))
    });
    add!("get_security_status", |s, _a| Ok(s.security.status()));
    add!("clear_caches", |s, _a| Ok(s.security.clear_caches()));
    add!("clear_stored_tokens", |s, _a| s.security.clear_tokens());
    add!("preview_diagnostics", |s, _a| Ok(s.diagnostics.preview()));
    add!("save_diagnostics", |s, a| {
        let h = a.str_max(0, "handle", 32)?;
        s.diagnostics.save(&json!(h))
    });
    add!("list_audit_log", |s, a| {
        let limit = if a.get(0).is_null() {
            200
        } else {
            require_int(a.get(0), "limit", 1, MAX_AUDIT)?
        };
        Ok(Value::Array(s.audit.tail(limit as usize)))
    });
    add!("clear_audit_log", |s, _a| {
        let n = s.audit.clear();
        s.audit.record("clear_audit", &[("entries", json!(n))]);
        Ok(json!(n))
    });
    add!("launch_safe_mode", |s, a| {
        let iid = a.str_max(0, "instance_id", 64)?;
        s.launcher.launch_with(&iid, true, None, true)
    });
    add!("verify_instance_files", |s, a| {
        let iid = a.str_max(0, "instance_id", 64)?;
        let name = s.instances.get(&iid)?["name"]
            .as_str()
            .unwrap_or("")
            .to_string();
        ensure_stopped(&s, &iid)?;
        let v = s.verifier.clone();
        Ok(s.ctx
            .tasks
            .try_start_instance(
                iid.clone(),
                &name,
                &format!("Verifying {name}"),
                true,
                None,
                move |t| v.run(&iid, t),
            )?
            .to_value())
    });
    add!("get_verify_report", |s, a| s.verifier.last(&a.str_max(
        0,
        "instance_id",
        64
    )?));
}
