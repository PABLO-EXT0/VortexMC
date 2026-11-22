//! routes.js: the single table of pages (same ids, paths, aliases, parents, nav flags, icons, motion hints) and the
//! saved order / hidden tabs. Page bodies arrive in later phases; the row's `phase` says which.

use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Route {
    pub path: &'static str,
    pub alias: &'static [&'static str],
    pub id: &'static str,
    /// i18n key of the label (resolved at use, so a locale switch shows at once).
    pub label_key: &'static str,
    pub icon: Option<&'static str>,
    /// Motion hint (`mi`): the icon animation the rail plays.
    pub mi: Option<&'static str>,
    pub parent: Option<&'static str>,
    pub nav: bool,
}

impl Route {
    pub fn label(&self) -> String {
        crate::i18n::t(self.label_key)
    }
}

const fn r(path: &'static str, id: &'static str, label_key: &'static str) -> Route {
    Route {
        path,
        alias: &[],
        id,
        label_key,
        icon: None,
        mi: None,
        parent: None,
        nav: true,
    }
}

pub static ROUTES: &[Route] = &[
    Route {
        alias: &["/home"],
        icon: Some("house"),
        mi: Some("settle"),
        ..r("/", "home", "routes.home")
    },
    Route {
        icon: Some("box"),
        ..r("/instances", "instances", "common.instances")
    },
    Route {
        icon: Some("zap"),
        ..r("/horizon", "horizon", "common.horizon")
    },
    Route {
        icon: Some("compass"),
        ..r("/discover", "discover", "common.discover")
    },
    Route {
        icon: Some("user"),
        ..r("/accounts", "accounts", "routes.accounts")
    },
    Route {
        parent: Some("instances"),
        nav: false,
        ..r("/instance", "instance", "common.instance")
    },
    Route {
        parent: Some("instances"),
        nav: false,
        ..r("/packs", "packs", "packs.resource_packs")
    },
    Route {
        parent: Some("discover"),
        nav: false,
        ..r("/horizon-project", "horizon-project", "hmods.project")
    },
    Route {
        parent: Some("accounts"),
        nav: false,
        ..r("/skin", "skin", "common.skin")
    },
    // Crit's Servers page (critlayout/servers.js): a route of its own, not a rail tab of other layouts
    Route {
        nav: false,
        ..r("/servers", "servers", "critlayout.servers")
    },
    Route {
        parent: Some("settings"),
        nav: false,
        ..r("/design", "design", "routes.design_gallery")
    },
    Route {
        parent: Some("settings"),
        nav: false,
        ..r("/themelab", "themelab", "lab.title")
    },
    Route {
        icon: Some("trash-2"),
        parent: Some("settings"),
        nav: false,
        ..r("/trash", "trash", "common.trash")
    },
    Route {
        parent: Some("settings"),
        nav: false,
        ..r("/security", "security", "common.security_privacy")
    },
    Route {
        icon: Some("settings"),
        mi: Some("turn"),
        ..r("/settings", "settings", "common.settings")
    },
];

pub fn find(path: &str) -> Option<&'static Route> {
    ROUTES
        .iter()
        .find(|x| x.path == path || x.alias.contains(&path))
}

pub fn by_id(id: &str) -> Option<&'static Route> {
    ROUTES.iter().find(|x| x.id == id)
}

fn ids(v: &Value) -> Vec<&str> {
    v.as_array()
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default()
}

/// Saved order first, then pages the saved order does not know yet. Unknown ids are dropped. (`ui` is `config.ui`.)
pub fn ordered_routes(routes: &[Route], ui: &Value) -> Vec<Route> {
    let order = ids(&ui["tabs_order"]);
    let rank = |r: &Route| order.iter().position(|i| *i == r.id).unwrap_or(order.len());
    let mut v: Vec<(usize, Route)> = routes
        .iter()
        .filter(|r| r.nav)
        .copied()
        .enumerate()
        .collect();
    v.sort_by_key(|(i, r)| (rank(r), *i));
    v.into_iter().map(|(_, r)| r).collect()
}

pub fn visible_routes(routes: &[Route], ui: &Value) -> Vec<Route> {
    let hidden = ids(&ui["tabs_hidden"]);
    ordered_routes(routes, ui)
        .into_iter()
        .filter(|r| !hidden.contains(&r.id))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn table_matches_routes_js() {
        assert_eq!(ROUTES.len(), 15);
        assert_eq!(find("/home").unwrap().id, "home");
        assert_eq!(find("/").unwrap().label(), "Home");
        assert_eq!(by_id("instance").unwrap().parent, Some("instances"));
        assert!(ROUTES.iter().filter(|r| r.nav).map(|r| r.id).eq([
            "home",
            "instances",
            "horizon",
            "discover",
            "accounts",
            "settings"
        ]));
        for r in ROUTES {
            assert_ne!(r.label(), r.label_key, "{} has a label in en.json", r.id);
            assert!(r.parent.is_none_or(|p| by_id(p).is_some()));
        }
    }

    #[test]
    fn order_and_hidden() {
        let ui = json!({"tabs_order": ["settings", "ghost", "home"], "tabs_hidden": ["horizon"]});
        let ids: Vec<_> = ordered_routes(ROUTES, &ui).iter().map(|r| r.id).collect();
        assert_eq!(
            ids,
            [
                "settings",
                "home",
                "instances",
                "horizon",
                "discover",
                "accounts"
            ]
        );
        let ids: Vec<_> = visible_routes(ROUTES, &ui).iter().map(|r| r.id).collect();
        assert_eq!(
            ids,
            ["settings", "home", "instances", "discover", "accounts"]
        );
    }
}
