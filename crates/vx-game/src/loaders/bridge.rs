//! Bridge methods of api_loaders.py.

use super::{
    meta::{check_loader, display},
    Loaders,
};
use crate::launch::launcher::Launcher;
use serde_json::{json, Value};
use std::sync::Arc;
use vx_core::bridge::{Args, Registry};
use vx_core::context::AppContext;
use vx_core::{VxError, VxResult};

pub const METHODS: &[&str] = &[
    "list_loader_games",
    "list_loader_versions",
    "set_instance_loader",
];

pub fn register(
    reg: &mut Registry,
    loaders: &Arc<Loaders>,
    launcher: &Arc<Launcher>,
    ctx: &Arc<AppContext>,
) {
    let l = loaders.clone();
    reg.add("list_loader_games", move |a: &Args| {
        let loader = check_loader(a.get(0))?;
        l.meta.games(&loader, a.get(1) == &json!(true))
    });
    let l = loaders.clone();
    reg.add("list_loader_versions", move |a: &Args| {
        let loader = check_loader(a.get(0))?;
        l.meta.versions(
            &loader,
            &a.str_max(1, "mc_version", 64)?,
            a.get(2) == &json!(true),
        )
    });
    let (l, la, c) = (loaders.clone(), launcher.clone(), ctx.clone());
    reg.add("set_instance_loader", move |a: &Args| -> VxResult<Value> {
        let iid = a.str_max(0, "instance_id", 64)?;
        let loader = match a.get(1).as_str() {
            Some("vanilla") | None => String::new(),
            Some(s) => s.to_string(),
        };
        if !loader.is_empty() {
            check_loader(&json!(loader))?;
        }
        let version = match a.get(2) {
            Value::String(s) => s.clone(),
            _ => return Err(VxError::validation("version must be text")),
        };
        if la.is_active(&iid) {
            return Err(VxError::validation("Stop the game first"));
        }
        let instance = la.instances.get(&iid)?;
        let name = if loader.is_empty() {
            format!(
                "Removing the loader from {}",
                instance["name"].as_str().unwrap_or("")
            )
        } else {
            format!(
                "Installing {} for {}",
                display(&loader),
                instance["name"].as_str().unwrap_or("")
            )
        };
        let instance_name = instance["name"].as_str().unwrap_or("").to_string();
        let game_la = la.clone();
        let (l, la) = (l.clone(), la.clone());
        Ok(c.tasks
            .try_start_instance(
                iid.clone(),
                &instance_name,
                &name,
                true,
                Some(&|i: &str| game_la.is_active(i)),
                move |t| {
                    let meta = l
                        .mojang
                        .meta(instance["mc_version"].as_str().unwrap_or(""))?;
                    let java = if loader == "forge" || loader == "neoforge" {
                        la.java_for(&instance, &meta, t, (0.0, 0.05), None)?
                    } else {
                        String::new()
                    };
                    let mut updated =
                        l.switch(&la.instances, &instance, &loader, &version, &java, t)?;
                    updated["state"] = json!(la.state(&iid));
                    Ok(updated)
                },
            )?
            .to_value())
    });
}
