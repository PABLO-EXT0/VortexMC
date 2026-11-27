//! pages/instance/views.js + pages/instance.js: the tab list, which tab opens first, how the URL follows, and the page
//! lifecycle (a tab is built the first time it opens and keeps its state while hidden; leaving frees everything).

use super::card::instance_hash;
use crate::i18n::t;

/// Links from Home and from notifications: `focus=console`, `focus=issues`.
pub fn focus_tab(focus: &str) -> Option<&'static str> {
    match focus {
        "console" => Some("console"),
        "issues" => Some("health"),
        _ => None,
    }
}

pub const TABS: [&str; 8] = [
    "overview",
    "mods",
    "worlds",
    "screenshots",
    "console",
    "health",
    "settings",
    "appearance",
];

/// The pages of Prism's Edit Instance window, top to bottom (prismlayout/instance.js paneDefs, then VortexMC's). Servers,
/// Modpack and Performance are not on a Horizon instance.
pub const PRISM_TABS: [&str; 15] = [
    "console",
    "version",
    "mods",
    "resourcepacks",
    "shaderpacks",
    "notes",
    "worlds",
    "servers",
    "screenshots",
    "settings",
    "overview",
    "health",
    "modpack",
    "performance",
    "appearance",
];

/// The VortexMC layout's page: five groups, each a list of (tab id, label). A group is addressed by its first tab.
pub fn groups(horizon: bool) -> Vec<(String, Vec<(&'static str, String)>)> {
    let mut content = vec![
        ("mods", t("common.mods")),
        ("resourcepacks", t("packs.resource_packs")),
        ("shaderpacks", t("discover_filters.shaders")),
    ];
    let mut saves = vec![
        ("worlds", t("instance.worlds")),
        ("screenshots", t("instance_screenshots.screenshots")),
    ];
    // Horizon takes no data packs, and its game has no saved server list
    if !horizon {
        content.push(("datapacks", t("discover_filters.data_packs")));
        saves.push(("servers", t("instance_servers.servers")));
    }
    vec![
        (
            t("instance.overview"),
            vec![("overview", t("instance.overview"))],
        ),
        (t("instance.content"), content),
        (t("instance.saves"), saves),
        (
            t("instance.diagnostics"),
            vec![
                ("console", t("instance_console.console")),
                ("health", t("instance.health")),
            ],
        ),
        (
            t("common.settings"),
            vec![
                ("settings", t("common.settings")),
                ("appearance", t("instance_appearance.title")),
            ],
        ),
    ]
}

/// The tab the grouped page opens for a wanted id: itself when the page has it, the nearest one otherwise.
pub fn grouped_tab(tab: &'static str, horizon: bool) -> &'static str {
    match tab {
        "performance" => "settings",
        "modpack" => "mods",
        _ if groups(horizon)
            .iter()
            .any(|g| g.1.iter().any(|x| x.0 == tab)) =>
        {
            tab
        }
        _ => "overview",
    }
}

/// A tab id the page can open: VortexMC's own or one of Prism's extra pages.
pub fn known_tab(id: &str) -> Option<&'static str> {
    TABS.iter()
        .chain(PRISM_TABS.iter())
        .chain(["datapacks"].iter())
        .find(|x| **x == id)
        .copied()
}

/// Tab id and label. Horizon calls the second tab "Mods" and the rest follow the same list.
pub fn tab_defs(horizon: bool) -> Vec<(&'static str, String)> {
    vec![
        ("overview", t("instance.overview")),
        (
            "mods",
            if horizon {
                t("common.mods")
            } else {
                t("instance.content")
            },
        ),
        ("worlds", t("instance.worlds")),
        ("screenshots", t("instance_screenshots.screenshots")),
        ("console", t("instance_console.console")),
        ("health", t("instance.health")),
        ("settings", t("common.settings")),
        ("appearance", t("instance_appearance.title")),
    ]
}

/// The tab to open: `focus` first, then `tab`, then Overview when the name is unknown.
pub fn start_tab(focus: Option<&str>, tab: Option<&str>) -> &'static str {
    let wanted = focus
        .and_then(focus_tab)
        .or_else(|| tab.and_then(known_tab));
    wanted.unwrap_or("overview")
}

