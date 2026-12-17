//! components/states.js: loading / empty / error / offline / not-found. Pure: what each state says and offers.

use vx_ui_base::bridge::ApiError;
use vx_ui_base::i18n::{t, t_with};

/// `STATES`: (label, badge kind) of `status.state`.
pub fn state_badge(state: &str) -> (String, &'static str) {
    match state {
        "up_to_date" => (t("horizon_native.up_to_date"), "ok"),
        "needs_rebuild" => (t("horizon_native.needs_rebuild"), "warn"),
        "not_built" => (t("horizon_native.not_built"), "warn"),
        "failed" => (t("horizon_native.build_failed"), "bad"),
        "mismatch" => (t("horizon_native.cannot_build"), "bad"),
        _ => (t("horizon_native.plain"), ""),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Normal,
    Danger,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Empty {
    pub icon: Option<String>,
    pub title: String,
    pub body: String,
    pub tone: Tone,
    /// No card chrome, for inside a popover.
    pub flat: bool,
}

pub fn empty(title: &str, body: &str, icon: Option<&str>, tone: Tone, flat: bool) -> Empty {
    Empty {
        icon: icon.map(Into::into),
        title: title.into(),
        body: body.into(),
        tone,
        flat,
    }
}

/// Page skeleton: a title bar and two cards.
pub const SKELETON_BLOCKS: [&str; 3] = ["sk-title", "sk-card", "sk-card"];

/// Row-shaped placeholders: a mark and two lines, the second short.
pub fn skeleton_rows(n: usize) -> usize {
    n
}

#[derive(Debug, Clone, PartialEq)]
pub struct Notice {
    pub title: String,
    pub body: String,
    /// "Code: x" line when the error has a code.
    pub code: Option<String>,
    pub retry: Option<String>,
}

/// errorState(err, retry): the whole-page failure card.
pub fn error_state(err: &ApiError, can_retry: bool) -> Notice {
    Notice {
        title: t("states.something_went_wrong"),
        body: err.message.clone(),
        code: (!err.code.is_empty()).then(|| t_with("states.code_code", &[("code", &err.code)])),
        retry: can_retry.then(|| t("common.try_again")),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Inline {
    pub offline: bool,
    pub title: String,
    pub body: String,
    pub retry: Option<String>,
}

/// inlineError: a failed part of a page; offline and network errors say "You are offline".
pub fn inline_error(err: &ApiError, can_retry: bool) -> Inline {
    let offline = matches!(err.code.as_str(), "offline" | "network");
    Inline {
        offline,
        title: if offline {
            t("states.you_are_offline")
        } else {
            t("states.that_did_not_load")
        },
        body: err.message.clone(),
        retry: can_retry.then(|| t("common.try_again")),
    }
}

pub fn not_found(path: &str) -> (String, String, String) {
    (
        t("states.page_not_found"),
        t_with("states.there_is_no_page_at_path", &[("path", path)]),
        t("states.go_home"),
    )
}

/// noBackendState: shown when the bridge is missing (never in the native build, kept for the gallery).
pub fn no_backend(message: &str) -> (String, String) {
    (t("states.vortexmc_is_not_connected"), message.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn err(code: &str) -> ApiError {
        ApiError {
            code: code.into(),
            message: "It broke".into(),
            details: json!({}),
        }
    }

    #[test]
    fn error_card_shows_code_and_retry_only_when_present() {
        vx_ui_base::i18n::set_locale("en");
        let n = error_state(&err("boom"), true);
        assert_eq!(
            (n.title.as_str(), n.code.as_deref(), n.retry.as_deref()),
            (
                "Something went wrong",
                Some("Code: boom"),
                Some("Try again")
            )
        );
        let n = error_state(&err(""), false);
        assert!(n.code.is_none() && n.retry.is_none());
    }

    #[test]
    fn offline_and_network_are_the_offline_banner() {
        vx_ui_base::i18n::set_locale("en");
        for c in ["offline", "network"] {
            let i = inline_error(&err(c), true);
            assert!(i.offline);
            assert_eq!(i.title, "You are offline");
        }
        let i = inline_error(&err("x"), false);
        assert!(!i.offline && i.title == "That did not load" && i.retry.is_none());
    }

    #[test]
    fn not_found_names_the_path() {
        vx_ui_base::i18n::set_locale("en");
        assert_eq!(
            not_found("#/zzz"),
            (
                "Page not found".into(),
                "There is no page at #/zzz.".into(),
                "Go home".into()
            )
        );
        assert_eq!(no_backend("m").0, "VortexMC is not connected");
    }

    #[test]
    fn empty_state_flags() {
        let e = empty("t", "b", Some("bell"), Tone::Danger, true);
        assert!(e.flat && e.tone == Tone::Danger && e.icon.as_deref() == Some("bell"));
        assert_eq!(SKELETON_BLOCKS.len(), 3);
        assert_eq!(skeleton_rows(4), 4);
    }
}
