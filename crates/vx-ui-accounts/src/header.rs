//! The header's account name and head (the `Chrome` global).
//!
//! Every path that changes the active account or its skin ends here: `refresh` re-reads the account from the
//! bridge, `set_skin` shows a just-applied skin at once. Each update takes a token from `LATEST`, and a bridge
//! reply is applied only while its token is still the newest, so a slow old reply cannot overwrite a newer head.
use crate::AccountsModel;
use serde_json::{json, Value};
use slint::ComponentHandle;
use std::sync::atomic::{AtomicU64, Ordering};
use vx_ui_bridge::Bridge;
use vx_ui_skin::tour;
use vx_ui_slint::{AppWindow, Chrome};

/// Side of the header head in pixels: 2x the 56px slot, so it stays sharp on HiDPI.
pub const HEAD_PX: u32 = 112;

/// Newest-wins token. `begin` hands out a token; `is_current` tells whether no later update started since.
#[derive(Default)]
pub struct Latest(AtomicU64);

impl Latest {
    /// For a `static`: the token starts at zero, so the first `begin` hands out 1.
    pub const fn new() -> Self {
        Self(AtomicU64::new(0))
    }

    pub fn begin(&self) -> u64 {
        self.0.fetch_add(1, Ordering::SeqCst) + 1
    }

    pub fn is_current(&self, token: u64) -> bool {
        self.0.load(Ordering::SeqCst) == token
    }
}

static LATEST: Latest = Latest::new();

/// Starts a header update and returns its token. Used by the Accounts page reload, which also loads heads.
pub fn begin() -> u64 {
    LATEST.begin()
}

/// True while `token` is still the newest header update (no later one has started).
pub fn is_current(token: u64) -> bool {
    LATEST.is_current(token)
}

/// The head shown for an account before (or instead of) its own skin: the tour's fixture skin, else the default face.
pub fn face(name: &str) -> slint::Image {
    let pixels = if tour::enabled() {
        vx_ui_skin::head::fixture_head_pixels(name, HEAD_PX)
    } else {
        None
    };
    slint::Image::from_rgba8(
        pixels.unwrap_or_else(|| vx_ui_skin::head::default_face_pixels(HEAD_PX)),
    )
}

/// The active account's id and name, or None when nobody is active. The header shows its head for this account.
pub fn head_target(model: &AccountsModel) -> Option<(String, String)> {
    model.active().map(|a| (a.id.clone(), a.name.clone()))
}

/// Shows the active account's name, signed-in state and placeholder head at once. Runs on the UI thread.
pub fn show_account(ui: &AppWindow, model: &AccountsModel) {
    let chrome = ui.global::<Chrome>();
    match model.active() {
        Some(a) => {
            chrome.set_signed_in(true);
            chrome.set_account_name(a.name.clone().into());
            chrome.set_avatar(face(&a.name));
            chrome.set_has_avatar(true);
        }
        None => {
            chrome.set_signed_in(false);
            chrome.set_account_name("Sign in".into());
            chrome.set_has_avatar(false);
        }
    }
}

fn set_head(ui: &AppWindow, img: slint::Image) {
    let chrome = ui.global::<Chrome>();
    chrome.set_avatar(img);
    chrome.set_has_avatar(true);
}

/// Loads the account's own head from the bridge (`get_account_skin`), with the default face when it has none.
/// The skin is decoded on the worker thread into a sharp 112 px head, the same picture `set_skin` shows.
/// The head is shown only while `token` is still the newest header update.
pub fn load_head(bridge: &Bridge, ui: &AppWindow, id: String, name: String, token: u64) {
    if tour::enabled() {
        return;
    }
    let weak = ui.as_weak();
    bridge.spawn("get_account_skin", vec![json!(id)], move |result| {
        let pixels = result
            .ok()
            .and_then(|value| value.get("data").and_then(Value::as_str).map(str::to_owned))
            .and_then(|data| head_for_skin(&data));
        vx_ui_core::upgrade_in_event_loop(weak, move |ui| {
            if !LATEST.is_current(token) {
                return;
            }
            let img = pixels.map_or_else(|| face(&name), slint::Image::from_rgba8);
            set_head(&ui, img);
        });
    });
}

