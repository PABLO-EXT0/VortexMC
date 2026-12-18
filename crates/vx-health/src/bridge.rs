//! Bridge methods of api_health.py ported so far: the compatibility checker (check, summaries, ignore, unignore).
//! fix_health_issue and apply_crash_fix are here. repair_instance, reinstall_loader, reset_instance_config and restore_instance_config follow
//! with health_fixes.py and repair.py.

use crate::engine::Health;
use serde_json::{json, Value};
use std::sync::Arc;
use vx_core::bridge::{Args, Registry};
use vx_core::{VxError, VxResult};

pub const METHODS: &[&str] = &[
    "check_health",
    "health_summaries",
    "ignore_health_issue",
    "unignore_health_issue",
    "open_finding_content",
    "fix_health_issue",
    "apply_crash_fix",
    "get_performance",
    "apply_jvm_preset",
];

pub fn register(
    reg: &mut Registry,
    h: &Arc<Health>,
    fixes: &Arc<crate::fixes::Fixes>,
    perf: &Arc<crate::perf::Perf>,
    instances: &Arc<vx_game::instances::Instances>,
) {
    let (f, hi) = (fixes.clone(), h.clone());
    let _ = hi;
    reg.add("fix_health_issue", move |a: &Args| {
        f.apply(
            &a.str_max(0, "instance_id", 64)?,
            &a.str_max(1, "finding_id", 32)?,
            &json!(vx_core::bridge::require_int(a.get(2), "fix_index", 0, 20)?),
        )
    });
    let f = fixes.clone();
    reg.add("apply_crash_fix", move |a: &Args| {
        f.apply_crash_fix(&a.str_max(0, "instance_id", 64)?)
    });
    let (p, i) = (perf.clone(), instances.clone());
    reg.add("get_performance", move |a: &Args| {
        let id = a.str_max(0, "instance_id", 64)?;
        i.get(&id)?;
        p.view(&id)
    });
    let (p, i) = (perf.clone(), instances.clone());
    reg.add("apply_jvm_preset", move |a: &Args| {
        let preset = a.str_max(1, "preset", 16)?;
        if preset != "none" && !crate::perf::presets().iter().any(|x| x.0 == preset) {
            return Err(VxError::validation("Unknown JVM preset"));
        }
        let id = a.str_max(0, "instance_id", 64)?;
        i.get(&id)?;
        p.apply_preset(&id, &preset)
    });
    let hh = h.clone();
    reg.add("check_health", move |a: &Args| {
        hh.check(&a.str_max(0, "instance_id", 64)?, true)
    });
    let hh = h.clone();
    reg.add("health_summaries", move |a: &Args| -> VxResult<Value> {
        let ids: Vec<String> = match a.get(0) {
            Value::Array(l) if l.len() <= 200 && l.iter().all(Value::is_string) => l
                .iter()
                .map(|x| x.as_str().unwrap().chars().take(64).collect())
                .collect(),
            _ => return Err(VxError::validation("instance_ids must be a list of ids")),
        };
        Ok(hh.summaries(&ids))
    });
    let hh = h.clone();
    reg.add("ignore_health_issue", move |a: &Args| {
        let iid = a.str_max(0, "instance_id", 64)?;
        let fid = a.str_max(1, "finding_id", 32)?;
        let reason = a.str_max(2, "reason", 200)?;
        hh.ignore(&iid, &fid, &json!(reason))
    });
    let hh = h.clone();
    reg.add("unignore_health_issue", move |a: &Args| {
        hh.unignore(
            &a.str_max(0, "instance_id", 64)?,
            &a.str_max(1, "finding_id", 32)?,
        )
    });
    let hh = h.clone();
    reg.add("open_finding_content", move |a: &Args| {
        hh.open_finding_content(
            &a.str_max(0, "instance_id", 64)?,
            &a.str_max(1, "finding_id", 32)?,
        )
    });
}
