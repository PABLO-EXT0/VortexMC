//! U5 glue: the Instances page and the Instance page on the Slint window. All decisions (strings, enable rules, calls)
//! come from `crate::u5`; this module owns the UI-thread state, runs bridge calls on worker threads and hands the answers
//! back, and writes the models of `IData`. One controller (`Ctl`) lives in a thread-local on the UI thread.

pub(crate) mod dialogs;
mod instance;
mod instances;
mod palette;
mod prism_main;
mod prism_tabs;
mod tabs;
pub(crate) mod tiles;
mod versions;

use crate::bridge::ApiError;
use crate::core::Core;
use crate::kit::tasks::{wait_task, Waited};
use crate::shell::ui::{AppWindow, IAct, IData, IField, IconSet};
use crate::u5::{self, Call};
use serde_json::{json, Value};
use slint::{ComponentHandle, Image, ModelRc, SharedString, Timer, TimerMode, VecModel, Weak};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

pub(crate) type Then = Box<dyn FnOnce(&mut Ctl, Result<Value, ApiError>)>;
pub(crate) type UndoFn = Box<dyn FnOnce(&mut Ctl)>;
pub(crate) type WaitFn = Box<dyn FnOnce(&mut Ctl, Waited)>;
type Subs = Vec<crate::store::Unsubscribe<crate::store::AppState>>;
type Pending = HashMap<u64, (u64, bool, Then)>;

pub(crate) type PMenu = (Vec<Option<usize>>, Box<dyn FnMut(&mut Ctl, usize)>);

pub(crate) struct Ctl {
    pub win: Weak<AppWindow>,
    pub core: Arc<Core>,
    pub data_dir: PathBuf,
    /// Grows with every mount: an answer computed for an older mount is dropped.
    pub token: u64,
    pub width: f32,
    pub list: Option<instances::List>,
    /// The VortexMC cards' pictures and custom icons, by what they were made from.
    pub card_art: std::collections::HashMap<String, slint::Image>,
    /// Prism's tile view (only while the layout is Prism).
    pub tiles: Option<tiles::View>,
    /// The command palette, while open.
    pub palette: Option<crate::kit::palette::Palette>,
    pub page: Option<instance::Page>,
    pub feed: u5::console::Feed,
    pub dlg: Option<dialogs::Dlg>,
    /// The window rectangle of the control that was just pressed (x, y, w, h): where a floating menu hangs.
    pub anchor: Option<(f32, f32, f32, f32)>,
    /// The floating menu: row -> value index (None for rows that do nothing), and what choosing a value does.
    pub pmenu: Option<PMenu>,
    pub toast_timer: Timer,
    pub toast_undo: Option<UndoFn>,
    pub waits: Vec<(String, WaitFn)>,
    pub search_timer: Timer,
    pub poll_timer: Timer,
    last_refresh: Option<(u64, std::time::Instant)>,
    pub subs: Vec<vx_core::events::Subscription>,
    pub store_subs: Subs,
    /// U7: Settings, Security, Design, Theme Lab.
    pub u7: Option<crate::pages_u7::Page>,
}

thread_local! {
    static NEXT: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    static WAITING: RefCell<Pending> = RefCell::new(HashMap::new());
    static CTL: RefCell<Option<Rc<RefCell<Ctl>>>> = const { RefCell::new(None) };
    /// Tests without an event loop (`testing::open`): calls are made at once and their answers wait here.
    static ANSWERS: RefCell<Option<Vec<(u64, Result<Value, ApiError>)>>> = const { RefCell::new(None) };
}

/// A call's answer reaches whoever waits for it, unless they asked from a page already left.
fn answered(id: u64, r: Result<Value, ApiError>) {
    let Some((tok, scoped, then)) = WAITING.with(|w| w.borrow_mut().remove(&id)) else {
        return;
    };
    with_ctl(|c| {
        if !scoped || c.token == tok {
            then(c, r);
        }
    });
}

/// A click on a layout's bar button (XMCL's system bar uses the same ids as Prism's toolbar).
pub fn bar_act(id: &str) {
    let id = id.to_string();
    with_ctl(|c| c.on_bar(&id));
}

/// Screenshot tour (`menu:<id>`): a toolbar or instance-bar menu as the real click opens it, anchored where its button is.
pub fn bar_menu(what: &str) {
    let (id, rect) = match what {
        "folders" => ("folders", (152.0, 0.0, 90.0, 38.0)),
        "help" => ("help", (360.0, 0.0, 70.0, 38.0)),
        "account" => ("account", (940.0, 0.0, 140.0, 38.0)),
        "launch" => ("launch", (975.0, 192.0, 120.0, 24.0)),
        "export" => ("export", (975.0, 324.0, 120.0, 24.0)),
        _ => ("ctx", (60.0, 130.0, 0.0, 0.0)),
    };
    with_ctl(|c| {
        c.anchor = Some(rect);
        match id {
            "launch" | "export" | "account" => c.prism_menu(id, rect),
            "ctx" => {
                if let Some(k) = c.tiles.as_ref().and_then(|v| v.sel.clone()) {
                    c.open_card_menu_pub(&k);
                }
            }
            _ => c.on_bar(id),
        }
    });
}

