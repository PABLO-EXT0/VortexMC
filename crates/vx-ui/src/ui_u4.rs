//! Binds the `U4` Slint global (ui/pages_u4.slint) to the headless page logic of `pages::*`: Accounts, Skin, Home, the
//! sign-in dialogs and the setup wizard. Everything runs on the UI thread; backend calls go through `Bridge::spawn` and come
//! back through `invoke_from_event_loop`. Page state is created when a page opens and dropped when it closes (the figure's
//! buffers, the library's pictures, the server list), so leaving Home or Skin gives the memory back.

use crate::bridge::ApiError;
use crate::core::Core;
use crate::i18n::t;
use crate::kit::format::format_when;
use crate::kit::play::{self, Inst};
use crate::pages::accounts as acc;
use crate::pages::home as hm;
use crate::pages::login::{self, ElyForm, ElyOutcome, MsLogin, View as MsView};
use crate::pages::skin::{self as sk, Library, SkinPage};
use crate::pages::wizard as wz;
use crate::shell::ui::{
    AcctRow, AppWindow, CardRow, ChoiceRow, EmberData, EmberInst, HomeTile, MarkRow, NoteRow,
    StatRow, StepRow, KV, U4,
};
use crate::skin_viewer::{look_target, Figure, Texture};
use serde_json::{json, Value};
use slint::{
    ComponentHandle, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, Timer,
    TimerMode, VecModel,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

type Ctl = Rc<RefCell<State>>;

thread_local! {
    static CTL: RefCell<Option<Ctl>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    CTL.with(|c| c.borrow().clone())
        .map(|c| f(&mut c.borrow_mut()))
}

#[derive(Clone, Copy, PartialEq)]
enum Confirm {
    Remove,
    SignOut,
    ResetSkin,
    RemoveServer,
    LaunchAnyway,
}

struct HomeState {
    instances: Vec<Value>,
    broken: Vec<String>,
    current: Option<String>,
    quick: Option<(Vec<Value>, Vec<Value>)>,
    panel: Option<hm::StatusPanel>,
    menu: Vec<hm::LaunchRow>,
    servers: Option<Vec<Value>>,
    results: serde_json::Map<String, Value>,
    pinging: bool,
    last_ping: Option<Instant>,
    stats: Option<Value>,
    notes: Option<hm::NotesData>,
    log_open: bool,
    account_open: bool,
    horizon: Option<Result<Value, ApiError>>,
    newer: Option<Value>,
    mods: hm::Mods,
    recent: Vec<Value>,
    /// The Home tiles' logical sizes (hero, news) and what each picture was last baked for.
    art_size: [(f32, f32); 2],
    art: [Option<(&'static str, u32, u32)>; 2],
    running: Vec<String>,
}

struct State {
    win: slint::Weak<AppWindow>,
    core: Arc<Core>,
    route: String,
    query: std::collections::BTreeMap<String, String>,
    started: Instant,
    // dialogs
    ms: Option<MsLogin>,
    ms_total: u64,
    ms_ends: Option<Instant>,
    ms_timer: Timer,
    ms_done_timer: Timer,
    ely: Option<ElyForm>,
    confirm: Option<(Confirm, Value)>,
    // faces
    heads: HashMap<String, Option<Texture>>,
    // skin
    skin: Option<SkinPage>,
    own: Option<Texture>,
    fig: Option<Figure>,
    /// `DRAWN` when the figure's last picture was handed to the window.
    fig_seen: u64,
    /// The Home hero's last requested render size: the callback can fire before the figure exists, so the figure takes it on creation.
    home_px: (f64, f64),
    /// The same for the Skins page figure.
    skin_px: (f64, f64),
    fig_timer: Timer,
    /// The last time the page body scrolled: the figure draws no frame for SCROLL_HOLD after it.
    scroll_at: Option<Instant>,
    cursor: crate::hero_extra::OutsideCursor,
    cursor_timer: Timer,
    cursor_busy: bool,
    cursor_fast: bool,
    fig_press: Option<f64>,
    lib: Library,
    lib_thumbs: HashMap<String, Texture>,
    capes_catalog: Option<Vec<Value>>,
    // home
    home: HomeState,
    home_notice_dismissed: Option<i64>,
    home_notice_request: u64,
    clock: Timer,
    // wizard
    wizard: Option<wz::Wizard>,
    wz_theme: usize,
    wz_accent: usize,
    wz_type: usize,
    wz_folder: Option<Value>,
    wz_import: Option<Result<Value, ApiError>>,
    wz_instances: Option<Result<Vec<Value>, ApiError>>,
    wz_error: Option<(String, String)>,
    wz_busy: bool,
    subs: Vec<vx_core::events::Subscription>,
    store_subs: Vec<crate::store::Unsubscribe<crate::store::AppState>>,
    go: Rc<dyn Fn(String)>,
    sync: bool,
}

fn ms_now(s: &State) -> f64 {
    s.started.elapsed().as_secs_f64() * 1000.0
}

fn ss(s: impl Into<String>) -> SharedString {
    SharedString::from(s.into())
}
fn strs(v: Vec<String>) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(
        v.into_iter().map(SharedString::from).collect::<Vec<_>>(),
    ))
}
fn rgba_pixels(px: &[u8], w: usize, h: usize) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    if px.is_empty() || w == 0 || h == 0 {
        return None;
    }
    let mut b = SharedPixelBuffer::<Rgba8Pixel>::new(w as u32, h as u32);
    b.make_mut_bytes().copy_from_slice(&px[..w * h * 4]);
    Some(b)
}
pub(crate) fn rgba_image(px: &[u8], w: usize, h: usize) -> Image {
    rgba_pixels(px, w, h).map_or_else(Image::default, Image::from_rgba8)
}
fn s_of<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn mark_model(m: Vec<acc::Mark>) -> ModelRc<MarkRow> {
    ModelRc::new(VecModel::from(
        m.into_iter()
            .map(|m| MarkRow {
                label: ss(m.label),
                kind: ss(m.kind),
                dot: m.dot,
            })
            .collect::<Vec<_>>(),
    ))
}

fn toast(s: &State, kind: crate::overlay::Kind, msg: &str) {
    let now = s.started.elapsed().as_millis() as u64;
    s.core.toasts.lock().unwrap().show(now, kind, msg, None);
    tracing::info!(target: "toast", "{msg}");
}

/// Run a backend call off the UI thread and hand its answer back to the controller. Tests run it inline (`sync`).
fn call(
    s: &mut State,
    name: &'static str,
    args: Vec<Value>,
    f: impl FnOnce(&mut State, Result<Value, ApiError>) + Send + 'static,
) {
    if s.sync {
        let r = s.core.bridge.call(name, args);
        f(s, r);
        return;
    }
    s.core.bridge.spawn(name, args, move |r| {
        let _ = slint::invoke_from_event_loop(move || {
            with(|s| f(s, r));
        });
    });
}

