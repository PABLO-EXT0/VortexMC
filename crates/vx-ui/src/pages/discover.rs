//! pages/discover.js, discover/filters.js, discover/results.js, discover/target.js: one search over Modrinth and
//! CurseForge. The controller holds the filters (they survive leaving the page), turns them into the exact
//! `search_content` request, applies answers only when they are the latest (token), and says what each result's action
//! slot shows. Drawing, the debounce timer (180 ms) and the skeleton delay (260 ms) belong to the view.

use super::content::{self, source_label};
use super::hz::discover as hzd;
use super::port::{arr, s, Api};
use crate::bridge::ApiError;
use crate::i18n::{t, t_count, t_with};
use crate::kit::play::{instance_label, loader_name, Inst};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use vx_content::content::types::loader_pref;

pub const DEBOUNCE_MS: u64 = 180;
pub const SKELETON_DELAY_MS: u64 = 260;
pub const SKELETON_CARDS: usize = 8;
pub const QUERY_MAX: usize = 100;
pub const WORLDS_PAGE: &str = "https://www.curseforge.com/minecraft/search?class=worlds";
/// Filters remembered between visits (and saved in the session).
pub const FILTER_KEYS: [&str; 6] = ["sources", "mc", "loader", "category", "sort", "incompat"];

pub fn kinds() -> Vec<(&'static str, String)> {
    vec![
        ("mod", t("common.mods")),
        ("modpack", t("discover_filters.modpacks")),
        ("shader", t("discover_filters.shaders")),
        ("resourcepack", t("discover_filters.resource_packs")),
        ("datapack", t("discover_filters.data_packs")),
        ("world", t("discover_filters.worlds")),
    ]
}
pub fn sorts() -> Vec<(&'static str, String)> {
    vec![
        ("relevance", t("discover_filters.relevance")),
        ("downloads", t("common.downloads")),
        ("updated", t("discover_filters.recently_updated")),
        ("newest", t("discover_filters.newest")),
    ]
}
pub fn is_kind(k: &str) -> bool {
    vx_content::content::types::KINDS.contains(&k)
}
/// The loader pills of the VortexMC layout, besides "any" and Horizon.
pub const LOADERS: [&str; 4] = ["fabric", "quilt", "forge", "neoforge"];

fn is_horizon(instance: &Value) -> bool {
    s(instance, "type") == "horizon"
}

/// Can this result go into this instance? The install rules of the VortexMC layout (a modpack from Modrinth or
/// CurseForge makes its own instance and is not asked about here).
#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    Fits,
    /// Right loader, not listed for this Minecraft version: refused unless the person says "Add anyway".
    Mismatch(String),
    /// Another loader (or nothing this instance can take): never installed.
    Refused(String),
}

