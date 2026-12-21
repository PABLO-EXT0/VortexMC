//! Skin page wiring: account and profile, catalog, saved skins, capes, and the live figure.
//! Request rules and the view model live in vx_ui_skin; this file only moves them onto SkinState.
use super::model;
use super::route::RouteDispatch;
use super::tour;
use serde_json::Value;
use slint::{ComponentHandle, SharedString, Timer, TimerMode};
use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};
use vx_ui_bridge::{ApiError, Bridge};
use vx_ui_skin::content::Kind;
use vx_ui_skin::decode_png_b64;
use vx_ui_skin::head::{cape_front_pixels, head_pixels};
use vx_ui_skin::page::{spawn_intent, tidy_error, Card, IdlePreview, Intent, Model, View};
use vx_ui_skin::upload::{self, PickedSkin};

mod dressing;

/// Tour only: the bundled skin of the tour account, used as the pending file.
const TOUR_PENDING_SKIN: &[u8] = include_bytes!("../../vx-ui-skin/fixtures/skin-endman.png");
use vx_ui_slint::{AppWindow, Nav, SkinState};

/// Accent used to rim-light the figure; matches Tokens.accent.
const ACCENT: &str = "#FFBC79";
/// Figure size in logical pixels; matches the figure frame in skin/figure.slint (344x688, the figure frame).
const FIGURE_W: f64 = 344.0;
const FIGURE_H: f64 = 688.0;
/// Head pictures for the skin cards are drawn at this size and scaled by Slint.
const FACE_PX: u32 = 128;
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
    /// Favourite cape ids from the backend, applied to the cape cards.
    static FAV_IDS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn now_ms() -> f64 {
    CLOCK.with(|c| c.elapsed().as_secs_f64() * 1000.0)
}

fn generation() -> u64 {
    GENERATION.with(Cell::get)
}

