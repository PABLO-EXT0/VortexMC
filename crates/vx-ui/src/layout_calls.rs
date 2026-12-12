//! The bridge calls the page modules of the four non-default layouts make (`ui/js/layouts/{prism,xmcl,crit,leather}layout/*`),
//! with the exact method names and argument order the JS used, plus the few decisions that choose between calls (mods or
//! packs, one screenshot or many, a local or an online cape, a risk confirmation). Pages call these through
//! `Bridge::call` / `Bridge::spawn`. Calls the default pages already own are reused, not retyped.
//! The tests compare every call with the JS file that makes it (name present as `api.<name>(`) and with its arguments.

pub use crate::kit::calls::Call;
use serde_json::{json, Value};

fn call(name: &'static str, args: Vec<Value>) -> Call {
    Call { name, args }
}

/// The three kinds of content a Prism/Crit page lists; `Mods` is the mod list, the other two are packs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Mods,
    Resource,
    Shader,
}

impl Kind {
    /// The kind name the content search and the pack calls use (`KINDS` of addons_modal.js, `K.bridge` of resources.js).
    pub fn bridge(self) -> &'static str {
        match self {
            Kind::Mods => "mod",
            Kind::Resource => "resourcepack",
            Kind::Shader => "shader",
        }
    }
    /// `load` of addons_modal.js / resources.js: the mod list, or the packs view.
    pub fn list(self, id: &str) -> Call {
        match self {
            Kind::Mods => call("list_mods", vec![id.into()]),
            _ => call("packs_view", vec![id.into()]),
        }
    }
    pub fn check_updates(self, id: &str) -> Call {
        match self {
            Kind::Mods => call("check_mod_updates", vec![id.into()]),
            _ => call("check_pack_updates", vec![id.into()]),
        }
    }
    pub fn update(self, id: &str, picked: &[&str]) -> Call {
        match self {
            Kind::Mods => call("update_mods", vec![id.into(), json!(picked)]),
            _ => call("update_packs", vec![id.into(), json!(picked)]),
        }
    }
    /// `force` is `!version.compatible`.
    pub fn switch_version(self, id: &str, row: &str, version: &str, force: bool) -> Call {
        let a = vec![id.into(), row.into(), version.into(), force.into()];
        match self {
            Kind::Mods => call("switch_mod_version", a),
            _ => call("switch_pack_version", a),
        }
    }
    /// `setOn` of resources.js: a shader pack is the one active shader ("" for none); the rest are switched one by one.
    pub fn set_enabled(self, id: &str, row: &str, on: bool) -> Call {
        match self {
            Kind::Mods => call("set_mod_enabled", vec![id.into(), row.into(), on.into()]),
            Kind::Resource => call("set_pack_enabled", vec![id.into(), row.into(), on.into()]),
            Kind::Shader => call(
                "set_active_shader",
                vec![id.into(), if on { row } else { "" }.into()],
            ),
        }
    }
    pub fn remove(self, id: &str, row: &str) -> Call {
        match self {
            Kind::Mods => call("remove_mod", vec![id.into(), row.into()]),
            _ => call("remove_pack", vec![id.into(), row.into()]),
        }
    }
    pub fn undo(self, id: &str, change: &str) -> Call {
        match self {
            Kind::Mods => call("undo_mod_change", vec![id.into(), change.into()]),
            _ => call("undo_pack_change", vec![id.into(), change.into()]),
        }
    }
}

/// `api.list_content_versions(source, project, kind, mc, loader, showIncompatible)` (browse.js, addons_modal.js).
pub fn list_content_versions(
    source: &str,
    project: &str,
    kind: Kind,
    mc: &str,
    loader: &str,
    show_incompatible: bool,
) -> Call {
    call(
        "list_content_versions",
        vec![
            source.into(),
            project.into(),
            kind.bridge().into(),
            mc.into(),
            loader.into(),
            show_incompatible.into(),
        ],
    )
}

/// Files dropped on a pack list stay under this size (the bridge's limit, pages/packs.js).
pub const MAX_DROP: u64 = 128 * 1024 * 1024;

pub fn pack_thumbnail(id: &str, pack: &str) -> Call {
    call("pack_thumbnail", vec![id.into(), pack.into()])
}
pub fn reorder_packs(id: &str, order: &[String]) -> Call {
    call("reorder_packs", vec![id.into(), json!(order)])
}
pub fn apply_shader_preset(id: &str, preset: &str) -> Call {
    call("apply_shader_preset", vec![id.into(), preset.into()])
}
pub fn save_shader_preset(id: &str, name: &str) -> Call {
    call("save_shader_preset", vec![id.into(), name.into()])
}
pub fn restore_shader_preset(id: &str) -> Call {
    call("restore_shader_preset", vec![id.into()])
}
pub fn delete_shader_preset(id: &str, preset: &str) -> Call {
    call("delete_shader_preset", vec![id.into(), preset.into()])
}
pub fn add_pack_file(id: &str, kind: Kind) -> Call {
    call("add_pack_file", vec![id.into(), kind.bridge().into()])
}
pub fn add_pack_dropped(id: &str, kind: Kind, name: &str, base64: &str) -> Call {
    call(
        "add_pack_dropped",
        vec![id.into(), kind.bridge().into(), name.into(), base64.into()],
    )
}
pub fn install_shader_engine(id: &str) -> Call {
    call("install_shader_engine", vec![id.into()])
}