/// The address after a tab change: `history.replaceState`, no navigation, the page stays.
pub fn tab_hash(instance: &str, tab: &str) -> String {
    instance_hash(instance, Some(tab))
}

/// Per-tab lifecycle. Tabs built stay in memory hidden; `leave` frees them all.
#[derive(Default)]
pub struct Built {
    built: Vec<&'static str>,
    pub current: Option<&'static str>,
}

impl Built {
    /// Show a tab; returns true when it has to be built now.
    pub fn show(&mut self, id: &'static str) -> bool {
        self.current = Some(id);
        if self.built.contains(&id) {
            false
        } else {
            self.built.push(id);
            true
        }
    }
    pub fn is_built(&self, id: &str) -> bool {
        self.built.contains(&id)
    }
    pub fn leave(&mut self) -> Vec<&'static str> {
        self.current = None;
        std::mem::take(&mut self.built)
    }
}

/// Not found: the empty state with the backend's message and a link to the list.
pub fn not_found(message: &str) -> (String, String, String) {
    (
        t("instance.instance_not_found"),
        message.into(),
        t("instance.all_instances"),
    )
}

/// When the tab bar sticks, a tab change keeps the scroll at the plate's bottom edge.
pub fn scroll_after_change(scroll: f32, plate_bottom: f32) -> f32 {
    scroll.min(plate_bottom.max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::u5::testing::js;

    #[test]
    fn tabs_match_the_js_order() {
        crate::i18n::set_locale("en");
        let d = tab_defs(false);
        assert_eq!(d.iter().map(|x| x.0).collect::<Vec<_>>(), TABS);
        assert_eq!(d[1].1, t("instance.content"));
        assert_eq!(tab_defs(true)[1].1, t("common.mods"));
        let src = js("pages/instance/views.js");
        let mut at = 0;
        for id in TABS {
            let p = src[at..]
                .find(&format!("['{id}'"))
                .unwrap_or_else(|| panic!("{id}"));
            at += p + 1;
        }
    }

    #[test]
    fn grouped_pages() {
        crate::i18n::set_locale("en");
        let ids = |h| -> Vec<Vec<&str>> {
            groups(h)
                .into_iter()
                .map(|g| g.1.into_iter().map(|x| x.0).collect())
                .collect()
        };
        assert_eq!(
            ids(false)[1],
            ["mods", "resourcepacks", "shaderpacks", "datapacks"]
        );
        assert_eq!(ids(true)[1], ["mods", "resourcepacks", "shaderpacks"]);
        assert_eq!(ids(true)[2], ["worlds", "screenshots"]);
        for id in ids(false).concat() {
            assert_eq!(known_tab(id), Some(id));
        }
        assert_eq!(grouped_tab("servers", true), "overview");
        assert_eq!(grouped_tab("performance", false), "settings");
        assert_eq!(grouped_tab("version", false), "overview");
        assert_eq!(grouped_tab("health", true), "health");
    }

    #[test]
    fn start_tab_rules() {
        assert_eq!(start_tab(None, None), "overview");
        assert_eq!(start_tab(Some("console"), Some("mods")), "console");
        assert_eq!(start_tab(Some("issues"), None), "health");
        assert_eq!(start_tab(Some("zzz"), Some("worlds")), "worlds");
        assert_eq!(start_tab(None, Some("nonsense")), "overview");
        assert!(js("pages/instance.js").contains("{ console: 'console', issues: 'health' }"));
        assert_eq!(tab_hash("a b", "mods"), "#/instance?id=a%20b&tab=mods");
    }

    #[test]
    fn tabs_are_built_once_and_freed_on_leave() {
        let mut b = Built::default();
        assert!(b.show("overview"));
        assert!(b.show("mods"));
        assert!(!b.show("overview")); // state kept while hidden
        assert!(b.is_built("mods") && !b.is_built("console"));
        assert_eq!(b.leave().len(), 2);
        assert!(!b.is_built("mods") && b.current.is_none());
        crate::i18n::set_locale("en");
        let (title, msg, link) = not_found("No such instance");
        assert!(!title.is_empty() && msg == "No such instance" && !link.is_empty());
        assert_eq!(scroll_after_change(500.0, 200.0), 200.0);
        assert_eq!(scroll_after_change(100.0, 200.0), 100.0);
    }
}
