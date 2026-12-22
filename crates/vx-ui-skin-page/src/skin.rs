//! Skin page wiring: account and profile, catalog, saved skins, capes, and the live figure.
//! Request rules and the view model live in vx_ui_skin; this file only moves them onto SkinState.
use super::model;
use super::route::RouteDispatch;
use super::tour;
use serde_json::Value;
use slint::{ComponentHandle, SharedString, Timer, TimerMode};
use std::cell::{Cell, RefCell};
use std::sync::mpsc::{channel, Sender};
use std::time::{Duration, Instant};
use vx_ui_accounts::header::Latest;
use vx_ui_accounts::seen::{classify, seen_of, Change, Seen};
use vx_ui_bridge::{ApiError, Bridge};
use vx_ui_skin::content::Kind;
use vx_ui_skin::page::{spawn_intent, tidy_error, Card, IdlePreview, Intent, Model, View};
use vx_ui_skin::upload::{self, PickedSkin};
use vx_ui_skin::{decode_png_b64, Job};

mod apply;
mod capes;
mod catalog;
mod dressing;
#[cfg(test)]
mod model_tests;
mod pictures;

/// Tour only: the bundled skin of the tour account, used as the pending file.
const TOUR_PENDING_SKIN: &[u8] = include_bytes!("../../vx-ui-skin/fixtures/skin-endman.png");
use vx_ui_slint::{AppWindow, Nav, SkinState, World};

/// Accent used to rim-light the figure; matches Tokens.accent.
const ACCENT: &str = "#FFBC79";
/// Figure size in logical pixels; matches the figure frame in skin/figure.slint (460x760, the figure frame).
const FIGURE_W: f64 = 460.0;
const FIGURE_H: f64 = 760.0;
const FRAME: Duration = Duration::from_millis(16);

thread_local! {
    static MODEL: RefCell<Model> = RefCell::new(Model::new());
    static FIGURE: RefCell<Option<IdlePreview>> = const { RefCell::new(None) };
    static PROFILE: Cell<&'static str> = const { Cell::new("loading") };
    /// Bumped by each fresh load; replies from an older load are dropped.
    static GENERATION: Cell<u64> = const { Cell::new(0) };
    static BUSY: Cell<bool> = const { Cell::new(false) };
    static TIMER: RefCell<Option<Timer>> = const { RefCell::new(None) };
    /// Set when a tour fixture replaces the page; start-up replies must not overwrite it.
    static FIXTURE: Cell<bool> = const { Cell::new(false) };
    static CLOCK: Instant = Instant::now();
    /// The PNG chosen with Choose PNG; Apply uploads it. None when nothing is chosen.
    static PENDING: RefCell<Option<PickedSkin>> = const { RefCell::new(None) };
    static FILE_ERROR: RefCell<String> = const { RefCell::new(String::new()) };
    /// True while the file dialog is open, so a second click does not open another.
    static PICKING: Cell<bool> = const { Cell::new(false) };
}

fn now_ms() -> f64 {
    CLOCK.with(|c| c.elapsed().as_secs_f64() * 1000.0)
}

fn generation() -> u64 {
    GENERATION.with(Cell::get)
}

fn bump_generation() -> u64 {
    pictures::reset();
    GENERATION.with(|g| {
        g.set(g.get() + 1);
        g.get()
    })
}

/// True when the catalog has nothing to show yet: the first load has not come back, or it failed.
fn needs_load(m: &Model) -> bool {
    m.state() == "error" || (m.loading && m.cards.is_empty())
}

fn profile_text(state: &'static str) -> (&'static str, &'static str) {
    match state {
        "ready" => ("ready", ""),
        "none" => ("empty", "No skin set on this account"),
        "empty" => ("empty", "Add an account to see your skin"),
        "error" => ("error", "Could not load the skin profile"),
        _ => ("loading", "Loading skin profile…"),
    }
}

