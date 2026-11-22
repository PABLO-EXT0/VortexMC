//! XMCL's chrome and page labels as data for the `XM` global (ui/layout_xmcl.slint): which rail item is current, the rail's
//! instances (xmcllayout/index.js: the six last played, plus the one on screen), and the translated labels. Nothing here is
//! built while another layout is active (`clear` empties the lists).

use crate::i18n::t;
use crate::shell::ui::{AppWindow, XInst, XMeta, XRow, XM};
use serde_json::Value;
use slint::{ComponentHandle, Model, ModelRc, VecModel};

/// XMCL lists every instance in its rail; VortexMC keeps the rest on its Instances page.
const RAIL_INSTANCES: usize = 6;

/// Which fixed rail item a route lights (index.js `match`).
pub fn selected(route: &str) -> &'static str {
    match route {
        "home" | "accounts" | "skin" => "home",
        "discover" | "horizon-project" => "store",
        "horizon" => "horizon",
        "instances" => "instances",
        "settings" | "security" | "trash" | "design" | "themelab" => "settings",
        _ => "",
    }
}

/// The first letters of the name, two words at most (index.js `initials`).
pub fn initials(name: &str) -> String {
    let mut out = String::new();
    for w in name
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .take(2)
    {
        out.extend(w.chars().next().into_iter().flat_map(char::to_uppercase));
    }
    if out.is_empty() {
        "?".into()
    } else {
        out
    }
}

/// The rail's instances: most recently played first, six at most; the one on screen (`open`, by name) is always in it.
pub fn rail(
    list: &[Value],
    open: Option<&str>,
) -> Vec<(String, String, String, String, String, bool)> {
    let s = |i: &Value, k: &str| i[k].as_str().unwrap_or("").to_string();
    let played = |i: &Value| i["last_played"].as_f64().unwrap_or(0.0);
    let mut sorted: Vec<&Value> = list.iter().collect();
    sorted.sort_by(|a, b| played(b).total_cmp(&played(a)));
    let mut shown: Vec<&Value> = sorted.iter().take(RAIL_INSTANCES).copied().collect();
    if let Some(o) = open.and_then(|n| list.iter().find(|i| i["name"].as_str() == Some(n))) {
        if !shown.iter().any(|i| i["id"] == o["id"]) {
            shown.pop();
            shown.push(o);
        }
    }
    shown
        .into_iter()
        .map(|i| {
            let name = s(i, "name");
            let sel = open == Some(name.as_str());
            (
                s(i, "id"),
                initials(&name),
                name,
                s(i, "mc_version"),
                s(i, "loader_version"),
                sel,
            )
        })
        .collect()
}

static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether XMCL is the layout on screen (Discover loads its two extra rows only then).
pub fn on() -> bool {
    ON.load(std::sync::atomic::Ordering::Relaxed)
}

