//! The Instance page (pages/instance.js, header.js, overview.js, views.js): plate, tabs, the lifecycle of a page.

use super::{model, ss, Ctl, FieldEv};
use crate::kit::play::{self, Inst};
use crate::kit::tasks::parse_tasks;
use crate::models::put;
use crate::shell::ui::{IData, IStep, ITile, TabInfo, IKV};
use crate::u5::{self, header, mods, overview, pics, screenshots, views, worlds};
use serde_json::Value;
use slint::ComponentHandle;
use std::collections::{BTreeMap, HashSet};

/// Everything the open Instance page holds. Dropped on leave: the page frees its state, pictures and lists.
pub(crate) struct Page {
    pub id: String,
    pub instance: Value,
    pub horizon: bool,
    pub tab: &'static str,
    pub built: views::Built,
    pub furthest: usize,
    // overview
    pub counts: [overview::Tile; 3],
    // mods
    pub mods: mods::State,
    pub mods_scroll: f32,
    pub mods_view: f32,
    pub mod_pics: pics::Lru<Option<pics::Decoded>>,
    pub asked: HashSet<String>,
    pub modpack: Option<Value>,
    pub modpack_update: Option<Value>,
    pub modpack_checking: bool,
    // worlds
    pub worlds: worlds::State,
    pub servers: Option<Vec<Value>>,
    pub server_results: BTreeMap<i64, Value>,
    pub checking_servers: bool,
    pub shelf: Vec<Value>,
    pub working: bool,
    pub work_text: String,
    // screenshots
    pub shots: screenshots::State,
    pub shots_scroll: f32,
    pub shots_view: f32,
    pub tiles: pics::Lru<Option<pics::Decoded>>,
    pub thumbs: screenshots::ThumbQueue,
    // console
    pub console: u5::console::View,
    pub console_scroll: f32,
    pub console_view: f32,
    // health
    pub report: Option<Value>,
    pub health_busy: bool,
    pub show_ignored: bool,
    pub verify: Option<Value>,
    pub repair_busy: Option<u5::repair::Job>,
    pub repair_text: String,
    pub repair_task: Option<String>,
    // settings
    pub perf: Option<Value>,
    pub prism: super::prism_tabs::PrismTab,
    pub busy: bool,
    pub appearance_error: String,
}

impl Page {
    pub fn name(&self) -> String {
        self.instance["name"].as_str().unwrap_or("").to_string()
    }
    /// Frees the page's tab state; returns the tabs that were built.
    pub fn leave(mut self) -> Vec<&'static str> {
        self.built.leave()
    }
    pub(crate) fn new(instance: Value) -> Self {
        let horizon = instance["type"] == "horizon";
        Self {
            id: instance["id"].as_str().unwrap_or("").to_string(),
            instance,
            horizon,
            tab: "overview",
            built: Default::default(),
            furthest: 0,
            counts: [
                overview::Tile::Loading,
                overview::Tile::Loading,
                overview::Tile::Loading,
            ],
            mods: Default::default(),
            mods_scroll: 0.0,
            mods_view: 600.0,
            mod_pics: pics::Lru::new(pics::ICON_CACHE),
            asked: HashSet::new(),
            modpack: None,
            modpack_update: None,
            modpack_checking: false,
            worlds: Default::default(),
            servers: None,
            server_results: BTreeMap::new(),
            checking_servers: false,
            shelf: vec![],
            working: false,
            work_text: String::new(),
            shots: screenshots::State::new(),
            shots_scroll: 0.0,
            shots_view: 600.0,
            tiles: pics::Lru::new(screenshots::TILE_CACHE),
            thumbs: screenshots::ThumbQueue::new(),
            console: Default::default(),
            console_scroll: 0.0,
            console_view: 400.0,
            report: None,
            health_busy: false,
            show_ignored: false,
            verify: None,
            repair_busy: None,
            repair_text: String::new(),
            repair_task: None,
            perf: None,
            prism: Default::default(),
            busy: false,
            appearance_error: String::new(),
        }
    }
}