thread_local! {
    /// Routes asked for while no event loop runs (tests).
    static NAV_LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Go to a hash route (`#/skin?id=a`) through the shell's router, after the current callback returns.
fn navigate(hash: &str) {
    let h = hash.to_string();
    let h2 = h.clone();
    let sent = slint::invoke_from_event_loop(move || {
        let go = CTL.with(|c| {
            c.borrow()
                .as_ref()
                .and_then(|c| c.try_borrow().ok().map(|s| s.go.clone()))
        });
        if let Some(go) = go {
            go(h);
        }
    });
    if sent.is_err() {
        NAV_LOG.with(|l| l.borrow_mut().push(h2));
    }
}

// =================================================================================================== install

/// `go` takes a hash route and moves the router there.
pub fn install(win: &AppWindow, core: Arc<Core>, go: impl Fn(String) + 'static) {
    install_icons(win);
    let st = Rc::new(RefCell::new(State {
        win: win.as_weak(),
        core: core.clone(),
        route: String::new(),
        query: Default::default(),
        started: Instant::now(),
        ms: None,
        ms_total: 900,
        ms_ends: None,
        ms_timer: Timer::default(),
        ms_done_timer: Timer::default(),
        ely: None,
        confirm: None,
        heads: HashMap::new(),
        skin: None,
        own: None,
        fig: None,
        fig_seen: 0,
        home_px: (0.0, 0.0),
        skin_px: (0.0, 0.0),
        fig_timer: Timer::default(),
        scroll_at: None,
        cursor: Default::default(),
        cursor_timer: Timer::default(),
        cursor_busy: false,
        cursor_fast: false,
        fig_press: None,
        lib: Library::default(),
        lib_thumbs: HashMap::new(),
        capes_catalog: None,
        home: empty_home(),
        home_notice_dismissed: None,
        home_notice_request: 0,
        clock: Timer::default(),
        wizard: None,
        wz_theme: 0,
        wz_accent: 0,
        wz_type: 0,
        wz_folder: None,
        wz_import: None,
        wz_instances: None,
        wz_error: None,
        wz_busy: false,
        subs: vec![],
        store_subs: vec![],
        go: Rc::new(go),
        sync: false,
    }));
    CTL.with(|c| *c.borrow_mut() = Some(st.clone()));
    let u = win.global::<U4>();
    wire(&u);
    wire_ember(&win.global::<EmberData>());
    // events: the login task's states and the games and tasks the Home panel reads
    let b = core.bridge.clone();
    let sub_login = b.on("login", |e| {
        let e = e.clone();
        let _ = slint::invoke_from_event_loop(move || {
            with(|s| on_login_event(s, &e));
        });
    });
    st.borrow_mut().subs.push(sub_login);
    let sub_task = b.on("task", |t| {
        let t = t.clone();
        let _ = slint::invoke_from_event_loop(move || task_event(&t));
    });
    st.borrow_mut().subs.push(sub_task);
    let store = core.store.clone();
    let mut unsub = vec![];
    unsub.push(store.subscribe(|_, _| {
        let _ = slint::invoke_from_event_loop(|| {
            with(store_changed);
        });
    }));
    st.borrow_mut().store_subs = unsub;
}

fn store_changed(s: &mut State) {
    if let Some(w) = s.win.upgrade() {
        let n = s
            .core
            .store
            .get()
            .tasks
            .values()
            .filter(|t| t["state"] == "running")
            .count();
        w.set_tasks_count(n as i32);
    }
    match s.route.as_str() {
        "accounts" => draw_accounts(s),
        "home" => {
            draw_home_live(s);
            draw_account_card(s);
        }
        _ => {}
    }
}

// =================================================================================================== routing

/// The router moved: free the page that closed, open the one that opened.
pub fn navigated(route: &str, query: &std::collections::BTreeMap<String, String>) {
    with(|s| {
        if s.route == route && s.query == *query {
            return;
        }
        leave(s);
        s.route = route.to_string();
        s.query = query.clone();
        let Some(w) = s.win.upgrade() else { return };
        let u = w.global::<U4>();
        u.set_route(route.into());
        match route {
            "accounts" => open_accounts(s),
            "skin" => open_skin(s),
            "home" => open_home(s),
            // the Servers page (outside Crit) shows the same list: load and ping it on entry
            "servers" => servers_load(s),
            _ => {}
        }
    });
}

/// Page state is freed on leave.
fn leave(s: &mut State) {
    match s.route.as_str() {
        "skin" => {
            if let Some(f) = s.fig.as_mut() {
                f.dispose();
            }
            s.fig = None;
            s.fig_timer.stop();
            s.skin = None;
            s.own = None;
            s.lib = Library::default();
            s.lib_thumbs.clear();
            s.capes_catalog = None;
            if let Some(w) = s.win.upgrade() {
                let u = w.global::<U4>();
                u.set_skin_figure(Image::default());
                u.set_lib_cards(ModelRc::new(VecModel::from(Vec::<CardRow>::new())));
            }
        }
        "home" => {
            if let Some(f) = s.fig.as_mut() {
                f.dispose();
            }
            s.fig = None;
            s.fig_timer.stop();
            s.cursor_timer.stop();
            s.cursor.back();
            s.clock.stop();
            s.home = HomeState {
                current: s.home.current.clone(),
                log_open: false,
                art_size: s.home.art_size,
                ..empty_home()
            };
            if let Some(w) = s.win.upgrade() {
                let u = w.global::<U4>();
                u.set_home_figure(Image::default());
                u.set_home_figure_on(false);
            }
        }
        _ => {}
    }
}

fn empty_home() -> HomeState {
    HomeState {
        instances: vec![],
        broken: vec![],
        current: None,
        quick: None,
        panel: None,
        menu: vec![],
        servers: None,
        results: Default::default(),
        pinging: false,
        last_ping: None,
        stats: None,
        notes: None,
        log_open: false,
        account_open: false,
        horizon: None,
        newer: None,
        mods: Default::default(),
        recent: vec![],
        art_size: [(0.0, 0.0); 2],
        art: [None; 2],
        running: vec![],
    }
}

// =================================================================================================== faces

fn head_for(s: &mut State, account: &Value) -> (Image, bool) {
    let url = s_of(account, "skin_url");
    let accent = s
        .core
        .theme
        .lock()
        .unwrap()
        .text("--accent")
        .unwrap_or_default();
    if url.is_empty() {
        let px = sk::avatar_head(account, None, &accent);
        return (rgba_image(&px, 8, 8), true);
    }
    match s.heads.get(url) {
        Some(Some(tex)) => (rgba_image(&sk::head_pixels(tex), 8, 8), true),
        Some(None) => (Image::default(), false),
        None => {
            if s.heads.len() > 64 {
                s.heads.clear(); // bounded
            }
            s.heads.insert(url.to_string(), None);
            let (id, url) = (s_of(account, "id").to_string(), url.to_string());
            call(s, "get_account_skin", vec![json!(id)], move |s, r| {
                if let Some(tex) = r
                    .ok()
                    .and_then(|v| v["data"].as_str().map(String::from))
                    .and_then(|d| decode_b64_png(&d))
                {
                    s.heads.insert(url, Some(tex));
                    store_changed(s);
                }
            });
            (Image::default(), false)
        }
    }
}

pub fn decode_b64_png(data: &str) -> Option<Texture> {
    use base64::Engine;
    use std::hash::{Hash, Hasher};
    thread_local! {
        // draw_library decodes every saved card on each redraw: remember the result by content
        static DECODED: RefCell<HashMap<u64, Option<Texture>>> = RefCell::new(HashMap::new());
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    data.hash(&mut h);
    let key = h.finish();
    if let Some(t) = DECODED.with(|d| d.borrow().get(&key).cloned()) {
        return t;
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data.trim())
        .ok();
    let tex = bytes.and_then(|b| Texture::decode_png(&b).ok());
    DECODED.with(|d| {
        let mut d = d.borrow_mut();
        if d.len() >= 256 {
            d.clear();
        }
        d.insert(key, tex.clone());
    });
    tex
}

fn acct_row(s: &mut State, a: &Value, view: &Value, info: &Value) -> AcctRow {
    let (face, has) = head_for(s, a);
    AcctRow {
        id: ss(s_of(a, "id")),
        name: ss(s_of(a, "name")),
        kind: ss(login::account_type_name(a)),
        marks: mark_model(acc::badges(a, view)),
        face,
        has_face: has,
        letter: ss(sk::tile_letter(s_of(a, "name"))),
        again: acc::can_sign_in_again(a, info),
        out: acc::can_sign_out(a, info),
    }
}

// =================================================================================================== accounts

fn open_accounts(s: &mut State) {
    let Some(w) = s.win.upgrade() else { return };
    let u = w.global::<U4>();
    u.set_t_playing_as(t("accounts.playing_as").into());
    u.set_t_skin(t("common.skin").into());
    u.set_t_sign_in_again(t("accounts.sign_in_again").into());
    u.set_t_sign_out(t("accounts.sign_out").into());
    u.set_t_remove(t("common.remove").into());
    u.set_t_use(t("accounts.use").into());
    u.set_others_title(t("accounts.other_players").into());
    u.set_offline_title(t("accounts.offline_profiles").into());
    u.set_offline_body(t("accounts.offline_profiles_play_singleplayer_and_offline").into());
    u.set_offline_label(t("accounts.player_name").into());
    u.set_offline_add(t("accounts.add_profile").into());
    u.set_page_title(t("routes.accounts").into());
    draw_accounts(s);
}

fn draw_accounts(s: &mut State) {
    let Some(w) = s.win.upgrade() else { return };
    let st = s.core.store.get();
    let (view, info) = (st.accounts.clone(), st.info.clone().unwrap_or(Value::Null));
    let page = acc::page(&view);
    let u = w.global::<U4>();
    match &page.active {
        Some(a) => {
            let mut row = acct_row(s, a, &view, &info);
            row.marks = mark_model(acc::badges(a, &view));
            u.set_plate(row);
            u.set_has_plate(true);
        }
        None => u.set_has_plate(false),
    }
    let (et, eb) = page.empty.clone().unwrap_or_default();
    u.set_empty_title(et.into());
    u.set_empty_body(eb.into());
    let (bt, bb) = acc::note_banner(page.active.as_ref()).unwrap_or_default();
    u.set_plate_banner_title(bt.into());
    u.set_plate_banner_body(bb.into());
    let rows: Vec<AcctRow> = page
        .others
        .iter()
        .map(|a| acct_row(s, a, &view, &info))
        .collect();
    u.set_others(ModelRc::new(VecModel::from(rows)));
    match acc::microsoft_panel(&view, &info) {
        acc::MsPanel::Later { title, body } => {
            u.set_ms_kind("later".into());
            u.set_ms_title(title.into());
            u.set_ms_body(body.into());
            u.set_ms_note("".into());
        }
        acc::MsPanel::Unconfigured { title, body } => {
            u.set_ms_kind("unconfigured".into());
            u.set_ms_title(title.into());
            u.set_ms_body(body.into());
            u.set_ms_note("".into());
        }
        acc::MsPanel::Ready {
            title,
            body,
            button,
            primary,
            note,
        } => {
            u.set_ms_kind("ready".into());
            u.set_ms_title(title.into());
            u.set_ms_body(body.into());
            u.set_ms_button(button.into());
            u.set_ms_primary(primary);
            u.set_ms_note(note.into());
        }
    }
    let ely = acc::elyby_panel(&view);
    u.set_ely_title(ely.title.into());
    u.set_ely_body(ely.body.into());
    u.set_ely_button(ely.button.into());
    u.set_ely_primary(ely.primary);
    u.set_ely_note(ely.note.into());
}

fn find_account(s: &State, id: &str) -> Option<Value> {
    s.core.store.get().accounts["accounts"]
        .as_array()?
        .iter()
        .find(|a| a["id"].as_str() == Some(id))
        .cloned()
}

fn set_accounts(s: &mut State, view: Value) {
    s.core.store.set(|st| crate::store::AppState {
        accounts: view.clone(),
        ..st.clone()
    });
    if s.sync {
        store_changed(s); // no event loop to deliver the store's notification
    }
}

fn acct_call(
    s: &mut State,
    name: &'static str,
    id: &str,
    after: impl FnOnce(&mut State) + Send + 'static,
) {
    call(s, name, vec![json!(id)], move |s, r| match r {
        Ok(v) => {
            set_accounts(s, v);
            after(s);
        }
        Err(e) => toast(s, crate::overlay::Kind::Error, &e.message),
    });
}

fn open_confirm(
    s: &mut State,
    kind: Confirm,
    a: Value,
    title: String,
    body: String,
    ok: String,
    danger: bool,
) {
    s.confirm = Some((kind, a));
    let Some(w) = s.win.upgrade() else { return };
    let u = w.global::<U4>();
    u.set_dialog_title(title.into());
    u.set_confirm_body(body.into());
    u.set_confirm_label(ok.into());
    u.set_confirm_danger(danger);
    u.set_dialog("confirm".into());
}

fn close_dialog(s: &mut State) {
    let which = s
        .win
        .upgrade()
        .map(|w| w.global::<U4>().get_dialog().to_string())
        .unwrap_or_default();
    match which.as_str() {
        "ms" => {
            if let Some(mut l) = s.ms.take() {
                if let Some(task) = l.closed() {
                    call(s, "cancel_task", vec![json!(task)], |_, _| {});
                }
            }
            s.ms_timer.stop();
        }
        "ely" => {
            if let Some(mut f) = s.ely.take() {
                f.closed();
            }
            if let Some(w) = s.win.upgrade() {
                w.global::<U4>().set_ely_pass("".into()); // never keep the password around
            }
        }
        "confirm" => s.confirm = None,
        "wizard" => {
            wizard_skip(s);
            return;
        }
        _ => {}
    }
    if let Some(w) = s.win.upgrade() {
        w.global::<U4>().set_dialog("none".into());
    }
}

fn set_dialog_texts(u: &U4<'_>) {
    u.set_close_label(t("common.close").into());
    u.set_cancel_label(t("common.cancel").into());
}

// ---- Microsoft

fn open_ms(s: &mut State, account: Option<Value>) {
    let acct = account
        .as_ref()
        .map(|a| (s_of(a, "id").to_string(), s_of(a, "name").to_string()));
    let l = MsLogin::new(acct.as_ref().map(|(i, n)| (i.as_str(), n.as_str())));
    let Some(w) = s.win.upgrade() else { return };
    let u = w.global::<U4>();
    set_dialog_texts(&u);
    u.set_dialog_title(l.title().into());
    u.set_dialog("ms".into());
    s.ms = Some(l);
    ms_start(s);
}

fn ms_start(s: &mut State) {
    let Some(l) = s.ms.as_mut() else { return };
    l.restart();
    let args = l.start_args();
    draw_ms(s);
    call(s, "start_microsoft_login", args, |s, r| {
        let Some(l) = s.ms.as_mut() else {
            // the dialog was closed while the call ran: cancel the task that just began
            if let Ok(v) = &r {
                if let Some(id) = v["task_id"].as_str() {
                    call(s, "cancel_task", vec![json!(id)], |_, _| {});
                }
            }
            return;
        };
        l.started(r);
        if let MsView::Code { total, .. } = &l.view {
            s.ms_total = *total;
            s.ms_ends = Some(Instant::now() + Duration::from_secs(*total));
            s.ms_timer
                .start(TimerMode::Repeated, Duration::from_secs(1), || {
                    with(draw_ms);
                });
        }
        draw_ms(s);
    });
}

fn draw_ms(s: &mut State) {
    let (Some(w), Some(l)) = (s.win.upgrade(), s.ms.as_ref()) else {
        return;
    };
    let u = w.global::<U4>();
    let left = s
        .ms_ends
        .map(|e| e.saturating_duration_since(Instant::now()).as_secs())
        .unwrap_or(s.ms_total);
    u.set_ms_again_visible(l.buttons.again_visible);
    u.set_ms_again_label(t("common.try_again").into());
    u.set_cancel_label(l.buttons.cancel_label.clone().into());
    match &l.view {
        MsView::Starting => u.set_ms_view("starting".into()),
        MsView::Code {
            code,
            uri,
            name,
            total,
            status,
        } => {
            let tm = login::code_timer(*total, left.min(*total));
            u.set_ms_view("code".into());
            u.set_ms_code(code.clone().into());
            u.set_ms_uri(uri.clone().into());
            let step3 = match name {
                Some(n) => crate::i18n::t_with("login.step_approve_as", &[("name", n)]),
                None => t("login.step_approve"),
            };
            u.set_ms_steps(strs(vec![
                format!("{} {}", t("login.step_open"), uri),
                t("login.step_code"),
                step3,
            ]));
            u.set_ms_status(status.clone().into());
            u.set_ms_open_label(t("login.open_sign_in_page").into());
            u.set_ms_copy_label(t("login.copy_code").into());
            u.set_ms_timer_text(tm.text.into());
            u.set_ms_timer_share(tm.share as f32);
            u.set_ms_timer_short(tm.short);
        }
        MsView::Signing { message } => {
            let (a, b) = login::signing_text(message);
            u.set_ms_view("signing".into());
            u.set_ms_signing_title(a.into());
            u.set_ms_signing_text(b.into());
        }
        MsView::Done { name, owner } => {
            let (a, b) = login::done_text(name, *owner);
            u.set_ms_view("done".into());
            u.set_ms_done_title(a.into());
            u.set_ms_done_hint(b.unwrap_or_default().into());
            u.set_ms_done_warn(!*owner);
        }
        MsView::Failed { title, body } => {
            u.set_ms_view("failed".into());
            u.set_ms_fail_title(title.clone().into());
            u.set_ms_fail_body(body.clone().into());
        }
    }
}

fn on_login_event(s: &mut State, e: &Value) {
    let Some(l) = s.ms.as_mut() else { return };
    let fx = l.on_login(e);
    if !matches!(l.view, MsView::Code { .. }) {
        s.ms_timer.stop();
    }
    draw_ms(s);
    match fx {
        login::Effect::Close => close_dialog(s),
        login::Effect::FinishLater { message, info } => {
            s.ms_done_timer.start(
                TimerMode::SingleShot,
                Duration::from_millis(login::DONE_HOLD_MS),
                move || {
                    with(|s| {
                        s.ms = None;
                        if let Some(w) = s.win.upgrade() {
                            w.global::<U4>().set_dialog("none".into());
                        }
                        toast(
                            s,
                            if info {
                                crate::overlay::Kind::Info
                            } else {
                                crate::overlay::Kind::Success
                            },
                            &message,
                        );
                    });
                },
            );
        }
        login::Effect::None => {}
    }
}

fn ms_task_event(s: &mut State, task: &Value) {
    if let Some(l) = s.ms.as_mut() {
        if l.on_task(task) {
            s.ms_timer.stop();
            draw_ms(s);
        }
    }
}

// ---- Ely.by

fn open_ely(s: &mut State, account: Option<Value>) {
    let acct = account
        .as_ref()
        .map(|a| (s_of(a, "id").to_string(), s_of(a, "name").to_string()));
    let f = ElyForm::new(acct.as_ref().map(|(i, n)| (i.as_str(), n.as_str())));
    let Some(w) = s.win.upgrade() else { return };
    let u = w.global::<U4>();
    set_dialog_texts(&u);
    u.set_dialog_title(f.title().into());
    u.set_ely_user(f.user.clone().into());
    u.set_ely_pass("".into());
    u.set_ely_code("".into());
    u.set_ely_intro(t("elyby.intro").into());
    u.set_ely_user_label(t("elyby.username").into());
    u.set_ely_pass_label(t("elyby.password").into());
    u.set_ely_code_label(t("elyby.code").into());
    u.set_ely_code_hint(t("elyby.code_hint").into());
    u.set_ely_submit(t("elyby.sign_in").into());
    u.set_ely_need_code(false);
    u.set_ely_error("".into());
    u.set_ely_busy(false);
    u.set_dialog("ely".into());
    s.ely = Some(f);
}

fn ely_submit(s: &mut State) {
    let (Some(w), Some(f)) = (s.win.upgrade(), s.ely.as_mut()) else {
        return;
    };
    if f.busy {
        return;
    }
    let u = w.global::<U4>();
    f.user = u.get_ely_user().to_string();
    f.code = u.get_ely_code().to_string();
    f.set_password(&u.get_ely_pass());
    match f.begin() {
        Err(e) => u.set_ely_error(e.into()),
        Ok(args) => {
            u.set_ely_error("".into());
            u.set_ely_busy(true);
            call(s, "sign_in_elyby", args, |s, r| {
                let (Some(w), Some(f)) = (s.win.upgrade(), s.ely.as_mut()) else {
                    return;
                };
                let out = f.answer(r);
                let u = w.global::<U4>();
                u.set_ely_pass("".into()); // the password goes to the backend once and is cleared as soon as the answer comes back
                u.set_ely_busy(false);
                u.set_ely_need_code(f.need_code);
                u.set_ely_error(f.error.clone().into());
                if let ElyOutcome::SignedIn { view, toast: msg } = out {
                    s.ely = None;
                    u.set_dialog("none".into());
                    set_accounts(s, view);
                    toast(s, crate::overlay::Kind::Success, &msg);
                }
            });
        }
    }
}

// ---- callbacks of the accounts page

pub(crate) fn acct_use(id: String) {
    with(|s| acct_call(s, "set_active_account", &id, |_| {}));
}
pub(crate) fn acct_remove(id: String) {
    with(|s| {
        if let Some(a) = find_account(s, &id) {
            let (t_, b, ok) = acc::remove_dialog(&a);
            open_confirm(s, Confirm::Remove, a, t_, b, ok, true);
        }
    });
}
pub(crate) fn acct_out(id: String) {
    with(|s| {
        if let Some(a) = find_account(s, &id) {
            let (t_, b, ok) = acc::sign_out_dialog(&a);
            open_confirm(s, Confirm::SignOut, a, t_, b, ok, false);
        }
    });
}
pub(crate) fn acct_again(id: String) {
    with(|s| {
        if let Some(a) = find_account(s, &id) {
            if a["type"] == "elyby" {
                open_ely(s, Some(a))
            } else {
                open_ms(s, Some(a))
            }
        }
    });
}
pub(crate) fn acct_skin(id: String) {
    navigate(&if id.is_empty() {
        "#/accounts".to_string()
    } else {
        format!("#/skin?id={}", acc::encode_component(&id))
    });
}
pub(crate) fn ms_sign_in() {
    with(|s| open_ms(s, None));
}
pub(crate) fn ely_sign_in() {
    with(|s| open_ely(s, None));
}
pub(crate) fn offline_add(name: String) {
    with(|s| {
        let (n, a) = acc::call_add_offline(&name);
        call(s, n, a, |s, r| match r {
            Ok(v) => {
                set_accounts(s, v);
                if let Some(w) = s.win.upgrade() {
                    w.global::<U4>().set_offline_name("".into());
                }
            }
            Err(e) => toast(s, crate::overlay::Kind::Error, &acc::add_offline_error(&e)),
        });
    });
}

pub(crate) fn confirm_yes() {
    with(|s| {
        let Some((kind, a)) = s.confirm.take() else {
            return;
        };
        if let Some(w) = s.win.upgrade() {
            w.global::<U4>().set_dialog("none".into());
        }
        let id = s_of(&a, "id").to_string();
        match kind {
            Confirm::Remove => acct_call(s, "remove_account", &id, |_| {}),
            Confirm::SignOut => {
                let msg = acc::signed_out_toast(&a);
                acct_call(s, "sign_out_account", &id, move |s| {
                    toast(s, crate::overlay::Kind::Info, &msg)
                });
            }
            Confirm::ResetSkin => skin_run(s, true),
            Confirm::RemoveServer => {
                let sid = id;
                call(
                    s,
                    "remove_home_server",
                    vec![json!(sid.clone())],
                    move |s, r| match r {
                        Ok(rows) => {
                            s.home.servers = rows.as_array().cloned();
                            s.home.results.remove(&sid);
                            draw_servers(s);
                        }
                        Err(e) => toast(s, crate::overlay::Kind::Error, &e.message),
                    },
                );
            }
            Confirm::LaunchAnyway => {
                let q = a["quick"].clone();
                home_launch_call(s, &id, true, if q.is_null() { None } else { Some(q) });
            }
        }
    });
}
pub(crate) fn dialog_close() {
    with(close_dialog);
}
pub(crate) fn ms_open() {
    with(|s| {
        s.core.bridge.spawn("open_microsoft_login", vec![], |r| {
            if let Err(e) = r {
                let _ = slint::invoke_from_event_loop(move || {
                    with(|s| toast(s, crate::overlay::Kind::Error, &e.message));
                });
            }
        });
    });
}
pub(crate) fn ms_copy() {
    // The code is plain text in the window: the user can read it; a clipboard crate is not part of the build (see U4-NOTES).
    with(|s| {
        toast(
            s,
            crate::overlay::Kind::Info,
            &t("login.select_the_code_and_copy_it"),
        )
    });
}
pub(crate) fn ms_again() {
    with(ms_start);
}
pub(crate) fn ely_submit_clicked() {
    with(ely_submit);
}

// =================================================================================================== skin

fn open_skin(s: &mut State) {
    let id = s
        .query
        .get("id")
        .cloned()
        .filter(|i| !i.is_empty())
        .unwrap_or_else(|| {
            s.core.store.get().accounts["active"]
                .as_str()
                .unwrap_or("")
                .to_string()
        });
    let Some(w) = s.win.upgrade() else { return };
    let u = w.global::<U4>();
    u.set_skin_state("loading".into());
    u.set_all_accounts(t("skin.all_accounts").into());
    let id2 = id.clone();
    call(s, "get_skin_profile", vec![json!(id)], move |s, r| {
        if s.route != "skin" {
            return;
        }
        let Some(w) = s.win.upgrade() else { return };
        let u = w.global::<U4>();
        match sk::open(&id2, &r) {
            sk::Open::Empty {
                title,
                body,
                danger,
            } => {
                u.set_skin_state("empty".into());
                u.set_empty_title(title.into());
                u.set_empty_body(body.into());
                u.set_confirm_danger(danger);
            }
            sk::Open::Ready => {
                let profile = r.unwrap_or(Value::Null);
                u.set_page_title(sk::page_title(&profile).into());
                let managed = profile["managed"] == "elyby";
                let page = SkinPage::new(&id2, profile);
                s.own = page.profile["skin"].as_str().and_then(decode_b64_png);
                s.skin = Some(page);
                u.set_skin_state("ready".into());
                u.set_skin_figure_label(t("hero_skin_preview.player_model_drag_or_use_the").into());
                u.set_skin_heading(t("common.skin").into());
                u.set_skin_arms_label(t("skin.arms").into());
                u.set_skin_arms(strs(vec![t("skin.classic"), t("skin.slim")]));
                u.set_skin_choose(t("skin.choose_png").into());
                u.set_skin_discard(t("skin.discard").into());
                u.set_skin_reset(t("skin.reset").into());
                u.set_skin_hint(t("skin.png_hint").into());
                u.set_skin_apply(t("skin.apply").into());
                u.set_skin_managed_text(t("skin.ely_managed").into());
                u.set_skin_open_label(t("skin.ely_open").into());
                u.set_skin_refresh_label(t("skin.ely_refresh").into());
                u.set_lib_on(!managed);
                if !managed {
                    u.set_lib_title(t("skinlib.library").into());
                    u.set_lib_more_label(t("skinlib.show_more").into());
                    u.set_lib_apply_label(t("skinlib.apply").into());
                    u.set_lib_retry_label(t("common.try_again").into());
                    lib_load(s, true);
                }
                draw_skin(s);
                start_skin_figure(s);
            }
        }
    });
}

fn accent_hex(s: &State) -> String {
    s.core
        .theme
        .lock()
        .unwrap()
        .text("--accent")
        .unwrap_or_else(|| "#f7a830".into())
}

fn draw_skin(s: &mut State) {
    let (Some(w), Some(p)) = (s.win.upgrade(), s.skin.as_ref()) else {
        return;
    };
    let u = w.global::<U4>();
    u.set_skin_managed(p.managed());
    u.set_skin_arms_current(if p.variant == "slim" { 1 } else { 0 });
    u.set_skin_choose_on(p.choose_enabled());
    u.set_skin_picked(p.picked.is_some());
    u.set_skin_reset_on(p.reset_enabled());
    u.set_skin_apply_on(p.apply_enabled());
    u.set_skin_note(p.local_note().unwrap_or_default().into());
    let (st, sb) = p.stale_notice().unwrap_or_default();
    u.set_skin_stale_title(st.into());
    u.set_skin_stale_body(sb.into());
    // the model shows what the page shows
    let tex = p.preview(s.own.as_ref(), &accent_hex(s));
    let slim = p.variant == "slim";
    let now = ms_now(s);
    if let (Some(f), Some(tex)) = (s.fig.as_mut(), tex) {
        f.set_skin(now, tex, slim);
    }
    wake_fig(s);
    draw_library(s);
}

fn start_skin_figure(s: &mut State) {
    let Some(p) = s.skin.as_ref() else { return };
    let Some(tex) = p.preview(s.own.as_ref(), &accent_hex(s)) else {
        if let Some(w) = s.win.upgrade() {
            w.global::<U4>().set_skin_figure_on(false);
        }
        return;
    };
    let still = figure_still(s);
    let slim = p.variant == "slim";
    let accent = accent_hex(s);
    let (w_, h_) = if s.skin_px.0 > 1.0 && s.skin_px.1 > 1.0 {
        s.skin_px
    } else {
        (360.0, 460.0)
    };
    let dpr = window_scale(s);
    let mut f = Figure::new(w_, h_, dpr, tex, slim, &accent, None, -0.6, 0.78, 0.0);
    f.set_still(still);
    f.wake(ms_now(s), 0.0);
    s.fig = Some(f);
    if let Some(w) = s.win.upgrade() {
        w.global::<U4>().set_skin_figure_on(true);
    }
    start_fig_timer(s);
    paint_figure(s, true);
}

/// Reduced motion and Lite mode keep the figure still.
fn figure_still(s: &State) -> bool {
    let t = s.core.theme.lock().unwrap();
    t.attr("motion") == Some("reduced") || t.attr("lite") == Some("on")
}

/// A still figure stops its timer (see `Figure::asleep`); this restarts it after an interaction.
fn start_fig_timer(s: &mut State) {
    s.fig_timer
        .start(TimerMode::Repeated, Duration::from_millis(16), || {
            with(|s| paint_figure(s, false));
        });
}

fn wake_fig(s: &mut State) {
    if s.fig.is_some() && !s.fig_timer.running() {
        start_fig_timer(s);
    }
}

/// Times the window was asked to draw. A compositor stops asking while the window cannot be seen (another workspace).
static DRAWN: AtomicU64 = AtomicU64::new(0);

pub fn window_drew() {
    DRAWN.fetch_add(1, Ordering::Relaxed);
}

/// True while the picture handed over at `seen` still waits for the window to draw: the next one would be wasted. 0 draws
/// means no window reports them (headless tests).
fn unseen(drawn: u64, seen: u64) -> bool {
    drawn != 0 && drawn == seen
}

const SCROLL_HOLD: Duration = Duration::from_millis(150);

/// Pixels per logical pixel of the window: the monitor's scale times the UI scale.
fn window_scale(s: &State) -> f64 {
    s.win
        .upgrade()
        .map_or(1.0, |w| f64::from(w.window().scale_factor()))
}

/// The window's scale may have changed: a figure (asleep or still) is drawn again at it.
pub fn figure_rescale() {
    let Some(c) = CTL.with(|c| c.borrow().clone()) else {
        return;
    };
    // painting from inside a page action: that figure takes the scale at its next frame (`paint_figure`)
    let Ok(mut s) = c.try_borrow_mut() else {
        return;
    };
    let dpr = window_scale(&s);
    if s.fig.as_mut().is_some_and(|f| f.set_dpr(dpr)) {
        paint_figure(&mut s, true);
    }
}

fn paint_figure(s: &mut State, force: bool) {
    let now = ms_now(s);
    if !force
        && s.win.upgrade().is_some_and(|w| {
            !crate::hero_extra::window_activity(w.window().is_visible(), w.window().is_minimized())
                .seen()
        })
    {
        return; // hero/activity.js: a hidden or minimised window stops the figure
    }
    if !force && unseen(DRAWN.load(Ordering::Relaxed), s.fig_seen) {
        return;
    }
    if !force && s.scroll_at.is_some_and(|t| t.elapsed() < SCROLL_HOLD) {
        return; // a 20 ms figure frame in the middle of a wheel scroll is a dropped scroll frame
    }
    let dpr = window_scale(s);
    let Some(f) = s.fig.as_mut() else { return };
    f.set_dpr(dpr);
    if f.drawing() {
        return; // the frame in flight shows first; the timer asks again
    }
    if !force && !f.tick(now) {
        if f.asleep() {
            s.fig_timer.stop();
        }
        return;
    }
    // A forced frame (first, resized, still) draws here; animation frames draw on a worker so scrolling and clicks never
    // wait for them. shortcut: a thread per frame; keep one worker if spawning ever shows in a profile.
    // shortcut: headless tests (no window draws reported) keep the forced frame synchronous
    let img = if force && DRAWN.load(Ordering::Relaxed) == 0 {
        let t0 = Instant::now();
        let (px, w, h) = f.render(now);
        let img = rgba_image(px, w, h);
        f.measure(t0.elapsed().as_secs_f64() * 1000.0);
        Some(img)
    } else {
        let job = f.job(now);
        std::thread::spawn(move || {
            let t0 = Instant::now();
            let buf = job.draw();
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            let px = rgba_pixels(&buf.px, buf.w, buf.h);
            let _ = slint::invoke_from_event_loop(move || {
                with(|s| {
                    let Some(f) = s.fig.as_mut() else { return };
                    if !f.give_back(buf) {
                        return;
                    }
                    f.measure(ms);
                    f.catch_up();
                    if let Some(px) = px {
                        show_figure(s, Image::from_rgba8(px));
                    }
                });
            });
        });
        None
    };
    if f.asleep() {
        s.fig_timer.stop(); // the last frame is on its way: no timer, no CPU, until the next change
    }
    if let Some(img) = img {
        show_figure(s, img);
    }
}

fn show_figure(s: &mut State, img: Image) {
    s.fig_seen = DRAWN.load(Ordering::Relaxed);
    let Some(win) = s.win.upgrade() else { return };
    let u = win.global::<U4>();
    if s.route == "skin" {
        u.set_skin_figure(img);
    } else if s.route == "home" {
        u.set_home_figure(img);
    }
}

fn skin_call(s: &mut State, c: sk::Call, then: impl FnOnce(&mut State, Value) + Send + 'static) {
    let sk::Call::Backend(name, args) = c;
    call(s, name, args, move |s, r| match r {
        Ok(v) => then(s, v),
        Err(e) => toast(s, crate::overlay::Kind::Error, &e.message),
    });
}

fn skin_applied(s: &mut State, profile: Value) {
    let Some(p) = s.skin.as_mut() else { return };
    let id = p.id.clone();
    let msg = p.applied(profile);
    s.heads.retain(|_, _| false); // the face of this account changed
    let _ = id;
    s.own = s
        .skin
        .as_ref()
        .and_then(|p| p.profile["skin"].as_str().and_then(decode_b64_png));
    draw_skin(s);
    toast(s, crate::overlay::Kind::Success, &msg);
}

fn skin_run(s: &mut State, reset: bool) {
    let Some(p) = s.skin.as_ref() else { return };
    let c = if reset {
        p.reset_call()
    } else {
        p.apply_call()
    };
    skin_call(s, c, skin_applied);
}

pub(crate) fn skin_variant(i: i32) {
    with(|s| {
        if let Some(p) = s.skin.as_mut() {
            p.set_variant(if i == 1 { "slim" } else { "classic" });
        }
        draw_skin(s);
    });
}
pub(crate) fn skin_choose() {
    with(|s| {
        if s.skin
            .as_ref()
            .is_some_and(|p| !p.managed() && p.choose_enabled())
        {
            pick_skin_png(s, take_skin_file);
        }
    });
}

/// Use the shell's native chooser off the UI thread, not a developer-only environment variable.
/// A dismissed picker (null) is a no-op; its answer belongs only to the same skin profile.
fn pick_skin_png(s: &mut State, picked: fn(&mut State, &std::path::Path)) {
    let Some(page) = s.skin.as_ref().filter(|p| !p.managed()) else {
        return;
    };
    let id = page.id.clone();
    call(
        s,
        "pick_appearance_file",
        vec![json!("player-skin")],
        move |s, result| {
            if s.route != "skin" || !s.skin.as_ref().is_some_and(|p| p.id == id) {
                return;
            }
            match result {
                Ok(v) => {
                    if let Some(path) = v.as_str().filter(|p| !p.is_empty()) {
                        picked(s, std::path::Path::new(path));
                    }
                }
                Err(e) => toast(s, crate::overlay::Kind::Error, &e.message),
            }
        },
    );
}

fn read_skin_bytes(s: &State, path: &std::path::Path) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut bytes = Vec::new();
    if std::fs::File::open(path)
        .and_then(|f| {
            f.take((sk::SKIN_MAX_BYTES + 1) as u64)
                .read_to_end(&mut bytes)
        })
        .is_err()
    {
        toast(s, crate::overlay::Kind::Error, &t("skin.file_unreadable"));
        return None;
    }
    if bytes.len() > sk::SKIN_MAX_BYTES {
        toast(s, crate::overlay::Kind::Error, &t("skin.too_large"));
        return None;
    }
    Some(bytes)
}

fn take_skin_file(s: &mut State, path: &std::path::Path) {
    use base64::Engine;
    let Some(bytes) = read_skin_bytes(s, path) else {
        return;
    };
    let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
    let Some(p) = s.skin.as_mut() else { return };
    match p.take_file(&bytes, b64) {
        Ok(()) => draw_skin(s),
        Err(e) => toast(s, crate::overlay::Kind::Error, &e),
    }
}
pub(crate) fn skin_discard() {
    with(|s| {
        if let Some(p) = s.skin.as_mut() {
            p.discard();
        }
        draw_skin(s);
    });
}
pub(crate) fn skin_reset() {
    with(|s| {
        let Some(p) = s.skin.as_ref() else { return };
        let (t_, b, ok) = p.reset_dialog();
        open_confirm(s, Confirm::ResetSkin, Value::Null, t_, b, ok, false);
    });
}
pub(crate) fn skin_apply() {
    with(|s| skin_run(s, false));
}
pub(crate) fn skin_open() {
    with(|s| {
        let url = s
            .skin
            .as_ref()
            .map(|p| s_of(&p.profile, "manage_url").to_string())
            .unwrap_or_default();
        open_external(s, &url);
    });
}
pub(crate) fn skin_refresh() {
    with(|s| {
        let Some(p) = s.skin.as_ref() else { return };
        let c = p.refresh_call();
        skin_call(s, c, skin_applied);
    });
}

/// external.js `openPage`: the backend asks the player first (`open_content_page` without, then with the confirmation).
fn open_external(s: &mut State, url: &str) {
    if url.is_empty() {
        return;
    }
    let c = crate::kit::calls::open_content_page(url, false);
    call(s, c.name, c.args, |s, r| {
        if let Err(e) = r {
            toast(s, crate::overlay::Kind::Error, &e.message);
        }
    });
}

pub(crate) fn figure_down(x: f32, y: f32) {
    with(|s| {
        let now = ms_now(s);
        s.fig_press = Some(now);
        if let Some(f) = s.fig.as_mut() {
            f.drag_start(now, x as f64, y as f64);
        }
        wake_fig(s);
    });
}
pub(crate) fn figure_move(x: f32, y: f32) {
    with(|s| {
        let now = ms_now(s);
        let moved_while_dragging = s.fig_press.is_some();
        let Some(f) = s.fig.as_mut() else { return };
        if moved_while_dragging {
            f.drag_move(now, x as f64, y as f64);
        } else {
            let (yaw, pitch) =
                look_target(x as f64, y as f64, (0.0, 0.0, 360.0, 460.0), (360.0, 460.0));
            f.look_at(now, yaw, pitch);
        }
        wake_fig(s);
    });
}
pub(crate) fn figure_up() {
    with(|s| {
        let now = ms_now(s);
        s.fig_press = None;
        if let Some(f) = s.fig.as_mut() {
            f.drag_end(now);
        }
        wake_fig(s);
    });
}
pub(crate) fn figure_click() {
    with(|s| {
        let now = ms_now(s);
        if let Some(f) = s.fig.as_mut() {
            f.do_wave(now);
        }
        wake_fig(s);
    });
}
pub(crate) fn figure_double() {
    with(|s| {
        let now = ms_now(s);
        if let Some(f) = s.fig.as_mut() {
            f.toggle_pose(now);
        }
        wake_fig(s);
    });
}
pub(crate) fn figure_key(key: String) {
    with(|s| {
        let now = ms_now(s);
        // ArrowLeft/ArrowRight turn the model by 0.3 radians (skin_preview.js)
        let d = match key.as_str() {
            "\u{F702}" => -0.3,
            "\u{F703}" => 0.3,
            "\n" => {
                if let Some(f) = s.fig.as_mut() {
                    f.do_wave(now); // Enter waves (stage.js)
                }
                wake_fig(s);
                return;
            }
            _ => return,
        };
        if let Some(f) = s.fig.as_mut() {
            f.turn(now, d);
        }
        wake_fig(s);
    });
}
pub(crate) fn figure_size(w: f32, h: f32) {
    with(|s| {
        if s.route == "home" {
            s.home_px = (w as f64, h as f64);
        } else if s.route == "skin" {
            s.skin_px = (w as f64, h as f64);
        }
        let now = ms_now(s);
        if let Some(f) = s.fig.as_mut() {
            f.resize(now, w as f64, h as f64);
            f.wake(now, 0.0);
        }
        wake_fig(s);
    });
}

// ---- library

fn lib_load(s: &mut State, reset: bool) {
    let Some((seq, c)) = s.lib.begin(reset) else {
        return;
    };
    skin_call_lib(s, seq, c);
    draw_library(s);
}
fn skin_call_lib(s: &mut State, seq: u64, c: sk::Call) {
    let sk::Call::Backend(name, args) = c;
    call(s, name, args, move |s, r| {
        if s.route == "skin" && s.lib.finish(seq, r) {
            draw_library(s);
            fetch_thumbs(s);
        }
    });
}

fn fetch_thumbs(s: &mut State) {
    let todo: Vec<sk::LibItem> = s
        .lib
        .items
        .iter()
        .filter(|i| {
            !i.saved && !s.lib.pictures.contains_key(&i.url) && !s.lib_thumbs.contains_key(&i.url)
        })
        .take(24)
        .cloned()
        .collect();
    for item in todo {
        s.lib.remember(&item.url, String::new()); // asked once per session
        let c = Library::call_texture(&item, "skin");
        let sk::Call::Backend(name, args) = c;
        let url = item.url.clone();
        call(s, name, args, move |s, r| {
            if let Some(d) = r.ok().and_then(|v| v.as_str().map(String::from)) {
                s.lib.remember(&url, d.clone());
                if let Some(t) = decode_b64_png(&d) {
                    if s.lib_thumbs.len() > sk::PICTURES_MAX {
                        s.lib_thumbs.clear();
                    }
                    s.lib_thumbs.insert(url, t);
                    draw_library(s);
                }
            }
        });
    }
}

/// The cape cards: a signed-in account's own capes, or the catalog (an offline profile wears a catalog cape in every game).
fn cape_cards(s: &State) -> Vec<CardRow> {
    let Some(p) = s.skin.as_ref() else {
        return vec![];
    };
    let card = |c: Option<&Value>, active: bool, face: Option<Texture>| {
        let (img, has) = match face {
            Some(t) => (rgba_image(&sk::cape_face(&t), 10, 16), true),
            None => (Image::default(), false),
        };
        CardRow {
            id: ss(c.map(|v| s_of(v, "id")).unwrap_or("")),
            title: ss(sk::cape_label(c)),
            sub: ss(""),
            text: ss(sk::cape_button(c, active)),
            state: ss(""),
            letter: ss(""),
            face: img,
            has_face: has,
            flag: active,
            flag2: active,
            progress: 0.0,
            level: 0,
        }
    };
    if let Some(owned) = p.capes_owned() {
        let worn = owned.iter().any(|c| c["active"].as_bool() == Some(true));
        let mut v = vec![card(None, !worn, None)];
        v.extend(owned.iter().map(|c| {
            card(
                Some(c),
                c["active"].as_bool() == Some(true),
                c["image"].as_str().and_then(decode_b64_png),
            )
        }));
        return v;
    }
    let Some(cat) = s.capes_catalog.as_ref() else {
        return vec![];
    };
    let now = p.cape_id();
    let mut v = vec![card(None, now.is_none(), None)];
    v.extend(cat.iter().map(|c| {
        card(
            Some(c),
            now.as_deref() == c["id"].as_str(),
            s.lib_thumbs.get(s_of(c, "url")).cloned(),
        )
    }));
    v
}

fn draw_library(s: &mut State) {
    let Some(w) = s.win.upgrade() else { return };
    let u = w.global::<U4>();
    let lib = &s.lib;
    u.set_lib_tabs(strs(vec![t("skinlib.skins"), t("skinlib.capes")]));
    u.set_lib_tab(if lib.tab == sk::Tab::Capes { 1 } else { 0 });
    u.set_lib_views(strs(vec![t("skinlib.my_skins"), t("skinlib.catalog")]));
    u.set_lib_view(if lib.view == sk::View::Catalog { 1 } else { 0 });
    u.set_lib_orders(strs(sk::ORDERS.iter().map(|o| t(o.1)).collect()));
    u.set_lib_order(
        sk::ORDERS
            .iter()
            .position(|o| o.0 == lib.order)
            .unwrap_or(0) as i32,
    );
    u.set_lib_sources(strs(vec!["LabyMod".into(), t("skinlib.critical")]));
    u.set_lib_source(if lib.source == "critical" { 1 } else { 0 });
    u.set_lib_provider_on(lib.provider_visible());
    u.set_lib_controls_on(lib.controls_visible());
    u.set_lib_search_placeholder(lib.search_placeholder().into());
    u.set_lib_error(lib.error.clone().into());
    u.set_lib_note(lib.note().unwrap_or_default().into());
    u.set_lib_more(lib.show_more());
    let cards: Vec<CardRow> = if lib.tab == sk::Tab::Skins {
        lib.items
            .iter()
            .map(|i| {
                let tex = if i.saved {
                    i.data.as_deref().and_then(decode_b64_png)
                } else {
                    s.lib_thumbs.get(&i.url).cloned()
                };
                let (face, has) = match tex {
                    Some(t) => (
                        rgba_image(&sk::flat_figure(&t, i.variant == "slim"), 16, 32),
                        true,
                    ),
                    None => (Image::default(), false),
                };
                CardRow {
                    id: ss(i.id.clone().unwrap_or_default()),
                    title: ss(i.name.clone()),
                    sub: ss(i.meta()),
                    text: ss(t("skinlib.apply")),
                    state: ss(if i.saved { "trash-2" } else { "star" }),
                    letter: ss(""),
                    face,
                    has_face: has,
                    flag: false,
                    flag2: false,
                    progress: 0.0,
                    level: 0,
                }
            })
            .collect()
    } else {
        cape_cards(s)
    };
    u.set_lib_cards(ModelRc::new(VecModel::from(cards)));
}

pub(crate) fn lib_tab_chose(i: i32) {
    with(|s| {
        s.lib.tab = if i == 1 {
            sk::Tab::Capes
        } else {
            sk::Tab::Skins
        };
        if s.lib.tab == sk::Tab::Capes
            && s.capes_catalog.is_none()
            && s.skin.as_ref().is_some_and(|p| p.capes_owned().is_none())
        {
            call(s, "skin_capes", vec![], |s, r| {
                s.capes_catalog = Some(
                    r.ok()
                        .and_then(|v| v.as_array().cloned())
                        .unwrap_or_default(),
                );
                let todo: Vec<Value> = s.capes_catalog.clone().unwrap_or_default();
                for c in todo.iter().take(24) {
                    let url = s_of(c, "url").to_string();
                    if url.is_empty() {
                        continue;
                    }
                    call(
                        s,
                        "skin_texture",
                        vec![json!(url.clone()), json!("cape")],
                        move |s, r| {
                            if let Some(t) =
                                r.ok().and_then(|v| v.as_str().and_then(decode_b64_png))
                            {
                                s.lib_thumbs.insert(url, t);
                                draw_library(s);
                            }
                        },
                    );
                }
                draw_library(s);
            });
        }
        draw_library(s);
    });
}
pub(crate) fn lib_view_chose(i: i32) {
    with(|s| {
        s.lib.set_view(if i == 1 {
            sk::View::Catalog
        } else {
            sk::View::Mine
        });
        if let Some(w) = s.win.upgrade() {
            w.global::<U4>().set_lib_search("".into());
        }
        lib_load(s, true);
    });
}
pub(crate) fn lib_source_chose(i: i32) {
    with(|s| {
        s.lib.source = if i == 1 {
            "critical".into()
        } else {
            "laby".into()
        };
        lib_load(s, true);
    });
}
pub(crate) fn lib_search_edited(q: String) {
    with(|s| {
        s.lib.search = q.trim().to_string();
        // the JS waits 350 ms after the last keystroke; one timer per edit, the newest query wins (`begin` bumps the sequence)
        let t = Timer::default();
        t.start(TimerMode::SingleShot, Duration::from_millis(350), || {
            with(|s| lib_load(s, true));
        });
        std::mem::forget(t);
    });
}
/// Equip card `i` of the capes tab (card 0 is "No cape").
fn equip_cape(s: &mut State, i: i32) {
    let Some(p) = s.skin.as_ref() else { return };
    let id: Option<String> = if i == 0 {
        None
    } else if let Some(owned) = p.capes_owned() {
        owned
            .get(i as usize - 1)
            .and_then(|c| c["id"].as_str().map(String::from))
    } else {
        s.capes_catalog
            .as_ref()
            .and_then(|l| l.get(i as usize - 1))
            .and_then(|c| c["id"].as_str().map(String::from))
    };
    let c = p.equip_call(id.as_deref());
    skin_call(s, c, skin_applied);
}

pub(crate) fn lib_card_use(i: i32) {
    with(|s| {
        if s.lib.tab == sk::Tab::Capes {
            equip_cape(s, i);
            return;
        }
        let Some(item) = s.lib.items.get(i as usize).cloned() else {
            return;
        };
        let data = if item.saved {
            item.data.clone()
        } else {
            s.lib
                .pictures
                .get(&item.url)
                .filter(|d| !d.is_empty())
                .cloned()
        };
        let Some(data) = data else { return };
        let Some(p) = s.skin.as_ref() else { return };
        let c = sk::Call::Backend(
            "upload_skin",
            vec![json!(p.id), json!(data), json!(item.variant)],
        );
        skin_call(s, c, skin_applied);
    });
}
pub(crate) fn lib_card_side(i: i32) {
    with(|s| {
        let Some(item) = s.lib.items.get(i as usize).cloned() else {
            return;
        };
        if item.saved {
            let c = Library::call_delete(&item);
            skin_call(s, c, |s, _| lib_load(s, true));
        } else if let Some(d) = s
            .lib
            .pictures
            .get(&item.url)
            .filter(|d| !d.is_empty())
            .cloned()
        {
            let c = Library::call_save(&item, &d);
            skin_call(s, c, |s, _| {
                toast(s, crate::overlay::Kind::Success, &t("skinlib.saved"))
            });
        }
    });
}
/// "New skin": a picked PNG is saved to My skins under the file's name (skinlib.js `newSkin`).
pub(crate) fn lib_new_skin() {
    with(|s| pick_skin_png(s, save_library_skin_file));
}

fn save_library_skin_file(s: &mut State, path: &std::path::Path) {
    use base64::Engine;
    let Some(bytes) = read_skin_bytes(s, path) else {
        return;
    };
    let tex = match sk::check_skin_file(&bytes) {
        Ok(t) => t,
        Err(e) => {
            toast(s, crate::overlay::Kind::Error, &e);
            return;
        }
    };
    let name = path
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into());
    let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
    let c = Library::new_skin_call(&name, &b64, &tex);
    skin_call(s, c, |s, _| lib_load(s, true));
}
pub(crate) fn lib_more() {
    with(|s| lib_load(s, false));
}
pub(crate) fn lib_retry() {
    with(|s| lib_load(s, true));
}