pub(crate) fn with_ctl<R>(f: impl FnOnce(&mut Ctl) -> R) -> Option<R> {
    let c = CTL.with(|c| c.borrow().clone())?;
    let mut b = c.try_borrow_mut().ok()?;
    Some(f(&mut b))
}

pub(crate) fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

pub(crate) fn ss(s: &str) -> SharedString {
    s.into()
}

pub(crate) fn svg_image(svg: Option<String>) -> Image {
    svg.and_then(|s| Image::load_from_svg_data(s.as_bytes()).ok())
        .unwrap_or_default()
}

pub(crate) fn now_s() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

pub(crate) fn offset() -> i64 {
    u5::pics::local_offset(now_s() as i64)
}

pub(crate) fn act(id: &str, icon: &str, label: &str, enabled: bool, danger: bool) -> IAct {
    IAct {
        id: ss(id),
        icon: ss(icon),
        label: ss(label),
        enabled,
        danger,
    }
}

pub(crate) fn field(kind: &str, key: &str, label: &str) -> IField {
    IField {
        key: ss(key),
        kind: ss(kind),
        label: ss(label),
        enabled: true,
        ..Default::default()
    }
}

impl Ctl {
    /// A row's tick box or switch was pressed: new elements for that row, so it shows what the model says.
    fn renew_rows(&self, key: &str) {
        let Some(w) = self.ui() else { return };
        let d = w.global::<IData>();
        crate::models::renew(&d.get_mod_rows(), |r| r.key == key);
        crate::models::renew(&d.get_shot_rows(), |r| {
            slint::Model::iter(&r.tiles).any(|t| t.id == key)
        });
    }
}

impl Ctl {
    /// Refresh only the data used on the current page; remounting would discard drafts,
    /// reset the current tab and scroll, and add an entry to navigation history.
    fn refresh_page(&mut self) {
        let Some(win) = self.ui() else { return };
        let u4 = win.global::<crate::shell::ui::U4>();
        let dialog = u4.get_dialog();
        if self.dlg.is_some()
            || (!dialog.is_empty() && dialog != "none")
            || win.global::<crate::shell::ui::Skin>().get_modal()
            || win.global::<crate::shell::ui::U6Data>().get_dlg_open()
            || self
                .last_refresh
                .is_some_and(|(tok, t)| self.token == tok && t.elapsed() < Duration::from_secs(2))
        {
            return;
        }
        self.last_refresh = Some((self.token, std::time::Instant::now()));
        let route = u4.get_route();
        match route.as_str() {
            "home" | "servers" | "accounts" | "skin" => crate::ui_u4::refresh_page(),
            "instances" => self.refresh_instances(),
            "instance" => {
                self.reload_page_data();
                if let Some(tab) = self.page.as_ref().map(|p| p.tab) {
                    self.refresh_tab(tab);
                    if matches!(tab, "resourcepacks" | "shaderpacks" | "content") {
                        crate::u6host::refresh_page();
                    }
                }
            }
            "discover" | "packs" | "trash" | "horizon" | "horizon-project" => {
                crate::u6host::refresh_page()
            }
            "settings" => self.refresh_settings_data(),
            _ => {}
        }
    }

    pub fn ui(&self) -> Option<AppWindow> {
        self.win.upgrade()
    }

    /// Run a bridge call off the UI thread; `then` runs on the UI thread with the answer, unless the page changed.
    /// (`then` may capture UI-thread state: only the answer crosses threads, the closure waits in a thread-local table.)
    pub fn run(&self, call: Call, then: impl FnOnce(&mut Ctl, Result<Value, ApiError>) + 'static) {
        self.run_inner(call, true, then);
    }

    /// Like `run`, but the answer is wanted even when the person already left the page (a toast, an Undo).
    pub fn run_global(
        &self,
        call: Call,
        then: impl FnOnce(&mut Ctl, Result<Value, ApiError>) + 'static,
    ) {
        self.run_inner(call, false, then);
    }