impl Ctl {
    pub fn mount_instance(&mut self, query: &BTreeMap<String, String>) {
        self.versions_close();
        let id = query.get("id").cloned().unwrap_or_default();
        let (focus, tab) = (query.get("focus").cloned(), query.get("tab").cloned());
        if let Some(w) = self.ui() {
            let d = w.global::<IData>();
            d.set_page(ss("instance"));
            d.set_not_found_title(ss(""));
            d.set_loading(true);
        }
        let idc = id.clone();
        self.run(crate::u5::loader::get_instance(&id), move |c, r| match r {
            Err(e) => {
                let (t, b, l) = views::not_found(&e.message);
                if let Some(w) = c.ui() {
                    let d = w.global::<IData>();
                    d.set_not_found_title(ss(&t));
                    d.set_not_found_body(ss(&b));
                    d.set_not_found_link(ss(&l));
                    d.set_loading(false);
                }
            }
            Ok(inst) => {
                let mut p = Page::new(inst);
                p.tab = views::start_tab(focus.as_deref(), tab.as_deref());
                let (tab, name) = (p.tab, p.name());
                c.page = Some(p);
                if let Some(w) = c.ui() {
                    w.global::<IData>().set_loading(false);
                }
                let _ = (idc, name);
                c.open_tab(tab);
                c.load_health(false);
                c.render_instance();
                c.start_page_clock();
            }
        });
    }

    /// The run clock and the console follow: a second tick while a game runs.
    fn start_page_clock(&mut self) {
        let weak = self.win.clone();
        self.poll_timer.start(
            slint::TimerMode::Repeated,
            std::time::Duration::from_millis(1000),
            move || {
                if weak.upgrade().is_some() {
                    super::with_ctl(|c| {
                        let running = c.page.as_ref().is_some_and(|p| c.running(&p.id));
                        // the clock is on the header. The console also moves on its own, Prism draws it inside its tab,
                        // and XMCL's header counts come from the Overview tab: those draw the whole page.
                        let whole = c.page.as_ref().is_some_and(|p| p.tab == "console")
                            || crate::skin::prism_on()
                            || c.ui()
                                .is_some_and(|w| w.global::<crate::shell::ui::Skin>().get_xmcl());
                        if running && whole {
                            c.render_instance();
                        } else if running {
                            c.render_plate();
                        }
                        c.poll_shots();
                    });
                }
            },
        );
    }

    /// A rename or a new icon changes what every list shows: the page draws itself again from the saved data.
    pub fn reload_page_data(&mut self) {
        if let Some(p) = &self.page {
            let id = p.id.clone();
            self.run(crate::u5::loader::get_instance(&id), |c, r| {
                if let (Ok(v), Some(p)) = (r, c.page.as_mut()) {
                    if let Some(o) = p.instance.as_object_mut() {
                        for (k, x) in v.as_object().cloned().unwrap_or_default() {
                            o.insert(k, x);
                        }
                    }
                    c.render_instance();
                }
            });
        } else {
            self.mount_instances();
        }
    }

    pub fn on_tab(&mut self, id: &str) {
        let Some(tab) = views::known_tab(id) else {
            return;
        };
        self.open_tab(tab);
        self.render_instance();
    }

    pub fn open_tab(&mut self, tab: &'static str) {
        // A Horizon instance's Mods tab (channel card, build panel, trust gate, sets, updates, configs) is the Horizon page for
        // this instance (phase U8, `u6host::u8host`): one place for everything Horizon, reached from the same tab.
        if tab == "mods" && self.page.as_ref().is_some_and(|p| p.horizon) {
            let id = self.page.as_ref().map(|p| p.id.clone()).unwrap_or_default();
            crate::shell::go(&format!(
                "#/horizon?instance={}",
                crate::pages::discover::enc(&id)
            ));
            return;
        }
        let Some(p) = self.page.as_mut() else { return };
        p.tab = tab;
        let build = p.built.show(tab);
        // tabs are built the first time they open and keep their state while hidden
        if build {
            self.load_tab(tab);
        } else {
            self.refresh_tab(tab);
        }
    }