// =================================================================================================== home

fn open_home(s: &mut State) {
    let Some(w) = s.win.upgrade() else { return };
    let u = w.global::<U4>();
    u.set_page_title(t("routes.home").into());
    home_static_texts(&u);
    let info = s.core.store.get().info.clone().unwrap_or(Value::Null);
    let version = s_of(&info, "version").to_string();
    s.home.notes = Some(hm::bundled_changelog(&version));
    draw_home_static(s);
    draw_art(s);
    load_home_instances(s, false);
    load_stats(s);
    load_home_network(s);
    // the clock of a running game ticks once a second, only while Home is open
    s.clock
        .start(TimerMode::Repeated, Duration::from_secs(1), || {
            with(|s| {
                if s.route == "home" {
                    draw_home_live(s);
                }
            });
        });
    start_home_figure(s);
}

fn load_home_network(s: &mut State) {
    let info = s.core.store.get().info.clone().unwrap_or(Value::Null);
    let version = s_of(&info, "version").to_string();
    // GitHub releases feed, 6 h cache, null when offline: the bundled entry stays. The VortexMC Home shows the notes of
    // exactly the installed version; the other layouts' changelog cards show the newest release.
    let own = crate::layouts::layout_of(s.core.store.get().ui()) == "vortex" && !version.is_empty();
    let want = if own { version } else { "latest".into() };
    call(s, "get_release_notes", vec![json!(want)], |s, r| {
        if s.route != "home" {
            return;
        }
        if let Some(n) = r.ok().as_ref().and_then(hm::release_notes) {
            s.home.notes = Some(n);
            draw_home_static(s);
        }
    });
    call(s, "get_integrations", vec![], |s, r| {
        if s.route != "home" {
            return;
        }
        let b = hm::update_banner(&r);
        if let Some(w) = s.win.upgrade() {
            let u = w.global::<U4>();
            let (a, c, d) = b.unwrap_or_default();
            u.set_banner_title(a.into());
            u.set_banner_body(c.into());
            u.set_banner_action(d.into());
        }
    });
    horizon_load(s);
    servers_load(s);
}