/// Pushes the page model onto SkinState. Runs on the UI thread only.
fn show(ui: &AppWindow) {
    let s = ui.global::<SkinState>();
    MODEL.with(|m| {
        let m = m.borrow();
        let cards = m.visible_cards();
        s.set_source(m.source.as_str().into());
        s.set_player_name(m.player_name.as_str().into());
        s.set_arm_model(m.arm_model.as_str().into());
        s.set_look_line(m.look_line().into());
        s.set_account_ready(m.account_id.is_some());
        s.set_busy(BUSY.with(Cell::get));
        s.set_has_more(m.can_load_more());
        s.set_loading_more(m.more_loading);
        s.set_content_state(m.state().into());
        s.set_status(m.status_message().unwrap_or_default().into());
        s.set_card_names(model(
            cards
                .iter()
                .map(|c| SharedString::from(c.name.as_str()))
                .collect(),
        ));
        s.set_card_saved(model(cards.iter().map(|c| c.saved).collect()));
        s.set_card_active(model(cards.iter().map(|c| c.active).collect()));
        s.set_card_meta(model(
            cards
                .iter()
                .map(|c| {
                    SharedString::from(if c.variant == "slim" {
                        "Slim arms"
                    } else {
                        "Classic arms"
                    })
                })
                .collect(),
        ));
        let (images, failed) = pictures::bind(&cards);
        s.set_card_images(images);
        s.set_card_failed(failed);
        let capes = m.visible_capes();
        s.set_cape_names(model(
            capes
                .iter()
                .map(|c| SharedString::from(c.name.as_str()))
                .collect(),
        ));
        s.set_cape_saved(model(capes.iter().map(|c| c.saved).collect()));
        s.set_cape_active(model(capes.iter().map(|c| c.active).collect()));
        s.set_cape_images(capes::cape_images(&capes));
        s.set_cape_none_active(m.active_cape.is_none());
        s.set_cape_loading(m.capes_loading);
        let (profile, message) = profile_text(PROFILE.with(Cell::get));
        s.set_profile_state(profile.into());
        s.set_profile_message(message.into());
        s.set_has_preview(FIGURE.with(|f| f.borrow().is_some()));
        s.set_has_custom(PENDING.with(|p| p.borrow().is_some()));
        s.set_custom_name(
            PENDING
                .with(|p| p.borrow().as_ref().map(|c| c.name.clone()))
                .unwrap_or_default()
                .into(),
        );
        s.set_file_error(FILE_ERROR.with(|e| e.borrow().clone()).into());
    });
    dressing::push(ui);
}

/// Starts a fresh load of the current tab. Older replies are ignored from now on.
fn reload(ui: &AppWindow, bridge: &Bridge) {
    catalog::stop_search();
    let (kind, intent) = MODEL.with(|m| {
        let mut m = m.borrow_mut();
        m.restart();
        m.content_call()
    });
    show(ui);
    fetch(ui, bridge, intent, kind, bump_generation());
}

/// Requests one browser page and stores the reply if no newer load has started. A catalog page that adds nothing
/// fetches the next one (see `Model::accept_content`); a failed further page keeps the cards and shows its error.
fn fetch(ui: &AppWindow, bridge: &Bridge, intent: Intent, kind: Kind, gen: u64) {
    let b = bridge.clone();
    spawn_intent(bridge, ui.as_weak(), intent, move |ui, result| {
        if generation() != gen {
            return;
        }
        BUSY.with(|busy| busy.set(false));
        let mut failure = None;
        let next = MODEL.with(|m| {
            let mut m = m.borrow_mut();
            match result {
                Ok(value) => {
                    let fresh = m.cards.is_empty();
                    let next = m.accept_content(kind, &value);
                    if fresh {
                        pictures::prune(&m);
                    }
                    next
                }
                Err(e) if m.cards.is_empty() => {
                    m.accept_error(e.message);
                    None
                }
                Err(e) => {
                    m.accept_more_error();
                    failure = Some(e.message);
                    None
                }
            }
        });
        if let Some(message) = failure {
            fail_with(message);
        }
        capes::mark_favourites();
        show(&ui);
        pictures::request_all(&ui, &b);
        if let Some(intent) = next {
            fetch(&ui, &b, intent, kind, gen);
        }
    });
}

