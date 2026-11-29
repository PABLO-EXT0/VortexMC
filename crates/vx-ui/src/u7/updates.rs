//! settings/updates.js: check, read what changed, install. Installing always waits for a click and a confirmation.

use super::settings::Env;
use super::{b, call, n, s, tr, tw, Act, DialogSpec, Ev, Fld};
use crate::kit::format::{format_bytes, format_when};
use serde_json::{json, Value};
use std::sync::Arc;

/// What the page knows about updates: the last `update` status, a running check or install, the last install's outcome.
#[derive(Clone, Debug, Default)]
pub struct State {
    pub status: Option<Value>,
    pub busy: bool,
    /// What the last install did (`update_result`), shown until the page is left.
    pub outcome: Option<Value>,
    /// The "Updating VortexMC" task: `Some(None)` is running without a known fraction.
    pub progress: Option<Option<f64>>,
}

fn outcome_rows(o: &Value) -> Vec<Fld> {
    match s(o, "result") {
        "installer_started" => vec![Fld::banner(
            "success",
            &tr("settings_updates.installing_the_update"),
            &tr("settings_updates.vortexmc_will_close_and_reopen_when"),
        )],
        "replaced" => vec![
            Fld::banner(
                "success",
                &tw(
                    "settings_updates.updated_to_version",
                    &[("version", s(o, "version"))],
                ),
                &tr("settings_updates.quit_and_start_vortexmc_again_to"),
            ),
            Fld::button("upd-quit", &tr("settings_updates.quit_now"), "").primary(),
        ],
        _ => vec![
            Fld::banner(
                "info",
                &tr("settings_updates.downloaded_and_verified"),
                &tr("settings_updates.this_copy_cannot_replace_itself_the"),
            ),
            Fld::button(
                "upd-folder",
                &tr("settings_updates.show_the_file"),
                "folder-open",
            ),
        ],
    }
}

/// The status block of `state()`.
fn status_rows(env: &Env) -> Vec<Fld> {
    let st = &env.update;
    let Some(status) = &st.status else {
        return vec![Fld::note("...")];
    };
    match s(status, "state") {
        "unconfigured" => vec![Fld::banner(
            "info",
            &tr("settings_updates.updates_are_not_set_up"),
            &tr("settings_updates.this_copy_was_built_without_a"),
        )],
        "managed" => vec![Fld::banner(
            "info",
            &tr("settings_updates.updates"),
            s(status, "message"),
        )],
        "error" => vec![Fld::banner(
            "danger",
            &tr("settings_updates.could_not_check_for_updates"),
            s(status, "message"),
        )],
        "available" => {
            let a = &status["asset"];
            let has = !a.is_null();
            let mut body = vec![tw(
                "settings_updates.you_have_current",
                &[("current", s(status, "current"))],
            )];
            if has {
                body.push(tw(
                    "settings_updates.download_bytes",
                    &[("bytes", &format_bytes(n(a, "size"), true))],
                ));
            }
            if !s(status, "message").is_empty() {
                body.push(s(status, "message").to_string());
            }
            let mut out = vec![Fld::banner(
                "success",
                &tw(
                    "common.vortexmc_latest_is_available",
                    &[("latest", s(status, "latest"))],
                ),
                &body.join(" "),
            )];
            if has {
                let label = if s(a, "kind") == "installer" {
                    tr("settings_updates.install_and_restart")
                } else {
                    tr("common.install")
                };
                out.push(
                    Fld::button("upd-install", &label, "download")
                        .primary()
                        .with_enabled(!st.busy),
                );
            }
            if !s(status, "notes").is_empty() {
                out.push(Fld::head(&tr("settings_updates.what_changed")));
                out.push(Fld::note(s(status, "notes")));
            }
            if let Some(p) = st.progress {
                let mut f = Fld::slider(
                    "upd-progress",
                    &tr("settings_updates.install_and_restart"),
                    "",
                    (0.0, 1.0, 0.01),
                    p.unwrap_or(0.0),
                    &p.map_or("...".into(), |p| format!("{}%", (p * 100.0).round() as i64)),
                    false,
                );
                f.enabled = false;
                out.push(f);
            }
            out
        }
        other => {
            let mut text = if other == "current" {
                tw(
                    "settings_updates.you_are_up_to_date_current",
                    &[("current", s(status, "current"))],
                )
            } else {
                tw(
                    "settings_updates.version_current_not_checked_yet",
                    &[("current", s(status, "current"))],
                )
            };
            if n(status, "checked_at") > 0.0 {
                text.push(' ');
                text.push_str(&tw(
                    "settings_updates.last_checked_when",
                    &[(
                        "when",
                        &format_when(n(status, "checked_at") as i64, env.now, env.offset, true),
                    )],
                ));
            }
            vec![Fld::note(&text)]
        }
    }
}

