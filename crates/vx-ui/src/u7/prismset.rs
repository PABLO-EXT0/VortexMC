//! Prism Layout's own Settings pages (layouts/prismlayout/gpages.js): General, Language, Minecraft. Every Prism setting VortexMC
//! has is live (the same config keys the VortexMC sections write); the others are drawn disabled. Appearance and Java are the
//! VortexMC sections of the same name; Accounts is the table in ui/layout_prism.slint.

use super::settings::Env;
use super::{b, n, s, tr, Act, Ev, Fld};
use serde_json::{json, Value};

/// (id, label key, icon): Prism's page list in Prism's order.
pub const PAGES: [(&str, &str, &str); 6] = [
    ("p-general", "prismlayout.tab_general", "settings"),
    ("p-language", "prismlayout.language", "globe"),
    ("appearance", "prismlayout.appearance", "palette"),
    ("p-minecraft", "prismlayout.minecraft", "box"),
    ("java", "prismlayout.tab_java", "cpu"),
    ("accounts", "routes.accounts", "user"),
];

/// The sections VortexMC adds under its own heading (its Look and Java are Prism's Appearance and Java above).
pub const VORTEX: [&str; 9] = [
    "layout",
    "home",
    "motion",
    "launcher",
    "downloads",
    "storage",
    "security",
    "updates",
    "about",
];

pub fn is_page(id: &str) -> bool {
    PAGES.iter().any(|p| p.0 == id)
}

pub fn pick(id: &str) -> Option<&'static str> {
    PAGES.iter().map(|p| p.0).find(|p| *p == id)
}

fn p(k: &str) -> String {
    tr(&format!("prismlayout.{k}"))
}

/// A check box Prism has and VortexMC has no backend for: drawn, disabled.
fn off(k: &str) -> Fld {
    Fld::switch(&format!("na-{k}"), &p(k), "", false, false)
}

/// A text row with a Browse button beside it.
fn path_row(key: &str, label: &str, value: &str, enabled: bool) -> Fld {
    let mut f = Fld::text(key, label, "", value, "").with_enabled(false);
    f.options = vec![p("browse")];
    f.icon = "browse".into();
    f.flags = vec![enabled];
    f
}

fn radios(key: &str, label: &str, opts: &[(&str, String)], cur: &str, on: bool) -> Fld {
    let mut f = Fld::choice(key, label, "", opts, cur);
    f.kind = "radio";
    f.enabled = on;
    f
}

pub fn general(env: &Env) -> Vec<Fld> {
    let ui = &env.ui;
    let st = crate::layout_pages::prism::state(ui);
    let sort = match s(ui, "instances_sort") {
        "" => "recent",
        v => v,
    };
    let instances = env
        .paths
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .map(|v| s(v, "instances").to_string())
        .unwrap_or_default();
    let l = &env.config["launcher"];
    let parallel = n(&env.config["downloads"], "max_parallel");
    let mut out = vec![
        Fld::head(&p("user_interface")),
        radios(
            "pl-sort",
            &p("instance_sorting"),
            &[
                ("name", p("sort_by_name")),
                ("recent", p("sort_by_last_launched")),
                ("played", p("sort_by_played")),
            ],
            sort,
            true,
        ),
        radios(
            "na-rename",
            &p("instance_renaming"),
            &[
                ("ask", p("rename_ask")),
                ("always", p("rename_always")),
                ("never", p("rename_never")),
            ],
            "never",
            false,
        ),
        Fld::switch(
            "pl-menubar",
            &p("menubar_instead"),
            "",
            b(&st, "menubar"),
            true,
        ),
        Fld::switch(
            "pl-dblclick",
            &p("edit_on_double_click"),
            "",
            b(&st, "edit_on_double_click"),
            true,
        ),
        Fld::head(&p("updater")),
        Fld::switch(
            "check_updates",
            &p("check_updates_auto"),
            "",
            b(l, "check_updates"),
            true,
        ),
        Fld::text("na-often", &p("how_often"), "", &p("on_start"), "").with_enabled(false),
        Fld::head(&p("folders")),
        path_row("na-f-instances", &p("folder_instances"), &instances, false),
    ];
    for (k, label) in [
        ("na-f-mods", "folder_mods"),
        ("na-f-icons", "folder_icons"),
        ("na-f-java", "folder_java_auto"),
        ("na-f-skins", "folder_skins_dir"),
        ("na-f-downloads", "folder_downloads"),
    ] {
        out.push(path_row(k, &p(label), "", false));
    }
    out.push(Fld::note(&p("data_folder_note")));
    out.push(Fld::head(&p("mods_and_modpacks")));
    for k in [
        "check_subfolders",
        "move_blocked",
        "keep_metadata",
        "install_deps",
        "detect_incompat",
    ] {
        out.push(off(k));
    }
    out.push(Fld::head(&p("console")));
    out.push(Fld::text("na-log", &p("log_limit"), "", "100000", "").with_enabled(false));
    out.push(off("stop_logging"));
    out.push(Fld::head(&p("tasks")));
    out.push(Fld::text(
        "pl-parallel",
        &p("download_limit"),
        "",
        &(parallel as i64).to_string(),
        "",
    ));
    for (k, label, v) in [
        ("na-retry", "retry_limit", "3"),
        ("na-tasks", "task_limit", "10"),
        ("na-http", "http_timeout", "10"),
    ] {
        out.push(Fld::text(k, &p(label), "", v, "").with_enabled(false));
    }
    out
}