/// The newest account and profile load. A reply from an older load is dropped, so a slow profile of an account
/// that is no longer active cannot overwrite the one shown now.
static PROFILE_LATEST: Latest = Latest::new();

/// The account the page shows right now, or None when nobody is active.
fn current_account() -> Option<String> {
    MODEL.with(|m| m.borrow().account_id.clone())
}

/// True while `account` is still the active one, so a reply for a changed account only tidies up, never shows.
fn still_on(account: &Option<String>) -> bool {
    current_account() == *account
}

/// Reads the account list and loads the active account's profile and figure. Takes the newest load token.
fn load_account(ui: &AppWindow, bridge: &Bridge) {
    let token = PROFILE_LATEST.begin();
    let b = bridge.clone();
    let intent = Intent {
        method: "list_accounts",
        args: vec![],
    };
    spawn_intent(bridge, ui.as_weak(), intent, move |ui, result| {
        if FIXTURE.with(Cell::get) || !PROFILE_LATEST.is_current(token) {
            return;
        }
        if let Ok(value) = result {
            let had_account = current_account().is_some();
            let switched = MODEL.with(|m| m.borrow_mut().accept_accounts(&value));
            if switched {
                // The new account's name shows at once; the old account's figure and pending file go with it.
                FIGURE.with(|f| *f.borrow_mut() = None);
                if had_account {
                    clear_custom_skin();
                }
                show(&ui);
            }
        }
        load_profile_for(&ui, &b, token);
    });
}

/// Loads the active account's profile and figure as a new load (after a change to the skin or the account).
fn load_profile(ui: &AppWindow, bridge: &Bridge) {
    load_profile_for(ui, bridge, PROFILE_LATEST.begin());
}

fn load_profile_for(ui: &AppWindow, bridge: &Bridge, token: u64) {
    let Some(intent) = MODEL.with(|m| m.borrow().profile_call()) else {
        PROFILE.with(|p| p.set("empty"));
        FIGURE.with(|f| *f.borrow_mut() = None);
        show(ui);
        return;
    };
    PROFILE.with(|p| p.set("loading"));
    show(ui);
    spawn_intent(bridge, ui.as_weak(), intent, move |ui, result| {
        if FIXTURE.with(Cell::get) || !PROFILE_LATEST.is_current(token) {
            return;
        }
        match result {
            Ok(value) => {
                apply_profile(&value);
                push_figure(&ui);
            }
            Err(_) => {
                PROFILE.with(|p| p.set("error"));
                FIGURE.with(|f| *f.borrow_mut() = None);
            }
        }
        show(&ui);
    });
}

/// Stores the profile and builds the figure from its skin PNG. Runs on the UI thread.
fn apply_profile(value: &Value) {
    MODEL.with(|m| m.borrow_mut().accept_profile(value));
    let ready = build_figure();
    PROFILE.with(|p| p.set(if ready { "ready" } else { "none" }));
}

/// Rebuilds the figure from the chosen file while one is pending, otherwise from the account's skin. It wears the
/// worn cape when its picture is known. A figure built over an older one keeps its turn and any drag in progress.
fn build_figure() -> bool {
    let png = PENDING
        .with(|p| p.borrow().as_ref().map(|c| c.data.clone()))
        .or_else(|| MODEL.with(|m| m.borrow().preview_png.clone()));
    let texture = png
        .as_deref()
        .and_then(decode_png_b64)
        .unwrap_or_else(vx_ui_home::default_texture);
    let slim = MODEL.with(|m| m.borrow().arm_model == "slim");
    let cape = MODEL.with(|m| capes::worn_png(&m.borrow()).and_then(decode_png_b64));
    let previous = FIGURE.with(|f| f.borrow_mut().take());
    let mut figure = IdlePreview::new(FIGURE_W, FIGURE_H, 1.0, texture, slim, ACCENT, cape);
    if let Some(old) = previous {
        figure.carry_view(&old, now_ms());
    }
    FIGURE.with(|f| *f.borrow_mut() = Some(figure));
    true
}