    pub fn render_instance(&mut self) {
        self.render_plate();
        let Some(tab) = self.page.as_ref().map(|p| p.tab) else {
            return;
        };
        match tab {
            "overview" => self.render_overview(),
            "mods" if crate::skin::prism_on() => self.render_prism_tab(),
            "mods" => self.render_mods(),
            "worlds" | "servers" if crate::skin::prism_on() => self.render_prism_tab(),
            "worlds" => self.render_worlds(),
            "screenshots" => self.render_shots(),
            "console" => self.render_console(),
            "health" => self.render_health(),
            "settings" => self.render_settings(),
            "appearance" => self.render_appearance(),
            "version" | "resourcepacks" | "shaderpacks" | "notes" => self.render_prism_tab(),
            "servers" => self.render_worlds(),
            "modpack" => self.render_mods(),
            "performance" => self.render_settings(),
            _ => {}
        }
    }

    /// The page's header and tab strip.
    fn render_plate(&mut self) {
        let Some(w) = self.ui() else { return };
        let Some(p) = self.page.as_ref() else { return };
        let d = w.global::<IData>();
        let st = self.core.store.get();
        let id = p.id.as_str();
        let gs = st.games.get(id);
        let gstate = gs.and_then(|g| g["state"].as_str());
        let started = gs.and_then(|g| g["started"].as_f64()).unwrap_or(0.0);
        let worst = st
            .health
            .get(id)
            .and_then(|h| h["worst"].as_str())
            .unwrap_or("");
        let tasks = parse_tasks(&st.tasks);
        let plate = header::plate(&p.instance, gstate, started, worst, &tasks, super::now_s());
        let sky = crate::chrome_parts::skyline_shape(id);
        d.set_sky_far(ss(&sky.far));
        d.set_sky_near(ss(&sky.near));
        d.set_sky_lx(sky.light.0);
        d.set_sky_ly(sky.light.1);
        crate::shell_layout::set_title(&w, &plate.page_title);
        d.set_name(ss(&plate.name));
        // Crit's View addons dialog names the version line "26.2 · Fabric 0.20.1"
        let sub = if crate::layout_crit::on() {
            crate::layout_crit::row_meta(&p.instance)
        } else {
            plate.sub.clone()
        };
        d.set_subtitle(ss(&sub));
        d.set_channel(ss(plate.channel.as_deref().unwrap_or("")));
        d.set_status_id(ss(plate.status.id));
        d.set_status_kind(ss(plate.status.kind));
        d.set_status_label(ss(&plate.status.label));
        d.set_clock(ss(plate.clock.as_deref().unwrap_or("")));
        d.set_more_label(ss(&plate.more_label));
        if w.global::<crate::shell::ui::Skin>().get_xmcl() {
            // the title strip is on every tab; Overview fills the counts when its tiles load
            let (_, rows) = overview::details(&p.instance, super::now_s() as i64, super::offset());
            let last = rows.last().map(|r| r.1.clone()).unwrap_or_default();
            crate::layout_xmcl::instance(&w, &p.instance, &last, &[]);
        }
        let inst = Inst::from_value(&p.instance);
        let state = play::game_state(gstate, &inst);
        let pv = play::play_view(
            &inst,
            &state,
            worst,
            true,
            &crate::i18n::t("common.play"),
            &u5::health::sev(worst).map(|s| s.0).unwrap_or_default(),
        );
        d.set_play_label(ss(&pv.label));
        d.set_play_icon(ss(pv.icon));
        d.set_play_primary(pv.primary);
        d.set_play_enabled(pv.phase != play::Phase::Preparing);
        // tabs: the health tab carries its finding count
        let (count, alert) = p
            .report
            .as_ref()
            .map_or((0, false), u5::issues::count_badge);
        let tabs: Vec<TabInfo> = views::tab_defs(p.horizon)
            .into_iter()
            .map(|(id, text)| TabInfo {
                id: ss(id),
                text: ss(&text),
                disabled: false,
                count: if id == "health" { count as i32 } else { 0 },
                alert: id == "health" && alert,
            })
            .collect();
        let tabs = self.prism_tabs(&w, tabs, &plate.name, &plate.sub, self.running(id));
        d.set_tabs(put(d.get_tabs(), tabs));
        d.set_tabs_label(ss(&crate::i18n::t("instance.sections")));
        d.set_tab(ss(p.tab));
    }