/// Re-reads the active account from the bridge and shows its name and head. Call it after any change to the
/// active account or its skin (account switch, sign in or out, add or remove, skin, variant, cape or reset).
pub fn refresh(ui: &AppWindow, bridge: &Bridge) {
    // The screenshot tour shows its fixture account and must not be replaced by the live account.
    if tour::enabled() {
        return;
    }
    let token = LATEST.begin();
    let b = bridge.clone();
    crate::load(bridge, ui.as_weak(), move |ui, result| {
        if !LATEST.is_current(token) {
            return;
        }
        // A failed list keeps what the header shows now.
        let Ok(model) = result else { return };
        show_account(&ui, &model);
        if let Some((id, name)) = head_target(&model) {
            load_head(&b, &ui, id, name, token);
        }
    });
}

/// The header head for a skin given as base64 PNG (the data sent to or returned by the bridge), or None when it
/// does not decode. Pure, so it can run on any thread.
pub fn head_for_skin(data_b64: &str) -> Option<slint::SharedPixelBuffer<slint::Rgba8Pixel>> {
    let texture = vx_ui_skin::decode_png_b64(data_b64.trim())?;
    vx_ui_skin::head::head_pixels(&texture, HEAD_PX)
}

/// Shows a just-applied skin (base64 PNG) as the header head before the bridge round-trip. It also supersedes any
/// refresh still in flight, so an older reply cannot bring back the previous skin.
pub fn set_skin(ui: &AppWindow, data_b64: &str) {
    if tour::enabled() {
        return;
    }
    let Some(pixels) = head_for_skin(data_b64) else {
        return;
    };
    LATEST.begin();
    set_head(ui, slint::Image::from_rgba8(pixels));
}

/// The one call a skin change makes: shows the applied skin at once (when there is one), then re-reads the
/// active account so the header ends on what the server reports. Use it after upload, variant, cape, reset
/// or a profile switch.
pub fn skin_changed(ui: &AppWindow, bridge: &Bridge, applied_b64: Option<&str>) {
    if let Some(data) = applied_b64 {
        set_skin(ui, data);
    }
    refresh(ui, bridge);
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    use serde_json::json;

    /// Base64 of a PNG, for building test skins.
    fn png_b64(width: u32, height: u32, rgba: &[u8]) -> String {
        let mut bytes = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut bytes, width, height);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(rgba).unwrap();
        }
        STANDARD.encode(bytes)
    }

    fn model(active: &str) -> AccountsModel {
        AccountsModel::from_value(&json!({
            "accounts":[{"id":"a","name":"Pablo","type":"microsoft"},{"id":"b","name":"Mika","type":"elyby"}],
            "active":active,"token_store":"keychain","token_unsaved":""
        }))
    }

    #[test]
    fn stale_reply_is_ignored() {
        let latest = Latest::default();
        let first = latest.begin();
        let second = latest.begin();
        assert!(!latest.is_current(first), "an older reply must not apply");
        assert!(latest.is_current(second));
        // A skin set after the refresh began also supersedes it.
        let third = latest.begin();
        assert!(!latest.is_current(second));
        assert!(latest.is_current(third));
    }

    #[test]
    fn head_follows_the_active_account_on_switch() {
        assert_eq!(head_target(&model("a")), Some(("a".into(), "Pablo".into())));
        // Switching the active account moves the header to the other account.
        assert_eq!(head_target(&model("b")), Some(("b".into(), "Mika".into())));
        assert_eq!(head_target(&AccountsModel::default()), None);
    }

    #[test]
    fn applied_skin_becomes_the_header_head_at_once() {
        let rgba: Vec<u8> = [200u8, 10, 10, 255].repeat(64 * 64);
        let data = png_b64(64, 64, &rgba);
        let head = head_for_skin(&data).expect("a 64x64 skin gives a head");
        assert_eq!((head.width(), head.height()), (HEAD_PX, HEAD_PX));
        let first = head.as_slice()[0];
        assert_eq!((first.r, first.g, first.b, first.a), (200, 10, 10, 255));
        assert!(head_for_skin("not base64 !!").is_none());
        assert!(head_for_skin(&png_b64(8, 8, &[0; 8 * 8 * 4])).is_none());
    }

    #[test]
    fn latest_is_per_instance() {
        // Separate instances do not share tokens, so parallel tests cannot disturb each other.
        let a = Latest::default();
        let b = Latest::default();
        let token = a.begin();
        b.begin();
        assert!(a.is_current(token));
    }
}