/// A cape picture arrived: when it is the worn cape, the figure is rebuilt once to wear it.
pub fn worn_cape_arrived(ui: &AppWindow, index: usize) {
    let worn = MODEL.with(|m| {
        let m = m.borrow();
        m.capes
            .get(index)
            .is_some_and(|cape| Some(cape.id.as_str()) == m.active_cape.as_deref())
    });
    if worn {
        build_figure();
        push_figure(ui);
    }
}

/// Runs `f` on the skin figure (if one is built) at the current time.
fn with_figure(f: impl FnOnce(&mut IdlePreview, f64)) {
    let now = now_ms();
    FIGURE.with(|c| {
        if let Some(figure) = c.borrow_mut().as_mut() {
            f(figure, now);
        }
    });
}

/// Draws the current figure pose into the preview image now, without waiting for the next clock tick.
fn push_figure(ui: &AppWindow) {
    let now = now_ms();
    FIGURE.with(|f| {
        // With a frame on its way from the worker, that one shows in a moment.
        if let Some(figure) = f.borrow_mut().as_mut().filter(|f| !f.drawing()) {
            figure.set_dpr(f64::from(ui.window().scale_factor()));
            ui.global::<SkinState>()
                .set_preview_image(figure.render(now));
        }
    });
}

/// Runs a write request and disables the actions until it returns.
fn act<F>(ui: &AppWindow, bridge: &Bridge, intent: Intent, then: F)
where
    F: FnOnce(&AppWindow, &Bridge, Result<Value, ApiError>) + Send + 'static,
{
    BUSY.with(|busy| busy.set(true));
    // A new action starts with a clean error line; a failure sets it again.
    FILE_ERROR.with(|e| e.borrow_mut().clear());
    show(ui);
    let b = bridge.clone();
    spawn_intent(bridge, ui.as_weak(), intent, move |ui, result| {
        BUSY.with(|busy| busy.set(false));
        then(&ui, &b, result);
        show(&ui);
    });
}

/// Shows a failed write as a red line by the preview. The card grid is for loads only, so it stays as it is.
fn fail(e: ApiError) {
    fail_with(e.message);
}

fn fail_with(message: impl Into<String>) {
    let message: String = message.into();
    set_file_error(tidy_error(&message));
}

/// After a skin, variant or reset change: reload the profile and figure.
fn after_profile_change(ui: &AppWindow, bridge: &Bridge, result: Result<Value, ApiError>) {
    match result {
        Ok(_) => {
            load_profile(ui, bridge);
            vx_ui_accounts::header::skin_changed(ui, bridge, None);
            dressing::refresh(ui, bridge);
        }
        Err(e) => fail(e),
    }
}

fn set_file_error(message: impl Into<String>) {
    FILE_ERROR.with(|e| *e.borrow_mut() = message.into());
}

fn clear_custom_skin() {
    PENDING.with(|p| *p.borrow_mut() = None);
    FILE_ERROR.with(|e| e.borrow_mut().clear());
}

/// Opens the file dialog on a worker thread. The reply comes back to the UI thread in finish_pick.
fn choose_png(ui: &AppWindow) {
    if PICKING.with(Cell::get) {
        return;
    }
    PICKING.with(|p| p.set(true));
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let picked = match upload::pick_png_file() {
            Ok(path) => path.map(|path| upload::load_picked_skin(&path)),
            Err(message) => Some(Err(message)),
        };
        vx_ui_core::upgrade_in_event_loop(weak, move |ui| finish_pick(&ui, picked));
    });
}

fn finish_pick(ui: &AppWindow, picked: Option<Result<PickedSkin, String>>) {
    PICKING.with(|p| p.set(false));
    match picked {
        // The dialog was cancelled: keep whatever was chosen before.
        None => {}
        Some(Err(message)) => set_file_error(message),
        Some(Ok(skin)) => {
            PENDING.with(|p| *p.borrow_mut() = Some(skin));
            FILE_ERROR.with(|e| e.borrow_mut().clear());
            build_figure();
            push_figure(ui);
        }
    }
    show(ui);
}