    fn run_inner(
        &self,
        call: Call,
        scoped: bool,
        then: impl FnOnce(&mut Ctl, Result<Value, ApiError>) + 'static,
    ) {
        let tok = self.token;
        let id = NEXT.with(|n| {
            let v = n.get() + 1;
            n.set(v);
            v
        });
        WAITING.with(|w| w.borrow_mut().insert(id, (tok, scoped, Box::new(then))));
        if ANSWERS.with(|a| a.borrow().is_some()) {
            let r = self.core.bridge.call(call.name, call.args);
            ANSWERS.with(|a| {
                a.borrow_mut()
                    .iter_mut()
                    .for_each(|v| v.push((id, r.clone())))
            });
            return;
        }
        self.core.bridge.spawn(call.name, call.args, move |r| {
            let _ = slint::invoke_from_event_loop(move || answered(id, r));
        });
    }

    /// Fire and forget; a failure is a toast with the backend's message.
    pub fn fire(&self, call: Call) {
        self.run_global(call, |c, r| {
            if let Err(e) = r {
                c.toast_error(&e.message);
            }
        });
    }

    // ---- toasts ----

    pub fn toast(&mut self, kind: &str, msg: &str, undo: Option<(String, UndoFn)>) {
        let Some(w) = self.ui() else { return };
        let d = w.global::<IData>();
        d.set_toast_kind(ss(kind));
        d.set_toast_text(ss(msg));
        d.set_toast_undo(ss(undo.as_ref().map_or("", |u| u.0.as_str())));
        d.set_toast_open(true);
        let ms = if undo.is_some() {
            8000
        } else if kind == "error" {
            7000
        } else {
            4500
        };
        self.toast_undo = undo.map(|u| u.1);
        let weak = self.win.clone();
        self.toast_timer.start(
            TimerMode::SingleShot,
            Duration::from_millis(ms),
            move || {
                if let Some(w) = weak.upgrade() {
                    w.global::<IData>().set_toast_open(false);
                }
            },
        );
    }
    pub fn toast_info(&mut self, m: &str) {
        self.toast("info", m, None);
    }
    pub fn toast_ok(&mut self, m: &str) {
        self.toast("success", m, None);
    }
    pub fn toast_error(&mut self, m: &str) {
        self.toast("error", m, None);
    }

    // ---- tasks ----

    /// Call `then` when task `id` reaches a final state (it may already have).
    pub fn wait(&mut self, id: &str, then: impl FnOnce(&mut Ctl, Waited) + 'static) {
        self.waits.push((id.into(), Box::new(then)));
        self.check_waits();
    }

    pub fn check_waits(&mut self) {
        let tasks = self.core.store.get().tasks.clone();
        let mut i = 0;
        while i < self.waits.len() {
            if let Some(w) = wait_task(&tasks, &self.waits[i].0) {
                let (_, cb) = self.waits.remove(i);
                cb(self, w);
            } else {
                i += 1;
            }
        }
    }

    pub fn task_progress(&self, id: &str) -> (Option<f64>, String) {
        let st = self.core.store.get();
        let t = st.tasks.get(id);
        (
            t.filter(|t| t["state"] == "running")
                .and_then(|t| t["progress"].as_f64()),
            t.and_then(|t| t["message"].as_str())
                .unwrap_or("")
                .to_string(),
        )
    }

    pub fn navigate(&mut self, hash: &str) {
        crate::shell::go(hash);
    }

    pub fn game_state(&self, id: &str) -> Option<String> {
        self.core
            .store
            .get()
            .games
            .get(id)
            .and_then(|g| g["state"].as_str())
            .map(String::from)
    }
    pub fn running(&self, id: &str) -> bool {
        self.game_state(id)
            .is_some_and(|s| u5::console::is_live(&s))
    }
    /// The saved `ui` of the config.
    pub fn ui_config(&self) -> Value {
        self.core.store.get().ui().clone()
    }

    /// `commit({..})` of theme.js for the keys this page owns: store first, then `set_config`.
    pub fn commit_ui(&mut self, patch: Value) {
        let p = patch.clone();
        self.core.store.set(|s| {
            let mut cfg = s.config.clone().unwrap_or(json!({}));
            if let (Some(ui), Some(p)) = (cfg["ui"].as_object_mut(), p.as_object()) {
                for (k, v) in p {
                    ui.insert(k.clone(), v.clone());
                }
            } else {
                cfg["ui"] = p.clone();
            }
            crate::store::AppState {
                config: Some(cfg),
                ..s.clone()
            }
        });
        let core = self.core.clone();
        self.run_global(
            u5::call("set_config", vec![json!({ "ui": patch })]),
            move |c, r| match r {
                Ok(cfg) => core.adopt_config(cfg),
                Err(e) => c.toast_error(&e.message),
            },
        );
    }

    /// Redraw whatever page is on screen (a store change: game state, tasks, health).
    pub fn redraw(&mut self) {
        match self
            .ui()
            .map(|w| w.global::<IData>().get_page().to_string())
            .as_deref()
        {
            Some("instances") => self.render_instances(),
            Some("instance") => self.render_instance(),
            Some("settings" | "security" | "design" | "themelab") => self.u7_redraw(),
            _ => {}
        }
    }