pub(crate) fn refresh_page() {
    with(|s| match s.route.as_str() {
        "home" => {
            load_home_instances(s, false);
            load_stats(s);
            load_home_network(s);
        }
        "servers" => servers_load(s),
        "accounts" => call(s, "list_accounts", vec![], |s, r| {
            if s.route == "accounts" {
                match r {
                    Ok(view) => set_accounts(s, view),
                    Err(e) => toast(s, crate::overlay::Kind::Error, &e.message),
                }
            }
        }),
        // Fetch the library data only; refreshing the skin itself would discard a pending PNG.
        "skin" if !s.lib.busy => lib_load(s, true),
        _ => {}
    });
}

fn load_home_instances(s: &mut State, retry: bool) {
    s.home_notice_request = s.home_notice_request.wrapping_add(1);
    let generation = s.home_notice_request;
    call(s, "list_instances", vec![], move |s, r| {
        if s.route != "home" || s.home_notice_request != generation {
            return;
        }
        let v = match r {
            Ok(v) => v,
            Err(e) => {
                if retry {
                    toast(s, crate::overlay::Kind::Error, &e.message);
                }
                return;
            }
        };
        let old_key = home_notice_key(s);
        s.home.instances = v["instances"].as_array().cloned().unwrap_or_default();
        s.home.broken = v["broken"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();
        if old_key.is_some() && old_key != home_notice_key(s) {
            s.home_notice_dismissed = None;
            if let Some(w) = s.win.upgrade() {
                w.global::<U4>().set_notice_help_open(false);
            }
        }
        let saved = s.home.current.clone();
        let cur = hm::start_instance(&s.home.instances, saved.as_deref())
            .map(|i| s_of(i, "id").to_string());
        s.home.current = cur;
        select_current(s);
    });
}

fn home_notice_key(s: &State) -> Option<i64> {
    let store = s.core.store.get();
    let data_dir = store
        .info
        .as_ref()
        .and_then(|i| i["data_dir"].as_str())
        .unwrap_or("");
    hm::instance_notice_key(data_dir, &s.home.broken)
}

fn draw_instance_notice(s: &State, u: &U4<'_>) {
    let notice = home_notice_key(s)
        .filter(|&key| {
            s.home_notice_dismissed != Some(key)
                && !hm::instance_notice_snoozed(s.core.store.get().ui(), key, now_secs())
        })
        .and_then(|_| hm::broken_notice(&s.home.broken));
    let (title, body) = notice.unwrap_or_default();
    if title.is_empty() {
        u.set_notice_help_open(false);
    }
    if u.get_notice_title().as_str() != title {
        u.set_notice_title(title.into());
    }
    if u.get_notice_body().as_str() != body {
        u.set_notice_body(body.into());
    }
}

fn dismiss_instance_notice() {
    with(|s| {
        s.home_notice_dismissed = home_notice_key(s);
        if let Some(w) = s.win.upgrade() {
            draw_instance_notice(s, &w.global::<U4>());
        }
    });
}

fn snooze_instance_notice() {
    with(|s| {
        let Some(key) = home_notice_key(s) else {
            return;
        };
        let until = now_secs().saturating_add(hm::INSTANCE_NOTICE_SNOOZE_SECONDS);
        call(
            s,
            "set_config",
            vec![json!({"ui": {
                "instance_notice_key": key,
                "instance_notice_until": until,
            }})],
            |s, r| {
                match r {
                    Ok(cfg) => s.core.adopt_config(cfg),
                    Err(e) => toast(s, crate::overlay::Kind::Error, &e.message),
                }
                if s.route == "home" {
                    if let Some(w) = s.win.upgrade() {
                        draw_instance_notice(s, &w.global::<U4>());
                    }
                }
            },
        );
    });
}

fn open_instance_notice_folder() {
    with(|s| {
        call(s, "open_folder", vec![json!("instances")], |s, r| {
            if let Err(e) = r {
                toast(s, crate::overlay::Kind::Error, &e.message);
            }
        })
    });
}

fn load_stats(s: &mut State) {
    call(s, "get_home_stats", vec![], |s, r| {
        s.home.stats = r.ok();
        draw_home_static(s);
    });
}

fn home_static_texts(u: &U4<'_>) {
    u.set_notice_dismiss(t("home_status_panel.dismiss").into());
    u.set_notice_snooze(t("home.instance_notice_snooze").into());
    u.set_notice_show_help(t("home.instance_notice_show_help").into());
    u.set_notice_hide_help(t("home.instance_notice_hide_help").into());
    u.set_notice_fix(t("home.instance_notice_fix").into());
    u.set_notice_folder(t("home.instance_notice_folder").into());
    u.set_notice_retry(t("home.instance_notice_retry").into());
    u.set_switch_label(t("home.switch_instance").into());
    u.set_skin_label(t("home.change_skin").into());
    u.set_week_title(t("home.played_this_week").into());
    u.set_mods_title(t("home_info.mods_installed").into());
    u.set_recent_title(t("home.recent").into());
    u.set_launch_label(t("home_launch.launch").into());
    u.set_stop_label(t("common.stop").into());
    u.set_launch_menu_label(t("home_launch.instance").into());
    u.set_quick_label(t("home_quick.quick_launch").into());
    u.set_add_instance_label(t("home_quick.add_an_instance").into());
    u.set_first_title(t("home_plain.make_your_first_instance").into());
    u.set_first_body(t("home_plain.pick_a_minecraft_version_press_play").into());
    u.set_new_instance_label(t("common.new_instance").into());
    u.set_import_label(t("home_plain.import_modpack").into());
    u.set_discover_label(t("common.discover").into());
    u.set_console_label(t("home_status_panel.show_console").into());
    u.set_repair_label(t("common.repair").into());
    u.set_dismiss_label(t("home_status_panel.dismiss").into());
    u.set_log_title(t("home_info.latest_changelog").into());
    u.set_stats_title(t("home_info.your_stats").into());
    u.set_servers_title(t("home_servers.your_servers").into());
    u.set_servers_sub(t("home_servers.servers_you_add_here_nothing_is").into());
    u.set_servers_refresh(t("home_servers.refresh").into());
    u.set_servers_add(t("home_servers.add_server").into());
    u.set_servers_empty_title(t("home_servers.no_servers_yet").into());
    u.set_servers_empty_body(t("home_servers.add_a_server_you_play_on").into());
    u.set_account_title(t("accountmenu.account").into());
    u.set_account_add_title(t("home_side.add_a_profile").into());
    u.set_account_add_text(t("home_side.you_need_one_to_play").into());
    u.set_now_title(t("home_status.right_now").into());
    u.set_now_empty_title(t("home_status.nothing_running").into());
    u.set_now_empty_body(t("home_status.games_you_start_and_downloads_in").into());
    u.set_inst_title(t("home_side.instances").into());
    u.set_hz_title(t("common.horizon").into());
    u.set_hz_sub(t("home_horizon.native_minecraft_in_rust").into());
    u.set_community_title(t("home_side.community").into());
    u.set_t_remove(t("common.remove").into());
    u.set_try_again(t("common.try_again").into());
    u.set_close_label(t("common.close").into());
    u.set_cancel_label(t("common.cancel").into());
}

fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn draw_home_static(s: &mut State) {
    let Some(w) = s.win.upgrade() else { return };
    let u = w.global::<U4>();
    if let Some((ver, date, secs)) = &s.home.notes {
        let n = hm::notes_block(secs);
        let mut rows = vec![];
        for (head, items) in &n.sections {
            for (i, (text, extra)) in items.iter().enumerate() {
                rows.push(NoteRow {
                    head: ss(if i == 0 { head.clone() } else { String::new() }),
                    text: ss(text.clone()),
                    extra: *extra,
                });
            }
        }
        u.set_log_notes(ModelRc::new(VecModel::from(rows)));
        u.set_log_collapsible(n.collapsible);
        u.set_log_open(s.home.log_open);
        u.set_log_toggle(hm::show_toggle_label(s.home.log_open).into());
        u.set_log_version(format!("v{ver}").into());
        // the VortexMC news tile writes the date out, as its instance pages do
        let shown = if crate::u6host::unified() {
            crate::layout_crit::nice_date(date)
        } else {
            date.clone()
        };
        u.set_log_date(shown.into());
        w.global::<crate::shell::ui::CritData>()
            .set_log_date(crate::layout_crit::nice_date(date).into());
    }
    if let Some((ver, ..)) = &s.home.notes {
        u.set_news_title(crate::i18n::t_with("home.whats_new", &[("version", ver)]).into());
    }
    let now = now_secs();
    let week = hm::week_play(
        &hm::recent_play(s.home.stats.as_ref()),
        now,
        &crate::u5::pics::local_offset,
    );
    let total = hm::week_total(week.iter().sum());
    u.set_week_label(crate::i18n::t_with("home.week_chart", &[("total", &total)]).into());
    u.set_week_total(total.into());
    u.set_week_bars(ModelRc::new(VecModel::from(hm::week_bars(&week))));
    u.set_tip(crate::whatsnew::tip_of_the_day(now as u64 * 1000).into());
    let tiles = hm::stat_tiles(s.home.stats.as_ref());
    u.set_stats(ModelRc::new(VecModel::from(
        tiles
            .into_iter()
            .map(|t| StatRow {
                label: ss(t.label),
                value: ss(crate::i18n::format_number(
                    t.value as i64,
                    &crate::i18n::locale(),
                )),
                icon: ss(t.icon),
                loading: t.loading,
            })
            .collect::<Vec<_>>(),
    )));
    draw_instance_notice(s, &u);
    let community = hm::community_card(s.core.store.get().ui());
    u.set_community_host(community.map(|c| c.1).unwrap_or_default().into());
    draw_account_card(s);
}

fn current_instance(s: &State) -> Option<Value> {
    let id = s.home.current.as_deref()?;
    s.home
        .instances
        .iter()
        .find(|i| s_of(i, "id") == id)
        .cloned()
}

fn select_current(s: &mut State) {
    s.home.quick = None;
    s.home.panel = current_instance(s).map(|i| hm::StatusPanel::new(&i));
    let Some(w) = s.win.upgrade() else { return };
    let u = w.global::<U4>();
    let cur = current_instance(s);
    u.set_home_has_instance(cur.is_some());
    let now = now_secs();
    if let Some(i) = &cur {
        let inst = Inst::from_value(i);
        let played = i["last_played"].as_f64().unwrap_or(0.0) > 0.0;
        u.set_home_eyebrow(
            (if played {
                t("home_scene.continue_playing")
            } else {
                t("common.ready_to_play")
            })
            .into(),
        );
        u.set_home_title(inst.name.clone().into());
        u.set_home_meta(
            format!(
                "{} · {}",
                play::instance_label(&inst),
                hm::played_line(i, now, 0)
            )
            .into(),
        );
        u.set_launch_name(inst.name.into());
        u.set_launch_sub(play::instance_label(&Inst::from_value(i)).into());
        u.set_launch_dock(crate::layout_pages::dock_sub(i, &play::loader_name).into());
        u.set_launch_horizon(i["type"] == "horizon");
        let id = s_of(i, "id").to_string();
        // health summary badge
        let worst = s
            .core
            .store
            .get()
            .health
            .get(&id)
            .map(|h| s_of(h, "worst").to_string())
            .unwrap_or_default();
        let (hk, hl) = match worst.as_str() {
            "red" => ("bad", t("home_side.needs_repair")),
            "amber" => ("warn", t("home_side.issues")),
            _ => ("", String::new()),
        };
        u.set_home_health(hl.into());
        u.set_home_health_kind(hk.into());
    }
    let q = hm::quick_row(&s.home.instances, s.home.current.as_deref());
    u.set_quick_tiles(ModelRc::new(VecModel::from(
        q.iter()
            .map(|i| CardRow {
                id: ss(s_of(i, "id")),
                title: ss(s_of(i, "name")),
                sub: ss(""),
                text: ss(""),
                state: ss(""),
                letter: ss(hm::mark_letter(s_of(i, "name"))),
                face: Image::default(),
                has_face: false,
                flag: false,
                flag2: false,
                progress: 0.0,
                level: 0,
            })
            .collect::<Vec<_>>(),
    )));
    load_mods(s);
    draw_recent(s);
    draw_art(s);
    draw_instances(s);
    draw_home_live(s);
    draw_servers(s);
}

/// The "Mods installed" tile of the shown instance: the count, then the update check.
fn load_mods(s: &mut State) {
    s.home.mods = Default::default();
    draw_mods(s);
    let Some(i) = current_instance(s) else { return };
    // a vanilla instance has no mods to ask about
    if hm::mods_tile(Some(&i), &s.home.mods).count == "0" {
        return;
    }
    let id = s_of(&i, "id").to_string();
    let horizon = i["type"] == "horizon";
    let (list, check) = if horizon {
        ("horizon_mods", "horizon_check_updates")
    } else {
        ("list_mods", "check_mod_updates")
    };
    let want = id.clone();
    call(s, list, vec![json!(id)], move |s, r| {
        if s.route != "home" || s.home.current.as_deref() != Some(&want) {
            return;
        }
        s.home.mods.count = r.ok().and_then(|v| {
            let list = if horizon { &v } else { &v["mods"] };
            list.as_array().map(Vec::len)
        });
        draw_mods(s);
        if s.home.mods.count.unwrap_or(0) == 0 {
            return;
        }
        let id = want.clone();
        call(s, check, vec![json!(id)], move |s, r| {
            if s.route != "home" || s.home.current.as_deref() != Some(&want) {
                return;
            }
            let found = r.ok().and_then(|v| v["updates"].as_array().map(Vec::len));
            s.home.mods.updates = Some(found.ok_or(()));
            draw_mods(s);
        });
    });
}

fn draw_mods(s: &mut State) {
    let Some(w) = s.win.upgrade() else { return };
    let u = w.global::<U4>();
    let m = hm::mods_tile(current_instance(s).as_ref(), &s.home.mods);
    u.set_mods_count(m.count.into());
    u.set_mods_line(m.line.into());
    u.set_mods_ok(m.ok);
    u.set_mods_button(m.button.into());
}

fn mods_open() {
    with(|s| {
        if let Some(id) = &s.home.current {
            navigate(&format!("{}&tab=mods", hm::instance_href(id, None)));
        }
    });
}

fn mods_action() {
    let open = with(|s| {
        let action = hm::mods_tile(current_instance(s).as_ref(), &s.home.mods).action;
        let Some(id) = s.home.current.clone() else {
            return false;
        };
        if action != hm::ModsAction::UpdateAll {
            return action == hm::ModsAction::Open;
        }
        // an empty path list updates everything
        let c = crate::u5::mods::update_mods(&id, &[]);
        // no task yet, but a second click must not start a second update
        s.home.mods.task = Some(String::new());
        draw_mods(s);
        call(s, c.name, c.args, move |s, r| {
            if s.home.current.as_deref() != Some(&id) {
                return;
            }
            match r {
                Ok(task) => s.home.mods.task = Some(s_of(&task, "id").to_string()),
                Err(e) => {
                    toast(s, crate::overlay::Kind::Error, &e.message);
                    s.home.mods.task = None;
                }
            }
            draw_mods(s);
        });
        false
    });
    if open == Some(true) {
        mods_open();
    }
}

/// "Recent": the instances played last, the shown one aside.
fn draw_recent(s: &mut State) {
    let Some(w) = s.win.upgrade() else { return };
    let u = w.global::<U4>();
    let rest: Vec<Value> = s
        .home
        .instances
        .iter()
        .filter(|i| Some(s_of(i, "id")) != s.home.current.as_deref())
        .cloned()
        .collect();
    s.home.recent = hm::recent_instances(&rest, 4);
    let now = now_secs();
    let st = s.core.store.get();
    let tiles: Vec<HomeTile> = s
        .home
        .recent
        .iter()
        .map(|i| {
            use crate::kit::instance_icon::{face, Face};
            let data = s_of(i, "icon_data").split_once(',').map_or("", |(_, d)| d);
            let (mut pic, mut block, mut glyph) = (None, String::new(), "box");
            match face(s_of(i, "icon"), !data.is_empty()) {
                Face::Custom => {
                    pic = decode_b64_png(data).map(|t| rgba_image(&t.data, t.w, t.h));
                }
                Face::Block(k) => block = k,
                Face::Glyph(g) => glyph = g,
            }
            let running = st
                .games
                .get(s_of(i, "id"))
                .is_some_and(|g| g["state"] == "running");
            let sub = if running {
                t("home.running_now")
            } else {
                let last = i["last_played"].as_f64().unwrap_or(0.0) as i64;
                format_when(last, now, crate::u5::pics::local_offset(now), false)
            };
            HomeTile {
                title: ss(s_of(i, "name")),
                sub: ss(sub),
                has_pic: pic.is_some(),
                pic: pic.unwrap_or_default(),
                block: ss(block),
                glyph: ss(glyph),
            }
        })
        .collect();
    u.set_recent(ModelRc::new(VecModel::from(tiles)));
    draw_ember(s);
    u.set_recent_all(
        crate::i18n::t_with(
            "home.all_count",
            &[("count", &s.home.instances.len().to_string())],
        )
        .into(),
    );
}

/// Ember Home: every instance as a tile (loader and version as the meta line), the current one selected.
fn draw_ember(s: &mut State) {
    let Some(w) = s.win.upgrade() else { return };
    let now = now_secs();
    let tiles: Vec<EmberInst> = s
        .home
        .instances
        .iter()
        .map(|i| {
            use crate::kit::instance_icon::{face, Face};
            let data = s_of(i, "icon_data").split_once(',').map_or("", |(_, d)| d);
            let (mut pic, mut glyph) = (None, "box");
            match face(s_of(i, "icon"), !data.is_empty()) {
                Face::Custom => {
                    pic = decode_b64_png(data).map(|t| rgba_image(&t.data, t.w, t.h));
                }
                Face::Block(_) => {}
                Face::Glyph(g) => glyph = g,
            }
            EmberInst {
                name: ss(s_of(i, "name")),
                meta: ss(play::instance_label(&Inst::from_value(i))),
                last_played: ss(hm::played_line(i, now, 0)),
                has_pic: pic.is_some(),
                pic: pic.unwrap_or_default(),
                glyph: ss(glyph),
            }
        })
        .collect();
    let at = s
        .home
        .instances
        .iter()
        .position(|i| Some(s_of(i, "id")) == s.home.current.as_deref())
        .map_or(-1, |p| p as i32);
    let d = w.global::<EmberData>();
    d.set_instances(ModelRc::new(VecModel::from(tiles)));
    d.set_selected(at);
    d.set_empty_title(t("instances.no_instances_yet").into());
    d.set_create_label(t("common.new_instance").into());
}

/// Select tile `i` in the hero without leaving Home.
fn ember_pick(i: i32) -> bool {
    with(|s| {
        let Some(id) = s
            .home
            .instances
            .get(i as usize)
            .map(|v| s_of(v, "id").to_string())
        else {
            return false;
        };
        if s.home.current.as_deref() != Some(id.as_str()) {
            s.home.current = Some(id);
            select_current(s);
        }
        true
    })
    .unwrap_or(false)
}

fn wire_ember(d: &EmberData<'_>) {
    d.on_select(|i| {
        ember_pick(i);
    });
    d.on_play(|i| {
        if ember_pick(i) {
            home_launch();
        }
    });
    d.on_stop(|i| {
        if ember_pick(i) {
            home_stop();
        }
    });
    d.on_create(go_new_instance);
}

fn home_recent(i: i32) {
    with(|s| {
        if let Some(x) = s.home.recent.get(i as usize) {
            navigate(&hm::instance_href(s_of(x, "id"), None));
        }
    });
}

/// Bake the hero's and the news tile's pictures at their size, when the size or the scene changed.
fn draw_art(s: &mut State) {
    use crate::home_art as art;
    let Some(w) = s.win.upgrade() else { return };
    let u = w.global::<U4>();
    let scale = w.window().scale_factor();
    let hero = current_instance(s).map_or("vanilla", |i| hm::scene_key(&i));
    for (slot, name, scrim) in [(0, hero, art::HERO), (1, "news", art::NEWS)] {
        let (lw, lh) = s.home.art_size[slot];
        // steps of 16 px: dragging the window's edge does not bake on every pixel
        let step = |v: f32| ((v * scale / 16.0).round() * 16.0) as u32;
        let key = (name, step(lw), step(lh));
        if key.1 == 0 || key.2 == 0 || (s.home.art[slot] == Some(key)) {
            continue;
        }
        let radius = 28.0 * scale * key.1 as f32 / (lw * scale);
        s.home.art[slot] = Some(key); // in flight: the same size is not baked twice
        std::thread::spawn(move || {
            let baked = art::bake(name, key.1, key.2, radius, scrim).and_then(|img| {
                let (iw, ih) = img.dimensions();
                rgba_pixels(img.as_raw(), iw as usize, ih as usize)
            });
            let _ = slint::invoke_from_event_loop(move || {
                with(|s| {
                    let Some(px) = baked else {
                        if s.home.art[slot] == Some(key) {
                            s.home.art[slot] = None;
                        }
                        return;
                    };
                    if s.home.art[slot] != Some(key) {
                        return; // a newer size was asked for meanwhile
                    }
                    let Some(w) = s.win.upgrade() else { return };
                    let u = w.global::<U4>();
                    if slot == 0 {
                        u.set_home_hero_art(Image::from_rgba8(px));
                    } else {
                        u.set_home_news_art(Image::from_rgba8(px));
                    }
                });
            });
        });
    }
}

fn home_art_size(slot: i32, w: f32, h: f32) {
    // reported while the page is being built: bake after it
    let _ = slint::invoke_from_event_loop(move || {
        with(|s| {
            if let Some(size) = s.home.art_size.get_mut(slot as usize) {
                *size = (w, h);
                draw_art(s);
            }
        });
    });
}

fn tasks_of(s: &State) -> (Vec<crate::kit::tasks::Task>, Vec<hm::LaunchTask>) {
    let st = s.core.store.get();
    (
        st.tasks
            .values()
            .filter_map(crate::kit::tasks::Task::from_value)
            .collect(),
        st.tasks
            .values()
            .filter_map(hm::LaunchTask::from_value)
            .collect(),
    )
}

/// Everything that follows the store: the launch control, the status panel, "Right now", the rows' chips.
fn draw_home_live(s: &mut State) {
    let Some(w) = s.win.upgrade() else { return };
    let u = w.global::<U4>();
    draw_instance_notice(s, &u);
    let st = s.core.store.get();
    let (tasks, ltasks) = tasks_of(s);
    let cur = current_instance(s);
    if let (Some(i), Some(panel)) = (cur.as_ref(), s.home.panel.as_mut()) {
        let game = st.games.get(s_of(i, "id")).cloned();
        if let Some(o) = panel.update(game.as_ref(), &ltasks) {
            u.set_launch_phase(o.phase.into());
            u.set_launch_fill(hm::launch_fill(o.progress) as f32);
            u.set_launch_step(o.text.clone().into());
            let (pk, steps, fail) = match &o.view {
                hm::PanelView::Idle => ("idle", vec![], String::new()),
                hm::PanelView::Preparing(v) => ("preparing", v.clone(), String::new()),
                hm::PanelView::Running => ("running", vec![], String::new()),
                hm::PanelView::Failed(r) => ("failed", vec![], r.clone()),
            };
            u.set_panel_kind(pk.into());
            u.set_steps(ModelRc::new(VecModel::from(
                steps
                    .into_iter()
                    .map(|(l, st)| StepRow {
                        label: ss(l),
                        state: ss(st),
                    })
                    .collect::<Vec<_>>(),
            )));
            u.set_fail_text(fail.into());
            u.set_launch_state_label(t("common.running").into());
            if let Some(snd) = o.sound {
                u_cue(&w, snd);
            }
        }
        if u.get_panel_kind() == "running" {
            let started = game
                .as_ref()
                .and_then(|g| g["started"].as_f64())
                .unwrap_or(now_secs() as f64);
            u.set_run_time(play::clock(now_secs() as f64 - started).into());
        }
    }
    let names: Vec<(String, String)> = s
        .home
        .instances
        .iter()
        .map(|i| (s_of(i, "id").to_string(), s_of(i, "name").to_string()))
        .collect();
    let rows = hm::now_rows(&st.games, &tasks, &names);
    u.set_now_rows(ModelRc::new(VecModel::from(
        rows.into_iter()
            .map(|r| match r {
                hm::NowRow::Game {
                    instance_id,
                    name,
                    state,
                    button,
                } => CardRow {
                    id: ss(instance_id),
                    title: ss(name),
                    sub: ss(state),
                    text: ss(button),
                    state: ss(""),
                    letter: ss(""),
                    face: Image::default(),
                    has_face: false,
                    flag: true,
                    flag2: false,
                    progress: 0.0,
                    level: 0,
                },
                hm::NowRow::Download {
                    id,
                    name,
                    text,
                    progress,
                } => CardRow {
                    id: ss(id),
                    title: ss(name),
                    sub: ss(text),
                    text: ss(""),
                    state: ss(""),
                    letter: ss(""),
                    face: Image::default(),
                    has_face: false,
                    flag: false,
                    flag2: false,
                    progress: progress.unwrap_or(-1.0) as f32,
                    level: 0,
                },
            })
            .collect::<Vec<_>>(),
    )));
    draw_instances(s);
    // an "update all" that ended: count and check again
    let ended = s
        .home
        .mods
        .task
        .as_ref()
        .is_some_and(|id| st.tasks.get(id).is_some_and(|t| t["state"] != "running"));
    let mut running: Vec<String> = st
        .games
        .iter()
        .filter(|(_, g)| g["state"] == "running")
        .map(|(id, _)| id.clone())
        .collect();
    running.sort();
    // a game that started or stopped: the tiles that name it, and the play time it added
    let games = running != s.home.running;
    let stopped = s.home.running.iter().any(|id| !running.contains(id));
    drop(st);
    if ended {
        load_mods(s);
    }
    if games {
        s.home.running = running;
        draw_recent(s);
    }
    if stopped {
        load_stats(s);
    }
}

fn draw_instances(s: &mut State) {
    let Some(w) = s.win.upgrade() else { return };
    let u = w.global::<U4>();
    let st = s.core.store.get();
    let (tasks, _) = tasks_of(s);
    let sec = hm::instances_section(&s.home.instances);
    u.set_inst_count(sec.count.to_string().into());
    u.set_inst_none(sec.empty_note.unwrap_or_default().into());
    u.set_inst_all(sec.all_link.unwrap_or_default().into());
    let rows: Vec<CardRow> = sec
        .shown
        .iter()
        .map(|i| {
            let id = s_of(i, "id");
            let worst = st
                .health
                .get(id)
                .map(|h| s_of(h, "worst").to_string())
                .unwrap_or_default();
            let gs = st
                .games
                .get(id)
                .and_then(|g| g["state"].as_str().map(String::from));
            let (sid, kind, label) = hm::instance_chip(i, gs.as_deref(), &tasks, &worst);
            CardRow {
                id: ss(id),
                title: ss(s_of(i, "name")),
                sub: ss(play::instance_label(&Inst::from_value(i))),
                text: ss(label),
                state: ss(kind),
                letter: ss(hm::mark_letter(s_of(i, "name"))),
                face: Image::default(),
                has_face: false,
                flag: sid != "ready",
                flag2: false,
                progress: 0.0,
                level: 0,
            }
        })
        .collect();
    u.set_inst_rows(ModelRc::new(VecModel::from(rows)));
}

fn draw_account_card(s: &mut State) {
    let Some(w) = s.win.upgrade() else { return };
    let view = s.core.store.get().accounts.clone();
    let card = hm::account_card(&view);
    match card {
        hm::AccountCard::Add { .. } => w.global::<U4>().set_account_has(false),
        hm::AccountCard::Active {
            name,
            kind,
            others,
            manage,
        } => {
            let active = acc::active_account(&view).cloned().unwrap_or(Value::Null);
            let (face, has) = head_for(s, &active);
            let rows: Vec<CardRow> = others
                .iter()
                .map(|(id, n, k)| {
                    let a = find_account(s, id).unwrap_or(Value::Null);
                    let (f, h) = head_for(s, &a);
                    CardRow {
                        id: ss(id.clone()),
                        title: ss(n.clone()),
                        sub: ss(k.clone()),
                        text: ss(""),
                        state: ss(""),
                        letter: ss(sk::tile_letter(n)),
                        face: f,
                        has_face: h,
                        flag: false,
                        flag2: false,
                        progress: 0.0,
                        level: 0,
                    }
                })
                .collect();
            let u = w.global::<U4>();
            u.set_account_has(true);
            u.set_account_name(name.clone().into());
            u.set_greeting(crate::i18n::t_with("home.hello", &[("name", &name)]).into());
            u.set_account_kind(kind.into());
            u.set_account_letter(sk::tile_letter(&name).into());
            u.set_account_face(face);
            u.set_account_face_on(has);
            u.set_account_manage(manage.into());
            u.set_account_open(s.home.account_open);
            u.set_account_others(ModelRc::new(VecModel::from(rows)));
        }
    }
}

fn start_home_figure(s: &mut State) {
    start_home_figure_with(s, true);
}

fn start_home_figure_with(s: &mut State, flat_ok: bool) {
    let prefs = hm::hero_prefs(s.core.store.get().ui(), false);
    let Some(w) = s.win.upgrade() else { return };
    let u = w.global::<U4>();
    if prefs.skin == "off" {
        u.set_home_figure_on(false);
        return;
    }
    let active = acc::active_account(&s.core.store.get().accounts).cloned();
    let name = active
        .as_ref()
        .map(|a| s_of(a, "name").to_string())
        .unwrap_or_else(|| t("common.player"));
    let accent = accent_hex(s);
    let tex = sk::default_skin(&name, &accent);
    u.set_home_figure_label(t("hero_skin_preview.player_model_drag_or_use_the").into());
    // hero/stage.js resolveHeroSkin: the settings' skin source goes on top of the account's skin
    let ui = s.core.store.get().ui().clone();
    let dir = crate::shell_layout::backgrounds_dir();
    let file = |n: &str| {
        dir.as_ref()
            .filter(|_| crate::shell_layout::background_name_ok(n))
            .map(|d| d.join(n))
            .filter(|p| p.is_file())
    };
    let choice = crate::hero_extra::skin_choice(&ui, &|n| file(n).is_some());
    if let (true, crate::hero_extra::SkinChoice::Flat(n)) = (flat_ok, &choice) {
        let px = |v: f64| (v * window_scale(s)).round() as u32;
        if let Some(p) = file(n) {
            // a cutout is one still picture: no frames, no timer. It decodes on a worker; the figure shows once it is
            // there, and a picture that does not decode falls back to the painted figure.
            let (w_, h_) = (px(300.0), px(260.0));
            s.fig = None;
            u.set_home_figure(Image::default());
            u.set_home_figure_on(true);
            std::thread::spawn(move || {
                let px = flat_pixels(&p, w_, h_);
                let _ = slint::invoke_from_event_loop(move || {
                    with(|s| {
                        if s.route != "home" || s.fig.is_some() {
                            return;
                        }
                        match px {
                            Some(px) => {
                                if let Some(w) = s.win.upgrade() {
                                    w.global::<U4>().set_home_figure(Image::from_rgba8(px));
                                }
                            }
                            None => start_home_figure_with(s, false),
                        }
                    });
                });
            });
            return;
        }
    }
    let (mut slim, mut cape) = (false, None);
    let mut own = None;
    if let crate::hero_extra::SkinChoice::Custom {
        skin,
        cape: c,
        slim: sl,
    } = &choice
    {
        own = file(skin)
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| Texture::decode_png(&b).ok());
        cape = c
            .as_deref()
            .and_then(file)
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| Texture::decode_png(&b).ok());
        slim = *sl;
    }
    let custom = own.is_some();
    let f = Figure::new(
        300.0,
        260.0,
        window_scale(s),
        own.unwrap_or(tex),
        slim,
        &accent,
        cape,
        -0.6,
        0.85, // fit 0.90: the figure is fit x the render height, so anything above 1.0 clips the head and feet at the bitmap edge
        0.0,
    );
    let mut f = f;
    f.set_still(prefs.reduced || figure_still(s));
    f.wake(s.started.elapsed().as_secs_f64() * 1000.0, 0.0);
    if s.home_px.0 > 1.0 && s.home_px.1 > 1.0 {
        let now = s.started.elapsed().as_secs_f64() * 1000.0;
        f.resize(now, s.home_px.0, s.home_px.1);
    }
    s.fig = Some(f);
    u.set_home_figure_on(true);
    start_cursor_watch(s, &ui);
    // the account's own skin replaces the painted one once it is known
    if let Some(a) = active.filter(|_| !custom) {
        if !s_of(&a, "skin_url").is_empty() {
            call(
                s,
                "get_account_skin",
                vec![json!(s_of(&a, "id"))],
                |s, r| {
                    if let (Some(tex), Some(f)) = (
                        r.ok()
                            .and_then(|v| v["data"].as_str().and_then(decode_b64_png)),
                        s.fig.as_mut(),
                    ) {
                        let now = s.started.elapsed().as_secs_f64() * 1000.0;
                        f.set_skin(now, tex, false);
                        wake_fig(s);
                    }
                },
            );
        }
    }
    if prefs.skin == "flat" {
        paint_figure(s, true); // reduced motion: one still frame
        return;
    }
    start_fig_timer(s);
    paint_figure(s, true);
}