/// Uploads the chosen file as the account's skin.
fn apply_custom(ui: &AppWindow, bridge: &Bridge) {
    let Some(skin) = PENDING.with(|p| p.borrow().clone()) else {
        return;
    };
    let Some(intent) = MODEL.with(|m| m.borrow().upload_call(&skin.data)) else {
        set_file_error("Add an account first");
        show(ui);
        return;
    };
    FILE_ERROR.with(|e| e.borrow_mut().clear());
    let data = skin.data.clone();
    let account = current_account();
    act(ui, bridge, intent, move |ui, bridge, result| {
        // The upload was for the account that was active when Apply was pressed; once another one is active, its
        // reload has already shown it, so a reply here only matters while the account is still the same.
        if !still_on(&account) {
            return;
        }
        match result {
            Ok(_) => {
                clear_custom_skin();
                load_profile(ui, bridge);
                vx_ui_accounts::header::skin_changed(ui, bridge, Some(&data));
            }
            Err(e) => set_file_error(e.message),
        }
    });
}

fn mark_saved(id: &str, saved: bool) {
    MODEL.with(|m| {
        if let Some(card) = m.borrow_mut().cards.iter_mut().find(|c| c.id == id) {
            card.saved = saved;
        }
    });
}

fn save_card(ui: &AppWindow, bridge: &Bridge, card: Card, png: String) {
    let Some(intent) = Model::save_call(&card, &png) else {
        return;
    };
    let id = card.id.clone();
    act(ui, bridge, intent, move |ui, b, result| match result {
        Ok(_) => {
            mark_saved(&id, true);
            dressing::refresh(ui, b);
        }
        Err(e) => fail(e),
    });
}

fn card_at(index: i32) -> Option<Card> {
    MODEL.with(|m| m.borrow().card_on_screen(usize::try_from(index).ok()?))
}

fn toggle_saved(ui: &AppWindow, bridge: &Bridge, index: i32) {
    let Some(card) = card_at(index) else { return };
    if card.saved {
        let mine = MODEL.with(|m| m.borrow().view == Some(View::Mine));
        let id = card.id.clone();
        act(
            ui,
            bridge,
            Model::delete_call(&card),
            move |ui, b, result| match result {
                Ok(_) if mine => {
                    reload(ui, b);
                    dressing::refresh(ui, b);
                }
                Ok(_) => {
                    mark_saved(&id, false);
                    dressing::refresh(ui, b);
                }
                Err(e) => fail(e),
            },
        );
    } else if let Some(png) = card.texture.clone() {
        save_card(ui, bridge, card, png);
    } else if let Some(intent) = Model::card_texture_call(&card, "skin") {
        // Save needs the PNG, so fetch the texture first.
        act(ui, bridge, intent, move |ui, b, result| match result {
            Ok(value) => {
                let png = value.as_str().unwrap_or_default().to_owned();
                save_card(ui, b, card, png);
            }
            Err(e) => fail(e),
        });
    }
}

/// The thread that draws the moving figure, so that a frame of it never holds up the window.
fn figure_worker(ui: &AppWindow) -> Sender<(u64, Job)> {
    let (jobs, queue) = channel::<(u64, Job)>();
    let weak = ui.as_weak();
    let started = std::thread::Builder::new()
        .name("vx-figure".into())
        .spawn(move || {
            for (key, job) in queue {
                let frame = job.draw();
                vx_ui_core::upgrade_in_event_loop(weak.clone(), move |ui| {
                    let picture = FIGURE.with(|f| {
                        let mut figure = f.borrow_mut();
                        figure.as_mut()?.finish(key, now_ms(), frame)
                    });
                    if let Some(picture) = picture {
                        ui.global::<SkinState>().set_preview_image(picture);
                    }
                });
            }
        });
    if let Err(e) = started {
        eprintln!("The skin figure can't move: {e}");
    }
    jobs
}