    pub fn unmount(&mut self) {
        self.token += 1;
        self.list = None;
        if let Some(p) = self.page.take() {
            let id = p.id.clone();
            p.leave();
            self.feed.detach(&id);
        }
        self.u7_unmount();
        self.waits.clear();
        self.poll_timer.stop();
        self.search_timer.stop();
        self.dlg = None;
        if let Some(w) = self.ui() {
            w.global::<IData>().set_page(ss(""));
            w.global::<IData>().set_dialog_open(false);
        }
    }

    pub fn mount(&mut self, route: &str, query: &std::collections::BTreeMap<String, String>) {
        // Rift keeps its list beside the open instance: choosing another one does not reload it
        let rift = route == "instance" && crate::u6host::unified();
        let keep = if rift { self.list.take() } else { None };
        self.unmount();
        if rift {
            match keep {
                Some(l) => {
                    self.list = Some(l);
                    self.render_instances();
                    self.refresh_instances();
                }
                None => self.mount_instances(),
            }
        }
        match route {
            "instances" => self.mount_instances(),
            "instance" => {
                self.mount_instance(query);
                // Crit's instance modals sit over the Instances list; Prism's instance page is the page itself
                if crate::layout_crit::on() {
                    self.prism_backdrop("instance");
                }
            }
            "settings" | "security" | "design" | "themelab" => {
                self.mount_u7(route, query);
                self.prism_backdrop(route);
            }
            "accounts" => self.prism_backdrop(""),
            _ => {}
        }
    }

    /// Prism draws its Settings and Accounts dialogs over the instances window: load that window behind them
    /// (the real page, dimmed by the shell), and leave the page id as the route had it.
    fn prism_backdrop(&mut self, page: &str) {
        // Crit draws its modals over the Instances list when it opened them from there (CritData.behind)
        let crit = crate::layout_crit::on()
            && crate::layout_pages::behind_key(&crate::shell_layout::behind()) == "instances";
        if crit
            || self
                .ui()
                .is_some_and(|w| w.global::<crate::shell::ui::Skin>().get_prism())
        {
            self.mount_instances();
            if let Some(w) = self.ui() {
                w.global::<IData>().set_page(ss(page));
            }
        }
    }
}

/// The import flows are another phase's dialogs (U6): it registers how to open them; until then the menu only names them.
pub static IMPORT: std::sync::OnceLock<fn(crate::u5::instances::ImportKind)> =
    std::sync::OnceLock::new();

/// Install the U5 pages on the window. Call once, before the first navigation.
pub fn install(win: &AppWindow, core: Arc<Core>, data_dir: PathBuf) {
    let d = win.global::<IconSet>();
    d.on_icon(|name: SharedString, size: f32| {
        svg_image(crate::icons::svg(
            &name,
            if size <= 18.0 {
                16
            } else if size <= 22.0 {
                20
            } else {
                24
            },
            "#000000",
        ))
    });
    d.on_coloured(|n: SharedString| crate::icons::has_prism_colour(&n));
    d.on_icon_colour(|name: SharedString, size: f32| {
        svg_image(crate::icons::prism_svg(
            &name,
            if size <= 18.0 {
                16
            } else if size <= 22.0 {
                20
            } else {
                24
            },
        ))
    });
    d.on_block(|key: SharedString, size: f32| crate::icons::block_image(&key, size));
    d.on_glyph(|id: SharedString, _: f32| svg_image(Some(crate::icons::glyph_svg(&id, "#000000"))));
    d.on_ring(|p: f32, size: f32| {
        let c = 2.0 * std::f32::consts::PI * 16.0;
        svg_image(Some(format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{size}\" height=\"{size}\" viewBox=\"0 0 40 40\"><circle cx=\"20\" cy=\"20\" r=\"16\" fill=\"none\" stroke=\"#000\" stroke-width=\"4\" stroke-linecap=\"round\" stroke-dasharray=\"{c}\" stroke-dashoffset=\"{}\" transform=\"rotate(-90 20 20)\"/></svg>", c * (1.0 - p.clamp(0.0, 1.0)))))
    });
    let ctl = Rc::new(RefCell::new(Ctl {
        win: win.as_weak(),
        core: core.clone(),
        data_dir,
        token: 0,
        width: 1000.0,
        list: None,
        card_art: Default::default(),
        tiles: None,
        palette: None,
        page: None,
        feed: Default::default(),
        dlg: None,
        anchor: None,
        pmenu: None,
        toast_timer: Timer::default(),
        toast_undo: None,
        waits: vec![],
        search_timer: Timer::default(),
        poll_timer: Timer::default(),
        last_refresh: None,
        subs: vec![],
        store_subs: vec![],
        u7: None,
    }));
    CTL.with(|c| *c.borrow_mut() = Some(ctl));
    wire(win);
    crate::pages_u7::wire(win);
    crate::pages_u7::init(&core);
    events(&core);
}

