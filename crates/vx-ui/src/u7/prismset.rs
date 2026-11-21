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
    ("p-appearance", "prismlayout.appearance", "palette"),
    ("p-minecraft", "prismlayout.minecraft", "box"),
    ("p-java", "prismlayout.tab_java", "cpu"),
    ("accounts", "routes.accounts", "user"),
];

/// The sections VortexMC adds under its own heading; one named like a Prism page says whose it is (gpages "vortex_named").
pub const VORTEX: [&str; 11] = [
    "appearance",
    "layout",
    "home",
    "motion",
    "launcher",
    "java",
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
    let g = Fld::grid(
        "pl-language",
        &p("language"),
        &[(&p("language"), 0), (&p("col_progress"), 90)],
        vec![("en".into(), vec!["English".into(), "100%".into()])],
        "en",
        200,
    );
    vec![Fld::head(""), g, Fld::note(&p("language_note"))]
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

/// The Theme list of the Appearance page: Prism's own look, VortexMC's themes, the saved ones.
pub fn appearance(env: &Env) -> Vec<Fld> {
    let cards = super::settings::theme_cards(env);
    let look = crate::layouts::entry("prismlayout").look;
    let ui = &env.ui;
    let prism_on = look["theme_id"] == ui["theme_id"]
        && look["colors"] == ui["colors"]
        && look["theme_id"].is_string();
    let mut opts: Vec<(&str, String)> = vec![("prism", p("theme_prism"))];
    for (id, label) in cards.ids.iter().zip(&cards.options) {
        opts.push((id.as_str(), label.clone()));
    }
    let active = cards
        .ids
        .get(cards.current.max(0) as usize)
        .map_or("", |s| s.as_str());
    let cur = if prism_on { "prism" } else { active };
    let mut icons = Fld::select(
        "na-icons",
        &p("icons_label"),
        "",
        &[("lucide", p("icons_lucide"))],
        "lucide",
    );
    icons.enabled = false;
    let mut out = vec![
        Fld::head(&p("theming")),
        Fld::select("theme-card", &p("theme_label"), "", &opts, cur),
        Fld::button("pl-open-themes", &p("open_folder"), "folder"),
        icons,
        Fld::text("na-cat", &p("cat_pack"), "", "", "").with_enabled(false),
        Fld::note(&p("more_looks_note")),
        Fld::head(&p("settings_box")),
        Fld::text("na-font", &p("console_font"), "", "", "").with_enabled(false),
        off("enable_cat"),
        Fld::head(&p("preview")),
    ];
    for k in [
        "preview_info",
        "preview_warn",
        "preview_error",
        "preview_debug",
    ] {
        out.push(Fld::note(&p(k)));
    }
    out
}

/// Prism's page tabs: (id, label key, usable). Java opens on its installations as the webview does.
pub fn tabs(page: &str) -> Vec<(&'static str, &'static str, bool)> {
    match page {
        "p-java" => vec![
            ("general", "prismlayout.tab_general", true),
            ("installs", "prismlayout.tab_installations", true),
        ],
        "p-minecraft" => vec![
            ("general", "prismlayout.tab_general", true),
            ("tweaks", "prismlayout.tab_tweaks", false),
            ("commands", "prismlayout.tab_commands", false),
            ("env", "prismlayout.tab_env", false),
        ],
        _ => vec![],
    }
}

pub fn tab_pick(id: &str) -> &'static str {
    ["general", "installs"]
        .into_iter()
        .find(|t| *t == id)
        .unwrap_or("")
}

/// The tab on show for `page` ("" when the page has none).
pub fn tab_now(page: &str, chosen: &str) -> &'static str {
    match page {
        "p-java" => match tab_pick(chosen) {
            "" => "installs",
            t => t,
        },
        "p-minecraft" => "general",
        _ => "",
    }
}

/// Prism's Java page. Installations: VortexMC's installed Javas. General: what Prism's General tab holds, drawn disabled.
pub fn java(env: &Env, tab: &str) -> Vec<Fld> {
    if tab == "installs" {
        return super::settings::java_rows_as(env, true);
    }
    vec![
        Fld::head(&p("java_installation")),
        off("auto_detect_java"),
        Fld::text("na-jexe", &p("java_executable"), "", "", "").with_enabled(false),
        off("auto_download_java"),
        off("skip_java_checks"),
        Fld::head(&p("memory")),
        Fld::text("na-jmin", &p("min_memory"), "", "", "").with_enabled(false),
        Fld::text("na-jmax", &p("max_memory"), "", "", "").with_enabled(false),
        Fld::head(&p("java_arguments")),
        Fld::text("na-jargs", "", "", "", "").with_enabled(false),
        Fld::note(&p("java_per_instance_note")),
    ]
}

pub fn build(id: &str, env: &Env) -> Option<Vec<Fld>> {
    build_tab(id, "", env)
}

pub fn build_tab(id: &str, tab: &str, env: &Env) -> Option<Vec<Fld>> {
    Some(match id {
        "p-appearance" => appearance(env),
        "p-java" => java(env, tab_now(id, tab)),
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
        ("theme-card", Ev::Choose(id)) if id == "prism" => {
            let mut look = crate::layouts::entry("prismlayout")
                .look
                .as_object()
                .cloned()
                .unwrap_or_default();
            look.insert("preset_id".into(), json!(""));
            vec![Act::Ui(look), Act::Redraw]
        }
        ("pl-open-themes", Ev::Press) => {
            vec![Act::Run(super::call("open_folder", vec![json!("themes")]))]
        }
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