/// A picture decoded at display size (a stored cutout can be 2048 px; the window shows 300 logical).
fn flat_pixels(path: &std::path::Path, w: u32, h: u32) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    let img = image::open(path).ok()?.thumbnail(w, h).to_rgba8();
    rgba_pixels(img.as_raw(), img.width() as usize, img.height() as usize)
}

/// hero/outside_cursor.js: while the setting is on and the backend can, watch the cursor; once it has left the window the
/// figure follows it at up to 30 Hz, and inside the window the pointer events do (so only a slow watch runs there).
fn start_cursor_watch(s: &mut State, ui: &Value) {
    s.cursor = crate::hero_extra::OutsideCursor::new(ui["track_outside"] == json!(true));
    if !s.cursor.enabled() {
        return;
    }
    call(s, "get_cursor_support", vec![], |s, r| {
        s.cursor
            .set_supported(r.is_ok_and(|v| v["supported"] == json!(true)));
        if s.cursor.left() && s.route == "home" {
            s.cursor_timer.start(
                TimerMode::Repeated,
                Duration::from_millis(crate::hero_extra::WATCH_MS),
                || with(cursor_tick).unwrap_or(()),
            );
        }
    });
}

fn cursor_tick(s: &mut State) {
    if s.cursor_busy || !s.cursor.on() || s.route != "home" {
        return;
    }
    let Some(w) = s.win.upgrade() else { return };
    if !w.window().is_visible() || w.window().is_minimized() {
        return;
    }
    s.cursor_busy = true;
    call(s, "get_cursor_position", vec![], |s, r| {
        s.cursor_busy = false;
        let (Ok(p), Some(w)) = (r, s.win.upgrade()) else {
            return;
        };
        let (Some(x), Some(y)) = (p["x"].as_f64(), p["y"].as_f64()) else {
            return;
        };
        let win = w.window();
        let size = win.size();
        let ratio = f64::from(win.scale_factor());
        let pos = win.position();
        let c =
            crate::hero_extra::to_client((x, y), ratio, (f64::from(pos.x), f64::from(pos.y)), 0.0);
        let dims = (
            f64::from(size.width) / ratio,
            f64::from(size.height) / ratio,
        );
        let outside = !crate::hero_extra::inside(c, dims);
        let ms = if outside {
            crate::hero_extra::POLL_MS
        } else {
            crate::hero_extra::WATCH_MS
        };
        if outside != s.cursor_fast {
            s.cursor_fast = outside;
            s.cursor_timer
                .start(TimerMode::Repeated, Duration::from_millis(ms), || {
                    with(cursor_tick).unwrap_or(())
                });
        }
        if outside {
            // shortcut: the figure's window position is not known here, so its box is taken as the window's middle
            let rect = (dims.0 / 2.0 - 180.0, dims.1 / 2.0 - 230.0, 360.0, 460.0);
            let (yaw, pitch) = look_target(c.0, c.1, rect, dims);
            let now = ms_now(s);
            if let Some(f) = s.fig.as_mut() {
                f.look_at(now, yaw, pitch);
            }
            wake_fig(s);
        }
    });
}