/// The events this page family needs: `game` and `health` keep the store current (play button, chips), `console` feeds
/// the console buffer, tasks wake the waiters. Handlers run on the backend's threads and only post to the UI thread.
fn events(core: &Arc<Core>) {
    let mut subs = vec![];
    let c = core.clone();
    subs.push(core.bridge.on("game", move |g| {
        let id = g["instance_id"].as_str().unwrap_or("").to_string();
        let g2 = g.clone();
        c.store.set(|s| {
            let mut games = s.games.clone();
            games.insert(id.clone(), g2.clone());
            crate::store::AppState { games, ..s.clone() }
        });
        let g3 = g.clone();
        let _ = slint::invoke_from_event_loop(move || {
            with_ctl(|c| {
                if let Some(f) = u5::console::on_game(&mut c.feed, &g3) {
                    c.fetch_console(f);
                }
            });
        });
    }));
    let c = core.clone();
    subs.push(core.bridge.on("health", move |h| {
        let id = h["instance_id"].as_str().unwrap_or("").to_string();
        let summary = h["summary"].clone();
        c.store.set(|s| {
            let mut health = s.health.clone();
            health.insert(id.clone(), summary.clone());
            crate::store::AppState {
                health,
                ..s.clone()
            }
        });
    }));
    subs.push(core.bridge.on("console", move |e| {
        let e = e.clone();
        let _ = slint::invoke_from_event_loop(move || {
            with_ctl(|c| {
                let (changed, fetch) = u5::console::on_console(&mut c.feed, &e);
                if let Some(f) = fetch {
                    c.fetch_console(f);
                }
                if changed {
                    c.console_changed(e["instance_id"].as_str().unwrap_or(""));
                }
            });
        });
    }));
    // any change of games, tasks or health redraws the page (coalesced: one pending post at a time)
    static PENDING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let unsub = core.store.subscribe(|s, p| {
        if (s.games != p.games
            || s.tasks != p.tasks
            || s.health != p.health
            || crate::u7::settings::look_key(s.ui()) != crate::u7::settings::look_key(p.ui()))
            && !PENDING.swap(true, std::sync::atomic::Ordering::SeqCst)
        {
            let _ = slint::invoke_from_event_loop(|| {
                PENDING.store(false, std::sync::atomic::Ordering::SeqCst);
                with_ctl(|c| {
                    c.check_waits();
                    c.redraw();
                });
            });
        }
    });
    let _ = with_ctl(|c| {
        c.subs = subs;
        c.store_subs.push(unsub);
    });
}

/// The shell tells the page family where the player went.
pub fn navigated(route_id: &str, query: &std::collections::BTreeMap<String, String>) {
    let (r, q) = (route_id.to_string(), query.clone());
    with_ctl(|c| c.mount(&r, &q));
}