/// Fill (xmcl) or empty (any other layout) the `XM` global.
pub fn paint(win: &AppWindow, on: bool, route: &str, title: &str, instances: &[Value]) {
    ON.store(on, std::sync::atomic::Ordering::Relaxed);
    let g = win.global::<XM>();
    if !on {
        if g.get_insts().row_count() > 0 {
            g.set_insts(ModelRc::default());
        }
        return;
    }
    g.set_sel(selected(route).into());
    let open = (route == "instance").then_some(title);
    g.set_insts(ModelRc::new(VecModel::from(
        rail(instances, open)
            .into_iter()
            .map(|(id, ini, name, mc, loader, sel)| XInst {
                id: id.into(),
                name: name.into(),
                initials: ini.into(),
                mc: mc.into(),
                loader: loader.into(),
                selected: sel,
            })
            .collect::<Vec<_>>(),
    )));
    g.set_back_label(t("common.back").into());
    g.set_home_label(t("routes.home").into());
    g.set_store_label(t("common.discover").into());
    g.set_horizon_label(t("common.horizon").into());
    g.set_all_label(t("xmcllayout.all_instances").into());
    g.set_add_label(t("common.new_instance").into());
    g.set_settings_label(t("common.settings").into());
    g.set_instances_label(t("common.instances").into());
    g.set_search_label(t("xmcllayout.quick_action").into());
    g.set_tasks_label(t("xmcllayout.task_manager").into());
    g.set_help_label(t("xmcllayout.help").into());
    g.set_bell_label(t("notify.notifications").into());
    g.set_launch_label(t("home_launch.launch").into());
    g.set_news_title(t("xmcllayout.news").into());
    g.set_read_more(t("xmcllayout.read_more").into());
    g.set_feedback_label(t("xmcllayout.feedback").into());
    g.set_current_title(t("xmcllayout.current_instance").into());
    g.set_more_label(t("xmcllayout.more_from_vortex").into());
    g.set_edit_skin_label(t("common.skin").into());
    // ModpackMarket (Discover)
    g.set_d_source(t("xmcllayout.market_source").into());
    g.set_d_sort(t("discover_filters.sort_by").into());
    g.set_d_versions(t("xmcllayout.market_game_versions").into());
    g.set_d_loaders(t("xmcllayout.market_mod_loaders").into());
    g.set_d_category(t("discover_filters.category").into());
    g.set_d_trending(t("xmcllayout.market_trending").into());
    g.set_d_latest(t("xmcllayout.market_latest").into());
    g.set_d_browse(t("packs.browse").into());
    g.set_d_more(t("xmcllayout.market_more").into());
    g.set_d_less(t("xmcllayout.market_less").into());
}

/// The instance page's strip, content rows and labels (instance.js `meta`, `contentCard`). `tiles` are the Overview tiles as
/// (tab, value) so the counts are the ones Overview shows; `last_played` is the Details row's text.
pub fn instance(win: &AppWindow, inst: &Value, last_played: &str, tiles: &[(String, String)]) {
    let g = win.global::<XM>();
    let s = |k: &str| inst[k].as_str().unwrap_or("");
    let loader = s("loader");
    let version = if loader.is_empty() {
        s("mc_version").to_string()
    } else {
        format!("{}-{}{}", s("mc_version"), loader, s("loader_version"))
    };
    let m = |icon: &str, key: &str, value: String| XMeta {
        icon: icon.into(),
        label: t(key).into(),
        value: value.into(),
    };
    let mut meta = vec![m("box", "common.version", version)];
    if !loader.is_empty() {
        let name = loader[..1].to_uppercase() + &loader[1..];
        meta.push(m(
            "puzzle",
            "common.mod_loader",
            format!("{name} {}", s("loader_version")),
        ));
    }
    let played = inst["playtime_s"].as_f64().unwrap_or(0.0);
    meta.push(m(
        "clock",
        "instance_overview.time_played",
        if played > 0.0 {
            crate::u5::card::format_playtime(played)
        } else {
            t("xmcllayout.never_played")
        },
    ));
    meta.push(m(
        "rotate-ccw",
        "instance_overview.last_played",
        last_played.to_string(),
    ));
    g.set_meta(ModelRc::new(VecModel::from(meta)));
    let tile = |tab: &str| {
        tiles
            .iter()
            .find(|x| x.0 == tab)
            .map(|x| x.1.clone())
            .unwrap_or_default()
    };
    let id = crate::router::percent_encode(s("id"));
    let row = |icon: &str, text: String, tab: &str, link: String| XRow {
        icon: icon.into(),
        text: text.into(),
        tab: tab.into(),
        link: link.into(),
    };
    let mut rows = vec![];
    // a Horizon instance has no loader, but its Mods tab (the Horizon mods page) is the same way in
    if inst["type"] == "horizon" {
        rows.push(row("puzzle", t("common.mods"), "mods", String::new()));
    } else if !loader.is_empty() {
        rows.push(row(
            "puzzle",
            t_count("xmcllayout.mods_enabled", &tile("mods")),
            "mods",
            String::new(),
        ));
    }
    rows.push(row(
        "palette",
        t("xmcllayout.resource_packs"),
        "",
        format!("#/packs?id={id}"),
    ));
    rows.push(row(
        "layers",
        t("xmcllayout.shader_pack"),
        "",
        format!("#/packs?id={id}"),
    ));
    rows.push(row(
        "globe",
        t_count("xmcllayout.worlds_count", &tile("worlds")),
        "worlds",
        String::new(),
    ));
    g.set_content_rows(ModelRc::new(VecModel::from(rows)));
    g.set_menu_title(t("xmcllayout.instance_settings").into());
    g.set_menu_foot(format!("Minecraft {}", s("mc_version")).into());
    g.set_content_title(t("instance.content").into());
    g.set_install_label(t("common.install").into());
    g.set_prev_label(t("common.previous").into());
    g.set_next_label(t("common.next").into());
    g.set_shots_label(t("instance_screenshots.screenshots").into());
    g.set_log_label(t("instance_console.console").into());
    g.set_folder_label(t("instance.open_folder").into());
    g.set_share_label(t("common.export").into());
}

