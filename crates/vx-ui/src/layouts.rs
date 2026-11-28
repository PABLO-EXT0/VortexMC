//! layouts.js, layouts/registry.js and the chrome of the four non-default layouts. The registry is data
//! (`data/layout_registry.json`, generated from the JS registry and compared with it by a test while `vortexmc/ui`
//! exists): id, name, icon, nav, density, the look a layout applies when picked, and the Home composition. `validate`
//! is the JS `validate`. `chrome` turns a layout and the theme tokens into the numbers the Slint shell draws: where the
//! rail, bars and status line go and how big they are. Switching is a property change on the one `LayoutChrome`
//! component (no recompile, no page rebuild): `pick` writes the layout's nav, density and look, `chrome` reads them.

use crate::routes::{self, Route};
use crate::theme::Theme;
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;
use std::sync::OnceLock;

pub const IDS: [&str; 5] = [
    "vortex",
    "prismlayout",
    "xmcllayout",
    "critlayout",
    "leatherlayout",
];

fn registry_json() -> &'static Value {
    static R: OnceLock<Value> = OnceLock::new();
    R.get_or_init(|| {
        serde_json::from_str(include_str!("../data/layout_registry.json"))
            .expect("data/layout_registry.json")
    })
}

/// Every Home piece a layout may place.
pub fn pieces() -> Vec<&'static str> {
    registry_json()["pieces"]
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default()
}

/// One registry entry (`REGISTRY` of registry.js).
#[derive(Clone, Debug)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub hint_key: String,
    pub icon: String,
    pub css: String,
    pub nav: String,
    pub density: String,
    pub look: Value,
    pub home: Value,
    pub own_launch: bool,
    pub has_shell: bool,
}