fn wire(win: &AppWindow) {
    let d = win.global::<IData>();
    // development: VORTEXMC_UI_ACT="scope,key,action,x,y,w,h" after VORTEXMC_UI_ACT_MS presses that control as the page would
    // (the anchor first), for screenshots of what a click opens
    if let Ok(v) = std::env::var("VORTEXMC_UI_ACT") {
        let p: Vec<String> = v.split(',').map(str::to_string).collect();
        let ms = std::env::var("VORTEXMC_UI_ACT_MS")
            .ok()
            .and_then(|m| m.parse().ok())
            .unwrap_or(6000);
        let t: &'static Timer = Box::leak(Box::new(Timer::default()));
        t.start(
            TimerMode::SingleShot,
            Duration::from_millis(ms),
            move || {
                let f = |i: usize| p.get(i).and_then(|x| x.parse::<f32>().ok()).unwrap_or(0.0);
                with_ctl(|c| {
                    c.anchor = Some((f(3), f(4), f(5), f(6)));
                    c.on_act(&p[0], &p[1], &p[2]);
                });
            },
        );
    }
    // development: VORTEXMC_UI_PRISM_MENU="id,x,y,w,h" after VORTEXMC_UI_ACT_MS opens that Prism menu (launch, export, account)
    if let Ok(v) = std::env::var("VORTEXMC_UI_PRISM_MENU") {
        let p: Vec<String> = v.split(',').map(str::to_string).collect();
        let ms = std::env::var("VORTEXMC_UI_ACT_MS")
            .ok()
            .and_then(|m| m.parse().ok())
            .unwrap_or(6000);
        let t: &'static Timer = Box::leak(Box::new(Timer::default()));
        t.start(
            TimerMode::SingleShot,
            Duration::from_millis(ms),
            move || {
                let f = |i: usize| p.get(i).and_then(|x| x.parse::<f32>().ok()).unwrap_or(0.0);
                with_ctl(|c| c.prism_menu(&p[0], (f(1), f(2), f(3), f(4))));
            },
        );
    }
    d.on_resized(|area, w| {
        with_ctl(|c| {
            c.width = w;
            if area == "instances" {
                c.render_instances();
            } else {
                c.render_instance();
            }
        });
    });
    let b = win.global::<crate::shell::ui::Bodies>();
    b.on_key(|scope, key, ctrl, shift, alt| {
        let (scope, key) = (scope.to_string(), key.to_string());
        with_ctl(|c| c.on_body_key(&scope, &key, ctrl, shift, alt));
    });
    b.on_global_key(|key, ctrl, shift, alt| {
        let key = key.to_string();
        with_ctl(|c| c.on_global_key(&key, ctrl, shift, alt)).unwrap_or(false)
    });
    b.on_palette_typed(|t| {
        let t = t.to_string();
        with_ctl(|c| c.on_palette("typed", &t, 0));
    });
    b.on_palette_key(|k| {
        let k = k.to_string();
        with_ctl(|c| c.on_palette("key", &k, 0));
    });
    b.on_palette_hover(|i| {
        with_ctl(|c| c.on_palette("hover", "", i));
    });
    b.on_palette_chosen(|i| {
        with_ctl(|c| c.on_palette("chosen", "", i));
    });
    b.on_bar_act(|id| {
        let id = id.to_string();
        with_ctl(|c| c.on_bar(&id));
    });
    win.global::<crate::shell::ui::PrismData>().on_act(|id| {
        let id = id.to_string();
        with_ctl(|c| c.on_prism_act(&id));
    });
    {
        let pd = win.global::<crate::shell::ui::PrismData>();
        pd.on_t_pick(|i| {
            with_ctl(|c| c.prism_pick(i));
        });
        pd.on_t_check(|i, on| {
            with_ctl(|c| c.prism_check(i, on));
        });
        pd.on_t_search_edit(|q| {
            let q = q.to_string();
            with_ctl(|c| c.prism_search(&q));
        });
        pd.on_notes_edit(|q| {
            let q = q.to_string();
            with_ctl(|c| c.prism_notes(&q));
        });
    }
    win.global::<crate::shell::ui::PrismData>()
        .on_menu(|id, x, y, w, h| {
            let id = id.to_string();
            with_ctl(|c| c.prism_menu(&id, (x, y, w, h)));
        });
    b.on_tile_act(|action, key| {
        let (action, key) = (action.to_string(), key.to_string());
        with_ctl(|c| c.on_tile_act(&action, &key));
    });
    d.on_act(|scope, key, action| {
        let (scope, key, action) = (scope.to_string(), key.to_string(), action.to_string());
        with_ctl(|c| c.on_act(&scope, &key, &action));
    });
    d.on_toggled(|scope, key, on| {
        let (scope, key) = (scope.to_string(), key.to_string());
        with_ctl(|c| {
            c.on_toggled(&scope, &key, on);
            c.renew_rows(&key);
        });
    });
    d.on_chip(|scope, id| {
        let (scope, id) = (scope.to_string(), id.to_string());
        with_ctl(|c| c.on_chip(&scope, &id));
    });
    d.on_choose(|scope, i| {
        let scope = scope.to_string();
        with_ctl(|c| c.on_choose(&scope, i));
    });
    d.on_text_edited(|scope, v| {
        let (scope, v) = (scope.to_string(), v.to_string());
        with_ctl(|c| c.on_text(&scope, &v));
    });
    d.on_tab_chose(|id| {
        let id = id.to_string();
        with_ctl(|c| c.on_tab(&id));
    });
    d.on_scrolled(|list, top, view| {
        let list = list.to_string();
        with_ctl(|c| c.on_scrolled(&list, top, view));
    });
    d.on_open_link(|h| {
        let h = h.to_string();
        with_ctl(|c| c.navigate(&h));
    });
    d.on_field_edited(|scope, key, v| {
        let (s, k, v) = (scope.to_string(), key.to_string(), v.to_string());
        with_ctl(|c| c.on_field(&s, &k, FieldEv::Edit(v)));
    });
    d.on_field_committed(|scope, key, v| {
        let (s, k, v) = (scope.to_string(), key.to_string(), v.to_string());
        with_ctl(|c| c.on_field(&s, &k, FieldEv::Commit(v)));
    });
    d.on_field_toggled(|scope, key, on| {
        let (s, k) = (scope.to_string(), key.to_string());
        with_ctl(|c| c.on_field(&s, &k, FieldEv::Toggle(on)));
    });
    d.on_field_chose(|scope, key, i| {
        let (s, k) = (scope.to_string(), key.to_string());
        with_ctl(|c| c.on_field(&s, &k, FieldEv::Choose(i)));
    });
    d.on_field_slider(|scope, key, v| {
        let (s, k) = (scope.to_string(), key.to_string());
        with_ctl(|c| c.on_field(&s, &k, FieldEv::Slide(v as f64)));
    });
    d.on_field_act(|scope, key| {
        let (s, k) = (scope.to_string(), key.to_string());
        with_ctl(|c| c.on_field(&s, &k, FieldEv::Press));
    });
    d.on_anchor(|x, y, w, h| {
        with_ctl(|c| c.anchor = Some((x, y, w, h)));
    });
    d.on_pmenu_chosen(|i| {
        with_ctl(|c| c.pmenu_chosen(i));
    });
    d.on_pmenu_closed(|| {
        with_ctl(|c| c.pmenu_close());
    });
    d.on_field_open(|scope, key, x, y, w, h| {
        let (s, k) = (scope.to_string(), key.to_string());
        with_ctl(|c| c.field_open(&s, &k, (x, y, w, h)));
    });
    d.on_select_open(|scope, x, y, w, h| {
        let s = scope.to_string();
        with_ctl(|c| c.select_open(&s, (x, y, w, h)));
    });
    d.on_dialog_act(|id| {
        let id = id.to_string();
        with_ctl(|c| c.dialog_act(&id));
    });
    d.on_dialog_closed(|| {
        with_ctl(|c| c.dialog_close());
    });
    d.on_toast_dismissed(|| {
        with_ctl(|c| {
            if let Some(w) = c.ui() {
                w.global::<IData>().set_toast_open(false);
            }
        });
    });
    d.on_toast_undone(|| {
        with_ctl(|c| {
            if let Some(w) = c.ui() {
                w.global::<IData>().set_toast_open(false);
            }
            if let Some(f) = c.toast_undo.take() {
                f(c);
            }
        });
    });
}