    fn render_overview(&mut self) {
        let Some(w) = self.ui() else { return };
        let Some(p) = self.page.as_ref() else { return };
        let d = w.global::<IData>();
        let t = overview::tiles(&p.instance);
        let val = |i: usize| match &p.counts[i] {
            overview::Tile::Value(v) | overview::Tile::Unavailable(v) => (v.clone(), false),
            overview::Tile::Loading => (String::new(), true),
        };
        let mut tiles = vec![
            ITile {
                label: ss(&t.time_played.0),
                value: ss(&t.time_played.1),
                icon: ss("clock"),
                tab: ss("overview"),
                loading: false,
            },
            ITile {
                label: ss(&t.sessions.0),
                value: ss(&t.sessions.1),
                icon: ss("play"),
                tab: ss("overview"),
                loading: false,
            },
        ];
        if let Some((l, tab)) = &t.mods {
            let (v, ld) = val(0);
            tiles.push(ITile {
                label: ss(l),
                value: ss(&v),
                icon: ss("puzzle"),
                tab: ss(tab),
                loading: ld,
            });
        }
        let (v, ld) = val(1);
        tiles.push(ITile {
            label: ss(&t.worlds.0),
            value: ss(&v),
            icon: ss("globe"),
            tab: ss(t.worlds.1),
            loading: ld,
        });
        let (v, ld) = val(2);
        tiles.push(ITile {
            label: ss(&t.shots.0),
            value: ss(&v),
            icon: ss("image"),
            tab: ss(t.shots.1),
            loading: ld,
        });
        let xm_tiles: Vec<(String, String)> = tiles
            .iter()
            .map(|x| (x.tab.to_string(), x.value.to_string()))
            .collect();
        d.set_tiles(model(tiles));
        let st = self.core.store.get();
        let hc = overview::health_card(st.health.get(&p.id));
        d.set_health_title(ss(&hc.title));
        d.set_health_sub(ss(&hc.sub));
        d.set_health_kind(ss(&hc.worst));
        d.set_health_icon(ss(hc.icon));
        d.set_health_button(ss(&hc.button));
        let (title, rows) = overview::details(&p.instance, super::now_s() as i64, super::offset());
        d.set_details_title(ss(&title));
        if w.global::<crate::shell::ui::Skin>().get_xmcl() {
            let last = rows.last().map(|r| r.1.clone()).unwrap_or_default();
            crate::layout_xmcl::instance(&w, &p.instance, &last, &xm_tiles);
        }
        d.set_details(model(
            rows.into_iter()
                .map(|(l, v)| IKV {
                    label: ss(&l),
                    value: ss(&v),
                })
                .collect(),
        ));
        // the now panel
        let state = self.game_state(&p.id).unwrap_or_else(|| "idle".into());
        let started = st
            .games
            .get(&p.id)
            .and_then(|g| g["started"].as_f64())
            .unwrap_or(0.0);
        let tasks = parse_tasks(&st.tasks);
        let launch = tasks
            .iter()
            .filter(|t| t.name == format!("Launching {}", p.name()))
            .max_by(|a, b| a.started.total_cmp(&b.started));
        let mut furthest = p.furthest;
        let (mut steps, mut now_text, mut link) = (vec![], String::new(), String::new());
        match state.as_str() {
            "preparing" => {
                // the launch task's `step` field names the stage; the model never steps back within one launch
                let step = st
                    .tasks
                    .values()
                    .find(|t| t["name"] == format!("Launching {}", p.name()))
                    .and_then(|t| t["step"].as_str())
                    .unwrap_or("");
                let _ = launch;
                if let overview::Now::Preparing { steps: s } =
                    overview::preparing(p.horizon, step, &mut furthest)
                {
                    steps = s
                        .into_iter()
                        .map(|(text, state)| IStep {
                            text: ss(&text),
                            state: ss(state),
                        })
                        .collect();
                }
            }
            "running" => {
                if let overview::Now::Running { clock, label, .. } =
                    overview::running(&p.id, started, super::now_s())
                {
                    now_text = format!("{label} {clock}");
                    link = crate::i18n::t("home_status_panel.show_console");
                }
            }
            _ => furthest = 0,
        }
        d.set_steps(model(steps));
        d.set_now_text(ss(&now_text));
        d.set_now_link(ss(&link));
        if let Some(p) = self.page.as_mut() {
            p.furthest = furthest;
        }
        self.xm_banner();
        self.render_prism_extras();
    }

