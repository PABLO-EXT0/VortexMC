//! Dressing room extras for the Skin page: Recent looks (the account's saved skins, newest first), the Idle / Walk /
//! Wave pose, and the My skins / Catalog / Favorites / Capes tabs. The request rules live in vx_ui_skin; page state stays in
//! skin.rs, which this file reaches through `super`.
use super::{act, after_profile_change, reload, show as show_only, with_figure, MODEL};
use crate::model;
use serde_json::Value;
use slint::{ComponentHandle, Image, SharedString};
use std::cell::{Cell, RefCell};
use vx_ui_bridge::Bridge;
use vx_ui_skin::decode_png_b64;
use vx_ui_skin::head::head_pixels;
use vx_ui_skin::page::{spawn_intent, Card, Model, View};
use vx_ui_slint::{AppWindow, SkinState};

/// How many saved skins the right rail lists.
const RECENT_LIMIT: usize = 4;
/// Head pictures are drawn at this size and scaled up by Slint with pixelated rendering.
const HEAD_PX: u32 = 64;

struct Look {
    card: Card,
    /// Unix seconds when the skin was saved (the backend's `saved` field).
    saved: f64,
    head: Option<Image>,
}

thread_local! {
    static LOOKS: RefCell<Vec<Look>> = const { RefCell::new(Vec::new()) };
    /// The pose picked in the pose row: "idle", "walk" or "wave". Hovering the figure walks it only while idle.
    static POSE: Cell<&'static str> = const { Cell::new("idle") };
}

/// Reloads the saved skins behind Recent looks. Runs on open and after a save, a delete or a skin change.
pub fn refresh(ui: &AppWindow, bridge: &Bridge) {
    spawn_intent(
        bridge,
        ui.as_weak(),
        Model::saved_call(),
        move |ui, result| {
            if let Ok(value) = result {
                store(&value);
                push(&ui);
            }
        },
    );
}

/// Keeps the newest RECENT_LIMIT saved skins and draws their heads.
fn store(value: &Value) {
    let mut saved: Vec<(f64, Card)> = value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| {
            let data = v["data"].as_str()?;
            let card = Card {
                id: v["id"].as_str().unwrap_or_default().into(),
                name: v["name"].as_str().unwrap_or_default().into(),
                variant: v["variant"].as_str().unwrap_or("classic").into(),
                texture: Some(data.to_owned()),
                texture_url: None,
                saved: true,
                active: false,
            };
            Some((v["saved"].as_f64().unwrap_or(0.0), card))
        })
        .collect();
    saved.sort_by(|a, b| b.0.total_cmp(&a.0));
    let looks = saved
        .into_iter()
        .take(RECENT_LIMIT)
        .map(|(saved, card)| {
            let head = card
                .texture
                .as_deref()
                .and_then(decode_png_b64)
                .and_then(|t| head_pixels(&t, HEAD_PX))
                .map(Image::from_rgba8);
            Look { card, saved, head }
        })
        .collect();
    LOOKS.with(|l| *l.borrow_mut() = looks);
}

/// Pushes the recent looks onto SkinState: name, "Classic · 2 days ago", and the head.
pub fn push(ui: &AppWindow) {
    let now = vx_core::now();
    let s = ui.global::<SkinState>();
    LOOKS.with(|l| {
        let l = l.borrow();
        s.set_recent_names(model(
            l.iter()
                .map(|look| SharedString::from(look.card.name.as_str()))
                .collect(),
        ));
        s.set_recent_meta(model(
            l.iter()
                .map(|look| {
                    let variant = if look.card.variant == "slim" {
                        "Slim"
                    } else {
                        "Classic"
                    };
                    SharedString::from(format!("{variant} · {}", ago(now - look.saved)))
                })
                .collect(),
        ));
        s.set_recent_heads(model(
            l.iter()
                .map(|look| look.head.clone().unwrap_or_default())
                .collect(),
        ));
    });
}

/// "just now", "5 min ago", "3 h ago", "2 days ago", "3 weeks ago", "4 months ago", "2 years ago".
fn ago(secs: f64) -> String {
    let minutes = (secs / 60.0).floor() as i64;
    if secs < 60.0 {
        return "just now".into();
    }
    if minutes < 60 {
        return format!("{minutes} min ago");
    }
    let hours = minutes / 60;
    if hours < 24 {
        return format!("{hours} h ago");
    }
    let days = hours / 24;
    let (n, unit) = match days {
        0..=6 => (days, "day"),
        7..=29 => (days / 7, "week"),
        30..=364 => (days / 30, "month"),
        _ => (days / 365, "year"),
    };
    let plural = if n == 1 { "" } else { "s" };
    format!("{n} {unit}{plural} ago")
}

/// Applies the recent look at `index` the way a My skins card applies: the saved PNG is uploaded to the account.
fn apply(ui: &AppWindow, bridge: &Bridge, index: i32) {
    let card = LOOKS.with(|l| {
        usize::try_from(index)
            .ok()
            .and_then(|i| l.borrow().get(i).map(|look| look.card.clone()))
    });
    let Some(card) = card else { return };
    let Some(intent) = MODEL.with(|m| m.borrow().apply_card_call(&card)) else {
        return;
    };
    act(ui, bridge, intent, after_profile_change);
}

/// A tab picked in the right column. My skins and Catalog load their skin cards; Capes and Favorites only choose
/// which of the loaded capes the page shows.
fn change_section(ui: &AppWindow, bridge: &Bridge, section: &str) {
    match section {
        "Capes" | "Favorites" => {
            MODEL.with(|m| m.borrow_mut().favourites_only = section == "Favorites");
            show_only(ui);
        }
        _ => {
            MODEL.with(|m| {
                let mut m = m.borrow_mut();
                m.favourites_only = false;
                m.set_view(if section == "My skins" {
                    View::Mine
                } else {
                    View::Catalog
                });
            });
            reload(ui, bridge);
        }
    }
}

/// The pose row. Walk keeps the stride on; Wave plays one wave. Idle goes back to the resting sway.
fn pose(name: &str) {
    let name: &'static str = match name {
        "walk" => "walk",
        "wave" => "wave",
        _ => "idle",
    };
    POSE.with(|p| p.set(name));
    with_figure(|f, now| match name {
        "walk" => f.set_walking(now, true),
        "wave" => {
            f.set_walking(now, false);
            f.wave(now);
        }
        _ => f.set_walking(now, false),
    });
}

/// The pointer is over the figure. Only Idle walks on hover, so Walk and Wave keep the pose that was picked.
pub fn hover(on: bool) {
    if POSE.with(Cell::get) == "idle" {
        with_figure(|f, now| f.set_walking(now, on));
    }
}

/// Registers the dressing-room callbacks and loads the recent looks.
pub fn attach(ui: &AppWindow, bridge: &Bridge) {
    let s = ui.global::<SkinState>();
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_change_section(move |section| {
        if let Some(ui) = w.upgrade() {
            change_section(&ui, &b, section.as_str());
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_apply_recent(move |index| {
        if let Some(ui) = w.upgrade() {
            apply(&ui, &b, index);
        }
    });
    s.on_pose_picked(|name| pose(name.as_str()));
    refresh(ui, bridge);
}