#[derive(Debug, Clone)]
pub(crate) enum FieldEv {
    Edit(String),
    Commit(String),
    Toggle(bool),
    Choose(i32),
    Slide(f64),
    Press,
}

/// Test hooks: put data on the pages without a backend or an event loop (the headless renderer has none), then draw.
#[doc(hidden)]
pub mod testing {
    use super::*;

    /// A core over a fake backend that answers every call with `ok: null`.
    pub fn core() -> Arc<Core> {
        let bus = Arc::new(vx_core::events::EventBus::new());
        let call: crate::bridge::CallFn = Arc::new(|_, _| json!({"ok": true, "data": null}));
        Core::new(crate::bridge::Bridge::new(call, bus, vec![]))
    }

    pub fn install_on(win: &AppWindow, core: Arc<Core>, data_dir: PathBuf) {
        install(win, core, data_dir);
    }

    pub fn instances(list: Vec<Value>, width: f32) {
        with_ctl(|c| {
            c.token += 1;
            c.width = width;
            let ui = c.ui_config();
            c.list = Some(instances::List {
                list,
                broken: vec![],
                ui: u5::instances::State::from_ui(&ui),
            });
            if let Some(w) = c.ui() {
                w.global::<IData>().set_page(ss("instances"));
            }
            c.render_instances();
        });
    }

    /// How many rows of tiles Prism's instance view holds.
    pub fn prism_rows() -> usize {
        use slint::Model;
        with_ctl(|c| {
            c.ui().map_or(0, |w| {
                w.global::<crate::shell::ui::Bodies>()
                    .get_rows()
                    .row_count()
            })
        })
        .unwrap_or(0)
    }

    /// The icons beside the mod loader choice in the New instance dialog.
    pub fn new_instance_loader_icons() -> Vec<String> {
        use slint::Model;
        with_ctl(|c| {
            c.new_instance_dialog();
            let found = c.ui().and_then(|w| {
                let d = w.global::<crate::shell::ui::IData>();
                let f = d.get_dialog_fields().iter().find(|f| f.key == "loader")?;
                Some(f.icons.iter().map(|i| i.to_string()).collect())
            });
            c.ui()
                .inspect(|w| w.global::<crate::shell::ui::IData>().set_dialog_open(false));
            found.unwrap_or_default()
        })
        .unwrap_or_default()
    }

