//! pages/discover/horizon.js: Discover for a Horizon instance. Horizon's own registry, the only source that applies; Java
//! mods do not run on Horizon. Installing only places files; native mods then wait for one prepare run, however many were
//! added. The install queue and the prepare note are in `project`.

use super::{al, bo, fail, st, tr, tw};
use crate::pages::content;
use crate::pages::port::{Api, Ui};
use crate::pages::snap::{ActSpec, CardSpec, NoticeSpec, Snap};
use serde_json::{json, Value};

pub const DEBOUNCE_MS: u64 = 180;

/// `KINDS`: (value, label).
pub fn kinds() -> Vec<(&'static str, String)> {
    vec![
        ("", tr("horizon_native.kind_all")),
        ("native-mod", tr("horizon_native.kind_native")),
        ("mod", tr("horizon_native.kind_content")),
        ("modpack", tr("horizon_native.kind_pack")),
        ("shader", tr("horizon_native.kind_shader")),
        ("resourcepack", tr("packs.resource_packs")),
    ]
}

/// `SORTS`.
pub fn sorts() -> Vec<(&'static str, String)> {
    vec![
        ("downloads", tr("hmods.sort_downloads")),
        ("newest", tr("hmods.sort_newest")),
        ("name", tr("hmods.sort_name")),
    ]
}

#[derive(Debug, Clone, PartialEq)]
pub struct Query {
    pub query: String,
    pub kind: String,
    pub category: String,
    pub sort: String,
}

