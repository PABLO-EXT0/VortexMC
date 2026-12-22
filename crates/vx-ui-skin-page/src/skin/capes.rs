//! Cape list for the Skin page: the cape cards, the favourites tab, and equipping a cape. Request rules and the view
//! model live in vx_ui_skin; page state stays in skin.rs, which this file reaches through `super`.
use super::{act, after_profile_change, fail, show, FIXTURE, MODEL};
use crate::model;
use serde_json::Value;
use slint::{ComponentHandle, Image, ModelRc, Rgba8Pixel, SharedPixelBuffer};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use vx_ui_bridge::Bridge;
use vx_ui_skin::decode_png_b64;
use vx_ui_skin::head::cape_front_pixels;
use vx_ui_skin::page::{spawn_intent, Card, Model};
use vx_ui_slint::{AppWindow, SkinState};

thread_local! {
    /// Favourite cape ids from the backend, applied to the cape cards.
    static FAV_IDS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    /// Cape pictures by cape id, so a cape is decoded once and not again each time the list shows.
    static PICS: RefCell<HashMap<String, SharedPixelBuffer<Rgba8Pixel>>> = RefCell::new(HashMap::new());
}

/// A cape's picture: the front of the cape. Runs on a worker thread.
fn cape_pixels(data: &str) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    decode_png_b64(data).and_then(|t| cape_front_pixels(&t))
}

/// The pictures of the capes on the page, in its order. A cape whose art has not arrived shows an empty picture.
pub fn cape_images(capes: &[Card]) -> ModelRc<Image> {
    model(
        capes
            .iter()
            .map(|c| {
                PICS.with(|p| p.borrow().get(&c.id).cloned())
                    .map(Image::from_rgba8)
                    .unwrap_or_default()
            })
            .collect(),
    )
}

/// The picture of the worn cape, if one is known: the profile's own, else the catalog's once it has loaded.
pub fn worn_png(m: &Model) -> Option<&str> {
    let id = m.active_cape.as_deref()?;
    let profile = m
        .profile_capes
        .iter()
        .find(|cape| cape.id == id)
        .and_then(|cape| cape.texture.as_deref());
    profile.or_else(|| {
        m.capes
            .iter()
            .find(|cape| cape.id == id)
            .and_then(|cape| cape.texture.as_deref())
    })
}

/// Downloads the picture of each cape that has none yet. The picture is drawn on the bridge worker; the UI thread
/// stores it and shows the list again.
fn fetch_cape_textures(ui: &AppWindow, bridge: &Bridge) {
    for (index, intent) in MODEL.with(|m| m.borrow().missing_cape_textures()) {
        let weak = ui.as_weak();
        bridge.spawn(intent.method, intent.args, move |result| {
            let Ok(value) = result else { return };
            let Some(data) = value.as_str().map(str::to_owned) else {
                return;
            };
            let picture = cape_pixels(&data);
            vx_ui_core::upgrade_in_event_loop(weak, move |ui| {
                if FIXTURE.with(Cell::get) {
                    return;
                }
                let id = MODEL.with(|m| m.borrow().capes.get(index).map(|c| c.id.clone()));
                let stored = MODEL.with(|m| m.borrow_mut().accept_cape_texture(index, data));
                if let (true, Some(id), Some(picture)) = (stored, id, picture) {
                    PICS.with(|p| p.borrow_mut().insert(id, picture));
                }
                if stored {
                    super::worn_cape_arrived(&ui, index);
                    show(&ui);
                }
            });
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

/// True when the cape list is empty and no load is on its way: a visit to the page loads it.
pub fn needs_load() -> bool {
    MODEL.with(|m| {
        let m = m.borrow();
        m.capes.is_empty() && !m.capes_loading
    })
}

/// Loads the cape list and the favourite ids. Called on a visit to the page while the list is empty.
pub fn load(ui: &AppWindow, bridge: &Bridge) {
    load_capes(ui, bridge);
    load_cape_favourites(ui, bridge);
}