fn horizon_load(s: &mut State) {
    s.home.horizon = None;
    draw_horizon(s);
    call(s, "horizon_status", vec![], |s, r| {
        s.home.horizon = Some(r);
        draw_horizon(s);
    });
}
fn draw_horizon(s: &mut State) {
    let Some(w) = s.win.upgrade() else { return };
    let u = w.global::<U4>();
    match &s.home.horizon {
        None => u.set_hz_state("loading".into()),
        Some(Err(e)) => {
            u.set_hz_state("error".into());
            u.set_hz_error_title(t("home_horizon.could_not_read_horizon").into());
            u.set_hz_error_body(e.message.clone().into());
        }
        Some(Ok(st)) => {
            let c = hm::horizon_card(st, s.home.newer.as_ref());
            if !c.body.is_empty() {
                u.set_hz_state("text".into());
                u.set_hz_text(c.body.into());
            } else {
                u.set_hz_state("ready".into());
            }
            let (bt, bk) = c.badge.unwrap_or_default();
            u.set_hz_badge(bt.into());
            u.set_hz_badge_kind(bk.into());
            u.set_hz_update_badge(c.update_badge.unwrap_or_default().into());
            u.set_hz_line(c.build_line.unwrap_or_default().into());
            u.set_hz_line2(c.update_line.or(c.newest).unwrap_or_default().into());
            u.set_hz_link(c.primary_link.unwrap_or_default().into());
            u.set_hz_check(c.check_button.unwrap_or_default().into());
        }
    }
}

fn servers_load(s: &mut State) {
    s.home.servers = None;
    draw_servers(s);
    call(s, "list_home_servers", vec![], |s, r| {
        match r {
            Ok(v) => s.home.servers = Some(v.as_array().cloned().unwrap_or_default()),
            Err(e) => {
                s.home.servers = Some(vec![]);
                toast(s, crate::overlay::Kind::Error, &e.message);
            }
        }
        draw_servers(s);
        let rows = s.home.servers.clone().unwrap_or_default();
        let last = s.home.last_ping.map(|t| t.elapsed().as_millis() as u64);
        if hm::should_ping(&rows, last.map(|_| 0).and(None), 0)
            && matches!(s.route.as_str(), "home" | "servers")
        {
            servers_ping(s);
        }
    });
}

fn servers_ping(s: &mut State) {
    if s.home.pinging || s.home.servers.as_ref().is_none_or(|r| r.is_empty()) {
        return;
    }
    s.home.pinging = true;
    draw_servers(s);
    call(s, "ping_home_servers", vec![], |s, r| {
        s.home.pinging = false;
        match r {
            Ok(v) => {
                s.home.results = v.as_object().cloned().unwrap_or_default();
                s.home.last_ping = Some(Instant::now());
            }
            Err(e) => toast(s, crate::overlay::Kind::Error, &e.message),
        }
        if matches!(s.route.as_str(), "home" | "servers") {
            draw_servers(s);
        }
    });
}

fn draw_servers(s: &mut State) {
    let Some(w) = s.win.upgrade() else { return };
    let u = w.global::<U4>();
    u.set_servers_loading(s.home.servers.is_none());
    u.set_servers_busy(s.home.pinging);
    let inst = current_instance(s);
    let cards: Vec<CardRow> = s
        .home
        .servers
        .iter()
        .flatten()
        .map(|sv| {
            let c = hm::server_card(
                sv,
                s.home.results.get(s_of(sv, "id")),
                s.home.pinging,
                inst.as_ref(),
            );
            let face = c
                .favicon
                .as_deref()
                .and_then(|f| f.strip_prefix("data:image/png;base64,"))
                .and_then(decode_b64_png);
            let (img, has) = match face {
                Some(t) => (rgba_image(&t.data, t.w, t.h), true),
                None => (Image::default(), false),
            };
            let level = c
                .latency_ms
                .map(|ms| crate::kit::signal::level(ms as f64) as i32)
                .unwrap_or(0);
            CardRow {
                id: ss(c.id),
                title: ss(c.name),
                sub: ss(match c.latency_ms {
                    Some(ms) => format!("{} · {ms} ms", c.motd),
                    None => c.motd,
                }),
                text: ss(c.count),
                state: ss(c.state),
                letter: ss(c.letter),
                face: img,
                has_face: has,
                flag: c.can_join,
                flag2: false,
                progress: 0.0,
                level,
            }
        })
        .collect();
    u.set_servers(ModelRc::new(VecModel::from(cards)));
}

fn home_launch_call(s: &mut State, id: &str, confirmed: bool, quick: Option<Value>) {
    let c = crate::kit::calls::launch_instance(id, confirmed, quick.clone());
    let id = id.to_string();
    call(s, c.name, c.args, move |s, r| match r {
        Ok(v) => {
            if let Some(m) = play::launch_notice(&v) {
                toast(s, crate::overlay::Kind::Info, &m);
            }
        }
        Err(e) => match play::launch_failure(&e.code, &e.message) {
            play::LaunchFail::Blocked => {
                let name = s
                    .home
                    .instances
                    .iter()
                    .find(|i| s_of(i, "id") == id)
                    .map(|i| s_of(i, "name").to_string())
                    .unwrap_or_else(|| t("play.this_instance"));
                let mut a = json!({"id": id});
                if let Some(q) = quick {
                    a["quick"] = q;
                }
                open_confirm(
                    s,
                    Confirm::LaunchAnyway,
                    a,
                    name,
                    e.message.clone(),
                    t("common.play"),
                    true,
                );
            }
            play::LaunchFail::Toast { message, goto } => {
                toast(s, crate::overlay::Kind::Error, &message);
                if let Some(g) = goto {
                    navigate(g);
                }
            }
        },
    });
}

/// A hero cue through the shared sound engine (it checks `ui.sound`, the volume and Lite itself).
fn u_cue(w: &AppWindow, name: &str) {
    w.global::<crate::shell::ui::Sfx>().invoke_cue(name.into());
}

pub(crate) fn home_launch() {
    with(|s| {
        if let Some(w) = s.win.upgrade() {
            u_cue(&w, "launch");
        }
        if let Some(id) = s.home.current.clone() {
            home_launch_call(s, &id, false, None);
        }
    });
}
pub(crate) fn home_stop() {
    with(|s| {
        if let Some(id) = s.home.current.clone() {
            let c = crate::kit::calls::stop_instance(&id);
            call(s, c.name, c.args, |s, r| {
                if let Err(e) = r {
                    toast(s, crate::overlay::Kind::Error, &e.message);
                }
            });
        }
    });
}
pub(crate) fn home_pick_toggle() {
    with(|s| {
        let Some(cur) = current_instance(s) else {
            return;
        };
        let rows = hm::launch_menu(&s.home.instances, &cur, s.home.quick.as_ref());
        s.home.menu = rows.clone();
        if let Some(w) = s.win.upgrade() {
            let u = w.global::<U4>();
            u.set_launch_menu_open(!u.get_launch_menu_open());
            // the highlight starts on the current instance
            u.set_launch_menu_hl(
                rows.iter()
                    .position(|r| r.checked && r.group.is_none())
                    .unwrap_or(0) as i32,
            );
            u.set_launch_menu(ModelRc::new(VecModel::from(
                rows.iter().map(menu_row).collect::<Vec<_>>(),
            )));
        }
        if s.home.quick.is_none() && hm::quick_play_ok(s_of(&cur, "mc_version"), s_of(&cur, "type"))
        {
            let id = s_of(&cur, "id").to_string();
            let [(wn, wa), (sn, sa)] = hm::quick_calls(&id);
            call(s, wn, wa, move |s, rw| {
                let worlds = rw
                    .ok()
                    .and_then(|v| v.as_array().cloned())
                    .unwrap_or_default();
                call(s, sn, sa, move |s, rs| {
                    let servers = rs
                        .ok()
                        .and_then(|v| v.as_array().cloned())
                        .unwrap_or_default();
                    s.home.quick = Some(hm::quick_lists(&worlds, &servers));
                    if let Some(cur) = current_instance(s) {
                        let rows = hm::launch_menu(&s.home.instances, &cur, s.home.quick.as_ref());
                        s.home.menu = rows.clone();
                        if let Some(w) = s.win.upgrade() {
                            w.global::<U4>()
                                .set_launch_menu(ModelRc::new(VecModel::from(
                                    rows.iter().map(menu_row).collect::<Vec<_>>(),
                                )));
                        }
                    }
                });
            });
        }
    });
}
fn menu_row(r: &hm::LaunchRow) -> crate::shell::ui::RowMenu {
    crate::shell::ui::RowMenu {
        meta: ss(&r.ver),
        inst: r.radio && r.group.is_none() && !r.ver.is_empty(),
        horizon: r.horizon_badge,
        label: ss(r.group.clone().unwrap_or_else(|| r.label.clone())),
        icon: ss(r.icon.unwrap_or("")),
        group: r.group.is_some(),
        checked: r.checked,
        disabled: r.disabled || r.action.is_none() && r.group.is_none(),
    }
}
pub(crate) fn launch_menu_chose(i: i32) {
    with(|s| launch_menu_chose_inner(s, i));
}

fn launch_menu_chose_inner(s: &mut State, i: i32) {
    {
        let Some(row) = s.home.menu.get(i as usize).cloned() else {
            return;
        };
        if let Some(w) = s.win.upgrade() {
            w.global::<U4>().set_launch_menu_open(false);
        }
        let Some(id) = s.home.current.clone() else {
            return;
        };
        match row.action {
            Some(hm::LaunchAction::Pick(pid)) => {
                s.home.current = Some(pid);
                select_current(s);
            }
            Some(hm::LaunchAction::Start(_)) => home_launch_call(s, &id, false, None),
            Some(hm::LaunchAction::Safe) => {
                call(s, "launch_safe_mode", vec![json!(id)], |s, r| {
                    if let Err(e) = r {
                        toast(s, crate::overlay::Kind::Error, &e.message);
                    }
                });
            }
            Some(a) => {
                let q = hm::quick_arg(&a);
                home_launch_call(s, &id, false, q);
            }
            None => {}
        }
    }
}

/// ArrowDown/ArrowUp move over the rows that can be chosen (wrapping), Enter chooses, Escape closes (launch.js).
pub(crate) fn launch_menu_key(key: &str) {
    with(|s| {
        let Some(w) = s.win.upgrade() else { return };
        let u = w.global::<U4>();
        let n = s.home.menu.len() as i32;
        let live = |i: i32| {
            s.home
                .menu
                .get(i as usize)
                .is_some_and(|r| r.group.is_none() && !r.disabled && r.action.is_some())
        };
        let hl = u.get_launch_menu_hl();
        match key {
            "\u{F701}" | "\u{F700}" => {
                let step = if key == "\u{F701}" { 1 } else { -1 };
                let mut i = hl;
                for _ in 0..n {
                    i = (i + step).rem_euclid(n.max(1));
                    if live(i) {
                        u.set_launch_menu_hl(i);
                        break;
                    }
                }
            }
            "\n" => {
                if live(hl) {
                    drop(u);
                    launch_menu_chose_inner(s, hl);
                }
            }
            "\u{1b}" => u.set_launch_menu_open(false),
            _ => {}
        }
    });
}

