//! Cape list for the Skin page: the cape cards, the favourites tab, and equipping a cape. Request rules and the view
//! model live in vx_ui_skin; page state stays in skin.rs, which this file reaches through `super`.
use super::{act, after_profile_change, fail, show, FIXTURE, MODEL};
use serde_json::Value;
use slint::ComponentHandle;
use std::cell::{Cell, RefCell};
use vx_ui_bridge::Bridge;
use vx_ui_skin::decode_png_b64;
use vx_ui_skin::head::cape_front_pixels;
use vx_ui_skin::page::{spawn_intent, Card, Model};
use vx_ui_slint::{AppWindow, SkinState};

thread_local! {
    /// Favourite cape ids from the backend, applied to the cape cards.
    static FAV_IDS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// A cape card picture: the front of the cape.
pub fn cape_image(data: Option<&str>) -> slint::Image {
    data.and_then(decode_png_b64)
        .and_then(|t| cape_front_pixels(&t))
        .map(slint::Image::from_rgba8)
        .unwrap_or_default()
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

/// Applies the favourite ids to the cape cards on screen. Skin cards are not touched.
pub fn mark_favourites() {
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

/// Registers the cape callbacks: equip, remove and the favourite toggle.
pub fn attach(ui: &AppWindow, bridge: &Bridge) {
    let s = ui.global::<SkinState>();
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
}

/// Loads the cape list and the favourite ids. Called once at the end of the page's attach.
pub fn load(ui: &AppWindow, bridge: &Bridge) {
    load_capes(ui, bridge);
    load_cape_favourites(ui, bridge);
}