pub fn language(_env: &Env) -> Vec<Fld> {
    let mut f = radios(
        "pl-language",
        &p("language"),
        &[("en", "English".to_string())],
        "en",
        true,
    );
    f.hint = p("language_note");
    vec![Fld::head(&p("language")), f]
}

pub fn minecraft(env: &Env) -> Vec<Fld> {
    let l = &env.config["launcher"];
    let mut out = vec![
        Fld::head(&p("game_window")),
        off("start_maximized"),
        Fld::text("na-size", &p("window_size"), "", "", "854 × 480").with_enabled(false),
        Fld::switch(
            "minimize_on_launch",
            &p("hide_launcher_on_open"),
            "",
            b(l, "minimize_on_launch"),
            true,
        ),
        off("quit_on_close"),
        Fld::head(&p("console_window")),
    ];
    for k in [
        "console_on_launch",
        "console_on_crash",
        "console_hide_on_quit",
    ] {
        out.push(off(k));
    }
    out.push(Fld::head(&p("global_datapacks")));
    out.push(Fld::text("na-datapacks", &p("folder_path"), "", "datapacks", "").with_enabled(false));
    out.push(Fld::head(&p("game_time")));
    for k in [
        "show_time",
        "record_time",
        "show_total_time",
        "time_in_hours",
    ] {
        out.push(off(k));
    }
    out
}

pub fn build(id: &str, env: &Env) -> Option<Vec<Fld>> {
    Some(match id {
        "p-general" => general(env),
        "p-language" => language(env),
        "p-minecraft" => minecraft(env),
        _ => return None,
    })
}

/// The events of Prism's own rows (the ones VortexMC's sections already handle, like `check_updates`, are not here).
pub fn on_event(key: &str, ev: &Ev, env: &Env) -> Option<Vec<Act>> {
    let ui = |pairs: Value| vec![Act::Ui(pairs.as_object().cloned().unwrap_or_default())];
    Some(match (key, ev) {
        ("pl-sort", Ev::Choose(v)) => ui(json!({"instances_sort": v})),
        ("pl-menubar", Ev::Toggle(on)) => ui(json!({"prismlayout":
            crate::layout_pages::prism::saved(&env.ui, json!({"menubar": on}))})),
        ("pl-dblclick", Ev::Toggle(on)) => ui(json!({"prismlayout":
            crate::layout_pages::prism::saved(&env.ui, json!({"edit_on_double_click": on}))})),
        ("pl-parallel", Ev::Text(v)) => match v.trim().parse::<i64>() {
            Ok(n) if (1..=32).contains(&n) => vec![
                Act::Config(json!({"downloads": {"max_parallel": n}}), false),
                Act::Redraw,
            ],
            _ => vec![Act::Redraw],
        },
        _ => return None,
    })
}