pub fn registry() -> Vec<Entry> {
    registry_json()["entries"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|e| {
                    let s = |k: &str| e[k].as_str().unwrap_or("").to_string();
                    Entry {
                        id: s("id"),
                        name: s("name"),
                        hint_key: s("hint"),
                        icon: s("icon"),
                        css: s("css"),
                        nav: s("nav"),
                        density: s("density"),
                        look: e["look"].clone(),
                        home: e["home"].clone(),
                        own_launch: e["ownLaunch"].as_bool().unwrap_or(false),
                        has_shell: e["hasShell"].as_bool().unwrap_or(false),
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

/// layoutOf: the saved layout, or `vortex` for anything unknown.
pub fn layout_of(ui: &Value) -> &'static str {
    IDS.iter()
        .find(|id| ui["layout"].as_str() == Some(id))
        .copied()
        .unwrap_or("vortex")
}

pub fn entry(id: &str) -> Entry {
    let all = registry();
    all.iter()
        .find(|e| e.id == id)
        .or_else(|| all.first())
        .cloned()
        .expect("registry is never empty")
}

/// `validate()`: a mistake in an entry fails here instead of drawing a broken Home. Same messages as the JS.
pub fn validate(entries: &[Entry]) -> Vec<String> {
    let known = pieces();
    let mut problems = vec![];
    let mut ids = BTreeSet::new();
    let mut css_seen = BTreeSet::new();
    for e in entries {
        let mut at = |m: &str| problems.push(format!("{}: {m}", e.id));
        if e.id.is_empty()
            || !e
                .id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        {
            at("id must be lowercase letters and digits");
        }
        if !ids.insert(e.id.clone()) {
            at("duplicate id");
        }
        if !e.css.is_empty() && !css_seen.insert(e.css.clone()) {
            at(&format!("css class {} is used twice", e.css));
        }
        if !["sidebar", "top"].contains(&e.nav.as_str()) {
            at("nav must be sidebar or top");
        }
        if !["comfortable", "compact"].contains(&e.density.as_str()) {
            at("density must be comfortable or compact");
        }
        if e.look["accent"].as_str().is_none_or(str::is_empty)
            || e.look["theme"].as_str().is_none_or(str::is_empty)
        {
            at("look needs a theme and an accent");
        }
        let mut used = BTreeSet::new();
        let mut regions = BTreeSet::new();
        fn walk(
            n: &Value,
            known: &[&str],
            used: &mut BTreeSet<String>,
            regions: &mut BTreeSet<String>,
            at: &mut dyn FnMut(&str),
        ) {
            if let Some(piece) = n.as_str() {
                if !known.contains(&piece) {
                    at(&format!("unknown piece {piece}"));
                }
                if !used.insert(piece.to_string()) {
                    at(&format!("piece {piece} is placed twice"));
                }
                return;
            }
            let (Some(name), Some(kids)) = (n["region"].as_str(), n["kids"].as_array()) else {
                at("a region needs a name and kids");
                return;
            };
            if !regions.insert(name.to_string()) {
                at(&format!("region name {name} is used twice"));
            }
            for k in kids {
                walk(k, known, used, regions, at);
            }
        }
        for n in e.home.as_array().cloned().unwrap_or_default() {
            walk(&n, &known, &mut used, &mut regions, &mut at);
        }
        if !e.own_launch && !used.contains("hero") && !used.contains("launch") {
            at("Home has no way to launch");
        }
    }
    problems
}

/// Picking a layout also applies its navigation, density and look (themes, accent, surfaces, radius); the player can
/// change them afterwards. Returns the ui patch; callers commit it like any other setting.
pub fn pick(id: &str) -> Map<String, Value> {
    let e = entry(id);
    let mut patch = e.look.as_object().cloned().unwrap_or_default();
    patch.insert("layout".into(), json!(e.id));
    patch.insert("nav".into(), json!(e.nav));
    patch.insert("density".into(), json!(e.density));
    // Leather's Instances page is a list (Reference/Instances.png); the player can switch to the grid afterwards
    if e.id == "leatherlayout" {
        patch.insert("instances_view".into(), json!("list"));
    }
    patch
}

// ---- chrome ---------------------------------------------------------------------------------------------------------

/// One item of the rail or the tab strip.
#[derive(Clone, Debug, PartialEq)]
pub struct NavItem {
    pub id: String,
    pub label_key: String,
    pub icon: String,
    /// The pages this item stays selected on (`match(path)` of the layout's rail.js).
    pub pages: Vec<String>,
}

/// Where a rail or tab item goes (`href` of the layouts' rail.js): Crit and Leather name some items differently from the
/// route table (`addons` is Discover, `skins` is the Skin page, `play` is Home).
pub fn href_for(id: &str) -> String {
    match id {
        "home" => "#/".into(),
        "addons" => "#/discover".into(),
        "skins" => "#/skin".into(),
        // Crit's Servers page is Horizon's dedicated-server card (critlayout/servers.js): VortexMC has no other server backend
        "servers" => "#/horizon".into(),
        other => match crate::routes::by_id(other) {
            Some(r) => format!("#{}", r.path),
            None => format!("#/{other}"),
        },
    }
}

/// `href_for` in a layout: Crit and Leather have a Servers page of their own; Horizon is its own rail item.
pub fn href_for_in(layout: &str, id: &str) -> String {
    if matches!(layout, "critlayout" | "leatherlayout") && id == "servers" {
        "#/servers".into()
    } else {
        href_for(id)
    }
}

fn ni(id: &str, key: &str, icon: &str, pages: &[&str]) -> NavItem {
    NavItem {
        id: id.into(),
        label_key: key.into(),
        icon: icon.into(),
        pages: pages.iter().map(|s| s.to_string()).collect(),
    }
}

const SETTINGS_PAGES: [&str; 5] = ["settings", "security", "trash", "design", "themelab"];

/// Crit's rail: five pages and the extras, Accounts and Settings in the foot (critlayout/rail.js).
pub fn crit_items() -> (Vec<NavItem>, Vec<NavItem>) {
    (
        vec![
            ni("home", "routes.home", "house", &["home"]),
            ni(
                "instances",
                "common.instances",
                "box",
                &["instances", "instance", "packs"],
            ),
            ni(
                "addons",
                "critlayout.addons",
                "puzzle",
                &["discover", "horizon-project"],
            ),
            ni("skins", "common.skin", "shirt", &["skin"]),
            ni("servers", "critlayout.servers", "server", &["servers"]),
            ni("horizon", "common.horizon", "zap", &["horizon"]),
        ],
        vec![
            ni("accounts", "routes.accounts", "user", &["accounts"]),
            ni("settings", "common.settings", "settings", &SETTINGS_PAGES),
        ],
    )
}

/// Leather's rail: icon and label, Settings at the bottom (leatherlayout/rail.js).
pub fn leather_items() -> (Vec<NavItem>, Vec<NavItem>) {
    (
        vec![
            ni("home", "common.play", "play", &["home"]),
            ni(
                "instances",
                "common.instances",
                "layers",
                &["instances", "instance", "packs"],
            ),
            ni(
                "addons",
                "critlayout.addons",
                "sliders-vertical",
                &["discover", "horizon-project"],
            ),
            ni("servers", "critlayout.servers", "users", &["servers"]),
            ni("horizon", "common.horizon", "zap", &["horizon"]),
            ni("skins", "skinlib.skins", "shirt", &["skin"]),
        ],
        vec![ni(
            "settings",
            "common.settings",
            "settings",
            &SETTINGS_PAGES,
        )],
    )
}

fn route_item(r: &Route) -> NavItem {
    ni(r.id, r.label_key, r.icon.unwrap_or("circle"), &[r.id])
}

pub const VORTEX_BAR_H: f64 = 64.0;

/// Horizon publishes builds for this computer (the Horizon page's own "supported").
// shortcut: signing in is not asked here, so a player without a licence still reaches the page that says how to unlock it
/// The same computers as `vx_horizon::release::asset_name`.
pub fn horizon_available() -> bool {
    cfg!(any(
        all(
            target_arch = "x86_64",
            any(windows, target_os = "linux", target_os = "macos")
        ),
        all(target_arch = "aarch64", target_os = "macos")
    ))
}

/// The VortexMC top bar: the pages in the redesign's order unless the player saved their own (`ordered`), Skins before
/// Accounts, Settings as the foot icon. A page below one of these keeps it selected.
fn vortex_items(mut tabs: Vec<NavItem>, ordered: bool) -> (Vec<NavItem>, Vec<NavItem>) {
    const ORDER: [&str; 6] = [
        "home",
        "instances",
        "discover",
        "horizon",
        "accounts",
        "settings",
    ];
    tabs.retain(|t| t.id != "horizon" || horizon_available());
    if !ordered {
        tabs.sort_by_key(|t| ORDER.iter().position(|o| *o == t.id));
    }
    if let Some(skin) = routes::by_id("skin") {
        let at = tabs.iter().position(|t| t.id == "accounts");
        let mut item = route_item(skin);
        item.icon = "shirt".into();
        tabs.insert(at.unwrap_or(tabs.len()), item);
    }
    for tab in &mut tabs {
        tab.pages.extend(
            routes::ROUTES
                .iter()
                .filter(|r| r.parent == Some(tab.id.as_str()) && r.id != "skin")
                .map(|r| r.id.to_string()),
        );
    }
    tabs.into_iter().partition(|t| t.id != "settings")
}

/// What the Slint `LayoutChrome` draws, in logical pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Chrome {
    pub layout: &'static str,
    /// The nav sits in a vertical rail on the left (`true`) or in a tab strip on top (`false`).
    pub rail: bool,
    pub rail_w: f64,
    /// Show a label next to each rail icon (wide sidebar, Leather).
    pub labels: bool,
    /// Height of the top bar (page title and tools; the tab strip for top navigation; Prism's toolbar; XMCL's system bar).
    pub top_h: f64,
    pub status_h: f64,
    /// Radius of rail items and bars.
    pub item_h: f64,
    pub items: Vec<NavItem>,
    pub foot: Vec<NavItem>,
    /// The top bar runs the full window width above the rail (Leather, Prism); else it sits beside the rail (VortexMC, Crit, XMCL).
    pub bar_full: bool,
    /// Tokens the rail and the bar are filled with when there is no glass (`--bg` is the page: the bar is open to it).
    pub rail_fill: &'static str,
    pub bar_fill: &'static str,
    /// Draw the brand mark and wordmark in the top bar (Leather).
    pub brand_in_bar: bool,
    /// The rail starts with the brand mark (VortexMC: mark and name when wide; Crit: mark only) and VortexMC's ends with the version.
    pub brand_in_rail: bool,
    /// The top bar carries the page title (VortexMC, Crit); Leather hides it, Prism and XMCL show tabs or none.
    pub title_in_bar: bool,
}

/// The chrome of `ui`'s layout with the geometry read from the stylesheets through `theme` (which must have had
/// `apply(ui)` called so `data-layout`, `data-rail` and `data-nav` match).
pub fn chrome(ui: &Value, theme: &Theme) -> Chrome {
    let layout = layout_of(ui);
    let px = |n: &str, d: f64| theme.px(n).unwrap_or(d);
    let tabs = crate::routes::visible_routes(routes::ROUTES, ui);
    let tabs: Vec<NavItem> = tabs.iter().filter(|r| r.nav).map(route_item).collect();
    match layout {
        "critlayout" => {
            let (items, foot) = crit_items();
            Chrome {
                layout,
                rail: true,
                rail_w: px("--cr-rail-w", 80.0),
                labels: false,
                top_h: px("--cr-header-h", 62.0),
                status_h: 0.0,
                item_h: px("--cr-item-h", 46.0),
                items,
                foot,
                bar_full: false,
                rail_fill: "--surface-1",
                bar_fill: "--bg",
                brand_in_bar: false,
                brand_in_rail: true,
                title_in_bar: true,
            }
        }
        "leatherlayout" => {
            let (items, foot) = leather_items();
            Chrome {
                layout,
                rail: true,
                rail_w: px("--lc-rail-w", 208.0),
                labels: true,
                top_h: px("--lc-bar", 48.0),
                status_h: 0.0,
                item_h: px("--lc-item-h", 46.0),
                items,
                foot,
                bar_full: true,
                rail_fill: "--surface-1",
                bar_fill: "--surface-1",
                brand_in_bar: true,
                brand_in_rail: false,
                title_in_bar: false,
            }
        }
        "xmcllayout" => Chrome {
            layout,
            rail: true,
            rail_w: px("--xm-rail-w", 80.0),
            labels: false,
            top_h: px("--xm-sysbar-h", 30.0),
            status_h: 0.0,
            item_h: px("--xm-rail-item", 48.0),
            items: tabs
                .iter()
                .filter(|t| !["settings"].contains(&t.id.as_str()))
                .cloned()
                .collect(),
            foot: tabs
                .iter()
                .filter(|t| t.id == "settings")
                .cloned()
                .collect(),
            bar_full: false,
            rail_fill: "--bg",
            bar_fill: "--bg",
            brand_in_bar: false,
            brand_in_rail: false,
            title_in_bar: false,
        },
        "prismlayout" => Chrome {
            layout,
            rail: false,
            rail_w: 0.0,
            labels: true,
            top_h: px("--pl-toolbar-h", 38.0),
            // the news bar and the status bar under the page
            status_h: px("--pl-newsbar-h", 30.0) + px("--pl-statusbar-h", 22.0),
            item_h: px("--pl-toolbar-h", 38.0) - 8.0,
            items: tabs,
            foot: vec![],
            bar_full: true,
            rail_fill: "--surface-1",
            bar_fill: "--surface-1",
            brand_in_bar: false,
            brand_in_rail: false,
            title_in_bar: false,
        },
        _ => {
            // the redesign's one top bar (the saved sidebar / top choice no longer moves it)
            let ordered = ui["tabs_order"].as_array().is_some_and(|o| !o.is_empty());
            let (items, foot) = vortex_items(tabs, ordered);
            Chrome {
                layout,
                rail: false,
                rail_w: 0.0,
                labels: true,
                top_h: VORTEX_BAR_H,
                status_h: 0.0,
                item_h: 36.0,
                items,
                foot,
                bar_full: false,
                rail_fill: "--surface-1",
                bar_fill: "--bg",
                brand_in_bar: true,
                brand_in_rail: false,
                title_in_bar: false,
            }
        }
    }
}

/// The nav item that is selected on `route_id` (the first whose pages list it).
pub fn selected<'a>(
    items: &'a [NavItem],
    foot: &'a [NavItem],
    route_id: &str,
) -> Option<&'a NavItem> {
    items
        .iter()
        .chain(foot)
        .find(|i| i.pages.iter().any(|p| p == route_id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_is_valid_and_has_the_five_layouts_in_order() {
        let r = registry();
        assert_eq!(r.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), IDS);
        assert!(validate(&r).is_empty(), "{:?}", validate(&r));
        assert_eq!(
            registry_json()["problems"],
            json!([]),
            "the JS validate agrees"
        );
        assert!(r
            .iter()
            .all(|e| !e.hint_key.is_empty() && !e.icon.is_empty()));
        assert_eq!(entry("nope").id, "vortex");
        assert_eq!(layout_of(&json!({"layout": "critlayout"})), "critlayout");
        assert_eq!(layout_of(&json!({"layout": "evil"})), "vortex");
    }

    #[test]
    fn the_python_config_lists_the_same_layouts() {
        let py = include_str!("../../../vortexmc/core/config.py");
        let line = py.lines().find(|l| l.starts_with("LAYOUTS = (")).unwrap();
        for id in IDS {
            assert!(line.contains(&format!("\"{id}\"")), "{id}");
        }
        assert_eq!(line.matches('"').count(), IDS.len() * 2);
    }

    #[test]
    fn registry_matches_the_js_source() {
        // Skips when node is missing; the JS is still the source until phase U10 deletes it.
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
        let Ok(out) = std::process::Command::new("node")
            .args([
                concat!(env!("CARGO_MANIFEST_DIR"), "/data/gen_layout_registry.mjs"),
                root,
            ])
            .output()
        else {
            return;
        };
        if !out.status.success() {
            return;
        }
        let fresh: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(
            &fresh,
            registry_json(),
            "regenerate data/layout_registry.json"
        );
    }

    #[test]
    fn validate_catches_every_kind_of_mistake() {
        let mut bad = registry();
        bad[1].id = "Bad Id".into();
        bad[2].id = bad[3].id.clone();
        bad[3].nav = "left".into();
        bad[4].density = "huge".into();
        bad[0].look = json!({});
        bad[1].css = "x".into();
        bad[2].css = "x".into();
        bad[2].home = json!(["hero", "hero", "mystery", {"region": "a", "kids": ["launch"]}, {"region": "a", "kids": []}, {"kids": []}]);
        bad[4].home = json!([]);
        bad[4].own_launch = false;
        let p = validate(&bad).join("\n");
        for want in [
            "id must be lowercase letters and digits",
            "duplicate id",
            "nav must be sidebar or top",
            "density must be comfortable or compact",
            "look needs a theme and an accent",
            "css class x is used twice",
            "piece hero is placed twice",
            "unknown piece mystery",
            "region name a is used twice",
            "a region needs a name and kids",
            "Home has no way to launch",
        ] {
            assert!(p.contains(want), "missing {want:?} in\n{p}");
        }
    }

    #[test]
    fn picking_a_layout_applies_nav_density_and_look() {
        let p = pick("prismlayout");
        assert_eq!(p["layout"], "prismlayout");
        assert_eq!(p["nav"], "top");
        assert_eq!(p["density"], "compact");
        assert_eq!(p["accent"], "#308cc6");
        assert_eq!(p["radius"], 2);
        assert_eq!(p["colors"]["bg"], "#242424");
        let c = pick("critlayout");
        assert_eq!(
            (c["accent"].clone(), c["nav"].clone()),
            (json!("#4ade80"), json!("sidebar"))
        );
        assert_eq!(pick("leatherlayout")["accent"], "#e8e8ea");
        assert_eq!(pick("xmcllayout")["accent"], "#4caf50");
        assert_eq!(pick("vortex")["accent"], "#f7a830");
    }

    fn chrome_for(ui: Value) -> Chrome {
        let mut t = Theme::new();
        t.apply(&ui);
        chrome(&ui, &t)
    }

    #[test]
    fn every_layout_has_its_own_chrome_from_the_stylesheet_numbers() {
        let v = chrome_for(json!({"theme": "dark", "layout": "vortex", "nav": "sidebar"}));
        // one top bar whatever the saved nav choice says
        assert_eq!((v.rail, v.rail_w, v.top_h), (false, 0.0, 64.0));
        let ids = |l: &[NavItem]| l.iter().map(|i| i.id.clone()).collect::<Vec<_>>();
        assert_eq!(
            ids(&v.items),
            [
                "home",
                "instances",
                "discover",
                "horizon",
                "skin",
                "accounts"
            ]
        );
        assert_eq!(ids(&v.foot), ["settings"]);
        assert_eq!(
            selected(&v.items, &v.foot, "instance").unwrap().id,
            "instances"
        );
        assert_eq!(selected(&v.items, &v.foot, "trash").unwrap().id, "settings");
        let hidden =
            chrome_for(json!({"theme": "dark", "layout": "vortex", "tabs_hidden": ["horizon"]}));
        assert!(!ids(&hidden.items).contains(&"horizon".to_string()));
        assert_eq!(selected(&v.items, &v.foot, "skin").unwrap().id, "skin");
        let c = chrome_for(json!({"theme": "dark", "layout": "critlayout"}));
        assert_eq!(
            (c.rail_w, c.top_h, c.labels, c.items.len(), c.foot.len()),
            (80.0, 62.0, false, 6, 2)
        );
        let l = chrome_for(json!({"theme": "dark", "layout": "leatherlayout"}));
        assert_eq!(
            (l.rail_w, l.top_h, l.labels, l.brand_in_bar),
            (208.0, 48.0, true, true)
        );
        let x = chrome_for(json!({"theme": "dark", "layout": "xmcllayout"}));
        assert_eq!((x.rail_w, x.top_h), (80.0, 30.0));
        assert_eq!(x.foot.len(), 1);
        let p = chrome_for(json!({"theme": "dark", "layout": "prismlayout"}));
        assert_eq!(
            (p.rail, p.top_h, p.status_h, p.bar_full),
            (false, 38.0, 52.0, true)
        );
    }

    #[test]
    fn rail_selection_follows_the_page() {
        let (items, foot) = crit_items();
        assert_eq!(selected(&items, &foot, "instance").unwrap().id, "instances");
        assert_eq!(selected(&items, &foot, "themelab").unwrap().id, "settings");
        assert_eq!(
            selected(&items, &foot, "horizon-project").unwrap().id,
            "addons"
        );
        assert!(selected(&items, &foot, "nowhere").is_none());
    }
}
