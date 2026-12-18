//! Bridge methods of api_feel.py owned by phase 3: downloads, prefetch, session.

use crate::Net;
use serde_json::{json, Value};
use std::sync::Arc;
use vx_core::bridge::{require_str, Registry};
use vx_core::context::AppContext;
use vx_core::VxError;

pub const METHODS: &[&str] = &[
    "list_downloads",
    "resume_downloads",
    "pause_download",
    "pause_all_downloads",
    "resume_all_downloads",
    "retry_failed_downloads",
    "list_live_downloads",
    "dismiss_downloads",
    "prefetch",
    "cancel_prefetch",
    "save_session",
];

pub fn register(reg: &mut Registry, net: &Arc<Net>, ctx: &Arc<AppContext>) {
    let n = net.clone();
    reg.add("list_downloads", move |_| Ok(n.downloads.view()));
    let n = net.clone();
    reg.add("resume_downloads", move |a| {
        let group = if a.get(0).is_null() {
            None
        } else {
            Some(a.str_max(0, "group", 32)?)
        };
        n.downloads.resume(group.as_deref())
    });
    let n = net.clone();
    reg.add("pause_download", move |a| {
        Ok(json!(n.downloads.pause(&a.str_max(0, "task_id", 64)?)?))
    });
    let n = net.clone();
    reg.add("pause_all_downloads", move |_| {
        Ok(json!({"paused": n.downloads.pause_all()?}))
    });
    let n = net.clone();
    reg.add("resume_all_downloads", move |_| n.downloads.resume_all());
    let n = net.clone();
    reg.add("retry_failed_downloads", move |a| {
        let group = if a.get(0).is_null() {
            None
        } else {
            Some(a.str_max(0, "group", 32)?)
        };
        n.downloads.retry_failed(group.as_deref())
    });
    let n = net.clone();
    reg.add("list_live_downloads", move |_| Ok(n.downloads.live()));
    let n = net.clone();
    reg.add("dismiss_downloads", move |a| {
        n.downloads.dismiss(&a.str_max(0, "group", 32)?);
        Ok(json!(true))
    });
    let n = net.clone();
    reg.add("prefetch", move |a| {
        let kind = a.str_max(0, "kind", 16)?;
        let r = Value::Object(a.dict(1, "ref")?);
        n.prefetch.request(&kind, &r)
    });
    let n = net.clone();
    reg.add("cancel_prefetch", move |a| {
        let kind = require_str(a.get(0), "kind", 16, false)?;
        Ok(json!(n.prefetch.cancel(&kind, a.get(1))))
    });
    let c = ctx.clone();
    reg.add("save_session", move |a| {
        if !a.get(0).is_object() {
            return Err(VxError::validation("session must be an object"));
        }
        c.config.update(&json!({"session": a.get(0)}))?;
        Ok(json!(true))
    });
}