/// A reorder of the enabled resource packs: move `row` by `step` (-1 up, 1 down) inside the enabled order; None when it
/// would fall off either end or is not enabled (`reorder` of resources.js).
pub fn reorder(enabled: &[String], row: &str, step: i32) -> Option<Vec<String>> {
    let at = enabled.iter().position(|r| r == row)? as i32;
    let to = at + step;
    if to < 0 || to >= enabled.len() as i32 {
        return None;
    }
    let mut out = enabled.to_vec();
    let r = out.remove(at as usize);
    out.insert(to as usize, r);
    Some(out)
}

/// `remove` of misc.js: one picture uses the single call.
pub fn delete_shots(id: &str, shots: &[String]) -> Call {
    match shots {
        [one] => call("delete_screenshot", vec![id.into(), one.as_str().into()]),
        _ => call("delete_screenshots", vec![id.into(), json!(shots)]),
    }
}

/// `list_screenshots(id, limit)`: 0 is all of them (Prism), 4 is XMCL's strip.
pub fn list_screenshots(id: &str, limit: u32) -> Call {
    call("list_screenshots", vec![id.into(), limit.into()])
}

pub fn set_active_account(id: &str) -> Call {
    call("set_active_account", vec![id.into()])
}
pub fn add_offline_account(name: &str) -> Call {
    call("add_offline_account", vec![name.into()])
}
pub fn get_release_notes(version: &str) -> Call {
    call("get_release_notes", vec![version.into()])
}
pub fn search_content(spec: &Value) -> Call {
    call("search_content", vec![spec.clone()])
}
pub fn create_instance(spec: &Value) -> Call {
    call("create_instance", vec![spec.clone()])
}
pub fn set_config_section(section: &str, patch: &Value) -> Call {
    call("set_config", vec![json!({ section: patch })])
}
pub fn get_paths() -> Call {
    call("get_paths", vec![])
}
pub fn list_java() -> Call {
    call("list_java", vec![])
}
pub fn install_java(major: i64) -> Call {
    call("install_java", vec![json!(major)])
}
pub fn remove_java(id: &str) -> Call {
    call("remove_java", vec![id.into()])
}
pub fn list_versions(refresh: bool) -> Call {
    call("list_versions", vec![refresh.into()])
}
pub fn list_loader_versions(loader: &str, mc: &str) -> Call {
    call(
        "list_loader_versions",
        vec![loader.into(), mc.into(), false.into()],
    )
}
pub fn list_loader_games(loader: &str) -> Call {
    call("list_loader_games", vec![loader.into(), false.into()])
}
pub fn set_instance_loader(id: &str, loader: &str, build: &str) -> Call {
    call(
        "set_instance_loader",
        vec![id.into(), loader.into(), build.into()],
    )
}
/// After `confirm_required` and the player's yes the same patch goes again with `confirmed`.
pub fn update_instance(id: &str, patch: &Value, confirmed: bool) -> Call {
    let mut a = vec![json!(id), patch.clone()];
    if confirmed {
        a.push(json!(true));
    }
    call("update_instance", a)
}
pub fn restore_trash_copy(id: &str) -> Call {
    call("restore_trash", vec![id.into(), "copy".into()])
}
pub fn ping_servers_all(id: &str) -> Call {
    call("ping_servers", vec![id.into(), Value::Null])
}
pub fn list_import_sources() -> Call {
    call("list_import_sources", vec![])
}
pub fn pick_import_folder() -> Call {
    call("pick_import_folder", vec![])
}
pub fn horizon_status() -> Call {
    call("horizon_status", vec![])
}
pub fn horizon_server_status() -> Call {
    call("horizon_server_status", vec![])
}
pub fn get_skin_profile(id: &str) -> Call {
    call("get_skin_profile", vec![id.into()])
}
pub fn upload_skin(id: &str, data: &str, variant: &str) -> Call {
    call("upload_skin", vec![id.into(), data.into(), variant.into()])
}
/// `equip` of Crit's skins page: a local (offline) profile keeps its cape locally; an online one sends `undefined`
/// for "no cape", which JSON drops, so the second argument is simply left out.
pub fn equip_cape(local: bool, id: &str, cape: Option<&str>) -> Call {
    match (local, cape) {
        (true, c) => call(
            "set_offline_cape",
            vec![id.into(), c.map_or(Value::Null, Value::from)],
        ),
        (false, Some(c)) => call("set_cape", vec![id.into(), c.into()]),
        (false, None) => call("set_cape", vec![id.into()]),
    }
}
/// titlebar.js: `minimize`, `maximize` (answers `{maximized}`) or `close` (to the tray when the setting says so).
pub fn window_action(action: &str) -> Call {
    call("window_action", vec![action.into()])
}
/// `grip` of titlebar.js: a window is never asked to be smaller than 900x600 (`MIN_SIZE` in main.py). The native
/// window is resized by the OS (`drag_resize_window`), so the shell does not send this; the call stays for a frameless
/// window whose platform cannot.
pub fn window_resize(w: i64, h: i64) -> Call {
    call("window_resize", vec![w.max(900).into(), h.max(600).into()])
}

