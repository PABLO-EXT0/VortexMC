//! pages/instance/horizon_trust.js: the trust gate. Names, versions, sha256, signature and source of every mod, the
//! commit it builds on, the profile, the estimate and the hosts it contacts, and an explicit yes that is never on by
//! default. Nothing here can start a build alone: the backend hands out a one-use token only for the review shown here,
//! and this module is the only place a `Token` is made, after the box was ticked and `horizon_native_confirm` accepted it.

use super::{al, bo, fmt_bytes, st, tr, tw};
use crate::kit::ui::BannerKind;
use crate::pages::port::{Api, Ask, Block, Button, ButtonKind, ToastKind, Ui};
use serde_json::{json, Value};

/// The confirmation token of one review. Private field and constructor: `confirm` is the only way to get one.
#[derive(Debug, PartialEq)]
pub struct Token(String);

impl Token {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// `SIGNATURE`: (label, badge kind).
pub fn signature(sig: &str) -> (String, &'static str) {
    match sig {
        "minisign" => (tr("horizon_native.sig_minisign"), "ok"),
        "registry" => (tr("horizon_native.sig_registry"), ""),
        _ => (tr("horizon_native.sig_unsigned"), "warn"),
    }
}

pub fn profile_name(profile: &str) -> String {
    tr(match profile {
        "dev" => "horizon_native.profile_dev",
        "release" => "horizon_native.profile_release",
        _ => "horizon_native.profile_performance",
    })
}

pub fn source_text(source: &str) -> String {
    tr(match source {
        "registry" => "horizon_native.source_registry",
        "unverified" => "horizon_native.source_unverified",
        _ => "horizon_native.source_local",
    })
}

/// `estimateText`.
pub fn estimate_text(est: &Value) -> String {
    if est.is_null() || est["minutes_high"].as_f64().unwrap_or(0.0) == 0.0 {
        return tr("horizon_native.estimate_none");
    }
    let n = |k: &str| est[k].as_f64().unwrap_or(0.0);
    tw(
        "horizon_native.estimate",
        &[
            ("low", &format!("{}", n("minutes_low"))),
            ("high", &format!("{}", n("minutes_high"))),
            ("size", &fmt_bytes(n("bytes"))),
            ("free", &fmt_bytes(n("free_bytes"))),
        ],
    )
}

fn text(t: String) -> Block {
    Block::Text {
        text: t,
        dim: true,
        warn: false,
    }
}

/// The dialog, in the JS order. Pure data: tests read it exactly as the player would.
pub fn dialog(review: &Value) -> Ask {
    let mut b: Vec<Block> = vec![Block::Banner {
        kind: BannerKind::Warning,
        title: Some(st(review, "sentence").to_string()),
        body: tr("horizon_native.trust_body"),
    }];
    if !st(review, "warning").is_empty() {
        b.push(Block::Banner {
            kind: BannerKind::Danger,
            title: Some(tr("horizon_native.trust_unsigned_title")),
            body: st(review, "warning").into(),
        });
    }
    let foreign = al(review, "foreign");
    if !foreign.is_empty() {
        b.push(Block::Banner {
            kind: BannerKind::Danger,
            title: Some(tr("horizon_native.trust_try_title")),
            body: st(review, "try_warning").into(),
        });
        for f in foreign {
            b.push(text(tw(
                "horizon_native.trust_foreign",
                &[("id", st(f, "id")), ("commit", st(f, "commit"))],
            )));
        }
    }
    for m in al(review, "mods") {
        let (label, kind) = signature(st(m, "signature"));
        b.push(Block::Text {
            text: format!("{} {} · {}", st(m, "id"), st(m, "version"), label),
            dim: false,
            warn: kind == "warn",
        });
        b.push(text(source_text(st(m, "source"))));
        b.push(Block::Mono {
            text: st(m, "sha256").into(),
        });
    }
    b.push(text(tw(
        "horizon_native.trust_target",
        &[
            ("commit", st(review, "commit")),
            ("base", st(review, "base")),
        ],
    )));
    b.push(text(tw(
        "horizon_native.trust_profile",
        &[("profile", &profile_name(st(review, "profile")))],
    )));
    if bo(review, "isolate") {
        b.push(text(tr("horizon_native.trust_isolate")));
    }
    b.push(text(estimate_text(&review["estimate"])));
    b.push(text(tr("horizon_native.trust_hosts")));
    if !st(review, "note").is_empty() {
        b.push(text(st(review, "note").into()));
    }
    b.push(Block::Check {
        id: "accept",
        label: tr("horizon_native.trust_accept"),
        hint: String::new(),
        required: true,
    });
    Ask {
        title: tr("horizon_native.trust_title"),
        blocks: b,
        buttons: vec![Button::new(
            "confirm",
            tr("horizon_native.trust_build"),
            ButtonKind::Danger,
        )],
        has_confirm: true,
    }
}

/// Resolves with a confirmation token, or None when the player backs out (or the backend refuses). The data sent is
/// `horizon_native_confirm(review_id, fingerprint, accepted)` with `accepted` true only if the box was ticked.
pub fn confirm(api: &dyn Api, ui: &dyn Ui, review: &Value) -> Option<Token> {
    let r = ui.ask(dialog(review));
    if !r.pressed("confirm") || !r.ticked("accept") {
        return None; // the button is asleep without the tick; a reply without it is not consent
    }
    match api.call(
        "horizon_native_confirm",
        vec![
            review["review_id"].clone(),
            review["fingerprint"].clone(),
            json!(true),
        ],
    ) {
        Ok(v) => v.as_str().map(|t| Token(t.to_string())),
        // the JS wrote the message on the dialog's button; the dialog is gone here, so it is a toast
        Err(e) => {
            ui.toast(ToastKind::Error, &e.message);
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::port::testkit::*;

    fn kinds(a: &Ask) -> Vec<&'static str> {
        a.blocks
            .iter()
            .map(|b| match b {
                Block::Banner {
                    kind: BannerKind::Warning,
                    ..
                } => "banner-warning",
                Block::Banner { .. } => "banner-danger",
                Block::Text { dim: true, .. } => "dim",
                Block::Text { warn: true, .. } => "warn",
                Block::Text { .. } => "text",
                Block::Mono { .. } => "mono",
                Block::Check { .. } => "check",
                _ => "other",
            })
            .collect()
    }

    #[test]
    fn the_dialog_says_everything_in_the_js_order() {
        crate::i18n::set_locale("en");
        let a = dialog(&super::super::fx::review());
        assert_eq!(a.title, "Build these mods?");
        assert_eq!(
            kinds(&a),
            [
                "banner-warning",
                "banner-danger",
                "text",
                "dim",
                "mono",
                "warn",
                "dim",
                "mono",
                "dim",
                "dim",
                "dim",
                "dim",
                "dim",
                "check"
            ]
        );
        let b = &a.blocks;
        assert!(
            matches!(&b[0], Block::Banner { title: Some(t), body, .. } if t == "This compiles and runs code from these mods on your computer." && body.starts_with("Native mods are not sandboxed"))
        );
        assert!(
            matches!(&b[1], Block::Banner { title: Some(t), .. } if t == "Not signed and not from the registry")
        );
        // mod 1: id, version, signature; its source; its hash
        assert!(
            matches!(&b[2], Block::Text { text, warn: false, dim: false } if text == "lumen_hud 1.2.0 · Minisign verified")
        );
        assert!(matches!(&b[3], Block::Text { text, .. } if text == "From Horizon's registry"));
        assert!(matches!(&b[4], Block::Mono { text } if text.len() == 64));
        // mod 2 is unsigned and local
        assert!(
            matches!(&b[5], Block::Text { text, warn: true, .. } if text == "pocket_map 1.2.0 · Unsigned")
        );
        assert!(
            matches!(&b[6], Block::Text { text, .. } if text == "Added from a file on this computer")
        );
        assert!(
            matches!(&b[8], Block::Text { text, .. } if text == "Builds on Horizon commit a1b2c3d, starting from Nightly 2026-11-03.")
        );
        assert!(matches!(&b[9], Block::Text { text, .. } if text == "Build profile: Performance."));
        assert!(
            matches!(&b[10], Block::Text { text, .. } if text == "About 20 to 30 minutes and 6 GB of disk. 92 GB free.")
        );
        assert!(
            matches!(&b[11], Block::Text { text, .. } if text.starts_with("This downloads Rust from static.rust-lang.org"))
        );
        assert!(
            matches!(&b[12], Block::Text { text, .. } if text.starts_with("A listing is not an endorsement"))
        );
        assert!(
            matches!(&b[13], Block::Check { id: "accept", required: true, label, .. } if label == "I trust these mods and want to build them")
        );
        assert_eq!(a.buttons[0].label, "I trust these mods: build");
        assert_eq!(a.buttons[0].kind, ButtonKind::Danger);
    }

    #[test]
    fn foreign_mods_the_isolate_note_and_a_clean_review_change_the_dialog() {
        crate::i18n::set_locale("en");
        let mut r = super::super::fx::review();
        r["warning"] = json!("");
        r["note"] = json!("");
        r["isolate"] = json!(true);
        r["foreign"] = json!([{"id": "lumen_hud", "commit": "a1b2c3d"}]);
        r["try_warning"] = json!("These mods were made for other Horizon versions.");
        r["estimate"] = json!({"minutes_high": 0});
        let a = dialog(&r);
        assert!(
            matches!(&a.blocks[1], Block::Banner { title: Some(t), body, .. } if t == "Built on a different Horizon than these mods were made for" && body.starts_with("These mods were made for other"))
        );
        assert!(
            matches!(&a.blocks[2], Block::Text { text, .. } if text == "lumen_hud was made for commit a1b2c3d")
        );
        assert!(a.blocks.iter().any(|b| matches!(b, Block::Text { text, .. } if text.starts_with("A mod that stops the build is left out"))));
        assert!(a
            .blocks
            .iter()
            .any(|b| matches!(b, Block::Text { text, .. } if text == "Nothing to build.")));
        assert!(!a.blocks.iter().any(
            |b| matches!(b, Block::Banner { title: Some(t), .. } if t.starts_with("Not signed"))
        ));
        assert_eq!(estimate_text(&json!(null)), "Nothing to build.");
    }

    #[test]
    fn the_tick_is_required_and_never_on_by_default() {
        crate::i18n::set_locale("en");
        let a = dialog(&super::super::fx::review());
        assert!(a
            .blocks
            .iter()
            .any(|b| matches!(b, Block::Check { required: true, .. })));
        // the real dialog keeps the button asleep until the box is ticked
        let (tx, rx) = std::sync::mpsc::channel();
        let mut f = crate::pages::dialogs::AskForm::new(a, tx);
        use crate::pages::dialogs::Form;
        assert!(
            !f.buttons()
                .iter()
                .find(|b| b.id == "confirm")
                .unwrap()
                .enabled
        );
        assert!(!f.press("confirm"), "a stray press does nothing");
        assert!(rx.try_recv().is_err());
        assert!(
            !f.blocks()
                .iter()
                .find(|b| b.kind == "check")
                .unwrap()
                .checked
        );
        f.check("accept", true);
        assert!(
            f.buttons()
                .iter()
                .find(|b| b.id == "confirm")
                .unwrap()
                .enabled
        );
        f.check("accept", false);
        assert!(
            !f.buttons()
                .iter()
                .find(|b| b.id == "confirm")
                .unwrap()
                .enabled
        );
        f.check("accept", true);
        assert!(f.press("confirm"));
        let r = rx.try_recv().unwrap();
        assert!(r.pressed("confirm") && r.ticked("accept"));
    }

    #[test]
    fn confirm_sends_the_review_ids_and_yes_and_returns_the_token() {
        crate::i18n::set_locale("en");
        let api = FakeApi::new();
        api.ok("horizon_native_confirm", json!("token-1"));
        let ui = FakeUi::default();
        ui.ticked("confirm", &["accept"]);
        let t = confirm(&api, &ui, &super::super::fx::review()).unwrap();
        assert_eq!(t.as_str(), "token-1");
        assert_eq!(
            api.calls("horizon_native_confirm"),
            vec![vec![json!("review"), json!("print"), json!(true)]]
        );
    }

    #[test]
    fn backing_out_or_an_untick_reply_gets_no_token_and_no_call() {
        crate::i18n::set_locale("en");
        let api = FakeApi::new();
        api.ok("horizon_native_confirm", json!("token-1"));
        let ui = FakeUi::default();
        assert!(
            confirm(&api, &ui, &super::super::fx::review()).is_none(),
            "closed"
        );
        ui.press("confirm"); // pressed, but the box was not ticked
        assert!(confirm(&api, &ui, &super::super::fx::review()).is_none());
        assert!(
            api.calls("horizon_native_confirm").is_empty(),
            "consent was never given, so nothing is sent"
        );
    }

    #[test]
    fn a_refused_confirmation_is_shown_and_gives_no_token() {
        crate::i18n::set_locale("en");
        let api = FakeApi::new();
        api.set(
            "horizon_native_confirm",
            Err(err(
                "trust_required",
                "Review the mods again before building.",
            )),
        );
        let ui = FakeUi::default();
        ui.ticked("confirm", &["accept"]);
        assert!(confirm(&api, &ui, &super::super::fx::review()).is_none());
        assert_eq!(ui.toast_texts(), ["Review the mods again before building."]);
    }
}
