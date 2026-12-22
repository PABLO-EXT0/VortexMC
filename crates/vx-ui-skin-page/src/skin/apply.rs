//! Choosing a skin on the Skin page. The figure wears it at once; the account's upload then runs in the background,
//! and a failure puts the account's own skin back on the figure. My skins, Catalog and the recent looks all use this.
use super::{
    act, build_figure, card_at, clear_custom_skin, current_account, dressing, fail, fail_with,
    load_profile, push_figure, show, still_on, MODEL,
};
use serde_json::Value;
use vx_ui_accounts::header;
use vx_ui_bridge::{ApiError, Bridge};
use vx_ui_skin::page::Card;
use vx_ui_slint::AppWindow;

/// What the backend says for an Ely.by account. Its skins are changed on ely.by, so the page does not try.
const ELY_MESSAGE: &str = "Skins of an Ely.by account are changed on ely.by.";

/// The shelf card at `index` (or the recent look at `index`) is chosen.
pub fn apply_at(ui: &AppWindow, bridge: &Bridge, index: i32) {
    if let Some(card) = card_at(index) {
        wear_and_upload(ui, bridge, card);
    }
}

/// Puts `card` on the figure, then uploads it as the account's skin. A catalog skin whose PNG is not here yet is
/// downloaded first, and it is worn when the download returns.
pub fn wear_and_upload(ui: &AppWindow, bridge: &Bridge, card: Card) {
    if MODEL.with(|m| m.borrow().account_type == "elyby") {
        fail_with(ELY_MESSAGE);
        show(ui);
        return;
    }
    let Some(intent) = MODEL.with(|m| m.borrow().apply_card_call(&card)) else {
        return;
    };
    let account = current_account();
    if intent.method == "skin_texture" {
        act(ui, bridge, intent, move |ui, b, result| match result {
            Ok(value) => {
                // The account changed while the skin downloaded: the new account's page is already shown.
                if !still_on(&account) {
                    return;
                }
                let png = value.as_str().unwrap_or_default().to_owned();
                let Some(upload) =
                    MODEL.with(|m| m.borrow().upload_downloaded_skin_call(&png, &card))
                else {
                    fail_with("This skin cannot be applied");
                    return;
                };
                wear(ui, &png, &card.variant);
                act(ui, b, upload, finish(account, png));
            }
            Err(e) => fail(e),
        });
    } else {
        let png = card.texture.clone().unwrap_or_default();
        wear(ui, &png, &card.variant);
        act(ui, bridge, intent, finish(account, png));
    }
}

/// The figure wears `png` in the arms of `variant` at once. The account's upload comes after.
fn wear(ui: &AppWindow, png: &str, variant: &str) {
    MODEL.with(|m| {
        let mut m = m.borrow_mut();
        m.preview_png = Some(png.to_owned());
        m.set_arm_model(variant);
        m.mark_worn();
    });
    clear_custom_skin();
    build_figure();
    push_figure(ui);
}

/// After the upload: the account's profile and figure reload, and the header shows the new head. A failure reloads the
/// profile, so the figure goes back to the account's own skin, and shows the error.
fn finish(
    account: Option<String>,
    png: String,
) -> impl FnOnce(&AppWindow, &Bridge, Result<Value, ApiError>) + Send + 'static {
    move |ui, bridge, result| {
        if !still_on(&account) {
            return;
        }
        match result {
            Ok(_) => {
                clear_custom_skin();
                load_profile(ui, bridge);
                header::skin_changed(ui, bridge, Some(&png));
                dressing::refresh(ui, bridge);
            }
            Err(e) => {
                load_profile(ui, bridge);
                fail(e);
            }
        }
    }
}