    /// Whether the first box of the New instance dialog stays the same element while its name is typed.
    pub fn new_instance_name_stays() -> bool {
        use slint::Model;
        with_ctl(|c| {
            c.new_instance_dialog();
            let rows = |c: &Ctl| {
                c.ui()
                    .map(|w| w.global::<crate::shell::ui::IData>().get_dialog_fields())
            };
            let before = rows(c);
            c.on_field("dialog", "name", FieldEv::Edit("My world".into()));
            let after = rows(c);
            c.ui()
                .inspect(|w| w.global::<crate::shell::ui::IData>().set_dialog_open(false));
            before.as_ref().is_some_and(|b| b.row_count() > 1) && before == after
        })
        .unwrap_or(false)
    }

    /// Esc with a menu open over a dialog: (menu still open, dialog still open) after one press.
    pub fn escape_with_a_menu_over_a_dialog(win: &AppWindow) -> (bool, bool) {
        use slint::platform::{Key, WindowEvent};
        with_ctl(|c| c.new_instance_dialog());
        let d = win.global::<crate::shell::ui::IData>();
        d.set_pmenu_open(true);
        let text = slint::SharedString::from(Key::Escape);
        win.window()
            .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        win.window()
            .dispatch_event(WindowEvent::KeyReleased { text });
        let left = (d.get_pmenu_open(), d.get_dialog_open());
        d.set_dialog_open(false);
        left
    }

    /// The Instance page on `tab` with the mods list (as `list_mods` answers) already loaded.
    pub fn instance(inst: Value, tab: &'static str, mods: Option<Value>, width: f32) {
        with_ctl(|c| {
            c.token += 1;
            c.width = width;
            let mut p = instance::Page::new(inst);
            p.tab = tab;
            p.mods.data = mods;
            p.built.show(tab);
            c.page = Some(p);
            if let Some(w) = c.ui() {
                w.global::<IData>().set_page(ss("instance"));
            }
            c.render_instance();
        });
    }

    /// Close the open dialog as the close button would.
    pub fn close_dialog() {
        with_ctl(|c| c.dialog_close());
    }

    /// Open the Instance page on `tab` through the controller itself, every call answered before this returns.
    pub fn open(id: &str, tab: &str, width: f32) {
        let query = [("id", id), ("tab", tab)]
            .into_iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        settle(|c| {
            c.width = width;
            c.mount("instance", &query);
        });
    }

    /// A click on a tab of the page on screen.
    pub fn tab(id: &str) {
        settle(|c| c.on_tab(id));
    }

    /// A press on a control inside a tab.
    pub fn act(scope: &str, key: &str, action: &str) {
        settle(|c| c.on_act(scope, key, action));
    }

    /// Do something on the page and answer every call it starts, and the calls those answers start.
    fn settle(f: impl FnOnce(&mut Ctl)) {
        ANSWERS.with(|a| *a.borrow_mut() = Some(vec![]));
        with_ctl(f);
        loop {
            let next = ANSWERS.with(|a| a.borrow_mut().as_mut().and_then(Vec::pop));
            let Some((id, r)) = next else { break };
            answered(id, r);
        }
        ANSWERS.with(|a| *a.borrow_mut() = None);
    }

    pub fn icon_dialog(id: &str) {
        with_ctl(|c| c.icon_dialog(id, "grass"));
    }

    pub fn scroll_mods(top: f32, view: f32) {
        with_ctl(|c| c.on_scrolled("mods", top, view));
    }

    pub fn leave() {
        with_ctl(|c| c.unmount());
    }

    pub fn page_held() -> bool {
        with_ctl(|c| c.page.is_some()).unwrap_or(false)
    }

    /// issues.js: "Ignore" opens the reason dialog; typing a reason and pressing Enter in the field presses its OK.
    /// Returns (dialog open after opening, dialog open after Enter with a reason, dialog open after Enter with a blank one).
    pub fn ignore_reason_flow() -> (bool, bool, bool) {
        let open = |w: &AppWindow| w.global::<IData>().get_dialog_open();
        with_ctl(|c| {
            let mut p = instance::Page::new(json!({"id": "i", "name": "Pack"}));
            p.report = Some(json!({"findings": [{"id": "f1", "title": "Wrong loader", "severity": "amber", "fixes": []}], "ignored": [], "summary": {}}));
            c.page = Some(p);
            let w = c.ui().unwrap();
            c.health_act("findings", "f1", "ignore");
            let opened = open(&w);
            c.on_field("dialog", "reason", FieldEv::Edit("   ".into()));
            c.on_field("dialog", "reason", FieldEv::Commit("   ".into()));
            let blank = open(&w); // a blank reason keeps the dialog open
            c.on_field("dialog", "reason", FieldEv::Edit("this pack always shows it".into()));
            c.on_field("dialog", "reason", FieldEv::Commit("this pack always shows it".into()));
            (opened, open(&w), blank)
        })
        .unwrap()
    }
}