pub fn verdict(inst: &Value, hit: &Value) -> Verdict {
    let name = [("name", s(inst, "name"))];
    let refused = |key: &str| Verdict::Refused(t_with(key, &name));
    if s(hit, "source") == "horizon" {
        return if !is_horizon(inst) {
            refused("discover.horizon_only_horizon")
        } else if s(inst, "horizon_channel") != "native" {
            Verdict::Refused(t("channel.registry_off"))
        } else if !s(hit, "cannot").is_empty() {
            Verdict::Refused(s(hit, "cannot").into())
        } else {
            Verdict::Fits
        };
    }
    if is_horizon(inst) {
        return refused("discover.horizon_takes_horizon");
    }
    let is_mod = s(hit, "kind") == "mod";
    let pref = loader_pref(s(inst, "loader"));
    let builds = arr(hit, "builds");
    if is_mod {
        if pref.is_empty() {
            return refused("discover.name_has_no_loader");
        }
        let named: Vec<&str> = if builds.is_empty() {
            arr(hit, "loaders")
                .iter()
                .filter_map(Value::as_str)
                .collect()
        } else {
            builds.iter().filter_map(|b| b[1].as_str()).collect()
        };
        let named: Vec<&str> = named.into_iter().filter(|l| LOADERS.contains(l)).collect();
        // a result that names no loader is left to the planner, which refuses another loader's build
        if !named.is_empty() && !named.iter().any(|l| pref.contains(l)) {
            return Verdict::Refused(t_with(
                "discover.other_loader_than",
                &[
                    ("name", s(inst, "name")),
                    ("loader", &loader_name(s(inst, "loader"))),
                ],
            ));
        }
    }
    let mc = s(inst, "mc_version");
    let versions = arr(hit, "mc_versions");
    let fits = if !builds.is_empty() {
        builds
            .iter()
            .any(|b| b[0] == mc && (!is_mod || b[1].as_str().is_none_or(|l| pref.contains(&l))))
    } else {
        versions.is_empty() || versions.iter().any(|v| v == mc)
    };
    if fits {
        Verdict::Fits
    } else {
        Verdict::Mismatch(t_with(
            "discover.not_listed_for",
            &[
                ("name", s(inst, "name")),
                ("instanceLabel", &instance_label(&inst_of(inst))),
            ],
        ))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Filters {
    pub query: String,
    pub kind: String,
    pub sources: String,
    /// None: never chosen (the first visit picks the first instance); Some(""): browse only.
    pub instance: Option<String>,
    pub mc: String,
    pub loader: String,
    pub category: String,
    pub sort: String,
    pub incompat: bool,
    /// The Horizon tab's own "type" filter (`hz::discover::kinds`).
    pub hz_kind: String,
}

impl Default for Filters {
    fn default() -> Self {
        Self {
            query: String::new(),
            kind: "mod".into(),
            sources: "all".into(),
            instance: None,
            mc: String::new(),
            loader: String::new(),
            category: String::new(),
            sort: "relevance".into(),
            incompat: false,
            hz_kind: String::new(),
        }
    }
}

/// Module-level state of the JS page: what survives leaving and coming back.
#[derive(Debug, Default)]
pub struct Memory {
    pub ui: Filters,
    pub restored: bool,
}

/// The route's query: `#/discover?instance=&kind=&q=`.
#[derive(Debug, Clone, Default)]
pub struct Route {
    pub instance: Option<String>,
    pub kind: Option<String>,
    pub q: Option<String>,
    /// The VortexMC layout: one page for every instance and Horizon, with the install rules of `verdict`.
    pub unified: bool,
}

pub enum Mount {
    /// Horizon has one source of its own: the page is `discover/horizon.js` (U8).
    Horizon {
        instance: Value,
        kind: Option<String>,
    },
    Page(Box<Discover>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Chip {
    pub label: String,
    /// What removing it resets: (filter key).
    pub key: &'static str,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Notice {
    /// "info" | "offline" | "warning"
    pub kind: &'static str,
    pub title: Option<String>,
    pub body: String,
    /// (label, href)
    pub action: Option<(String, String)>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Body {
    Loading,
    Cards,
    Empty {
        title: String,
        body: String,
    },
    Failed {
        offline: bool,
        title: String,
        body: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum MainAction {
    /// "Open on CurseForge" (manual downloads).
    OpenOnCurseforge,
    Installing {
        progress: Option<f64>,
    },
    Installed,
    Install {
        disabled: Option<String>,
        label: String,
    },
}

#[derive(Debug, PartialEq)]
pub enum Applied {
    /// A newer search superseded this answer.
    Ignored,
    /// A failed load-more: the page goes back, nothing is shown.
    Silent,
    /// Cards from index `enter_from` are new (they rise in one after another).
    Cards {
        enter_from: usize,
    },
    Empty,
    Failed,
}

#[derive(Debug, PartialEq)]
pub enum InstallClick {
    PickTarget,
    Install,
}

pub struct Discover {
    pub ui: Filters,
    pub targets: Vec<Value>,
    pub releases: Vec<String>,
    pub curseforge: bool,
    pub categories: Vec<(String, String)>,
    pub hits: Vec<Value>,
    pub has_more: bool,
    pub stale: bool,
    pub notes: Vec<Value>,
    pub total: i64,
    pub body: Body,
    pub dimmed: bool,
    installed: HashMap<String, Value>,
    busy: HashMap<String, Option<String>>,
    token: u64,
    cat_seq: u64,
    page: u32,
    pending: bool,
    /// XMCL's market: the layout wants the Trending and Latest Minecraft Version rows (two more searches).
    pub xmcl: bool,
    /// Leather draws the source switch from `sn.xd.source` too.
    pub leather: bool,
    pub trend: Vec<Value>,
    pub latest: Vec<Value>,
    extras_key: String,
    /// See `Route::unified`.
    pub unified: bool,
    /// The Horizon instances (empty: Horizon is not offered). Only filled when `unified`.
    pub horizon: Vec<Value>,
}

/// How many projects each of XMCL's two rows shows.
pub const TREND_N: usize = 9;
pub const LATEST_N: usize = 8;

fn inst_of(v: &Value) -> Inst {
    Inst::from_value(v)
}

impl Discover {
    /// The page's first moves: instances and release versions, the saved tab/search/filters on the first visit since the
    /// launcher started, the route's own wishes, and the target instance.
    pub fn mount(
        api: &dyn Api,
        memory: &mut Memory,
        route: &Route,
        saved: Option<&Value>,
        curseforge: bool,
    ) -> Result<Mount, ApiError> {
        let instances = api.call("list_instances", vec![]);
        let versions = api.call("list_versions", vec![json!(false)]).ok();
        let instances = instances?;
        let all = arr(&instances, "instances").to_vec();
        if let Some(r) = route
            .instance
            .as_deref()
            .filter(|_| !route.unified && route.kind.as_deref() != Some("world"))
        {
            if let Some(h) = all
                .iter()
                .find(|i| s(i, "id") == r && s(i, "type") == "horizon")
            {
                return Ok(Mount::Horizon {
                    instance: h.clone(),
                    kind: route.kind.clone(),
                });
            }
        }
        let horizon: Vec<Value> = if route.unified {
            all.iter().filter(|i| is_horizon(i)).cloned().collect()
        } else {
            vec![]
        };
        let targets: Vec<Value> = all
            .into_iter()
            .filter(|i| route.unified || !is_horizon(i))
            .collect();
        let ui = &mut memory.ui;
        if !memory.restored {
            memory.restored = true;
            if let Some(sv) = saved {
                if let Some(tab) = sv["tab"].as_str().filter(|k| is_kind(k) || *k == "horizon") {
                    ui.kind = tab.into();
                }
                ui.query = sv["query"].as_str().unwrap_or("").into();
                let f = &sv["filters"];
                for k in FILTER_KEYS {
                    let Some(v) = f.get(k) else { continue };
                    match k {
                        "incompat" => {
                            if let Some(b) = v.as_bool() {
                                ui.incompat = b
                            }
                        }
                        _ => {
                            if let Some(x) = v.as_str() {
                                match k {
                                    "sources" => ui.sources = x.into(),
                                    "mc" => ui.mc = x.into(),
                                    "loader" => ui.loader = x.into(),
                                    "category" => ui.category = x.into(),
                                    _ => ui.sort = x.into(),
                                }
                            }
                        }
                    }
                }
            }
        }
        let releases: Vec<String> = versions
            .as_ref()
            .map(|v| arr(v, "versions"))
            .unwrap_or(&[])
            .iter()
            .filter(|v| s(v, "type") == "release")
            .map(|v| s(v, "id").to_string())
            .collect();
        if let Some(k) = route.kind.as_deref().filter(|k| is_kind(k)) {
            ui.kind = k.into();
        }
        if let Some(q) = &route.q {
            ui.query = q.chars().take(QUERY_MAX).collect();
        }
        let wanted = route.instance.clone().or_else(|| ui.instance.clone());
        ui.instance = Some(match &wanted {
            Some(w) if targets.iter().any(|i| s(i, "id") == w) => w.clone(),
            _ if ui.instance.is_none() && route.instance.is_none() => targets
                .iter()
                .find(|i| !is_horizon(i))
                .map(|i| s(i, "id").to_string())
                .unwrap_or_default(),
            _ => String::new(),
        });
        let mut d = Discover {
            ui: ui.clone(),
            targets,
            releases,
            curseforge,
            categories: vec![],
            hits: vec![],
            has_more: false,
            stale: false,
            notes: vec![],
            total: 0,
            body: Body::Loading,
            dimmed: false,
            installed: HashMap::new(),
            busy: HashMap::new(),
            token: 0,
            cat_seq: 0,
            xmcl: false,
            leather: false,
            trend: vec![],
            latest: vec![],
            extras_key: String::new(),
            unified: route.unified,
            horizon,
            page: 0,
            pending: false,
        };
        if d.ui.kind == "horizon" && d.horizon.is_empty() {
            d.ui.kind = "mod".into();
        }
        if d.current().is_some() {
            d.pick_instance();
        }
        if d.ui.kind != "world" && route.instance.is_some() && d.current().is_some_and(is_horizon) {
            // opened from a Horizon instance: its own tab, and the route's kind is a Horizon type
            d.ui.kind = "horizon".into();
            d.ui.category.clear();
            if let Some(k) = &route.kind {
                d.ui.hz_kind = hzd::Query::new(k).kind;
            }
        }
        if d.ui.kind == "modpack" {
            d.ui.mc.clear();
            d.ui.loader.clear();
        }
        Ok(Mount::Page(Box::new(d)))
    }

    /// Hand the filters back to the memory when leaving (the JS mutated a module-level object).
    pub fn leave(&mut self, memory: &mut Memory) {
        self.token += 1;
        memory.ui = self.ui.clone();
    }

    pub fn current(&self) -> Option<&Value> {
        let id = self.ui.instance.as_deref()?;
        self.targets.iter().find(|i| s(i, "id") == id)
    }
    fn pick_instance(&mut self) {
        if self.ui.kind == "world" {
            return;
        }
        if let Some(i) = self.current().cloned() {
            if is_horizon(&i) {
                self.ui.mc.clear();
                self.ui.loader.clear();
            } else if self.ui.kind != "modpack" {
                self.ui.mc = s(&i, "mc_version").into();
                self.ui.loader = s(&i, "loader").into();
            }
        }
    }

    // ---- the controls ----

    pub fn set_query(&mut self, text: &str) {
        self.ui.query = text.trim().into();
    }
    pub fn set_kind(&mut self, kind: &str) {
        self.ui.kind = kind.into();
        self.ui.category.clear();
        if kind == "modpack" {
            self.ui.mc.clear();
            self.ui.loader.clear();
        } else if kind == "world" {
            self.ui.loader.clear();
            self.hits.clear();
            self.body = Body::Loading;
        } else {
            self.pick_instance();
        }
    }
    pub fn pick_target(&mut self, id: &str) {
        self.ui.instance = Some(id.into());
        // a Horizon target shows Horizon's content, any other target leaves it
        if self.unified {
            match self.current().map(is_horizon) {
                Some(true) if self.ui.kind != "horizon" => {
                    self.ui.kind = "horizon".into();
                    self.ui.category.clear();
                }
                Some(false) if self.ui.kind == "horizon" => {
                    self.ui.kind = "mod".into();
                    self.ui.category.clear();
                }
                _ => {}
            }
        }
        self.pick_instance();
    }
    /// A loader pill ("" is any, "horizon" is the Horizon tab).
    pub fn set_loader(&mut self, loader: &str) {
        if loader == "horizon" {
            self.set_kind("horizon");
        } else {
            if self.ui.kind == "horizon" {
                self.set_kind("mod");
            }
            self.ui.loader = loader.into();
        }
    }
    /// The tabs: the content kinds, and Horizon mods when this page offers Horizon.
    pub fn tabs(&self) -> Vec<(&'static str, String)> {
        let mut v = kinds();
        if !self.horizon.is_empty() {
            v.push(("horizon", t("discover.horizon_mods")));
        }
        v
    }
    /// The Horizon instance the registry is asked about: the target if it is one, else the first.
    pub fn browse(&self) -> Option<&Value> {
        self.current()
            .filter(|i| is_horizon(i))
            .or_else(|| self.horizon.first())
    }
    /// A chip's remove button: back to the empty value.
    pub fn clear_filter(&mut self, key: &str) {
        match key {
            "sources" => self.ui.sources = "all".into(),
            "mc" => self.ui.mc.clear(),
            "loader" => self.ui.loader.clear(),
            "category" => self.ui.category.clear(),
            "incompat" => self.ui.incompat = false,
            _ => {}
        }
    }

    // ---- categories ----

    /// `list_content_categories(kind)` for the current kind; a failure is an empty list; a category that does not exist
    /// there is dropped. Returns false when a newer request superseded this one.
    pub fn load_categories(&mut self, api: &dyn Api) -> bool {
        let (mine, kind) = self.categories_request();
        let list = api.call("list_content_categories", vec![json!(kind)]).ok();
        self.apply_categories(mine, list)
    }

    /// The split form for a caller that must not hold the controller across the call: (token, kind) now, answer later.
    pub fn categories_request(&mut self) -> (u64, String) {
        self.cat_seq += 1;
        (self.cat_seq, self.ui.kind.clone())
    }

    pub fn apply_categories(&mut self, mine: u64, list: Option<Value>) -> bool {
        // Horizon's categories come with its search answer
        if mine != self.cat_seq || self.ui.kind == "horizon" {
            return false;
        }
        self.categories = list
            .as_ref()
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .map(|c| (s(c, "slug").to_string(), s(c, "name").to_string()))
                    .collect()
            })
            .unwrap_or_default();
        if !self.categories.iter().any(|c| c.0 == self.ui.category) {
            self.ui.category.clear();
        }
        true
    }
    pub fn category_label(&self, slug: &str) -> String {
        self.categories
            .iter()
            .find(|c| c.0 == slug)
            .map_or_else(|| slug.to_string(), |c| c.1.clone())
    }

    // ---- searching ----

    /// What the session should remember after each search.
    pub fn remembered(&self) -> Value {
        let mut f = Map::new();
        f.insert("sources".into(), json!(self.ui.sources));
        f.insert("mc".into(), json!(self.ui.mc));
        f.insert("loader".into(), json!(self.ui.loader));
        f.insert("category".into(), json!(self.ui.category));
        f.insert("sort".into(), json!(self.ui.sort));
        f.insert("incompat".into(), json!(self.ui.incompat));
        json!({"tab": self.ui.kind, "query": self.ui.query, "filters": f})
    }

    /// Start a search: the token that its answer must carry, and the `search_content` argument.
    pub fn begin(&mut self, reset: bool) -> (u64, Value) {
        self.token += 1;
        self.pending = true;
        if reset {
            self.page = 0;
            self.has_more = false;
            self.dimmed = true; // old results stay (dimmed) until the answer replaces them, or the skeleton shows
        } else {
            self.page += 1;
        }
        let sources = if self.ui.kind == "world" {
            json!(["curseforge"])
        } else if self.ui.sources == "all" {
            json!(["modrinth", "curseforge"])
        } else {
            json!([self.ui.sources])
        };
        (
            self.token,
            json!({"query": self.ui.query, "kind": self.ui.kind, "sources": sources, "mc_version": self.ui.mc,
                "loader": if self.ui.kind == "world" { "" } else { &self.ui.loader }, "category": self.ui.category, "sort": self.ui.sort, "page": self.page,
                "show_incompatible": self.ui.incompat}),
        )
    }

    /// A manual retry uses the current filters, but does not compete with an in-flight search.
    pub fn begin_refresh(&mut self) -> Option<(u64, &'static str, Vec<Value>)> {
        if self.pending || self.worlds_browser_only() {
            return None;
        }
        self.extras_key.clear(); // XMCL's auxiliary rows also get a fresh request after reconnecting.
        Some(self.begin_call(true))
    }

    /// `begin` as the backend call: Horizon's registry for its tab, `search_content` for everything else.
    pub fn begin_call(&mut self, reset: bool) -> (u64, &'static str, Vec<Value>) {
        let (token, req) = self.begin(reset);
        if self.ui.kind != "horizon" {
            return (token, "search_content", vec![req]);
        }
        let sort = hzd::sorts()
            .iter()
            .find(|x| x.0 == self.ui.sort)
            .map_or("downloads", |x| x.0);
        let id = self.browse().map_or("", |i| s(i, "id"));
        (
            token,
            "horizon_registry_search",
            vec![
                json!(id),
                json!(self.ui.query),
                json!(self.ui.hz_kind),
                json!(self.ui.category),
                json!(sort),
            ],
        )
    }

    /// The two searches behind XMCL's Trending (top by downloads) and Latest Minecraft Version (newest for the latest release)
    /// rows, when the kind, source or release list changed since they were loaded.
    pub fn extras_request(&mut self) -> Option<(String, Value, Value)> {
        if !self.xmcl || self.ui.kind == "world" {
            self.trend.clear();
            self.latest.clear();
            self.extras_key.clear();
            return None;
        }
        let latest = self.releases.first().cloned().unwrap_or_default();
        let key = format!("{}|{}|{}", self.ui.kind, self.ui.sources, latest);
        if key == self.extras_key {
            return None;
        }
        let sources = if self.ui.sources == "all" {
            json!(["modrinth", "curseforge"])
        } else {
            json!([self.ui.sources])
        };
        let req = |mc: &str, sort: &str| {
            json!({"query": "", "kind": self.ui.kind, "sources": sources, "mc_version": mc, "loader": "",
                "category": "", "sort": sort, "page": 0, "show_incompatible": true})
        };
        Some((key, req("", "downloads"), req(&latest, "newest")))
    }

    pub fn apply_extras(&mut self, key: String, trend: Option<Value>, latest: Option<Value>) {
        if self.ui.kind == "world" {
            return;
        }
        let hits = |r: Option<Value>, n: usize| {
            r.map(|v| arr(&v, "hits").iter().take(n).cloned().collect::<Vec<_>>())
                .unwrap_or_default()
        };
        self.trend = hits(trend, TREND_N);
        self.latest = hits(latest, LATEST_N);
        self.extras_key = key;
    }

    /// The search is slow: skeletons instead of the dimmed old results.
    pub fn show_skeleton(&mut self, token: u64) {
        // a timer that fires after the answer landed must not undo it (that left Modpacks on skeletons for good)
        if token == self.token && self.pending {
            self.dimmed = false;
            self.hits.clear();
            self.body = Body::Loading;
        }
    }

    pub fn apply(&mut self, token: u64, reset: bool, res: Result<Value, ApiError>) -> Applied {
        if token != self.token {
            return Applied::Ignored;
        }
        self.pending = false;
        self.dimmed = false;
        let res = match res {
            Ok(r) => r,
            Err(e) => {
                if !reset {
                    self.page = self.page.saturating_sub(1);
                    return Applied::Silent;
                }
                let offline = e.code == "offline" || e.code == "network";
                self.hits.clear();
                // Horizon's list has one source; with no saved copy say what that means, as the Horizon page does
                let no_list = self.ui.kind == "horizon"
                    && matches!(e.code.as_str(), "network" | "rate_limited");
                self.body = Body::Failed {
                    offline,
                    title: if no_list {
                        t("discover.horizon_unavailable")
                    } else if offline {
                        t("states.you_are_offline")
                    } else {
                        t("discover.search_failed")
                    },
                    body: if no_list {
                        t("discover.horizon_unavailable_body").replace("{error}", &e.message)
                    } else {
                        e.message
                    },
                };
                return Applied::Failed;
            }
        };
        let before = self.hits.len();
        let mut new = arr(&res, "hits").to_vec();
        if self.ui.kind == "horizon" {
            // what is installed or cannot be added was answered for the browsed instance only
            let own = self.current().is_some_and(is_horizon);
            for h in new.iter_mut().filter_map(Value::as_object_mut) {
                h.insert("source".into(), json!("horizon"));
                if !own {
                    h.remove("installed");
                    h.remove("cannot");
                }
            }
            self.categories = arr(&res, "categories")
                .iter()
                .filter_map(Value::as_str)
                .map(|c| (c.to_string(), c.to_string()))
                .collect();
            if !self.categories.iter().any(|c| c.0 == self.ui.category) {
                self.ui.category.clear();
            }
        }
        if reset {
            self.hits = new;
        } else {
            self.hits.extend(new);
        }
        self.has_more = res["has_more"].as_bool().unwrap_or(false);
        self.stale = res["stale"].as_bool().unwrap_or(false);
        self.notes = arr(&res, "errors").to_vec();
        self.total = res
            .get("total")
            .and_then(Value::as_i64)
            .unwrap_or(self.hits.len() as i64);
        if self.worlds_browser_only() {
            self.body = Body::Failed {
                offline: false,
                title: t("discover.worlds_browser_title"),
                body: t("discover.worlds_browser_body"),
            };
            return Applied::Failed;
        }
        if self.hits.is_empty() {
            self.body = Body::Empty {
                title: t("discover.nothing_found"),
                body: if self.ui.incompat {
                    t("discover.try_different_words_or_filters")
                } else {
                    t("discover.nothing_matches_these_filters_try_other")
                },
            };
            return Applied::Empty;
        }
        self.body = Body::Cards;
        Applied::Cards {
            enter_from: if reset { 0 } else { before },
        }
    }

    pub fn worlds_browser_only(&self) -> bool {
        self.ui.kind == "world"
            && (!self.curseforge || self.notes.iter().any(|n| s(n, "code") == "not_configured"))
    }

    /// "N results", empty while there are none or the search failed.
    pub fn count_text(&self) -> String {
        if matches!(self.body, Body::Cards) {
            t_count("discover.results", self.total, &[])
        } else {
            String::new()
        }
    }

    /// `list_installed_content(instance)`: the Installed badges are a convenience, a failure costs only them.
    pub fn refresh_installed(&mut self, api: &dyn Api) {
        let id = self.installed_request();
        let list = id.and_then(|id| api.call("list_installed_content", vec![json!(id)]).ok());
        self.apply_installed(list);
    }

    /// The instance whose installed content to ask for (None: browse only), clearing the old badges.
    pub fn installed_request(&mut self) -> Option<String> {
        self.installed.clear();
        if self.ui.kind == "world" || self.current().is_some_and(is_horizon) {
            return None; // the registry search says what a Horizon instance has
        }
        self.ui.instance.clone().filter(|i| !i.is_empty())
    }

    pub fn apply_installed(&mut self, list: Option<Value>) {
        for e in list.as_ref().and_then(Value::as_array).unwrap_or(&vec![]) {
            if e["present"].as_bool() == Some(true) {
                self.installed.insert(
                    format!("{}:{}", s(e, "source"), s(e, "project_id")),
                    e.clone(),
                );
            }
        }
    }

    // ---- notices, chips, filter panel ----

    pub fn notices(&self) -> Vec<Notice> {
        let mut out = vec![];
        if self.ui.kind == "horizon" {
            if self
                .current()
                .is_some_and(|i| is_horizon(i) && s(i, "horizon_channel") != "native")
            {
                out.push(Notice {
                    kind: "info",
                    title: Some(t("channel.mods_off_title")),
                    body: t("channel.registry_off"),
                    action: None,
                });
            }
        } else if let Some(i) = self.current() {
            if self.ui.kind == "mod" && s(i, "loader").is_empty() && !is_horizon(i) {
                out.push(Notice {
                    kind: "info",
                    title: Some(t("discover.this_instance_has_no_mod_loader_2")),
                    body: t("discover.mods_need_fabric_quilt_forge_or"),
                    action: Some((
                        t("discover.choose_loader"),
                        format!("#/instance?id={}&tab=mods", enc(s(i, "id"))),
                    )),
                });
            }
        }
        if self.stale {
            out.push(Notice {
                kind: "offline",
                title: None,
                body: t("discover.could_not_reach_the_sites_showing"),
                action: None,
            });
        }
        for n in self
            .notes
            .iter()
            .filter(|n| s(n, "code") != "not_configured")
        {
            let skipped = s(n, "code") == "skipped";
            let src = source_label(s(n, "source"));
            out.push(Notice {
                kind: if skipped { "info" } else { "warning" },
                title: Some(t_with(
                    if skipped {
                        "discover.source_skipped"
                    } else {
                        "discover.source_problem"
                    },
                    &[("source", &src)],
                )),
                body: s(n, "message").into(),
                action: None,
            });
        }
        out
    }

    /// What narrows the list now, each with a way out. Filters set by the target instance are not listed.
    pub fn chips(&self) -> Vec<Chip> {
        if self.unified {
            return vec![]; // every filter is on show
        }
        let locked = self.current().is_some() && self.ui.kind != "modpack";
        let u = &self.ui;
        let mut out = vec![];
        let mut push = |show: bool, key: &'static str, label: String| {
            if show {
                out.push(Chip { label, key });
            }
        };
        push(
            u.kind != "world" && u.sources != "all",
            "sources",
            source_label(&u.sources),
        );
        push(!locked && !u.mc.is_empty(), "mc", u.mc.clone());
        push(!locked && !u.loader.is_empty(), "loader", u.loader.clone());
        push(
            !u.category.is_empty(),
            "category",
            self.category_label(&u.category),
        );
        push(u.incompat, "incompat", t("discover.incompatible_shown"));
        out
    }

    pub fn filter_view(&self) -> FilterView {
        let u = &self.ui;
        let inst = self.current();
        let locked =
            !self.unified && inst.is_some() && !matches!(u.kind.as_str(), "world" | "modpack");
        let uses_loader = u.kind == "mod" || u.kind == "modpack";
        let mut releases = self.releases.clone();
        if !u.mc.is_empty() && !releases.contains(&u.mc) {
            releases.insert(0, u.mc.clone());
        }
        FilterView {
            locked,
            uses_loader,
            releases,
            lock_hint: if locked {
                t_with(
                    "discover.set_by_instance",
                    &[("name", s(inst.unwrap(), "name"))],
                )
            } else {
                String::new()
            },
            categories: self.categories.clone(),
            curseforge_missing: (!self.curseforge).then(|| {
                (
                    t("discover.curseforge_is_not_configured"),
                    t("discover.cf_key_hint"),
                )
            }),
        }
    }

    // ---- results: the action slot of each card ----

    pub fn can_install(&self, hit: &Value) -> bool {
        if s(hit, "kind") == "world" {
            return false;
        }
        if self.unified {
            return self
                .current()
                .is_some_and(|i| !matches!(verdict(i, hit), Verdict::Refused(_)));
        }
        self.current().is_some_and(|i| {
            !(s(hit, "kind") == "mod" && s(i, "loader").is_empty()) && s(hit, "kind") != "modpack"
        })
    }

    /// Why this result cannot be installed into the target, or "".
    pub fn reason(&self, hit: &Value) -> String {
        let Some(i) = self.current() else {
            return String::new();
        };
        if s(hit, "kind") == "mod" && s(i, "loader").is_empty() {
            return t("discover.this_instance_has_no_mod_loader");
        }
        if hit.get("compatible") == Some(&json!(false)) {
            return t_with(
                "discover.not_listed_for_name_instancelabel_open",
                &[
                    ("name", s(i, "name")),
                    ("instanceLabel", &instance_label(&inst_of(i))),
                ],
            );
        }
        String::new()
    }

    pub fn main_action(&self, hit: &Value, progress: impl Fn(&str) -> Option<f64>) -> MainAction {
        let key = key_of(hit);
        if s(hit, "kind") == "world" || hit["manual"].as_bool() == Some(true) {
            return MainAction::OpenOnCurseforge;
        }
        if let Some(task) = self.busy.get(&key) {
            return MainAction::Installing {
                progress: task.as_deref().and_then(progress),
            };
        }
        if self.installed.contains_key(&key) || hit["installed"] == json!(true) {
            return MainAction::Installed;
        }
        // the unified page keeps Install awake and explains a refusal when it is pressed
        let why = if self.unified {
            String::new()
        } else {
            self.reason(hit)
        };
        MainAction::Install {
            disabled: (!why.is_empty()).then_some(why),
            label: t_with("discover.install_title", &[("title", s(hit, "title"))]),
        }
    }

    /// The Install button: with no target a modpack still installs (it makes its own instance), anything else asks where.
    pub fn click_install(&self, hit: &Value) -> InstallClick {
        let new_instance = s(hit, "kind") == "modpack" && s(hit, "source") != "horizon";
        if !new_instance && self.current().is_none() {
            InstallClick::PickTarget
        } else {
            InstallClick::Install
        }
    }

    pub fn begin_install(&mut self, hit: &Value) {
        self.busy.insert(key_of(hit), None);
    }
    pub fn tracking(&mut self, hit: &Value, task_id: &str) {
        self.busy.insert(key_of(hit), Some(task_id.into()));
    }
    pub fn end_install(&mut self, hit: &Value) {
        self.busy.remove(&key_of(hit));
    }

    pub fn card(&self, hit: &Value, now: i64, offset: i64) -> content::Card {
        if s(hit, "kind") == "world" {
            return content::card(hit, None, now, offset);
        }
        let pre = json!({"kind": "discover", "ref": {"source": s(hit, "source"), "project_id": s(hit, "id"),
            "kind": s(hit, "kind"), "mc_version": self.ui.mc, "loader": self.ui.loader}});
        if !self.unified {
            return content::card(hit, Some(pre), now, offset);
        }
        // the tags speak about the target instance, not about the search filters
        let mut h = hit.clone();
        if let Some(o) = h.as_object_mut() {
            o.remove("compatible");
        }
        let fit = self
            .current()
            .filter(|_| s(hit, "kind") != "modpack")
            .map(|i| verdict(i, hit));
        if matches!(fit, Some(Verdict::Mismatch(_))) {
            h["compatible"] = json!(false);
        }
        let mut c = content::card(&h, Some(pre), now, offset);
        if matches!(fit, Some(Verdict::Refused(_))) {
            c.incompatible = true;
            c.tags.push(content::Tag {
                text: t("discover.cannot_go_here"),
                kind: "warn",
                tip: String::new(),
            });
        }
        c
    }

    /// The "more" menu of a card: Versions, and View online when the hit has a page.
    pub fn more_menu(&self, hit: &Value) -> Vec<(&'static str, String)> {
        let first = if s(hit, "source") == "horizon" {
            ("details", t("hmods.details"))
        } else {
            ("versions", t("discover.versions"))
        };
        let mut v = vec![first];
        if !s(hit, "page").is_empty() {
            v.push(("view_online", t("discover.view_online")));
        }
        v
    }

    // ---- the target picker ----

    pub fn target_view(&self) -> TargetView {
        let kind = &self.ui.kind;
        let i = self.current();
        if kind == "modpack" {
            return TargetView::Note {
                title: t("discover.modpacks_create_a_new_instance"),
                sub: t("discover.a_modpack_sets_up_its_own"),
            };
        }
        let mut menu = vec![MenuRow {
            id: String::new(),
            label: t("discover_filters.no_instance_browse_only"),
            meta: String::new(),
            checked: i.is_none(),
        }];
        menu.extend(self.targets.iter().map(|x| MenuRow {
            id: s(x, "id").into(),
            label: s(x, "name").into(),
            meta: instance_label(&inst_of(x)),
            checked: i.is_some_and(|c| s(c, "id") == s(x, "id")),
        }));
        TargetView::Picker {
            eyebrow: t("discover_filters.install_to"),
            name: match i {
                Some(i) => s(i, "name").into(),
                None if !self.targets.is_empty() => t("discover.pick_an_instance"),
                None => t("discover.create_an_instance_to_install_content"),
            },
            sub: match i {
                Some(i) => instance_label(&inst_of(i)),
                None => t("discover.you_can_browse_now_to_install"),
            },
            instance_id: i.map(|i| s(i, "id").to_string()),
            menu,
            search: self.targets.len() > 7,
        }
    }
}

pub fn key_of(hit: &Value) -> String {
    format!("{}:{}", s(hit, "source"), s(hit, "id"))
}
pub fn enc(x: &str) -> String {
    x.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct FilterView {
    pub locked: bool,
    pub uses_loader: bool,
    pub releases: Vec<String>,
    pub lock_hint: String,
    pub categories: Vec<(String, String)>,
    /// (the note, its tooltip) when CurseForge has no API key.
    pub curseforge_missing: Option<(String, String)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MenuRow {
    pub id: String,
    pub label: String,
    pub meta: String,
    pub checked: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TargetView {
    Note {
        title: String,
        sub: String,
    },
    Picker {
        eyebrow: String,
        name: String,
        sub: String,
        instance_id: Option<String>,
        menu: Vec<MenuRow>,
        search: bool,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::port::testkit::*;

    fn instances() -> Value {
        json!({"instances":[
            {"id":"a1","name":"Alpha","type":"java","mc_version":"1.21.1","loader":"fabric","loader_version":"0.16"},
            {"id":"b2","name":"Bare","type":"java","mc_version":"1.20.1","loader":"","loader_version":""},
            {"id":"h3","name":"Hz","type":"horizon","mc_version":"1.21","loader":"","loader_version":""}]})
    }
    fn api() -> FakeApi {
        let a = FakeApi::new();
        a.ok("list_instances", instances());
        a.ok("list_versions", json!({"versions":[{"id":"1.21.1","type":"release"},{"id":"24w01a","type":"snapshot"},{"id":"1.20.1","type":"release"}]}));
        a
    }
    fn page(a: &FakeApi, mem: &mut Memory, route: Route, saved: Option<&Value>) -> Box<Discover> {
        match Discover::mount(a, mem, &route, saved, true).unwrap() {
            Mount::Page(d) => d,
            _ => panic!("horizon"),
        }
    }

    #[test]
    fn first_visit_targets_first_instance_and_follows_it() {
        let a = api();
        let mut mem = Memory::default();
        let d = page(&a, &mut mem, Route::default(), None);
        assert_eq!(d.ui.instance.as_deref(), Some("a1"));
        assert_eq!(
            (d.ui.mc.as_str(), d.ui.loader.as_str()),
            ("1.21.1", "fabric")
        );
        assert_eq!(d.releases, ["1.21.1", "1.20.1"]);
        assert_eq!(d.targets.len(), 2); // Horizon is not a target
        assert_eq!(a.calls("list_versions")[0], vec![json!(false)]);
    }

    #[test]
    fn horizon_instance_in_the_route_hands_over() {
        let a = api();
        let mut mem = Memory::default();
        let r = Route {
            instance: Some("h3".into()),
            kind: Some("shader".into()),
            ..Route::default()
        };
        assert!(matches!(
            Discover::mount(&a, &mut mem, &r, None, true).unwrap(),
            Mount::Horizon { .. }
        ));
    }

    #[test]
    fn saved_session_applies_once_and_route_wins() {
        let a = api();
        let mut mem = Memory::default();
        let saved = json!({"tab":"shader","query":"bloom","filters":{"sources":"modrinth","sort":"downloads","incompat":true,"mc":5}});
        let r = Route {
            instance: Some("".into()),
            kind: None,
            q: Some("x".repeat(150)),
            ..Route::default()
        };
        let d = page(&a, &mut mem, r, Some(&saved));
        assert_eq!(d.ui.kind, "shader");
        assert_eq!(
            (d.ui.sources.as_str(), d.ui.sort.as_str(), d.ui.incompat),
            ("modrinth", "downloads", true)
        );
        assert_eq!(d.ui.mc, "", "a filter of the wrong type is ignored");
        assert_eq!(d.ui.query.len(), QUERY_MAX, "the route's q is cut to 100");
        assert_eq!(
            d.ui.instance.as_deref(),
            Some(""),
            "an explicit empty instance is browse-only"
        );
        let mut mem2 = Memory {
            ui: Filters::default(),
            restored: true,
        };
        let d2 = page(&a, &mut mem2, Route::default(), Some(&saved));
        assert_eq!(d2.ui.kind, "mod", "restored only on the first visit");
    }

    #[test]
    fn modpack_kind_clears_version_and_loader_and_search_request_is_exact() {
        let a = api();
        let mut mem = Memory::default();
        let mut d = page(&a, &mut mem, Route::default(), None);
        d.set_kind("modpack");
        assert_eq!((d.ui.mc.as_str(), d.ui.loader.as_str()), ("", ""));
        d.set_query("  fab  ");
        let (_, req) = d.begin(true);
        assert_eq!(
            req,
            json!({"query":"fab","kind":"modpack","sources":["modrinth","curseforge"],"mc_version":"",
            "loader":"","category":"","sort":"relevance","page":0,"show_incompatible":false})
        );
        d.set_kind("mod");
        assert_eq!(d.ui.mc, "1.21.1");
        d.ui.sources = "curseforge".into();
        let (_, req) = d.begin(true);
        assert_eq!(req["sources"], json!(["curseforge"]));
    }

    #[test]
    fn stale_answers_are_ignored_and_load_more_appends() {
        let a = api();
        let mut mem = Memory::default();
        let mut d = page(&a, &mut mem, Route::default(), None);
        let (t1, _) = d.begin(true);
        let (t2, _) = d.begin(true);
        let r = |n: usize| {
            json!({"hits": (0..n).map(|i| json!({"source":"modrinth","id":format!("p{i}"),"title":"T","kind":"mod"})).collect::<Vec<_>>(),
            "has_more": true, "stale": false, "errors": [], "total": 40})
        };
        assert_eq!(d.apply(t1, true, Ok(r(3))), Applied::Ignored);
        assert_eq!(
            d.apply(t2, true, Ok(r(2))),
            Applied::Cards { enter_from: 0 }
        );
        assert!(d.has_more && d.count_text().contains("40"));
        let (t3, req) = d.begin(false);
        assert_eq!(req["page"], 1);
        assert_eq!(
            d.apply(t3, false, Err(err("network", "x"))),
            Applied::Silent
        );
        let (t4, req) = d.begin(false);
        assert_eq!(req["page"], 1, "a failed load-more steps the page back");
        assert_eq!(
            d.apply(t4, false, Ok(r(2))),
            Applied::Cards { enter_from: 2 }
        );
        assert_eq!(d.hits.len(), 4);
    }

    #[test]
    fn refresh_retries_an_offline_search_without_losing_filters_or_overlapping() {
        let a = api();
        let mut mem = Memory::default();
        let mut d = page(&a, &mut mem, Route::default(), None);
        d.set_kind("mod");
        d.set_query("network retry");
        d.ui.mc = "1.21.1".into();
        d.ui.loader = "fabric".into();
        d.ui.sources = "modrinth".into();
        d.ui.category = "optimization".into();
        let remembered = d.remembered();
        let (first, _, args) = d.begin_call(true);
        assert!(
            d.begin_refresh().is_none(),
            "do not duplicate a live search"
        );
        assert_eq!(
            d.apply(first, true, Err(err("offline", "disconnected"))),
            Applied::Failed
        );

        let (retry, method, retry_args) = d.begin_refresh().expect("the failed search can retry");
        assert_eq!(method, "search_content");
        assert_eq!(args, retry_args);
        assert_eq!(remembered, d.remembered());
        assert!(d.begin_refresh().is_none(), "no parallel manual retries");
        let hit = json!({"source":"modrinth","id":"p","title":"Restored","kind":"mod"});
        assert_eq!(
            d.apply(retry, true, Ok(json!({"hits":[hit],"total":1}))),
            Applied::Cards { enter_from: 0 }
        );
        assert_eq!(d.hits[0]["title"], "Restored");
        assert_eq!(d.remembered(), remembered);
    }

    #[test]
    fn late_skeleton_timer_does_not_undo_the_answer() {
        let a = api();
        let mut mem = Memory::default();
        let mut d = page(&a, &mut mem, Route::default(), None);
        let (t, _) = d.begin(true);
        let hit = json!({"source":"modrinth","id":"p","title":"T","kind":"modpack"});
        d.apply(t, true, Ok(json!({"hits": [hit], "total": 1})));
        d.show_skeleton(t);
        assert!(matches!(d.body, Body::Cards) && d.hits.len() == 1);
        let (t, _) = d.begin(true);
        d.show_skeleton(t);
        assert!(matches!(d.body, Body::Loading));
    }

    #[test]
    fn failures_empty_results_and_notices() {
        let a = api();
        let mut mem = Memory::default();
        let mut d = page(&a, &mut mem, Route::default(), None);
        let (tk, _) = d.begin(true);
        d.apply(tk, true, Err(err("offline", "no net")));
        let Body::Failed { offline, .. } = &d.body else {
            panic!()
        };
        assert!(*offline && d.count_text().is_empty());
        d.ui.kind = "horizon".into();
        let (tk, _) = d.begin(true);
        d.apply(tk, true, Err(err("network", "server replied 404")));
        let Body::Failed { title, body, .. } = &d.body else {
            panic!()
        };
        assert_eq!(title, "Horizon's mod list is not available");
        assert!(body.contains("no saved copy") && body.contains("(server replied 404)"));
        d.ui.kind = "mod".into();
        let (tk, _) = d.begin(true);
        d.ui.incompat = true;
        let res = json!({"hits":[],"has_more":false,"stale":true,"errors":[
            {"code":"skipped","source":"curseforge","message":"m1"},{"code":"not_configured","source":"curseforge","message":"x"},
            {"code":"http","source":"modrinth","message":"m2"}]});
        assert_eq!(d.apply(tk, true, Ok(res)), Applied::Empty);
        let n = d.notices();
        assert_eq!(
            n.iter().map(|x| x.kind).collect::<Vec<_>>(),
            ["offline", "info", "warning"]
        );
        d.pick_target("b2");
        let n = d.notices();
        assert_eq!(n[0].action.as_ref().unwrap().1, "#/instance?id=b2&tab=mods");
    }

    #[test]
    fn chips_hide_what_the_target_locks() {
        let a = api();
        let mut mem = Memory::default();
        let mut d = page(&a, &mut mem, Route::default(), None);
        d.ui.sources = "modrinth".into();
        d.categories = vec![("tech".into(), "Technology".into())];
        d.ui.category = "tech".into();
        assert_eq!(
            d.chips().iter().map(|c| c.key).collect::<Vec<_>>(),
            ["sources", "category"]
        );
        d.pick_target("");
        d.ui.mc = "1.19".into();
        assert!(d.chips().iter().any(|c| c.key == "mc"));
        d.clear_filter("category");
        assert_eq!(d.ui.category, "");
        let v = d.filter_view();
        assert!(!v.locked && v.releases[0] == "1.19");
    }

    #[test]
    fn categories_fall_back_to_empty() {
        let a = api();
        a.on("list_content_categories", Err(err("network", "x")));
        let mut mem = Memory::default();
        let mut d = page(&a, &mut mem, Route::default(), None);
        d.ui.category = "gone".into();
        assert!(d.load_categories(&a));
        assert_eq!((d.categories.len(), d.ui.category.as_str()), (0, ""));
        assert_eq!(a.calls("list_content_categories")[0], vec![json!("mod")]);
    }

    #[test]
    fn action_slot_follows_the_javascript() {
        let a = api();
        a.ok("list_installed_content", json!([{"source":"modrinth","project_id":"p1","present":true},{"source":"modrinth","project_id":"p9","present":false}]));
        let mut mem = Memory::default();
        let mut d = page(&a, &mut mem, Route::default(), None);
        d.refresh_installed(&a);
        assert_eq!(a.calls("list_installed_content")[0], vec![json!("a1")]);
        let hit =
            |id: &str, kind: &str| json!({"source":"modrinth","id":id,"title":"T","kind":kind});
        assert_eq!(
            d.main_action(&hit("p1", "mod"), |_| None),
            MainAction::Installed
        );
        let mut manual = hit("m", "mod");
        manual["manual"] = json!(true);
        assert_eq!(
            d.main_action(&manual, |_| None),
            MainAction::OpenOnCurseforge
        );
        let mut bad = hit("p2", "mod");
        bad["compatible"] = json!(false);
        let MainAction::Install { disabled, .. } = d.main_action(&bad, |_| None) else {
            panic!()
        };
        assert!(disabled.unwrap().contains("Alpha"));
        d.begin_install(&hit("p2", "mod"));
        d.tracking(&hit("p2", "mod"), "t1");
        assert_eq!(
            d.main_action(&hit("p2", "mod"), |id| (id == "t1").then_some(0.5)),
            MainAction::Installing {
                progress: Some(0.5)
            }
        );
        d.end_install(&hit("p2", "mod"));
        // a mod into a loaderless instance is refused with its reason; a datapack is not
        d.pick_target("b2");
        let MainAction::Install { disabled, .. } = d.main_action(&hit("p3", "mod"), |_| None)
        else {
            panic!()
        };
        assert!(disabled.is_some());
        assert!(
            !d.can_install(&hit("p3", "mod"))
                && d.can_install(&hit("p3", "datapack"))
                && !d.can_install(&hit("p3", "modpack"))
        );
        d.pick_target("");
        assert_eq!(d.click_install(&hit("p3", "mod")), InstallClick::PickTarget);
        assert_eq!(
            d.click_install(&hit("p3", "modpack")),
            InstallClick::Install
        );
    }

    fn inst(loader: &str, kind: &str, channel: &str) -> Value {
        json!({"id":"x","name":"X","type":kind,"mc_version":"1.21.1","loader":loader,"horizon_channel":channel})
    }
    fn hit(kind: &str, loaders: &[&str], mc: &[&str]) -> Value {
        json!({"source":"modrinth","id":"p","kind":kind,"title":"T","loaders":loaders,"mc_versions":mc})
    }

    #[test]
    fn another_loader_is_never_allowed_and_another_version_only_with_add_anyway() {
        use Verdict::*;
        let fabric = inst("fabric", "java", "");
        let v = |i: &Value, h: &Value| match verdict(i, h) {
            Fits => "fits",
            Mismatch(_) => "anyway",
            Refused(_) => "never",
        };
        let m = |l: &[&str], mc: &[&str]| hit("mod", l, mc);
        assert_eq!(v(&fabric, &m(&["fabric"], &["1.21.1"])), "fits");
        assert_eq!(v(&fabric, &m(&["fabric"], &["1.20.1"])), "anyway");
        assert_eq!(v(&fabric, &m(&["forge", "neoforge"], &["1.21.1"])), "never");
        assert_eq!(v(&fabric, &m(&["forge"], &["1.20.1"])), "never");
        assert_eq!(
            v(&inst("quilt", "java", ""), &m(&["fabric"], &["1.21.1"])),
            "fits"
        );
        assert_eq!(v(&fabric, &m(&["quilt"], &["1.21.1"])), "never");
        assert_eq!(
            v(&inst("forge", "java", ""), &m(&["neoforge"], &["1.21.1"])),
            "never"
        );
        assert_eq!(
            v(&inst("", "java", ""), &m(&["fabric"], &["1.21.1"])),
            "never"
        );
        // no loader named: left to the planner
        assert_eq!(v(&fabric, &m(&[], &["1.21.1"])), "fits");
        // CurseForge's exact (version, loader) pairs
        let mut cf = m(&["fabric", "forge"], &["1.21.1", "1.20.1"]);
        cf["builds"] = json!([["1.21.1", "forge"], ["1.20.1", "fabric"]]);
        assert_eq!(v(&fabric, &cf), "anyway");
        // shaders, resource packs and data packs do not care about the loader
        for kind in ["shader", "resourcepack", "datapack"] {
            assert_eq!(
                v(
                    &inst("", "java", ""),
                    &hit(kind, &["datapack"], &["1.21.1"])
                ),
                "fits"
            );
            assert_eq!(v(&fabric, &hit(kind, &[], &["1.19"])), "anyway");
        }
        // Horizon and Java never mix, in either direction
        let hz = inst("", "horizon", "native");
        let native = json!({"source":"horizon","id":"h","kind":"native-mod","title":"H"});
        assert_eq!(v(&hz, &native), "fits");
        assert_eq!(v(&fabric, &native), "never");
        assert_eq!(v(&inst("", "java", ""), &native), "never");
        assert_eq!(v(&hz, &m(&["fabric"], &["1.21.1"])), "never");
        assert_eq!(v(&hz, &hit("resourcepack", &[], &["1.21.1"])), "never");
        assert_eq!(v(&inst("", "horizon", "nightly"), &native), "never");
        let mut cannot = native.clone();
        cannot["cannot"] = json!("Needs Horizon 0.3");
        assert_eq!(verdict(&hz, &cannot), Refused("Needs Horizon 0.3".into()));
    }

    #[test]
    fn the_unified_page_holds_every_instance_and_horizon() {
        let a = api();
        a.ok("horizon_registry_search", json!({"hits":[{"id":"lamp","kind":"mod","title":"Lamp","installed":true,"cannot":"no"}],"categories":["decor"]}));
        let mut mem = Memory::default();
        let route = Route {
            unified: true,
            ..Route::default()
        };
        let mut d = page(&a, &mut mem, route, None);
        assert_eq!(d.targets.len(), 3);
        assert_eq!(d.ui.instance.as_deref(), Some("a1"));
        assert_eq!(d.tabs().last().unwrap().0, "horizon");
        assert!(d.chips().is_empty() && !d.filter_view().locked);
        // the Horizon pill, with a Fabric target: browsing works, nothing is "installed", installing is refused
        d.set_loader("horizon");
        assert_eq!(d.ui.kind, "horizon");
        let (t, method, args) = d.begin_call(true);
        assert_eq!(method, "horizon_registry_search");
        assert_eq!(
            args,
            [
                json!("h3"),
                json!(""),
                json!(""),
                json!(""),
                json!("downloads")
            ]
        );
        d.apply(t, true, a.call(method, args));
        let h = d.hits[0].clone();
        assert_eq!(h["source"], "horizon");
        assert!(h.get("installed").is_none() && h.get("cannot").is_none());
        assert!(matches!(
            verdict(d.current().unwrap(), &h),
            Verdict::Refused(_)
        ));
        assert!(!d.can_install(&h));
        // a Horizon target keeps what the registry said about it, and leaving it leaves the tab
        d.pick_target("h3");
        let (t, method, args) = d.begin_call(true);
        d.apply(t, true, a.call(method, args));
        assert_eq!(
            d.main_action(&d.hits[0].clone(), |_| None),
            MainAction::Installed
        );
        assert_eq!(d.installed_request(), None);
        d.set_loader("forge");
        assert_eq!((d.ui.kind.as_str(), d.ui.loader.as_str()), ("mod", "forge"));
        d.set_kind("horizon");
        d.pick_target("a1");
        assert_eq!(
            (d.ui.kind.as_str(), d.ui.loader.as_str()),
            ("mod", "fabric")
        );
        // no instance: Install asks, for Horizon modpacks too, but a Java modpack makes its own
        d.pick_target("");
        assert_eq!(
            d.click_install(&json!({"source":"horizon","kind":"modpack"})),
            InstallClick::PickTarget
        );
        assert_eq!(
            d.click_install(&json!({"source":"modrinth","kind":"modpack"})),
            InstallClick::Install
        );
        assert_eq!(
            d.click_install(&json!({"source":"modrinth","kind":"shader"})),
            InstallClick::PickTarget
        );
    }

    #[test]
    fn a_horizon_instance_opens_its_tab_and_without_one_horizon_is_not_offered() {
        let a = api();
        let mut mem = Memory::default();
        let route = Route {
            unified: true,
            instance: Some("h3".into()),
            kind: Some("shader".into()),
            ..Route::default()
        };
        let mut d = page(&a, &mut mem, route, None);
        assert_eq!(
            (d.ui.kind.as_str(), d.ui.hz_kind.as_str()),
            ("horizon", "shader")
        );
        d.leave(&mut mem);
        let a = FakeApi::new();
        a.ok("list_versions", json!({"versions": []}));
        a.ok("list_instances", json!({"instances":[{"id":"a1","name":"Alpha","type":"java","mc_version":"1.21.1","loader":"fabric"}]}));
        // the remembered tab was Horizon, the last Horizon instance is gone
        let d = page(
            &a,
            &mut mem,
            Route {
                unified: true,
                ..Route::default()
            },
            None,
        );
        assert_eq!(d.ui.kind, "mod");
        assert!(d.tabs().iter().all(|t| t.0 != "horizon"));
    }

    #[test]
    fn target_view_and_prefetch_spec() {
        let a = api();
        let mut mem = Memory::default();
        let mut d = page(&a, &mut mem, Route::default(), None);
        let TargetView::Picker {
            menu, name, search, ..
        } = d.target_view()
        else {
            panic!()
        };
        assert_eq!((menu.len(), name.as_str(), search), (3, "Alpha", false));
        assert!(menu[1].checked && !menu[0].checked);
        d.set_kind("modpack");
        assert!(matches!(d.target_view(), TargetView::Note { .. }));
        let c = d.card(
            &json!({"source":"modrinth","id":"p","kind":"mod","title":"T"}),
            0,
            0,
        );
        let spec = crate::prefetch::parse_spec(c.prefetch.as_ref().unwrap()).unwrap();
        assert_eq!(spec.kind, "discover");
        assert_eq!(spec.r#ref["project_id"], "p");
    }
}
