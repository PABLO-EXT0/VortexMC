//! Bridge methods for themes and background images (api_appearance.py).

use crate::appearance as svc;
use serde_json::{json, Value};
use std::sync::Arc;
use vx_core::bridge::{require_str, Registry};
use vx_core::context::AppContext;
use vx_core::{VxError, VxResult};

pub const METHODS: &[&str] = &[
    "export_theme",
    "import_theme",
    "export_preset",
    "import_preset",
    "set_background",
    "clear_background",
    "set_look_background",
    "clear_look_background",
    "reset_appearance",
];

fn ui(ctx: &AppContext) -> Value {
    ctx.config.get()["ui"].clone()
}

/// Puts (or, with name None, removes) bg_image in one saved look. The global background is not touched.
fn set_look(ctx: &AppContext, preset_id: &Value, name: Option<&str>) -> VxResult<Value> {
    let pid = require_str(preset_id, "preset_id", 40, false)?;
    let ui = ui(ctx);
    let presets = ui["presets"].as_array().cloned().unwrap_or_default();
    if !presets.iter().any(|p| p["id"] == json!(pid)) {
        return Err(VxError::validation("That look does not exist"));
    }
    let changed: Vec<Value> = presets
        .into_iter()
        .map(|mut p| {
            if p["id"] == json!(pid) {
                let mut values = p["values"].as_object().cloned().unwrap_or_default();
                values.shift_remove("bg_image");
                values.shift_remove("wallpaper_custom");
                if let Some(n) = name {
                    values.insert("bg_image".into(), json!(n));
                    values.insert("wallpaper_custom".into(), json!(true));
                }
                p["values"] = Value::Object(values);
            }
            p
        })
        .collect();
    ctx.config.update(&json!({"ui": {"presets": changed}}))
}

pub fn tidy(ctx: &AppContext, config: &Value) {
    svc::remove_backgrounds(
        &ctx.paths.backgrounds_dir(),
        &svc::backgrounds_in_use(&config["ui"]),
    );
}

pub fn register(reg: &mut Registry, ctx: &Arc<AppContext>) {
    let c = ctx.clone();
    reg.add("export_theme", move |a| {
        let name = require_str(a.get(0), "name", 60, false)?.trim().to_string();
        if name.is_empty() {
            return Err(VxError::validation("Give the theme a name first"));
        }
        let path = svc::export_theme(&c.paths.themes_dir(), &name, &ui(&c))?;
        Ok(json!({"path": path.to_string_lossy(), "name": path.file_name().unwrap().to_string_lossy()}))
    });
    let c = ctx.clone();
    reg.add("import_theme", move |a| {
        let text = a
            .get(0)
            .as_str()
            .ok_or_else(|| VxError::validation("Theme file must be text"))?;
        let patch = svc::parse_theme(text)?;
        let cur = ui(&c);
        let record = json!({"name": svc::theme_name(text), "values": patch});
        let (themes, theme_id) = svc::add_record(&cur["themes"], &record, "theme")?;
        let mut ui_patch = patch;
        ui_patch.insert("themes".into(), themes);
        ui_patch.insert("theme_id".into(), json!(theme_id));
        ui_patch.insert("preset_id".into(), json!(""));
        c.config.update(&json!({"ui": ui_patch}))
    });
    let c = ctx.clone();
    reg.add("export_preset", move |a| {
        // saved presets only; built-in ones are UI data and are duplicated first
        let pid = require_str(a.get(0), "preset_id", 40, false)?;
        let cur = ui(&c);
        let record = cur["presets"].as_array().into_iter().flatten().find(|r| r["id"] == json!(pid)).cloned();
        let record = record.ok_or_else(|| VxError::validation("That preset no longer exists"))?;
        let path = svc::export_preset(&c.paths.themes_dir(), &record)?;
        Ok(json!({"path": path.to_string_lossy(), "name": path.file_name().unwrap().to_string_lossy()}))
    });
    let c = ctx.clone();
    reg.add("import_preset", move |a| {
        // adds the preset to the list and leaves the current look alone
        let text = a
            .get(0)
            .as_str()
            .ok_or_else(|| VxError::validation("Preset file must be text"))?;
        let (presets, _) =
            svc::add_record(&ui(&c)["presets"], &svc::parse_preset(text)?, "preset")?;
        c.config.update(&json!({"ui": {"presets": presets}}))
    });
    let c = ctx.clone();
    reg.add("set_background", move |a| {
        let name = svc::save_background(&c.paths.backgrounds_dir(), a.get(0))?;
        match c
            .config
            .update(&json!({"ui": {"bg_image": name, "wallpaper_custom": true}}))
        {
            Ok(config) => {
                tidy(&c, &config);
                Ok(config)
            }
            Err(e) => {
                tidy(&c, &c.config.get());
                Err(e)
            }
        }
    });
    let c = ctx.clone();
    reg.add("clear_background", move |_| {
        let config = c
            .config
            .update(&json!({"ui": {"bg_image": "", "wallpaper_custom": true}}))?;
        tidy(&c, &config);
        Ok(config)
    });
    let c = ctx.clone();
    reg.add("set_look_background", move |a| {
        // a wallpaper for one saved look (an instance's own look), next to the launcher's main background
        let name = svc::save_background(&c.paths.backgrounds_dir(), a.get(1))?;
        match set_look(&c, a.get(0), Some(&name)) {
            Ok(config) => {
                tidy(&c, &config);
                Ok(config)
            }
            Err(e) => {
                tidy(&c, &c.config.get());
                Err(e)
            }
        }
    });
    let c = ctx.clone();
    reg.add("clear_look_background", move |a| {
        // the look goes back to the launcher's main background
        let config = set_look(&c, a.get(0), None)?;
        tidy(&c, &config);
        Ok(config)
    });
    let c = ctx.clone();
    reg.add("reset_appearance", move |_| {
        // language is not an appearance setting; saved themes, presets and bindings are the player's own work
        let keep = [
            "language",
            "themes",
            "presets",
            "instance_presets",
            "prismlayout",
        ];
        let defaults: serde_json::Map<String, Value> = vx_core::config::DEFAULTS["ui"]
            .as_object()
            .map(|m| {
                m.iter()
                    .filter(|(k, _)| !keep.contains(&k.as_str()))
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect()
            })
            .unwrap_or_default();
        let config = c.config.update(&json!({"ui": defaults}))?;
        tidy(&c, &config);
        Ok(config)
    });
}