fn t_count(key: &str, n: &str) -> String {
    crate::i18n::t_count(key, n.trim().parse().unwrap_or(0), &[])
}

thread_local! {
    /// Finished rows the player cleared in the Task Manager; the tasks stay in the store (tasks.js `cleared`).
    static CLEARED: std::cell::RefCell<std::collections::BTreeSet<String>> = const { std::cell::RefCell::new(std::collections::BTreeSet::new()) };
}

/// The Task Manager's rows: what has not been cleared, newest first.
pub fn shown(all: &[crate::layout_dialogs::TaskRow]) -> Vec<crate::layout_dialogs::TaskRow> {
    CLEARED.with(|c| crate::layout_dialogs::shown_tasks(all, &c.borrow()))
}

/// "Clear Finished Tasks".
pub fn clear_finished_now(tasks: &[crate::kit::tasks::Task]) {
    let rows: Vec<_> = tasks
        .iter()
        .map(|t| crate::layout_dialogs::TaskRow {
            id: t.id.clone(),
            running: t.running(),
            finished: t.finished.is_some(),
            started: t.started,
            rate: None,
        })
        .collect();
    CLEARED.with(|c| crate::layout_dialogs::clear_finished(&rows, &mut c.borrow_mut()));
}

/// A rail click -> the hash it opens (`None`: the caller does something else: back, add).
pub fn href(action: &str) -> Option<String> {
    Some(match action {
        "home" => "#/".into(),
        "store" => "#/discover".into(),
        "horizon" => "#/horizon".into(),
        "instances" => "#/instances".into(),
        "settings" => "#/settings".into(),
        a => format!("#/instance?id={}", urlencode(a.strip_prefix("inst:")?)),
    })
}

fn urlencode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn initials_two_words() {
        assert_eq!(initials("Create: Above and Beyond"), "CA");
        assert_eq!(initials("Fabric Daily"), "FD");
        assert_eq!(initials("neoforge"), "N");
        assert_eq!(initials("--"), "?");
    }

    #[test]
    fn routes_light_the_right_item() {
        assert_eq!(selected("skin"), "home");
        assert_eq!(selected("themelab"), "settings");
        assert_eq!(selected("instance"), "");
    }

    #[test]
    fn rail_is_recent_first_and_keeps_the_open_one() {
        let l: Vec<Value> = (0..9)
            .map(|i| json!({"id": format!("i{i}"), "name": format!("N{i}"), "last_played": i as f64}))
            .collect();
        let r = rail(&l, Some("N0"));
        assert_eq!(r.len(), 6);
        assert_eq!(r[0].0, "i8");
        assert!(r.iter().any(|x| x.0 == "i0" && x.5));
    }

    #[test]
    fn hrefs() {
        assert_eq!(href("inst:a b").unwrap(), "#/instance?id=a%20b");
        assert!(href("add").is_none());
    }
}