pub fn rows(env: &Env) -> Vec<Fld> {
    let mut out = vec![Fld::head(&tr("settings_updates.updates"))];
    out.extend(status_rows(env));
    if let Some(o) = &env.update.outcome {
        out.extend(outcome_rows(o));
    }
    // nothing to check for: no update source, or Flatpak does the updating
    let no_check = env
        .update
        .status
        .as_ref()
        .is_some_and(|s_| matches!(s(s_, "state"), "unconfigured" | "managed"));
    if !no_check {
        out.push(
            Fld::button("upd-check", &tr("settings_updates.check_now"), "refresh-cw")
                .with_enabled(!env.update.busy),
        );
    }
    out.push(Fld::switch(
        "check_updates",
        &tr("settings_updates.check_automatically"),
        &tr("settings_updates.about_every_6_hours_vortexmc_asks"),
        b(&env.config["launcher"], "check_updates"),
        true,
    ));
    out
}

pub fn on_event(key: &str, ev: &Ev, env: &Env) -> Vec<Act> {
    match (key, ev) {
        ("upd-check", Ev::Press) => vec![Act::UpdateCheck],
        ("upd-install", Ev::Press) => {
            let latest = env
                .update
                .status
                .as_ref()
                .map_or("", |s_| s(s_, "latest"))
                .to_string();
            vec![Act::Dialog(DialogSpec {
                title: tw(
                    "settings_updates.install_vortexmc_latest",
                    &[("latest", &latest)],
                ),
                body: tr("settings_updates.vortexmc_downloads_the_update_checks_that"),
                confirm: tr("settings_updates.download_and_install"),
                danger: false,
                input: None,
                ok: Arc::new(|_| vec![Act::UpdateInstall]),
            })]
        }
        ("upd-folder", Ev::Press) => vec![Act::Run(call("open_folder", vec![json!("updates")]))],
        ("upd-quit", Ev::Press) => vec![Act::Run(call("quit_app", vec![]))],
        _ => vec![],
    }
}

/// Calls the page makes: the check, and the first load (`get_integrations().update`).
pub fn check_call() -> super::Call {
    call("check_for_updates", vec![])
}
pub fn install_call() -> super::Call {
    call("install_update", vec![])
}

/// The task the install runs as, by its backend name.
pub const TASK_NAME: &str = "Updating VortexMC";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::u7::settings::Env;

    fn env(status: Value) -> Env {
        let mut e = Env {
            config: json!({"launcher": {"check_updates": true}}),
            ..Default::default()
        };
        e.update.status = Some(status);
        e
    }
    fn keys(r: &[Fld]) -> Vec<&str> {
        r.iter().map(|f| f.key.as_str()).collect()
    }

    #[test]
    fn available_offers_install_after_a_confirmation() {
        crate::i18n::set_locale("en");
        let e = env(
            json!({"state": "available", "latest": "1.2.0", "current": "1.1.0", "asset": {"kind": "installer", "size": 5242880}, "notes": "Fixes"}),
        );
        let r = rows(&e);
        assert!(keys(&r).contains(&"upd-install"));
        assert!(keys(&r).contains(&"upd-check"));
        let acts = on_event("upd-install", &Ev::Press, &e);
        // nothing is installed by the click itself: it opens the confirmation
        let Act::Dialog(d) = &acts[0] else {
            panic!("no dialog")
        };
        assert!(d.title.contains("1.2.0"));
        assert_eq!((d.ok)(""), vec![Act::UpdateInstall]);
    }

    #[test]
    fn unconfigured_has_no_check_button_and_error_says_why() {
        crate::i18n::set_locale("en");
        let r = rows(&env(json!({"state": "unconfigured"})));
        assert!(!keys(&r).contains(&"upd-check"));
        let r = rows(&env(json!({"state": "error", "message": "offline"})));
        assert_eq!(r[1].text, "offline");
    }

    #[test]
    fn outcomes_word_each_result() {
        crate::i18n::set_locale("en");
        let mut e = env(json!({"state": "current", "current": "1.1.0"}));
        e.update.outcome = Some(json!({"result": "replaced", "version": "1.2.0"}));
        assert!(keys(&rows(&e)).contains(&"upd-quit"));
        e.update.outcome = Some(json!({"result": "downloaded"}));
        assert!(keys(&rows(&e)).contains(&"upd-folder"));
        e.update.outcome = Some(json!({"result": "installer_started"}));
        let r = rows(&e);
        assert!(!keys(&r).contains(&"upd-quit"));
    }

    #[test]
    fn calls_match_the_js() {
        for n in [
            "check_for_updates",
            "install_update",
            "open_folder",
            "quit_app",
            "set_config",
            "get_integrations",
        ] {
            assert!(
                crate::u7::testing::js_calls("pages/settings/updates.js", n),
                "{n}"
            );
        }
        assert_eq!(check_call().name, "check_for_updates");
        assert_eq!(TASK_NAME, "Updating VortexMC");
    }

    #[test]
    fn a_flatpak_copy_offers_no_check_or_install() {
        let r = rows(&env(
            json!({"state": "managed", "message": "Update it with Flatpak."}),
        ));
        let k = keys(&r);
        assert!(!k.contains(&"upd-check") && !k.contains(&"upd-install"));
    }
}