impl Query {
    /// An unknown `?kind=` falls back to All.
    pub fn new(kind: &str) -> Self {
        let kind = if kinds().iter().any(|(k, _)| *k == kind) {
            kind
        } else {
            ""
        };
        Query {
            query: String::new(),
            kind: kind.into(),
            category: String::new(),
            sort: "downloads".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    pub instance: Value,
    pub q: Query,
    pub hits: Vec<Value>,
    pub categories: Vec<String>,
    pub busy: std::collections::BTreeSet<String>,
    pub error: Option<String>,
    pub loaded: bool,
    /// Sequence number: a slow answer never replaces a newer one.
    seq: u64,
}

impl Page {
    pub fn new(instance: Value, kind: &str) -> Self {
        Page {
            instance,
            q: Query::new(kind),
            hits: vec![],
            categories: vec![],
            busy: Default::default(),
            error: None,
            loaded: false,
            seq: 0,
        }
    }
    pub fn nightly(&self) -> bool {
        st(&self.instance, "horizon_channel") != "native"
    }
    pub fn begin(&mut self) -> u64 {
        self.seq += 1;
        self.seq
    }

    /// `load()`: `horizon_registry_search(instance, query, kind, category, sort)`. `token` from `begin`.
    pub fn apply(&mut self, token: u64, r: Result<Value, crate::bridge::ApiError>) {
        if token != self.seq {
            return;
        }
        self.loaded = true;
        match r {
            Ok(res) => {
                self.hits = al(&res, "hits").to_vec();
                self.categories = al(&res, "categories")
                    .iter()
                    .filter_map(|c| c.as_str().map(String::from))
                    .collect();
                if !self.categories.contains(&self.q.category) {
                    self.q.category.clear();
                }
                self.error = None;
            }
            Err(e) => self.error = Some(e.message),
        }
    }

    pub fn search(&mut self, api: &dyn Api) {
        let t = self.begin();
        let q = self.q.clone();
        let r = api.call(
            "horizon_registry_search",
            vec![
                json!(st(&self.instance, "id")),
                json!(q.query),
                json!(q.kind),
                json!(q.category),
                json!(q.sort),
            ],
        );
        self.apply(t, r);
    }

    /// The card's action: nothing on Nightly or when the project cannot be installed; a badge when installed; else Install.
    fn action(&self, hit: &Value) -> Option<ActSpec> {
        if self.nightly() || !st(hit, "cannot").is_empty() {
            return None;
        }
        if bo(hit, "installed") {
            return Some(
                ActSpec::new(
                    "installed",
                    &tr(if bo(hit, "has_update") {
                        "hmods.update_available"
                    } else {
                        "hmods.installed"
                    }),
                    "ghost",
                )
                .off(),
            );
        }
        let busy = self.busy.contains(st(hit, "id"));
        let mut a = ActSpec::new(
            "install",
            &tr(if busy {
                "discover.installing"
            } else {
                "common.install"
            }),
            "secondary",
        );
        a.enabled = !busy;
        a.busy = busy;
        Some(a)
    }

    pub fn card(&self, hit: &Value, now: i64) -> CardSpec {
        let mut tags = vec![];
        if bo(hit, "official") {
            tags.push(("".to_string(), tr("horizon_native.official")));
        }
        tags.push((
            if bo(hit, "signed") { "" } else { "warn" }.to_string(),
            tr(if bo(hit, "signed") {
                "horizon_native.signed"
            } else {
                "horizon_native.not_signed"
            }),
        ));
        for extra in [st(hit, "version"), st(hit, "license")] {
            if !extra.is_empty() {
                tags.push((String::new(), extra.to_string()));
            }
        }
        let note = if st(hit, "cannot").is_empty() {
            st(hit, "permission")
        } else {
            st(hit, "cannot")
        };
        let mut acts: Vec<ActSpec> = self.action(hit).into_iter().collect();
        acts.push(ActSpec::new("details", &tr("hmods.details"), "ghost"));
        CardSpec {
            key: st(hit, "id").to_string(),
            title: st(hit, "title").to_string(),
            meta: content::project_meta(hit),
            summary: format!("{}\n{}", st(hit, "summary"), note)
                .trim()
                .to_string(),
            tags,
            age: content::age(st(hit, "updated"), now, 0),
            icon_url: st(hit, "icon").to_string(),
            incompatible: false,
            acts,
            prefetch: String::new(),
        }
    }

    pub fn snap(&self, note: Option<NoticeSpec>, now: i64) -> Snap {
        let mut sn = Snap {
            page: "discover".into(),
            heading: tr("common.discover"),
            state: "ready".into(),
            ..Snap::default()
        };
        sn.tabs = kinds()
            .into_iter()
            .map(|(k, l)| (k.to_string(), l, 0))
            .collect();
        sn.tab = self.q.kind.clone();
        sn.field = Some((
            tr("discover_filters.search_2"),
            tr("discover_filters.search"),
        ));
        sn.target = Some((
            tw(
                "horizon_native.registry_intro",
                &[("name", st(&self.instance, "name"))],
            ),
            st(&self.instance, "name").to_string(),
            crate::kit::play::instance_label(&crate::kit::play::Inst::from_value(&self.instance)),
        ));
        sn.filters = vec![
            ActSpec::new(
                "category",
                &format!(
                    "{}: {}",
                    tr("hmods.category"),
                    if self.q.category.is_empty() {
                        tr("hmods.all_categories")
                    } else {
                        self.q.category.clone()
                    }
                ),
                "",
            ),
            ActSpec::new(
                "sort",
                &format!(
                    "{}: {}",
                    tr("hmods.sort"),
                    sorts()
                        .into_iter()
                        .find(|(k, _)| *k == self.q.sort)
                        .map(|(_, l)| l)
                        .unwrap_or_default()
                ),
                "",
            ),
            ActSpec::new("back", &tr("horizon_native.back_to_mods"), "ghost").icon("arrow-left"),
        ];
        if self.nightly() {
            sn.notices.push(NoticeSpec {
                kind: "info".into(),
                title: tr("channel.mods_off_title"),
                body: tr("channel.registry_off"),
                ..NoticeSpec::default()
            });
        }
        sn.notices.extend(note);
        match (&self.error, self.loaded, self.hits.is_empty()) {
            (Some(e), _, _) => {
                sn.state = "error".into();
                sn.state_icon = "triangle-alert".into();
                sn.state_title = tr("discover.search_failed");
                sn.state_body = e.clone();
                sn.state_retry = tr("common.try_again");
            }
            (None, false, _) => sn.state = "loading".into(),
            (None, true, true) => {
                sn.state = "empty".into();
                sn.state_icon = "search".into();
                sn.state_title = tr("discover.nothing_found");
                sn.state_body = tr("horizon_native.registry_nothing");
            }
            _ => sn.cards = self.hits.iter().map(|h| self.card(h, now)).collect(),
        }
        sn
    }

    pub fn details_hash(&self, hit_id: &str) -> String {
        format!(
            "#/horizon-project?instance={}&id={}",
            crate::pages::discover::enc(st(&self.instance, "id")),
            crate::pages::discover::enc(hit_id)
        )
    }
    pub fn back_hash(&self) -> String {
        format!(
            "#/instance?id={}&tab=mods",
            crate::pages::discover::enc(st(&self.instance, "id"))
        )
    }
}

pub fn fail_search(ui: &dyn Ui, e: &crate::bridge::ApiError) {
    fail(ui, e);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::port::testkit::*;

    fn inst(channel: &str) -> Value {
        json!({"id": "i1", "name": "Mods", "type": "horizon", "horizon_channel": channel, "mc_version": "26.3"})
    }
    fn result() -> Value {
        json!({"hits": [
            {"id": "lumen_hud", "kind": "native-mod", "source": "horizon", "title": "Lumen HUD", "summary": "A clean status overlay.", "author": "Horizon", "version": "2.0.0", "license": "MIT", "downloads": 8123, "signed": true, "official": true, "permission": "Compiled into the game.", "installed": false},
            {"id": "glow_blocks", "kind": "mod", "title": "Glow Blocks", "summary": "Lamps.", "author": "Someone", "version": "0.3.1", "license": "CC0-1.0", "downloads": 412, "signed": false, "official": false, "permission": "May add blocks.", "installed": true, "has_update": true},
            {"id": "dusk", "kind": "shader", "title": "Dusk", "summary": "Shadows.", "signed": true, "cannot": "Needs Horizon 0.3", "permission": "x"}],
            "categories": ["utility", "decor"]})
    }

    #[test]
    fn the_search_sends_the_five_arguments_in_order_and_keeps_the_category_if_listed() {
        crate::i18n::set_locale("en");
        let api = FakeApi::new();
        api.ok("horizon_registry_search", result());
        let mut p = Page::new(inst("native"), "mod");
        p.q.query = "lamp".into();
        p.q.category = "decor".into();
        p.search(&api);
        assert_eq!(
            api.calls("horizon_registry_search"),
            vec![vec![
                json!("i1"),
                json!("lamp"),
                json!("mod"),
                json!("decor"),
                json!("downloads")
            ]]
        );
        assert_eq!(p.q.category, "decor");
        p.q.category = "gone".into();
        p.search(&api);
        assert_eq!(
            p.q.category, "",
            "a category the registry no longer lists is dropped"
        );
        assert_eq!(Query::new("weird").kind, "");
        assert_eq!(kinds().len(), 6);
        assert_eq!(sorts()[0].1, "Most downloaded");
    }

    #[test]
    fn a_slow_answer_never_replaces_a_newer_one() {
        let mut p = Page::new(inst("native"), "");
        let (a, b) = (p.begin(), p.begin());
        p.apply(b, Ok(json!({"hits": [{"id": "x"}], "categories": []})));
        p.apply(a, Ok(json!({"hits": [], "categories": []})));
        assert_eq!(p.hits.len(), 1);
    }

    #[test]
    fn cards_offer_install_a_badge_or_nothing() {
        crate::i18n::set_locale("en");
        let api = FakeApi::new();
        api.ok("horizon_registry_search", result());
        let mut p = Page::new(inst("native"), "");
        p.search(&api);
        let sn = p.snap(None, 0);
        assert_eq!(sn.cards.len(), 3);
        let (lumen, glow, dusk) = (&sn.cards[0], &sn.cards[1], &sn.cards[2]);
        assert_eq!(
            lumen
                .acts
                .iter()
                .map(|a| a.label.as_str())
                .collect::<Vec<_>>(),
            ["Install", "Details"]
        );
        assert_eq!(
            lumen.tags.iter().map(|t| t.1.as_str()).collect::<Vec<_>>(),
            ["Official", "Signed", "2.0.0", "MIT"]
        );
        assert!(lumen.summary.ends_with("Compiled into the game."));
        assert_eq!(glow.acts[0].label, "Update available");
        assert!(!glow.acts[0].enabled);
        assert_eq!(glow.tags[0], ("warn".to_string(), "Not signed".to_string()));
        assert_eq!(
            dusk.acts.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(),
            ["details"],
            "a refused project has no Install"
        );
        assert!(dusk.summary.ends_with("Needs Horizon 0.3"));
        p.busy.insert("lumen_hud".into());
        let busy = p.card(&p.hits[0].clone(), 0);
        assert_eq!(
            (busy.acts[0].label.as_str(), busy.acts[0].enabled),
            ("Installing…", false)
        );
        assert_eq!(
            p.details_hash("lumen hud"),
            "#/horizon-project?instance=i1&id=lumen%20hud"
        );
        assert_eq!(p.back_hash(), "#/instance?id=i1&tab=mods");
    }

    #[test]
    fn a_nightly_instance_browses_but_cannot_install() {
        crate::i18n::set_locale("en");
        let api = FakeApi::new();
        api.ok("horizon_registry_search", result());
        let mut p = Page::new(inst("nightly"), "");
        p.search(&api);
        let sn = p.snap(None, 0);
        assert_eq!(
            sn.notices[0].title,
            "Nightly instances play unmodified Horizon"
        );
        assert!(sn
            .cards
            .iter()
            .all(|c| c.acts.iter().all(|a| a.id == "details")));
    }

    #[test]
    fn empty_failed_and_loading_states() {
        crate::i18n::set_locale("en");
        let mut p = Page::new(inst("native"), "");
        assert_eq!(p.snap(None, 0).state, "loading");
        let t = p.begin();
        p.apply(t, Ok(json!({"hits": [], "categories": []})));
        let sn = p.snap(None, 0);
        assert_eq!(
            (
                sn.state.as_str(),
                sn.state_title.as_str(),
                sn.state_body.as_str()
            ),
            (
                "empty",
                "Nothing found",
                "Horizon's registry has nothing matching that."
            )
        );
        let t = p.begin();
        p.apply(t, Err(err("x", "registry down")));
        let sn = p.snap(None, 0);
        assert_eq!(
            (
                sn.state.as_str(),
                sn.state_body.as_str(),
                sn.state_retry.as_str()
            ),
            ("error", "registry down", "Try again")
        );
        assert_eq!(
            sn.target.as_ref().unwrap().0,
            "Horizon's registry, installing into Mods. Java mods do not run on Horizon."
        );
    }
}