/// Starts the 60 Hz figure clock. It draws only while the Skin route is open and the window is not minimised.
/// Without keyboard focus it still runs while the figure is restless (a fade, a drag), then goes quiet.
fn start_figure(ui: &AppWindow) {
    let jobs = figure_worker(ui);
    let weak = ui.as_weak();
    let timer = Timer::default();
    timer.start(TimerMode::Repeated, FRAME, move || {
        let Some(ui) = weak.upgrade() else { return };
        if ui.global::<Nav>().get_route() != "skin" || ui.window().is_minimized() {
            return;
        }
        let now = now_ms();
        let awake = ui.global::<World>().get_awake();
        let scale = f64::from(ui.window().scale_factor());
        FIGURE.with(|f| {
            if let Some(figure) = f.borrow_mut().as_mut() {
                if !awake && !figure.restless(now) {
                    return;
                }
                // One frame at a time: a slow computer shows fewer frames, and the page stays quick.
                if !figure.drawing() && figure.tick(now) {
                    figure.set_dpr(scale);
                    let _ = jobs.send(figure.job(now));
                }
            }
        });
    });
    TIMER.with(|t| *t.borrow_mut() = Some(timer));
}

pub fn attach(ui: &AppWindow, bridge: &Bridge, routes: &mut RouteDispatch) {
    let s = ui.global::<SkinState>();
    // Switching account anywhere (header menu, Accounts page) publishes `accounts`: reload the active
    // account's profile and figure so the page never shows the previous account's skin. A new skin or a rename on
    // the same account reloads the profile, so a skin set elsewhere shows here too. The profile call publishes
    // again with the same values, which classifies as no change, so the reloads stop.
    let (w, b) = (ui.as_weak(), bridge.clone());
    let last = std::sync::Mutex::new(None::<Seen>);
    let _ = bridge.on("accounts", move |data| {
        let now = seen_of(data);
        let change = {
            let mut last = last.lock().unwrap_or_else(|e| e.into_inner());
            let change = classify(last.as_ref(), &now);
            *last = Some(now);
            change
        };
        let b = b.clone();
        match change {
            Change::Nothing => {}
            Change::Reload => {
                let _ = w.upgrade_in_event_loop(move |ui| {
                    if !FIXTURE.with(Cell::get) {
                        load_account(&ui, &b);
                    }
                });
            }
            Change::Figure(_) => {
                let _ = w.upgrade_in_event_loop(move |ui| {
                    if !FIXTURE.with(Cell::get) {
                        load_profile(&ui, &b);
                    }
                });
            }
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    routes.add(move |route| {
        if route != "skin" {
            // Leaving the page ends a tour fixture, so a later visit loads the real account.
            FIXTURE.with(|f| f.set(false));
            return;
        }
        if let Some(ui) = w.upgrade() {
            // Screenshot tour only: the named catalog state replaces the fetch of a visit. The accounts
            // states of the tour also open this route, so only the skin states count here.
            let state = tour::state_for(&ui, route).filter(|s| s.contains("skin"));
            let after_fixture = FIXTURE.with(|f| f.replace(state.is_some()));
            let Some(state) = state else {
                // A live visit loads the catalog when nothing has loaded yet, when the last load failed (a launch
                // without network heals on the next visit), or after a tour fixture. Capes load the same way.
                if after_fixture || MODEL.with(|m| needs_load(&m.borrow())) {
                    reload(&ui, &b);
                }
                if capes::needs_load() {
                    capes::load(&ui, &b);
                }
                return;
            };
            // Drops replies from the start-up loads that are still in flight.
            bump_generation();
            MODEL.with(|m| *m.borrow_mut() = vx_ui_skin::page::screenshot_fixture(&state));
            match vx_ui_skin::page::screenshot_profile(&state) {
                Some(profile) => {
                    apply_profile(&profile);
                    // Tour only: a pending PNG, so the primary Apply reads enabled as in the mockups.
                    let seed = upload::picked_from_bytes("", TOUR_PENDING_SKIN);
                    PENDING.with(|p| *p.borrow_mut() = Some(seed));
                    build_figure();
                    push_figure(&ui);
                }
                None => {
                    // The tour's offline account is active (header shows it) but has no skin file.
                    MODEL.with(|m| {
                        let mut m = m.borrow_mut();
                        if m.account_id.is_none() {
                            m.account_id = Some("offline-pablo".into());
                        }
                    });
                    PROFILE.with(|p| p.set("none"));
                    FIGURE.with(|f| *f.borrow_mut() = None);
                }
            }
            show(&ui);
            pictures::request_all(&ui, &b);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_change_source(move |value| {
        let Some(ui) = w.upgrade() else { return };
        MODEL.with(|m| m.borrow_mut().set_source(value.as_str()));
        reload(&ui, &b);
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_search(move |text| {
        let Some(ui) = w.upgrade() else { return };
        MODEL.with(|m| m.borrow_mut().query = text.to_string());
        catalog::typed(&ui, &b);
    });
    let w = ui.as_weak();
    s.on_arms_picked(move |arms| {
        let Some(ui) = w.upgrade() else { return };
        MODEL.with(|m| m.borrow_mut().arms = arms.to_string());
        show(&ui);
    });
    capes::attach(ui, bridge);
    let w = ui.as_weak();
    s.on_reset_view(move || {
        if let Some(ui) = w.upgrade() {
            // A new figure starts in the resting pose, turned to the front: nothing is carried over, and any drag
            // in progress ends with the figure it belonged to.
            FIGURE.with(|f| *f.borrow_mut() = None);
            build_figure();
            push_figure(&ui);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_load_more(move || {
        if let Some(ui) = w.upgrade() {
            catalog::load_more(&ui, &b);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_retry(move || {
        if let Some(ui) = w.upgrade() {
            reload(&ui, &b);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_apply_card(move |index| {
        if let Some(ui) = w.upgrade() {
            apply::apply_at(&ui, &b, index);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_toggle_saved(move |index| {
        if let Some(ui) = w.upgrade() {
            toggle_saved(&ui, &b, index);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_choose_model(move |variant| {
        let Some(ui) = w.upgrade() else { return };
        let previous = MODEL.with(|m| m.borrow().arm_model.clone());
        MODEL.with(|m| m.borrow_mut().set_arm_model(variant.as_str()));
        if let Some(intent) = MODEL.with(|m| m.borrow().variant_call()) {
            // A failed change puts the previous model back, so the toggle matches the saved skin. Only for the account
            // the change was made on: after a switch, the arms shown belong to the new account.
            let account = current_account();
            act(&ui, &b, intent, move |ui, bridge, result| {
                if !still_on(&account) {
                    return;
                }
                if result.is_err() {
                    MODEL.with(|m| m.borrow_mut().set_arm_model(&previous));
                }
                after_profile_change(ui, bridge, result);
            });
        }
        show(&ui);
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_reset_current(move || {
        let Some(ui) = w.upgrade() else { return };
        if let Some(intent) = MODEL.with(|m| m.borrow().reset_call()) {
            // A reset account has no chosen file left to show or apply.
            let account = current_account();
            act(&ui, &b, intent, move |ui, bridge, result| {
                if !still_on(&account) {
                    return;
                }
                if result.is_ok() {
                    clear_custom_skin();
                }
                after_profile_change(ui, bridge, result);
            });
        }
    });
    s.on_preview_drag_start(|x, y| {
        with_figure(|f, now| f.drag_start(now, f64::from(x), f64::from(y)))
    });
    s.on_preview_drag_move(|x, y| {
        with_figure(|f, now| f.drag_move(now, f64::from(x), f64::from(y)))
    });
    s.on_preview_drag_end(|| with_figure(|f, now| f.drag_end(now)));
    s.on_preview_hover(dressing::hover);
    let w = ui.as_weak();
    s.on_choose_png(move || {
        if let Some(ui) = w.upgrade() {
            choose_png(&ui);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_apply_current(move || {
        if let Some(ui) = w.upgrade() {
            apply_custom(&ui, &b);
        }
    });

    dressing::attach(ui, bridge);
    show(ui);
    start_figure(ui);
    load_account(ui, bridge);
}