fn bump_generation() -> u64 {
    GENERATION.with(|g| {
        g.set(g.get() + 1);
        g.get()
    })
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

/// A skin card picture: the face from the skin texture (empty until the texture arrives).
fn face_image(data: Option<&str>) -> slint::Image {
    data.and_then(decode_png_b64)
        .and_then(|t| head_pixels(&t, FACE_PX))
        .map(slint::Image::from_rgba8)
        .unwrap_or_default()
}

/// A cape card picture: the front of the cape.
fn cape_image(data: Option<&str>) -> slint::Image {
    data.and_then(decode_png_b64)
        .and_then(|t| cape_front_pixels(&t))
        .map(slint::Image::from_rgba8)
        .unwrap_or_default()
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
        s.set_has_back(m.can_go_back());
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
        s.set_card_images(model(
            cards
                .iter()
                .map(|c| face_image(c.texture.as_deref()))
                .collect(),
        ));
        let capes = m.visible_capes();
        s.set_cape_names(model(
            capes
                .iter()
                .map(|c| SharedString::from(c.name.as_str()))
                .collect(),
        ));
        s.set_cape_saved(model(capes.iter().map(|c| c.saved).collect()));
        s.set_cape_active(model(capes.iter().map(|c| c.active).collect()));
        s.set_cape_images(model(
            capes
                .iter()
                .map(|c| cape_image(c.texture.as_deref()))
                .collect(),
        ));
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
    let (kind, intent) = MODEL.with(|m| {
        let mut m = m.borrow_mut();
        m.restart();
        m.content_call()
    });
    show(ui);
    fetch(ui, bridge, intent, kind, bump_generation());
}

/// Requests one browser page and stores the reply if no newer load has started.
fn fetch(ui: &AppWindow, bridge: &Bridge, intent: Intent, kind: Kind, gen: u64) {
    let b = bridge.clone();
    spawn_intent(bridge, ui.as_weak(), intent, move |ui, result| {
        if generation() != gen {
            return;
        }
        BUSY.with(|busy| busy.set(false));
        MODEL.with(|m| {
            let mut m = m.borrow_mut();
            match result {
                Ok(value) => m.accept_content(kind, &value),
                Err(e) => m.accept_error(e.message),
            }
        });
        mark_favourites();
        show(&ui);
        fetch_textures(&ui, &b, gen);
    });
}

/// Downloads thumbnails for cards that have a URL but no art yet, one request per card.
fn fetch_textures(ui: &AppWindow, bridge: &Bridge, gen: u64) {
    for (index, intent) in MODEL.with(|m| m.borrow().missing_textures()) {
        spawn_intent(bridge, ui.as_weak(), intent, move |ui, result| {
            let Ok(value) = result else { return };
            let Some(data) = value.as_str().map(str::to_owned) else {
                return;
            };
            if generation() != gen {
                return;
            }
            let stored = MODEL.with(|m| m.borrow_mut().accept_card_texture(index, data));
            if stored {
                show(&ui);
            }
        });
    }
}

/// Downloads the picture of each cape that has none yet, then shows the list again.
fn fetch_cape_textures(ui: &AppWindow, bridge: &Bridge) {
    for (index, intent) in MODEL.with(|m| m.borrow().missing_cape_textures()) {
        spawn_intent(bridge, ui.as_weak(), intent, move |ui, result| {
            let Ok(value) = result else { return };
            let Some(data) = value.as_str().map(str::to_owned) else {
                return;
            };
            if FIXTURE.with(Cell::get) {
                return;
            }
            let stored = MODEL.with(|m| m.borrow_mut().accept_cape_texture(index, data));
            if stored {
                show(&ui);
            }
        });
    }
}

/// Loads the cape list once; it is shown in the Capes section and on the Capes and Favorites tabs.
fn load_capes(ui: &AppWindow, bridge: &Bridge) {
    MODEL.with(|m| m.borrow_mut().capes_loading = true);
    show(ui);
    let b = bridge.clone();
    spawn_intent(
        bridge,
        ui.as_weak(),
        Model::cape_list_call(),
        move |ui, result| {
            if FIXTURE.with(Cell::get) {
                return;
            }
            match result {
                Ok(value) => {
                    MODEL.with(|m| m.borrow_mut().accept_capes(&value));
                    mark_favourites();
                }
                Err(_) => MODEL.with(|m| m.borrow_mut().capes_loading = false),
            }
            show(&ui);
            fetch_cape_textures(&ui, &b);
        },
    );
}

/// Reads the account list and loads the active account's profile and figure.
fn load_account(ui: &AppWindow, bridge: &Bridge) {
    let b = bridge.clone();
    let intent = Intent {
        method: "list_accounts",
        args: vec![],
    };
    spawn_intent(bridge, ui.as_weak(), intent, move |ui, result| {
        if FIXTURE.with(Cell::get) {
            return;
        }
        if let Ok(value) = result {
            MODEL.with(|m| m.borrow_mut().accept_accounts(&value));
        }
        load_profile(&ui, &b);
    });
}

fn load_profile(ui: &AppWindow, bridge: &Bridge) {
    let Some(intent) = MODEL.with(|m| m.borrow().profile_call()) else {
        PROFILE.with(|p| p.set("empty"));
        FIGURE.with(|f| *f.borrow_mut() = None);
        show(ui);
        return;
    };
    PROFILE.with(|p| p.set("loading"));
    show(ui);
    spawn_intent(bridge, ui.as_weak(), intent, move |ui, result| {
        if FIXTURE.with(Cell::get) {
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

/// Rebuilds the figure from the chosen file while one is pending, otherwise from the account's skin. True when a figure exists.
fn build_figure() -> bool {
    let png = PENDING
        .with(|p| p.borrow().as_ref().map(|c| c.data.clone()))
        .or_else(|| MODEL.with(|m| m.borrow().preview_png.clone()));
    let texture = png.as_deref().and_then(decode_png_b64);
    let texture = Some(texture.unwrap_or_else(vx_ui_home::default_texture));
    let slim = MODEL.with(|m| m.borrow().arm_model == "slim");
    let figure = texture.map(|t| IdlePreview::new(FIGURE_W, FIGURE_H, 1.0, t, slim, ACCENT, None));
    let ready = figure.is_some();
    FIGURE.with(|f| *f.borrow_mut() = figure);
    ready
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
        if let Some(figure) = f.borrow_mut().as_mut() {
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

/// Applies the favourite ids to the cape cards on screen. Skin cards are not touched.
fn mark_favourites() {
    FAV_IDS.with(|f| {
        MODEL.with(|m| m.borrow_mut().mark_favourite_capes(&f.borrow()));
    });
}

fn accept_favourites(value: &Value) {
    let ids = value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(str::to_owned))
        .collect();
    FAV_IDS.with(|f| *f.borrow_mut() = ids);
    mark_favourites();
}

fn load_cape_favourites(ui: &AppWindow, bridge: &Bridge) {
    spawn_intent(
        bridge,
        ui.as_weak(),
        Model::cape_favourites_call(),
        move |ui, result| {
            if FIXTURE.with(Cell::get) {
                return;
            }
            if let Ok(value) = result {
                accept_favourites(&value);
            }
            show(&ui);
        },
    );
}

/// Adds or removes the cape from favourites; the backend returns the full list.
fn toggle_cape_favourite(ui: &AppWindow, bridge: &Bridge, index: i32) {
    let Some(card) = cape_at(index) else { return };
    let intent = Model::cape_favourite_call(&card.id, !card.saved);
    act(ui, bridge, intent, |_, _, result| match result {
        Ok(value) => accept_favourites(&value),
        Err(e) => fail(e),
    });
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
    act(ui, bridge, intent, move |ui, bridge, result| match result {
        Ok(_) => {
            clear_custom_skin();
            load_profile(ui, bridge);
            vx_ui_accounts::header::skin_changed(ui, bridge, Some(&data));
        }
        Err(e) => set_file_error(e.message),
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

/// The cape at `index` in the list the page shows (the favourites on the Favorites tab).
fn cape_at(index: i32) -> Option<Card> {
    MODEL.with(|m| {
        m.borrow()
            .visible_capes()
            .get(usize::try_from(index).ok()?)
            .cloned()
    })
}

/// Equips the cape at `index`, or no cape when `cape` is None. Offline accounts use their own cape call.
fn equip_cape(ui: &AppWindow, bridge: &Bridge, cape: Option<String>) {
    let intent = MODEL.with(|m| {
        let m = m.borrow();
        let offline = m.account_type == "offline";
        m.equip_cape_call(cape.as_deref(), offline)
    });
    if let Some(intent) = intent {
        act(ui, bridge, intent, after_profile_change);
    }
}

fn apply_cape(ui: &AppWindow, bridge: &Bridge, index: i32) {
    if let Some(card) = cape_at(index) {
        equip_cape(ui, bridge, Some(card.id));
    }
}

fn apply_card(ui: &AppWindow, bridge: &Bridge, index: i32) {
    let Some(card) = card_at(index) else { return };
    let Some(intent) = MODEL.with(|m| m.borrow().apply_card_call(&card)) else {
        return;
    };
    if intent.method == "skin_texture" {
        // Catalog skins are downloaded first, then uploaded to the account.
        act(ui, bridge, intent, move |ui, b, result| match result {
            Ok(value) => {
                let data = value.as_str().unwrap_or_default();
                match MODEL.with(|m| m.borrow().upload_downloaded_skin_call(data, &card)) {
                    Some(upload) => act(ui, b, upload, after_profile_change),
                    None => fail_with("This skin cannot be applied"),
                }
            }
            Err(e) => fail(e),
        });
    } else {
        act(ui, bridge, intent, after_profile_change);
    }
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

/// Starts the 60 Hz figure clock. It draws only while the Skin route is open.
fn start_figure(ui: &AppWindow) {
    let weak = ui.as_weak();
    let timer = Timer::default();
    timer.start(TimerMode::Repeated, FRAME, move || {
        let Some(ui) = weak.upgrade() else { return };
        if ui.global::<Nav>().get_route() != "skin" {
            return;
        }
        let now = now_ms();
        FIGURE.with(|f| {
            if let Some(figure) = f.borrow_mut().as_mut() {
                if figure.tick(now) {
                    ui.global::<SkinState>()
                        .set_preview_image(figure.render(now));
                }
            }
        });
    });
    TIMER.with(|t| *t.borrow_mut() = Some(timer));
}

pub fn attach(ui: &AppWindow, bridge: &Bridge, routes: &mut RouteDispatch) {
    let s = ui.global::<SkinState>();
    // Switching account anywhere (header menu, Accounts page) publishes `accounts`: reload the active
    // account's profile and figure so the page never shows the previous account's skin.
    let (w, b) = (ui.as_weak(), bridge.clone());
    let last = std::sync::Mutex::new(None::<String>);
    let _ = bridge.on("accounts", move |data| {
        // Token refreshes publish too; only a change of the active account needs a reload.
        let active = data["active"].as_str().map(str::to_owned);
        let mut seen = last.lock().unwrap_or_else(|e| e.into_inner());
        if *seen == active {
            return;
        }
        *seen = active;
        drop(seen);
        let b = b.clone();
        let _ = w.upgrade_in_event_loop(move |ui| {
            if !FIXTURE.with(Cell::get) {
                load_account(&ui, &b);
            }
        });
    });
    let w = ui.as_weak();
    routes.add(move |route| {
        if route != "skin" {
            // Leaving the page ends a tour fixture, so a later visit loads the real account.
            FIXTURE.with(|f| f.set(false));
            return;
        }
        if let Some(ui) = w.upgrade() {
            // Screenshot tour only: the named catalog state replaces the fetch that attach starts. The accounts
            // states of the tour also open this route, so only the skin states count here.
            let state = tour::state_for(&ui, route).filter(|s| s.contains("skin"));
            FIXTURE.with(|f| f.set(state.is_some()));
            if let Some(state) = state {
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
            }
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_change_source(move |value| {
        let Some(ui) = w.upgrade() else { return };
        MODEL.with(|m| m.borrow_mut().set_source(value.as_str()));
        reload(&ui, &b);
    });
    let w = ui.as_weak();
    s.on_search(move |text| {
        let Some(ui) = w.upgrade() else { return };
        MODEL.with(|m| {
            let mut m = m.borrow_mut();
            m.query = text.to_string();
            m.display_offset = 0;
        });
        show(&ui);
    });
    let w = ui.as_weak();
    s.on_arms_picked(move |arms| {
        let Some(ui) = w.upgrade() else { return };
        MODEL.with(|m| {
            let mut m = m.borrow_mut();
            m.arms = arms.to_string();
            m.display_offset = 0;
        });
        show(&ui);
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_apply_cape(move |index| {
        if let Some(ui) = w.upgrade() {
            apply_cape(&ui, &b, index);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_remove_cape(move || {
        if let Some(ui) = w.upgrade() {
            equip_cape(&ui, &b, None);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_toggle_cape_saved(move |index| {
        if let Some(ui) = w.upgrade() {
            toggle_cape_favourite(&ui, &b, index);
        }
    });
    let w = ui.as_weak();
    s.on_reset_view(move || {
        if let Some(ui) = w.upgrade() {
            // A new figure starts in the resting pose, turned to the front.
            build_figure();
            push_figure(&ui);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_load_more(move || {
        let Some(ui) = w.upgrade() else { return };
        let next = MODEL.with(|m| m.borrow_mut().load_more());
        match next {
            None => show(&ui),
            Some(intent) => {
                BUSY.with(|busy| busy.set(true));
                show(&ui);
                fetch(&ui, &b, intent, Kind::Catalog, generation());
            }
        }
    });
    let w = ui.as_weak();
    s.on_go_back(move || {
        let Some(ui) = w.upgrade() else { return };
        MODEL.with(|m| m.borrow_mut().go_back());
        show(&ui);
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
            apply_card(&ui, &b, index);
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
            // A failed change puts the previous model back, so the toggle matches the saved skin.
            act(&ui, &b, intent, move |ui, bridge, result| {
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
            act(&ui, &b, intent, |ui, bridge, result| {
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
    reload(ui, bridge);
    load_account(ui, bridge);
    load_capes(ui, bridge);
    load_cape_favourites(ui, bridge);
}
