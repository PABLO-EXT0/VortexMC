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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::calls as k;
    use crate::u5::{card::open_instance_folder as open_folder_of, testing::js_calls};

    fn row(js: &str, c: Call, name: &str, args: Value) {
        assert_eq!(c.name, name, "{js}");
        assert_eq!(Value::Array(c.args.clone()), args, "{js}: {name}");
        assert!(js_calls(js, name), "{js} no longer calls api.{name}(");
    }

    #[test]
    fn prism_resources_choose_calls_by_kind() {
        let f = "layouts/prismlayout/resources.js";
        row(f, Kind::Mods.list("i"), "list_mods", json!(["i"]));
        row(f, Kind::Resource.list("i"), "packs_view", json!(["i"]));
        row(
            f,
            Kind::Shader.set_enabled("i", "s1", true),
            "set_active_shader",
            json!(["i", "s1"]),
        );
        row(
            f,
            Kind::Shader.set_enabled("i", "s1", false),
            "set_active_shader",
            json!(["i", ""]),
        );
        row(
            f,
            Kind::Mods.set_enabled("i", "a.jar", false),
            "set_mod_enabled",
            json!(["i", "a.jar", false]),
        );
        row(
            f,
            Kind::Resource.set_enabled("i", "p", true),
            "set_pack_enabled",
            json!(["i", "p", true]),
        );
        row(
            f,
            Kind::Mods.remove("i", "a.jar"),
            "remove_mod",
            json!(["i", "a.jar"]),
        );
        row(
            f,
            Kind::Shader.remove("i", "s"),
            "remove_pack",
            json!(["i", "s"]),
        );
        row(
            f,
            Kind::Mods.check_updates("i"),
            "check_mod_updates",
            json!(["i"]),
        );
        row(
            f,
            Kind::Resource.check_updates("i"),
            "check_pack_updates",
            json!(["i"]),
        );
        row(
            f,
            Kind::Mods.update("i", &["a"]),
            "update_mods",
            json!(["i", ["a"]]),
        );
        row(
            f,
            Kind::Shader.update("i", &["a"]),
            "update_packs",
            json!(["i", ["a"]]),
        );
        row(
            f,
            Kind::Mods.switch_version("i", "a.jar", "v", false),
            "switch_mod_version",
            json!(["i", "a.jar", "v", false]),
        );
        row(
            f,
            Kind::Resource.switch_version("i", "p", "v", true),
            "switch_pack_version",
            json!(["i", "p", "v", true]),
        );
        row(
            f,
            pack_thumbnail("i", "p"),
            "pack_thumbnail",
            json!(["i", "p"]),
        );
        row(
            f,
            reorder_packs("i", &["b".into(), "a".into()]),
            "reorder_packs",
            json!(["i", ["b", "a"]]),
        );
        row(
            f,
            apply_shader_preset("i", "p"),
            "apply_shader_preset",
            json!(["i", "p"]),
        );
        row(
            f,
            save_shader_preset("i", "n"),
            "save_shader_preset",
            json!(["i", "n"]),
        );
        row(
            f,
            restore_shader_preset("i"),
            "restore_shader_preset",
            json!(["i"]),
        );
        row(
            f,
            delete_shader_preset("i", "p"),
            "delete_shader_preset",
            json!(["i", "p"]),
        );
        row(
            f,
            add_pack_file("i", Kind::Shader),
            "add_pack_file",
            json!(["i", "shader"]),
        );
        row(
            f,
            add_pack_dropped("i", Kind::Resource, "x.zip", "QQ=="),
            "add_pack_dropped",
            json!(["i", "resourcepack", "x.zip", "QQ=="]),
        );
        row(
            f,
            install_shader_engine("i"),
            "install_shader_engine",
            json!(["i"]),
        );
        row(f, open_folder_of("i"), "open_instance_folder", json!(["i"]));
        // the undo goes to the list the change was made on
        assert_eq!(Kind::Resource.undo("i", "c").name, "undo_pack_change");
        assert_eq!(Kind::Mods.undo("i", "c").name, "undo_mod_change");
    }

    #[test]
    fn resource_pack_order_moves_inside_the_enabled_ones_only() {
        let o: Vec<String> = ["a", "b", "c"].map(String::from).to_vec();
        assert_eq!(reorder(&o, "b", -1).unwrap(), ["b", "a", "c"]);
        assert_eq!(reorder(&o, "b", 1).unwrap(), ["a", "c", "b"]);
        assert!(reorder(&o, "a", -1).is_none() && reorder(&o, "c", 1).is_none());
        assert!(reorder(&o, "off", 1).is_none());
    }

    #[test]
    fn prism_browse_and_new_instance_calls() {
        let f = "layouts/prismlayout/browse.js";
        row(
            f,
            list_content_versions("modrinth", "p", Kind::Mods, "1.21", "fabric", false),
            "list_content_versions",
            json!(["modrinth", "p", "mod", "1.21", "fabric", false]),
        );
        let spec = json!({"query": "x", "kind": "mod", "sources": ["modrinth"], "mc_version": "", "loader": "", "category": "", "sort": "relevance", "page": 0, "show_incompatible": true});
        row(f, search_content(&spec), "search_content", json!([spec]));
        let a = "layouts/prismlayout/addinstance.js";
        row(
            a,
            list_loader_versions("fabric", "1.21"),
            "list_loader_versions",
            json!(["fabric", "1.21", false]),
        );
        row(a, list_versions(true), "list_versions", json!([true]));
        row(
            a,
            list_loader_games("forge"),
            "list_loader_games",
            json!(["forge", false]),
        );
        let made = json!({"name": "N", "memory_mb": 4096, "mc_version": "1.21"});
        row(a, create_instance(&made), "create_instance", json!([made]));
    }

    #[test]
    fn prism_settings_pages_and_instance_pages() {
        let g = "layouts/prismlayout/gpages.js";
        row(
            g,
            set_config_section("downloads", &json!({"max_parallel": 4})),
            "set_config",
            json!([{"downloads": {"max_parallel": 4}}]),
        );
        row(g, get_paths(), "get_paths", json!([]));
        row(
            g,
            k::open_folder("themes"),
            "open_folder",
            json!(["themes"]),
        );
        row(g, list_java(), "list_java", json!([]));
        row(g, install_java(21), "install_java", json!([21]));
        row(g, remove_java("j1"), "remove_java", json!(["j1"]));
        row(
            g,
            set_active_account("a"),
            "set_active_account",
            json!(["a"]),
        );
        row(
            g,
            add_offline_account("Steve"),
            "add_offline_account",
            json!(["Steve"]),
        );
        let i = "layouts/prismlayout/index.js";
        row(i, k::open_folder("data"), "open_folder", json!(["data"]));
        row(
            i,
            get_release_notes("1.1.0"),
            "get_release_notes",
            json!(["1.1.0"]),
        );
        row(
            i,
            set_active_account("a"),
            "set_active_account",
            json!(["a"]),
        );
        let n = "layouts/prismlayout/instance.js";
        row(n, k::get_instance("i"), "get_instance", json!(["i"]));
        row(n, k::stop_instance("i"), "stop_instance", json!(["i"]));
        let s = "layouts/prismlayout/isettings.js";
        row(
            s,
            update_instance("i", &json!({"name": "x"}), false),
            "update_instance",
            json!(["i", {"name": "x"}]),
        );
        row(
            s,
            update_instance("i", &json!({"name": "x"}), true),
            "update_instance",
            json!(["i", {"name": "x"}, true]),
        );
        row(
            "layouts/prismlayout/logpage.js",
            crate::u5::console::export_console("i"),
            "export_console",
            json!(["i"]),
        );
        let m = "layouts/prismlayout/main.js";
        row(m, k::list_instances(), "list_instances", json!([]));
        row(m, k::stop_instance("i"), "stop_instance", json!(["i"]));
        row(
            m,
            update_instance("i", &json!({"name": "n"}), false),
            "update_instance",
            json!(["i", {"name": "n"}]),
        );
        row(
            m,
            set_active_account("a"),
            "set_active_account",
            json!(["a"]),
        );
        row(m, open_folder_of("i"), "open_instance_folder", json!(["i"]));
    }

    #[test]
    fn prism_misc_and_saves_pages() {
        let m = "layouts/prismlayout/misc.js";
        row(
            m,
            set_instance_loader("i", "", ""),
            "set_instance_loader",
            json!(["i", "", ""]),
        );
        row(m, k::get_instance("i"), "get_instance", json!(["i"]));
        row(m, open_folder_of("i"), "open_instance_folder", json!(["i"]));
        row(
            m,
            list_screenshots("i", 0),
            "list_screenshots",
            json!(["i", 0]),
        );
        row(
            m,
            restore_trash_copy("t"),
            "restore_trash",
            json!(["t", "copy"]),
        );
        row(
            m,
            delete_shots("i", &["a".into()]),
            "delete_screenshot",
            json!(["i", "a"]),
        );
        row(
            m,
            delete_shots("i", &["a".into(), "b".into()]),
            "delete_screenshots",
            json!(["i", ["a", "b"]]),
        );
        row(
            m,
            crate::u5::screenshots::set_background("QQ=="),
            "set_background",
            json!(["QQ=="]),
        );
        row(
            m,
            crate::u5::screenshots::save_screenshot_as("i", "a"),
            "save_screenshot_as",
            json!(["i", "a"]),
        );
        row(
            m,
            crate::u5::screenshots::open_screenshots_folder("i"),
            "open_screenshots_folder",
            json!(["i"]),
        );
        row(
            m,
            crate::u5::screenshots::export_screenshots("i", &["a".into()]),
            "export_screenshots",
            json!(["i", ["a"]]),
        );
        let s = "layouts/prismlayout/saves.js";
        row(
            s,
            crate::u5::worlds::list_worlds("i"),
            "list_worlds",
            json!(["i"]),
        );
        row(
            s,
            crate::u5::worlds::open_world_folder("i", "W"),
            "open_world_folder",
            json!(["i", "W"]),
        );
        row(
            s,
            crate::u5::worlds::backup_world("i", "W"),
            "backup_world",
            json!(["i", "W"]),
        );
        row(
            s,
            crate::u5::worlds::backup_instance("i"),
            "backup_instance",
            json!(["i"]),
        );
        row(
            s,
            crate::u5::worlds::open_backups_folder("i"),
            "open_backups_folder",
            json!(["i"]),
        );
        row(
            s,
            crate::u5::worlds::list_backups("i"),
            "list_backups",
            json!(["i"]),
        );
        row(
            s,
            crate::u5::backups::restore_backup("i", "b"),
            "restore_backup",
            json!(["i", "b"]),
        );
        row(
            s,
            crate::u5::backups::delete_backup("i", "b"),
            "delete_backup",
            json!(["i", "b"]),
        );
        row(
            s,
            crate::u5::servers::list_servers("i"),
            "list_servers",
            json!(["i"]),
        );
        row(s, ping_servers_all("i"), "ping_servers", json!(["i", null]));
        row(
            s,
            crate::u5::servers::update_server("i", 2, "n", "a"),
            "update_server",
            json!(["i", 2, "n", "a"]),
        );
        row(
            s,
            crate::u5::servers::add_server("i", "New server", "localhost"),
            "add_server",
            json!(["i", "New server", "localhost"]),
        );
        row(
            s,
            crate::u5::servers::remove_server("i", 2),
            "remove_server",
            json!(["i", 2]),
        );
    }

    #[test]
    fn crit_pages() {
        let m = "layouts/critlayout/addons_modal.js";
        row(m, Kind::Mods.list("i"), "list_mods", json!(["i"]));
        row(m, Kind::Shader.list("i"), "packs_view", json!(["i"]));
        row(
            m,
            Kind::Mods.switch_version("i", "a.jar", "v", false),
            "switch_mod_version",
            json!(["i", "a.jar", "v", false]),
        );
        row(
            m,
            Kind::Resource.switch_version("i", "p", "v", true),
            "switch_pack_version",
            json!(["i", "p", "v", true]),
        );
        row(
            m,
            list_content_versions("curseforge", "9", Kind::Resource, "1.21", "", true),
            "list_content_versions",
            json!(["curseforge", "9", "resourcepack", "1.21", "", true]),
        );
        let a = "layouts/critlayout/accounts.js";
        row(
            a,
            add_offline_account("Steve"),
            "add_offline_account",
            json!(["Steve"]),
        );
        row(
            a,
            set_active_account("a"),
            "set_active_account",
            json!(["a"]),
        );
        for f in ["home", "instances", "rail"] {
            row(
                &format!("layouts/critlayout/{f}.js"),
                k::list_instances(),
                "list_instances",
                json!([]),
            );
        }
        row(
            "layouts/critlayout/instances.js",
            open_folder_of("i"),
            "open_instance_folder",
            json!(["i"]),
        );
        let i = "layouts/critlayout/import.js";
        row(i, list_import_sources(), "list_import_sources", json!([]));
        row(i, pick_import_folder(), "pick_import_folder", json!([]));
        let s = "layouts/critlayout/servers.js";
        row(s, horizon_status(), "horizon_status", json!([]));
        row(
            s,
            horizon_server_status(),
            "horizon_server_status",
            json!([]),
        );
        let sk = "layouts/critlayout/skins.js";
        row(sk, get_skin_profile("a"), "get_skin_profile", json!(["a"]));
        row(
            sk,
            equip_cape(true, "a", Some("c")),
            "set_offline_cape",
            json!(["a", "c"]),
        );
        row(
            sk,
            equip_cape(true, "a", None),
            "set_offline_cape",
            json!(["a", null]),
        );
        row(
            sk,
            equip_cape(false, "a", Some("c")),
            "set_cape",
            json!(["a", "c"]),
        );
        row(sk, equip_cape(false, "a", None), "set_cape", json!(["a"]));
        row(
            sk,
            upload_skin("a", "QQ==", "slim"),
            "upload_skin",
            json!(["a", "QQ==", "slim"]),
        );
    }

    #[test]
    fn xmcl_and_leather_pages_and_the_shared_chrome() {
        row(
            "layouts/xmcllayout/index.js",
            k::list_instances(),
            "list_instances",
            json!([]),
        );
        let i = "layouts/xmcllayout/instance.js";
        row(i, Kind::Mods.list("i"), "list_mods", json!(["i"]));
        row(i, Kind::Resource.list("i"), "packs_view", json!(["i"]));
        row(
            i,
            crate::u5::worlds::list_worlds("i"),
            "list_worlds",
            json!(["i"]),
        );
        row(
            i,
            list_screenshots("i", 4),
            "list_screenshots",
            json!(["i", 4]),
        );
        row(i, k::get_instance("i"), "get_instance", json!(["i"]));
        row(i, open_folder_of("i"), "open_instance_folder", json!(["i"]));
        row(
            "layouts/leatherlayout/home.js",
            k::list_instances(),
            "list_instances",
            json!([]),
        );
        row(
            "layouts/leatherlayout/horizon.js",
            k::list_instances(),
            "list_instances",
            json!([]),
        );
        row(
            "components/titlebar.js",
            window_resize(1200, 700),
            "window_resize",
            json!([1200, 700]),
        );
        for a in ["minimize", "maximize", "close"] {
            row(
                "components/titlebar.js",
                window_action(a),
                "window_action",
                json!([a]),
            );
        }
        assert_eq!(window_resize(100, 100).args, vec![json!(900), json!(600)]);
    }
}