    /// Tiles count what other tabs show; a count that fails simply stops being a number.
    pub fn load_overview(&mut self) {
        let Some(p) = self.page.as_ref() else { return };
        let (id, loader) = (
            p.id.clone(),
            p.instance["loader"].as_str().unwrap_or("").to_string(),
        );
        if p.horizon {
            if let Some(p) = self.page.as_mut() {
                p.counts[0] = overview::Tile::Value("0".into());
            }
        } else if loader.is_empty() {
            if let Some(p) = self.page.as_mut() {
                p.counts[0] = overview::tile_result::<()>(Ok(0));
            }
        } else {
            self.run(mods::list_mods(&id), |c, r| {
                c.set_count(0, r.map(|v| v["mods"].as_array().map_or(0, Vec::len)))
            });
        }
        self.run(worlds::list_worlds(&id), |c, r| {
            c.set_count(1, r.map(|v| v.as_array().map_or(0, Vec::len)))
        });
        self.run(screenshots::list_screenshots(&id), |c, r| {
            // XMCL's banner shows the newest ones: keep the list the count came from
            if let (Ok(Value::Array(a)), Some(p)) = (&r, c.page.as_mut()) {
                if p.shots.shots.is_none() {
                    p.shots.loaded(a.clone(), "");
                }
            }
            c.set_count(2, r.map(|v| v.as_array().map_or(0, Vec::len)))
        });
    }

    fn set_count(&mut self, i: usize, r: Result<usize, crate::bridge::ApiError>) {
        if let Some(p) = self.page.as_mut() {
            p.counts[i] = overview::tile_result(r);
        }
        self.render_instance();
    }

    pub fn on_act(&mut self, scope: &str, key: &str, action: &str) {
        self.act_inner(scope, key, action);
        // an anchor belongs to the press that set it: a later menu from the keyboard must not use it
        self.anchor = None;
    }

    fn act_inner(&mut self, scope: &str, key: &str, action: &str) {
        if self.on_instances_act(scope, key, action) {
            return;
        }
        match (scope, action) {
            ("plate", "play") => {
                let id = self.page.as_ref().map(|p| p.id.clone()).unwrap_or_default();
                self.play(&id);
            }
            ("plate", "menu") => self.open_plate_menu(),
            ("plate", "folder" | "export") => {
                let Some(p) = &self.page else { return };
                if action == "export" {
                    self.export_dialog();
                } else {
                    let call = crate::u5::card::open_instance_folder(&p.id.clone());
                    self.fire(call);
                }
            }
            ("overview", "console") => self.on_tab("console"),
            _ => self.on_tab_act(scope, key, action),
        }
    }

    fn open_plate_menu(&mut self) {
        let Some(p) = &self.page else { return };
        let (id, name) = (p.id.clone(), p.name());
        let label = crate::i18n::t("instance.more_actions");
        self.menu_dialog(&label, header::menu(), move |c, a| {
            match header::effect(a, &id) {
                header::Effect::Go(h) => c.navigate(&h),
                header::Effect::Call(call) => c.fire(call),
                header::Effect::Delete => c.delete_instance_flow(&id, &name),
            }
        });
    }

    pub fn on_toggled(&mut self, scope: &str, key: &str, on: bool) {
        self.on_tab_toggled(scope, key, on);
    }

    pub fn on_chip(&mut self, scope: &str, id: &str) {
        match scope {
            "filter" => self.on_instances_chip(id),
            _ => self.on_tab_chip(scope, id),
        }
    }

    pub fn on_choose(&mut self, scope: &str, i: i32) {
        match scope {
            "sort" | "view" => self.on_instances_choose(scope, i),
            _ => self.on_tab_choose(scope, i),
        }
    }

    pub fn on_text(&mut self, scope: &str, v: &str) {
        match scope {
            "search" => self.on_instances_search(v),
            _ => self.on_tab_text(scope, v),
        }
    }

    pub fn on_field(&mut self, scope: &str, key: &str, ev: FieldEv) {
        match scope {
            "dialog" => self.dialog_field(key, ev),
            "u7" | "u7h" => self.u7_field(scope, key, ev),
            _ => self.on_tab_field(scope, key, ev),
        }
    }

    pub fn on_scrolled(&mut self, list: &str, top: f32, view: f32) {
        self.on_tab_scrolled(list, top, view);
    }
}