pub(crate) fn launch_menu_close() {
    with(|s| {
        if let Some(w) = s.win.upgrade() {
            w.global::<U4>().set_launch_menu_open(false);
        }
    });
}
/// Crit's rail picked an instance: it is Home's current one, and the scene switches where it stands when Home is open.
pub fn pick_instance(id: &str) {
    with(|s| {
        s.home.current = Some(id.to_string());
        if s.route == "home" {
            select_current(s);
        }
    });
}
pub(crate) fn quick_tile(i: i32) {
    with(|s| {
        let q = hm::quick_row(&s.home.instances, s.home.current.as_deref());
        let Some(inst) = q.get(i as usize).cloned() else {
            return;
        };
        let id = s_of(&inst, "id").to_string();
        s.home.current = Some(id.clone());
        select_current(s);
        let running = play::is_active(
            s.core
                .store
                .get()
                .games
                .get(&id)
                .and_then(|g| g["state"].as_str())
                .unwrap_or(""),
        );
        if !running {
            home_launch_call(s, &id, false, None);
        }
    });
}
pub(crate) fn go_new_instance() {
    navigate("#/instances?new=1");
}
pub(crate) fn go_import() {
    navigate("#/instances?import=1");
}
pub(crate) fn home_open_instance() {
    with(|s| {
        if let Some(id) = s.home.current.clone() {
            navigate(&hm::instance_href(&id, None));
        }
    });
}
pub(crate) fn home_console() {
    with(|s| {
        if let Some(id) = s.home.current.clone() {
            navigate(&hm::instance_href(&id, Some("console")));
        }
    });
}
pub(crate) fn home_repair() {
    with(|s| {
        if let Some(id) = s.home.current.clone() {
            call(s, "repair_instance", vec![json!(id)], |s, r| match r {
                Ok(_) => toast(s, crate::overlay::Kind::Info, &hm::repair_started_toast()),
                Err(e) => toast(s, crate::overlay::Kind::Error, &e.message),
            });
        }
    });
}
pub(crate) fn home_dismiss() {
    with(|s| {
        let st = s.core.store.get();
        let (_, lt) = tasks_of(s);
        let game = s
            .home
            .current
            .as_deref()
            .and_then(|id| st.games.get(id))
            .cloned();
        if let Some(p) = s.home.panel.as_mut() {
            p.dismiss(game.as_ref(), &lt);
        }
        draw_home_live(s);
    });
}
pub(crate) fn banner_open() {
    navigate("#/settings?focus=updates");
}
pub(crate) fn log_toggle() {
    with(|s| {
        s.home.log_open = !s.home.log_open;
        draw_home_static(s);
    });
}
pub(crate) fn server_join(i: i32) {
    with(|s| {
        let Some(sv) = s
            .home
            .servers
            .as_ref()
            .and_then(|r| r.get(i as usize))
            .cloned()
        else {
            return;
        };
        let Some(cur) = current_instance(s) else {
            return;
        };
        home_launch_call(
            s,
            s_of(&cur, "id"),
            false,
            Some(hm::join_arg(s_of(&sv, "id"))),
        );
    });
}
pub(crate) fn server_remove(i: i32) {
    with(|s| {
        let Some(sv) = s
            .home
            .servers
            .as_ref()
            .and_then(|r| r.get(i as usize))
            .cloned()
        else {
            return;
        };
        let (t_, b, ok) = hm::remove_server_dialog(s_of(&sv, "name"));
        open_confirm(s, Confirm::RemoveServer, sv, t_, b, ok, true);
    });
}
pub(crate) fn servers_refresh() {
    with(servers_ping);
}
pub(crate) fn servers_add() {
    with(|s| {
        let Some(w) = s.win.upgrade() else { return };
        let u = w.global::<U4>();
        set_dialog_texts(&u);
        u.set_dialog_title(t("home_servers.add_a_server_to_home").into());
        u.set_server_name("".into());
        u.set_server_address("".into());
        u.set_server_error("".into());
        u.set_server_name_label(t("common.name").into());
        u.set_server_address_label(t("home_servers.address").into());
        u.set_server_hint(t("home_servers.port_is_optional_and_defaults_to").into());
        u.set_server_save(t("home_servers.add_server").into());
        u.set_dialog("server".into());
    });
}
pub(crate) fn server_save() {
    with(|s| {
        let Some(w) = s.win.upgrade() else { return };
        let u = w.global::<U4>();
        let (n, a) = hm::add_server_call(&u.get_server_name(), &u.get_server_address());
        call(s, n, a, |s, r| {
            let Some(w) = s.win.upgrade() else { return };
            let u = w.global::<U4>();
            match r {
                Ok(rows) => {
                    u.set_dialog("none".into());
                    s.home.servers = rows.as_array().cloned();
                    draw_servers(s);
                    servers_ping(s);
                }
                Err(e) => u.set_server_error(e.message.into()),
            }
        });
    });
}
pub(crate) fn account_toggle() {
    with(|s| {
        s.home.account_open = !s.home.account_open;
        draw_account_card(s);
    });
}
pub(crate) fn account_pick(i: i32) {
    with(|s| {
        let view = s.core.store.get().accounts.clone();
        let others: Vec<Value> = view["accounts"]
            .as_array()
            .map(|l| {
                l.iter()
                    .filter(|a| a["id"] != view["active"])
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        if let Some(a) = others.get(i as usize) {
            s.home.account_open = false;
            acct_call(s, "set_active_account", s_of(a, "id"), |_| {});
        }
    });
}
pub(crate) fn account_manage() {
    navigate("#/accounts");
}
pub(crate) fn now_stop(i: i32) {
    with(|s| {
        let Some(w) = s.win.upgrade() else { return };
        let row = w.global::<U4>().get_now_rows().row_data(i as usize);
        if let Some(r) = row {
            let c = crate::kit::calls::stop_instance(&r.id);
            call(s, c.name, c.args, |_, _| {});
        }
    });
}
fn inst_at(s: &State, i: i32) -> Option<Value> {
    s.home.instances.get(i as usize).cloned()
}
pub(crate) fn inst_open(i: i32) {
    with(|s| {
        if let Some(x) = inst_at(s, i) {
            navigate(&hm::instance_href(s_of(&x, "id"), None));
        }
    });
}
pub(crate) fn inst_play(i: i32) {
    with(|s| {
        if let Some(x) = inst_at(s, i) {
            let id = s_of(&x, "id").to_string();
            let running = play::is_active(
                s.core
                    .store
                    .get()
                    .games
                    .get(&id)
                    .and_then(|g| g["state"].as_str())
                    .unwrap_or(""),
            );
            if running {
                navigate(&hm::instance_href(&id, Some("console")));
            } else {
                home_launch_call(s, &id, false, None);
            }
        }
    });
}
pub(crate) fn inst_more(i: i32) {
    with(|s| {
        if let Some(x) = inst_at(s, i) {
            // the row's menu: open, console, repair. The first entry opens the instance (a native menu popup arrives with the shell's menu host).
            let id = s_of(&x, "id").to_string();
            call(s, "repair_instance", vec![json!(id)], |s, r| match r {
                Ok(_) => toast(s, crate::overlay::Kind::Info, &hm::repair_started_toast()),
                Err(e) => toast(s, crate::overlay::Kind::Error, &e.message),
            });
        }
    });
}
pub(crate) fn inst_all() {
    navigate("#/instances");
}
pub(crate) fn hz_check() {
    with(|s| {
        call(s, "horizon_check_update", vec![], |s, r| {
            match r {
                Ok(v) => s.home.newer = Some(v),
                Err(e) => toast(s, crate::overlay::Kind::Error, &e.message),
            }
            draw_horizon(s);
        });
    });
}
pub(crate) fn hz_open() {
    navigate("#/horizon");
}
pub(crate) fn hz_retry() {
    with(horizon_load);
}
pub(crate) fn community_open() {
    with(|s| {
        let url = s.core.store.get().ui()["community_url"]
            .as_str()
            .unwrap_or("")
            .to_string();
        open_external(s, &url);
    });
}
pub(crate) fn action_tile(i: i32) {
    with(|s| match i {
        0 => navigate("#/instances?new=1"),
        1 => navigate("#/discover"),
        _ => {
            call(s, "open_folder", vec![json!("data")], |s, r| {
                if let Err(e) = r {
                    toast(s, crate::overlay::Kind::Error, &e.message);
                }
            });
        }
    });
}

/// A `task` event of the store: the Microsoft dialog follows its login task's progress.
pub fn task_event(task: &Value) {
    with(|s| ms_task_event(s, task));
}

// =================================================================================================== wizard

/// The boot's `get_onboarding` answer: open the setup over Home when it says so.
pub fn onboarding(ob: Option<Value>) {
    with(|s| {
        let Some(ob) = ob else { return };
        if !wz::should_open(&Ok(ob.clone())) {
            return;
        }
        let w = wz::Wizard::new(&ob);
        let Some(win) = s.win.upgrade() else { return };
        let u = win.global::<U4>();
        set_dialog_texts(&u);
        u.set_wz_label(w.dialog_label().into());
        u.set_wz_setup(t("wizard_index.setup").to_uppercase().into());
        u.set_wz_skip(t("wizard_index.skip_setup").into());
        u.set_wz_back(t("wizard_index.back").into());
        s.wizard = Some(w);
        u.set_dialog("wizard".into());
        wizard_enter(s);
    });
}

fn wizard_skip(s: &mut State) {
    let Some(w) = s.wizard.as_mut() else { return };
    let (n, a) = w.skip_call();
    call(s, n, a, |s, r| match r {
        Err(e) => toast(s, crate::overlay::Kind::Error, &e.message),
        Ok(_) => {
            if let Some(w) = s.wizard.as_mut() {
                let (_, msg) = w.skipped();
                toast(s, crate::overlay::Kind::Info, &msg);
            }
            s.wizard = None;
            if let Some(win) = s.win.upgrade() {
                win.global::<U4>().set_dialog("none".into());
            }
            refresh_route(s);
        }
    });
}

fn refresh_route(s: &mut State) {
    let r = std::mem::take(&mut s.route);
    let q = std::mem::take(&mut s.query);
    let _ = (r.clone(), q.clone());
    s.route = String::new();
    // re-open the page that is showing
    let (route, query) = (r, q);
    let w = s.win.clone();
    let _ = slint::invoke_from_event_loop(move || {
        let _ = w;
        navigated(&route, &query);
    });
}

fn wizard_enter(s: &mut State) {
    let Some(w) = s.wizard.as_ref() else { return };
    let step = w.step.clone();
    s.wz_error = None;
    s.wz_busy = false;
    match step.as_str() {
        "folder" => {
            call(s, "get_data_folder", vec![], |s, r| {
                s.wz_folder = r.ok();
                wizard_draw(s);
            });
        }
        "import" => {
            s.wz_import = None;
            call(s, "list_import_sources", vec![], |s, r| {
                s.wz_import = Some(r);
                wizard_draw(s);
            });
        }
        "instance" => {
            s.wz_instances = None;
            call(s, "list_instances", vec![], |s, r| {
                s.wz_instances =
                    Some(r.map(|v| v["instances"].as_array().cloned().unwrap_or_default()));
                wizard_draw(s);
            });
        }
        "done" => {
            call(s, "get_data_folder", vec![], |s, r| {
                s.wz_folder = r.ok();
                wizard_draw(s);
            });
        }
        _ => {}
    }
    wizard_draw(s);
}

fn footer_to(u: &U4<'_>, f: &wz::Footer) {
    u.set_wz_back_on(f.back);
    u.set_wz_primary_hidden(f.primary.is_none());
    if let Some(p) = &f.primary {
        u.set_wz_primary(p.label.clone().into());
        u.set_wz_primary_on(!p.disabled);
        u.set_wz_primary_busy(p.busy);
    }
    u.set_wz_extra(
        f.extra
            .as_ref()
            .map(|e| e.0.clone())
            .unwrap_or_default()
            .into(),
    );
}

fn wizard_draw(s: &mut State) {
    let (Some(win), Some(w)) = (s.win.upgrade(), s.wizard.as_ref()) else {
        return;
    };
    let u = win.global::<U4>();
    u.set_wz_step(w.step.clone().into());
    u.set_wz_index(w.index() as i32);
    u.set_wz_count(w.order.len() as i32);
    u.set_wz_progress(w.progress_label().into());
    let mut footer = w.footer();
    let st = s.core.store.get();
    let (title, text): (String, String) = match w.step.as_str() {
        "welcome" => {
            u.set_wz_points(ModelRc::new(VecModel::from(
                wz::welcome_points()
                    .into_iter()
                    .map(|(i, a, b)| ChoiceRow {
                        id: ss(""),
                        icon: ss(i),
                        title: ss(a),
                        text: ss(b),
                    })
                    .collect::<Vec<_>>(),
            )));
            (
                t("wizard_welcome.welcome_to_vortexmc"),
                t("wizard_welcome.five_quick_steps_and_you_can"),
            )
        }
        "look" => {
            u.set_wz_themes(ModelRc::new(VecModel::from(
                wz::theme_cards()
                    .into_iter()
                    .map(|(id, n)| ChoiceRow {
                        id: ss(id),
                        icon: ss(""),
                        title: ss(n),
                        text: ss(""),
                    })
                    .collect::<Vec<_>>(),
            )));
            u.set_wz_theme(s.wz_theme as i32);
            let accent = wz::ACCENTS
                .get(s.wz_accent)
                .map_or("#f7a830".to_string(), |c| c.to_string());
            let hex = |h: &str| {
                let v = u32::from_str_radix(h.trim_start_matches('#'), 16).unwrap_or(0x808080);
                slint::Color::from_rgb_u8((v >> 16) as u8, (v >> 8) as u8, v as u8)
            };
            let mut cols = vec![];
            for (id, _) in wz::theme_cards() {
                let look = serde_json::json!({"theme": id, "accent": accent, "colors": {}});
                let (bg, surface, ac) = crate::audit::look_swatch(&look);
                cols.extend([hex(&bg), hex(&surface), hex(&ac)]);
            }
            u.set_wz_colors(ModelRc::new(VecModel::from(cols)));
            u.set_wz_accent_colors(ModelRc::new(VecModel::from(
                wz::ACCENTS.iter().map(|c| hex(c)).collect::<Vec<_>>(),
            )));
            u.set_wz_accent_hex(accent.clone().into());
            u.set_wz_accents(strs(wz::ACCENTS.iter().map(|c| c.to_string()).collect()));
            u.set_wz_accent(s.wz_accent as i32);
            u.set_wz_accent_label(t("wizard_look.accent_color").into());
            (
                t("wizard_look.choose_a_look"),
                t("wizard_look.pick_a_theme_and_an_accent"),
            )
        }
        "folder" => {
            let view = s.wz_folder.clone().unwrap_or(Value::Null);
            footer = wz::folder_footer(&view, w.index() == 0);
            u.set_wz_folder_path(s_of(&view, "path").into());
            u.set_wz_folder_label(
                t(if view["is_default"].as_bool() == Some(true) {
                    "datafolder.current_folder_default"
                } else {
                    "datafolder.current_folder"
                })
                .into(),
            );
            u.set_wz_folder_choose(t("datafolder.choose_another_folder").into());
            u.set_wz_folder_open(t("common.open").into());
            u.set_wz_folder_default(t("datafolder.use_the_default").into());
            u.set_wz_folder_default_on(
                !(view["is_default"].as_bool() == Some(true) && view["pending"].is_null()),
            );
            u.set_wz_folder_warn(
                if view["pending"].is_string() {
                    t("datafolder.restart_to_use_the_new_folder")
                } else {
                    String::new()
                }
                .into(),
            );
            (
                t("wizard_folder.where_should_files_go"),
                t("wizard_folder.game_files_instances_worlds_and_backups"),
            )
        }
        "profile" => {
            match wz::profile_step(&st.accounts) {
                wz::ProfileStep::Have { name } => {
                    u.set_wz_have(true);
                    u.set_wz_have_name(name.into());
                    u.set_wz_have_text(t("common.ready_to_play").into());
                }
                wz::ProfileStep::Form => {
                    u.set_wz_have(false);
                    u.set_wz_name_label(t("wizard_profile.player_name").into());
                    u.set_wz_name_hint(wz::profile_hint().into());
                    footer.primary = Some(wz::Primary {
                        label: t("wizard_profile.create_profile"),
                        icon: None,
                        disabled: s.wz_busy,
                        busy: s.wz_busy,
                        action: wz::Action::CreateProfile,
                    });
                }
            }
            u.set_wz_name_error(
                s.wz_error
                    .as_ref()
                    .map(|e| e.1.clone())
                    .unwrap_or_default()
                    .into(),
            );
            (
                t("wizard_profile.who_is_playing"),
                t("wizard_profile.an_offline_profile_is_just_a"),
            )
        }
        "import" => {
            u.set_wz_import_button(t("wizard_import.import_instances").into());
            match &s.wz_import {
                None => u.set_wz_import_state("loading".into()),
                Some(r) => match wz::import_step(r) {
                    wz::ImportStep::Found { title, launchers } => {
                        u.set_wz_import_state("found".into());
                        u.set_wz_import_title(title.into());
                        u.set_wz_import_text(launchers.into());
                    }
                    wz::ImportStep::Nothing(m) => {
                        u.set_wz_import_state("nothing".into());
                        u.set_wz_import_title("".into());
                        u.set_wz_import_text(m.into());
                    }
                    wz::ImportStep::Failed { title, body } => {
                        u.set_wz_import_state("failed".into());
                        u.set_wz_error_title(title.into());
                        u.set_wz_error_body(body.into());
                    }
                },
            }
            (
                t("wizard_import.bring_your_instances"),
                t("wizard_import.copied_never_changed"),
            )
        }
        "instance" => {
            u.set_wz_types(ModelRc::new(VecModel::from(
                wz::instance_type_cards()
                    .into_iter()
                    .map(|(id, ic, a, b)| ChoiceRow {
                        id: ss(id),
                        icon: ss(ic),
                        title: ss(a),
                        text: ss(b),
                    })
                    .collect::<Vec<_>>(),
            )));
            u.set_wz_type(s.wz_type as i32);
            u.set_wz_type_label(t("wizard_instance.instance_type").into());
            u.set_wz_iname_label(t("wizard_instance.name_optional").into());
            u.set_wz_iname_placeholder(t("wizard_instance.uses_the_version_if_left_empty").into());
            match &s.wz_instances {
                None => u.set_wz_inst_state("loading".into()),
                Some(Err(e)) => {
                    u.set_wz_inst_state("failed".into());
                    u.set_wz_error_title(t("wizard_instance.could_not_read_your_instances").into());
                    u.set_wz_error_body(e.message.clone().into());
                    footer = wz::Footer {
                        back: footer.back,
                        primary: Some(wz::Primary {
                            label: t("wizard_instance.skip_for_now"),
                            icon: None,
                            disabled: false,
                            busy: false,
                            action: wz::Action::Next,
                        }),
                        extra: None,
                    };
                }
                Some(Ok(list)) => match wz::instance_step(w.made.as_ref(), list) {
                    wz::InstanceStep::Done { name, text } => {
                        u.set_wz_inst_state("done".into());
                        u.set_wz_inst_name(name.into());
                        u.set_wz_inst_text(text.into());
                        footer = wz::Footer {
                            back: footer.back,
                            primary: Some(wz::Primary {
                                label: t("common.continue"),
                                icon: None,
                                disabled: false,
                                busy: false,
                                action: wz::Action::Next,
                            }),
                            extra: None,
                        };
                    }
                    wz::InstanceStep::Form => {
                        u.set_wz_inst_state("form".into());
                        let mut f = wz::creating_footer(s.wz_busy);
                        f.back = footer.back;
                        footer = f;
                        let (a, b) = s.wz_error.clone().unwrap_or_default();
                        u.set_wz_error_title(a.into());
                        u.set_wz_error_body(b.into());
                    }
                },
            }
            (
                t("wizard_instance.make_your_first_instance"),
                t("wizard_instance.an_instance_is_one_copy_of"),
            )
        }
        "done" => {
            let ui = st.ui();
            let look = look_name(ui);
            let acct = acc::active_account(&st.accounts);
            let folder = s.wz_folder.clone().map(Ok);
            let rows = wz::done_rows(look.as_deref(), acct, w.made.as_ref(), folder.as_ref());
            u.set_wz_rows(ModelRc::new(VecModel::from(
                rows.into_iter()
                    .map(|(k, v)| KV { k: ss(k), v: ss(v) })
                    .collect::<Vec<_>>(),
            )));
            (
                t("wizard_done.you_are_all_set"),
                t("wizard_done.setup_can_be_run_again_any"),
            )
        }
        _ => (String::new(), String::new()),
    };
    u.set_wz_title(title.into());
    u.set_wz_text(text.into());
    footer_to(&u, &footer);
}

fn look_name(ui: &Value) -> Option<String> {
    let id = ui["theme_id"].as_str().unwrap_or("");
    wz::theme_cards()
        .into_iter()
        .find(|(i, _)| *i == id)
        .map(|(_, n)| n)
}

pub(crate) fn wz_back() {
    with(|s| {
        if let Some(w) = s.wizard.as_mut() {
            if let Some((n, a)) = w.back() {
                call(s, n, a, |_, _| {});
                wizard_enter(s);
            }
        }
    });
}

fn wizard_next(s: &mut State) {
    if let Some(w) = s.wizard.as_mut() {
        if let Some((n, a)) = w.next() {
            call(s, n, a, |_, _| {});
            wizard_enter(s);
        }
    }
}

fn wizard_finish(s: &mut State, target: String) {
    let Some(w) = s.wizard.as_ref() else { return };
    let (n, a) = w.finish_call();
    call(s, n, a, move |s, r| match r {
        Err(e) => toast(s, crate::overlay::Kind::Error, &e.message),
        Ok(_) => {
            if let Some(w) = s.wizard.as_mut() {
                w.finished(&target);
            }
            s.wizard = None;
            if let Some(win) = s.win.upgrade() {
                win.global::<U4>().set_dialog("none".into());
            }
            navigate(&format!("#{target}"));
        }
    });
}

pub(crate) fn wz_primary() {
    with(|s| {
        let Some(w) = s.wizard.as_ref() else { return };
        let step = w.step.clone();
        let folder_pending = s
            .wz_folder
            .as_ref()
            .is_some_and(|v| v["pending"].is_string());
        let have = wz::profile_step(&s.core.store.get().accounts);
        let made = s.wizard.as_ref().and_then(|w| w.made.clone());
        let has_instance =
            matches!(&s.wz_instances, Some(Ok(l)) if !l.is_empty()) || made.is_some();
        match step.as_str() {
            "folder" if folder_pending => {
                let [(a, aa), (b, ba)] = wz::folder_restart_calls();
                call(s, a, aa, move |s, _| {
                    call(s, b, ba, |s, r| {
                        if let Err(e) = r {
                            toast(s, crate::overlay::Kind::Error, &e.message);
                        }
                    });
                });
            }
            "profile" if have == wz::ProfileStep::Form => wz_name_submit_inner(s),
            "instance" if !has_instance && s.wz_instances.as_ref().is_some_and(|r| r.is_ok()) => {
                create_instance(s)
            }
            "done" => {
                let target = "/".to_string();
                wizard_finish(s, target);
            }
            _ => wizard_next(s),
        }
    });
}
pub(crate) fn wz_extra() {
    with(|s| {
        let step = s
            .wizard
            .as_ref()
            .map(|w| w.step.clone())
            .unwrap_or_default();
        if step == "done" {
            if let Some(m) = s.wizard.as_ref().and_then(|w| w.made.clone()) {
                wizard_finish(
                    s,
                    format!("/instance?id={}", acc::encode_component(s_of(&m, "id"))),
                );
            }
        } else {
            wizard_next(s); // "Skip for now"
        }
    });
}
pub(crate) fn wz_skip() {
    with(wizard_skip);
}
pub(crate) fn wz_theme_chose(i: i32) {
    with(|s| {
        s.wz_theme = i as usize;
        if let Some((id, _)) = wz::theme_cards().get(i as usize) {
            commit_look(s, wz::theme_patch(id));
        }
        wizard_draw(s);
    });
}
pub(crate) fn wz_accent_chose(i: i32) {
    with(|s| {
        s.wz_accent = i as usize;
        if let Some(c) = wz::ACCENTS.get(i as usize) {
            commit_look(s, wz::accent_patch(c));
        }
        wizard_draw(s);
    });
}
/// The window behind the setup changes as you click: the same `set_config` of the appearance commit as Settings.
fn commit_look(s: &mut State, patch: serde_json::Map<String, Value>) {
    call(s, "set_config", vec![json!({"ui": patch})], |s, r| {
        if let Ok(cfg) = r {
            s.core.adopt_config(cfg);
        }
    });
}
pub(crate) fn wz_type_chose(i: i32) {
    with(|s| {
        s.wz_type = i as usize;
        s.wz_error = None;
        wizard_draw(s);
    });
}
pub(crate) fn wz_folder_choose() {
    with(|s| {
        call(s, "choose_data_folder", vec![], |s, r| {
            match r {
                Ok(v) => s.wz_folder = Some(v),
                Err(e) => toast(s, crate::overlay::Kind::Error, &e.message),
            }
            wizard_draw(s);
        });
    });
}
pub(crate) fn wz_folder_open() {
    with(|s| {
        call(s, "open_folder", vec![json!("data")], |_, _| {});
    });
}
pub(crate) fn wz_folder_default() {
    with(|s| {
        call(s, "reset_data_folder", vec![], |s, r| {
            match r {
                Ok(v) => s.wz_folder = Some(v),
                Err(e) => toast(s, crate::overlay::Kind::Error, &e.message),
            }
            wizard_draw(s);
        });
    });
}
pub(crate) fn wz_import() {
    navigate("#/instances?import=1");
}
pub(crate) fn wz_name_submit() {
    with(wz_name_submit_inner);
}
fn wz_name_submit_inner(s: &mut State) {
    let Some(win) = s.win.upgrade() else { return };
    match wz::profile_submit(&win.global::<U4>().get_wz_name()) {
        Err(e) => {
            s.wz_error = Some((String::new(), e));
            wizard_draw(s);
        }
        Ok((n, a)) => {
            s.wz_error = None;
            s.wz_busy = true;
            wizard_draw(s);
            call(s, n, a, |s, r| {
                s.wz_busy = false;
                match r {
                    Ok(v) => {
                        set_accounts(s, v);
                        wizard_next(s);
                    }
                    Err(e) => {
                        s.wz_error = Some((String::new(), e.message));
                        wizard_draw(s);
                    }
                }
            });
        }
    }
}

fn create_instance(s: &mut State) {
    let Some(win) = s.win.upgrade() else { return };
    let kind = wz::INSTANCE_TYPES[s.wz_type.min(3)];
    let name = win.global::<U4>().get_wz_iname().to_string();
    s.wz_busy = true;
    s.wz_error = None;
    wizard_draw(s);
    let finish = move |s: &mut State, r: Result<Value, ApiError>| match r {
        Ok(v) => {
            s.wz_busy = false;
            if let Some(w) = s.wizard.as_mut() {
                w.made = Some(wz::made_instance(kind, &v));
            }
            wizard_next(s);
        }
        Err(e) => {
            s.wz_busy = false;
            s.wz_error = Some(wz::create_error(&e));
            wizard_draw(s);
        }
    };
    if kind == "horizon" {
        let (n, a) = wz::create_call(kind, &name, "");
        call(s, n, a, finish);
        return;
    }
    call(s, "list_versions", vec![json!(false)], move |s, rv| {
        let versions = match rv {
            Ok(v) => v,
            Err(e) => return finish(s, Err(e)),
        };
        let go = move |s: &mut State, games: Value| match wz::pick_version(kind, &versions, &games)
        {
            Err(m) => finish(
                s,
                Err(ApiError {
                    code: "error".into(),
                    message: m,
                    details: json!({}),
                }),
            ),
            Ok(mc) => {
                let (n, a) = wz::create_call(kind, &name, &mc);
                call(s, n, a, finish);
            }
        };
        if kind == "vanilla" {
            go(s, Value::Null);
        } else {
            call(
                s,
                "list_loader_games",
                vec![json!("fabric"), json!(false)],
                move |s, rg| match rg {
                    Ok(g) => go(s, g),
                    Err(e) => {
                        s.wz_busy = false;
                        s.wz_error = Some(wz::create_error(&e));
                        wizard_draw(s);
                    }
                },
            );
        }
    });
}

fn install_icons(win: &AppWindow) {
    use crate::shell::ui::IconSet;
    fn img(svg: Option<String>) -> Image {
        svg.and_then(|s| Image::load_from_svg_data(s.as_bytes()).ok())
            .unwrap_or_default()
    }
    let icons = win.global::<IconSet>();
    icons.on_icon(|name: SharedString, size: f32| {
        let px = if size <= 18.0 {
            16
        } else if size <= 22.0 {
            20
        } else {
            24
        };
        img(crate::icons::svg(&name, px, "#000000"))
    });
    icons.on_coloured(|n: SharedString| crate::icons::has_prism_colour(&n));
    icons.on_icon_colour(|name: SharedString, size: f32| {
        img(crate::icons::prism_svg(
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
    icons.on_block(|key: SharedString, size: f32| crate::icons::block_image(&key, size));
    icons.on_glyph(|id: SharedString, _: f32| img(Some(crate::icons::glyph_svg(&id, "#000000"))));
    icons.on_ring(|p: f32, size: f32| {
        let c = 2.0 * std::f32::consts::PI * 16.0;
        let off = c * (1.0 - p.clamp(0.0, 1.0));
        img(Some(format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{size}\" height=\"{size}\" viewBox=\"0 0 40 40\"><circle cx=\"20\" cy=\"20\" r=\"16\" fill=\"none\" stroke=\"#000\" stroke-width=\"4\" stroke-linecap=\"round\" stroke-dasharray=\"{c}\" stroke-dashoffset=\"{off}\" transform=\"rotate(-90 20 20)\"/></svg>")))
    });
}

fn wire(u: &U4<'_>) {
    u.on_scroll_pulse(|| {
        with(|s| s.scroll_at = Some(Instant::now()));
    });
    u.on_acct_use(|id| acct_use(id.to_string()));
    u.on_acct_again(|id| acct_again(id.to_string()));
    u.on_acct_out(|id| acct_out(id.to_string()));
    u.on_acct_remove(|id| acct_remove(id.to_string()));
    u.on_acct_skin(|id| acct_skin(id.to_string()));
    u.on_ms_sign_in(ms_sign_in);
    u.on_ely_sign_in(ely_sign_in);
    u.on_offline_add_clicked(|n| offline_add(n.to_string()));
    u.on_confirm_yes(confirm_yes);
    u.on_dialog_close(dialog_close);
    u.on_ms_open(ms_open);
    u.on_ms_copy(ms_copy);
    u.on_ms_again(ms_again);
    u.on_ely_submit_clicked(ely_submit_clicked);
    u.on_skin_variant(skin_variant);
    u.on_skin_choose_clicked(skin_choose);
    u.on_skin_discard_clicked(skin_discard);
    u.on_skin_reset_clicked(skin_reset);
    u.on_skin_apply_clicked(skin_apply);
    u.on_skin_open_clicked(skin_open);
    u.on_skin_refresh_clicked(skin_refresh);
    u.on_figure_down(figure_down);
    u.on_figure_move(figure_move);
    u.on_figure_up(figure_up);
    u.on_figure_click(figure_click);
    u.on_figure_double(figure_double);
    u.on_figure_key(|k| figure_key(k.to_string()));
    u.on_figure_size(figure_size);
    u.on_lib_tab_chose(lib_tab_chose);
    u.on_lib_view_chose(lib_view_chose);
    u.on_lib_source_chose(lib_source_chose);
    u.on_lib_search_edited(|q| lib_search_edited(q.to_string()));
    u.on_lib_order_chose(|i| {
        with(|s| {
            if let Some(o) = sk::ORDERS.get(i as usize) {
                s.lib.order = o.0.into();
                lib_load(s, true);
            }
        });
    });
    u.on_lib_card_use(lib_card_use);
    u.on_lib_card_side(lib_card_side);
    u.on_lib_new_skin(lib_new_skin);
    u.on_lib_more_clicked(lib_more);
    u.on_lib_retry_clicked(lib_retry);
    u.on_home_launch(home_launch);
    u.on_home_stop(home_stop);
    u.on_home_pick_toggle(home_pick_toggle);
    u.on_launch_menu_chose(launch_menu_chose);
    u.on_launch_menu_close(launch_menu_close);
    u.on_launch_menu_key(|k| launch_menu_key(k.as_str()));
    u.on_quick_tile(quick_tile);
    u.on_quick_add(go_new_instance);
    u.on_first_new(go_new_instance);
    u.on_first_import(go_import);
    u.on_home_open_instance(home_open_instance);
    u.on_home_console(home_console);
    u.on_home_repair(home_repair);
    u.on_home_dismiss(home_dismiss);
    u.on_notice_dismiss_clicked(dismiss_instance_notice);
    u.on_notice_snooze_clicked(snooze_instance_notice);
    u.on_notice_folder_clicked(open_instance_notice_folder);
    u.on_notice_retry_clicked(|| {
        with(|s| load_home_instances(s, true));
    });
    u.on_banner_open(banner_open);
    u.on_home_art_size(home_art_size);
    u.on_mods_action(mods_action);
    u.on_mods_open(mods_open);
    u.on_home_recent(home_recent);
    u.on_log_toggle_clicked(log_toggle);
    u.on_server_join(server_join);
    u.on_server_remove(server_remove);
    u.on_servers_refresh_clicked(servers_refresh);
    u.on_servers_add_clicked(servers_add);
    u.on_server_save_clicked(server_save);
    u.on_account_toggle(account_toggle);
    u.on_account_pick(account_pick);
    u.on_account_manage_clicked(account_manage);
    u.on_nametag_clicked(|| navigate("#/skin"));
    u.on_now_stop(now_stop);
    u.on_inst_open(inst_open);
    u.on_inst_play(inst_play);
    u.on_inst_more(inst_more);
    u.on_inst_new(go_new_instance);
    u.on_inst_all_clicked(inst_all);
    u.on_hz_check_clicked(hz_check);
    u.on_hz_open(hz_open);
    u.on_hz_retry(hz_retry);
    u.on_community_open(community_open);
    u.on_action_tile(action_tile);
    u.on_wz_back_clicked(wz_back);
    u.on_wz_primary_clicked(wz_primary);
    u.on_wz_extra_clicked(wz_extra);
    u.on_wz_skip_clicked(wz_skip);
    u.on_wz_theme_chose(wz_theme_chose);
    u.on_wz_accent_chose(wz_accent_chose);
    u.on_wz_folder_choose_clicked(wz_folder_choose);
    u.on_wz_folder_open_clicked(wz_folder_open);
    u.on_wz_folder_default_clicked(wz_folder_default);
    u.on_wz_type_chose(wz_type_chose);
    u.on_wz_import_clicked(wz_import);
    u.on_wz_name_submit(wz_name_submit);
}

/// Hooks for the headless tests (tests/u4.rs): no event loop runs there, so calls run inline and events are fed by hand.
pub mod testing {
    use super::*;
    pub fn sync_calls(on: bool) {
        with(|s| s.sync = on);
    }
    pub fn navigate(route: &str, query: &[(&str, &str)]) {
        navigated(
            route,
            &query
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        );
    }
    pub fn login_event(e: &Value) {
        with(|s| on_login_event(s, e));
    }
    pub fn task_event(t: &Value) {
        super::task_event(t);
    }
    pub fn store_changed() {
        with(super::store_changed);
    }
    pub fn take_navigations() -> Vec<String> {
        NAV_LOG.with(|l| std::mem::take(&mut *l.borrow_mut()))
    }
    /// One animation frame of the visible figure; returns its pixel size (0, 0 when none).
    pub fn frame() -> (usize, usize) {
        with(|s| {
            paint_figure(s, true);
            s.fig.as_ref().map(|f| f.size()).unwrap_or((0, 0))
        })
        .unwrap_or((0, 0))
    }
    pub fn figure_bytes() -> usize {
        with(|s| s.fig.as_ref().map(|f| f.buffer_bytes()).unwrap_or(0)).unwrap_or(0)
    }
    pub fn onboarding(ob: Value) {
        super::onboarding(Some(ob));
    }
    pub fn ms_countdown_tick() {
        with(draw_ms);
    }
}
