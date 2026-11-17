//! pages/security.js, security/data.js, security/audit.js: one verdict, what protects the player, what is (not) sent
//! anywhere, the tools to clean up or share a redacted report, and the local audit log.

use super::{call, n, s, tr, tw, Act, DialogSpec, Done, Ev, Fld};
use crate::kit::format::{format_bytes, time_ago};
use serde_json::{json, Value};
use std::sync::Arc;

#[derive(Clone, Debug, Default)]
pub struct State {
    pub status: Option<Result<Value, String>>,
    pub audit: Option<Result<Vec<Value>, String>>,
    /// The audit filter: an action id, "" for everything.
    pub action: String,
    pub query: String,
}

/// (label, badge kind) of a protection's state.
pub fn state_label(state: &str) -> (String, &'static str) {
    match state {
        "ok" => (tr("security.active"), "ok"),
        "warn" => (tr("security.check"), "warn"),
        "bad" => (tr("security.problem"), "bad"),
        _ => (tr("common.off"), ""),
    }
}

/// The verdict's headline and sub line.
pub fn verdict(s_: &Value) -> (String, String, &'static str) {
    let items = s_["items"].as_array().cloned().unwrap_or_default();
    let active = items.iter().filter(|i| i["state"] == "ok").count();
    let worst = s(s_, "worst");
    let title = match worst {
        "ok" => tr(if active == items.len() {
            "security.all_protections_are_active"
        } else {
            "security.nothing_needs_attention"
        }),
        "bad" => tr("security.a_protection_is_not_working"),
        _ => tr("security.a_protection_needs_a_look"),
    };
    let sub = if worst == "ok" {
        tw(
            "security.active_count",
            &[
                ("active", &active.to_string()),
                ("total", &items.len().to_string()),
            ],
        )
    } else {
        tr("security.see_the_list_below")
    };
    let kind = match worst {
        "ok" => "success",
        "bad" => "danger",
        _ => "warning",
    };
    (title, sub, kind)
}

/// The audit log's action words.
pub fn audit_label(action: &str) -> String {
    let key = match action {
        "install" => "common.installed",
        "delete" => "security_audit.deleted",
        "launch" => "security_audit.launched",
        "import" => "security_audit.imported",
        "java_path_change" => "security_audit.java_path_changed",
        "jvm_args_change" => "security_audit.jvm_arguments_changed",
        "open_external_url" => "security_audit.opened_an_outside_site",
        "clear_caches" => "security_audit.cleared_caches",
        "clear_tokens" => "security_audit.forgot_sign_ins",
        "sign_in" => "security_audit.signed_in",
        "sign_out" => "security_audit.signed_out",
        "export_diagnostics" => "security_audit.exported_diagnostics",
        "clear_audit" => "security_audit.cleared_this_log",
        _ => return action.to_string(),
    };
    tr(key)
}

/// `detail(e)`: every field but time and action, "key: value" joined by " · ". Values are text, never markup.
pub fn audit_detail(e: &Value) -> String {
    e.as_object()
        .into_iter()
        .flatten()
        .filter(|(k, _)| *k != "t" && *k != "action")
        .map(|(k, v)| {
            let text = match v {
                Value::String(x) => x.clone(),
                other => other.to_string(),
            };
            format!("{}: {text}", k.replace('_', " "))
        })
        .collect::<Vec<_>>()
        .join(" · ")
}

fn shown<'a>(entries: &'a [Value], action: &str, query: &str) -> Vec<&'a Value> {
    let q = query.trim().to_lowercase();
    entries
        .iter()
        .filter(|e| {
            (action.is_empty() || s(e, "action") == action)
                && (q.is_empty()
                    || format!("{} {}", audit_label(s(e, "action")), audit_detail(e))
                        .to_lowercase()
                        .contains(&q))
        })
        .collect()
}

pub fn rows(st: &State, now: i64, offset: i64) -> Vec<Fld> {
    let mut out = vec![];
    let status = match &st.status {
        None => return vec![Fld::note("...")],
        Some(Err(e)) => {
            return vec![
                Fld::banner("danger", &tr("states.something_went_wrong"), e),
                Fld::button("sec-retry", &tr("common.try_again"), "refresh-cw"),
            ]
        }
        Some(Ok(v)) => v,
    };
    let (title, sub, kind) = verdict(status);
    out.push(Fld::banner(kind, &title, &sub));
    out.push(Fld::button(
        "sec-back",
        &tr("common.settings"),
        "arrow-left",
    ));
    out.push(Fld::head(&tr("security.protections")));
    for i in status["items"].as_array().into_iter().flatten() {
        let (label, kind) = state_label(s(i, "state"));
        let mut f = Fld::actions("sec-item", s(i, "label"), s(i, "detail"), &[]);
        f.kind = "prot";
        f.text = label;
        f.placeholder = kind.into();
        f.icon = match kind {
            "ok" => "shield-check",
            "warn" => "triangle-alert",
            "bad" => "circle-x",
            _ => "info",
        }
        .into();
        out.push(f);
    }
    out.push(Fld::head(&tr("security.privacy")));
    for p in status["privacy"].as_array().into_iter().flatten() {
        out.push(Fld::note(p.as_str().unwrap_or("")));
    }
    let stats = &status["stats"];
    out.push(Fld::head(&tr("security_data.your_data")));
    out.push(Fld::actions(
        "sec-caches",
        &tr("security_data.caches"),
        &tw(
            "security_data.bytes_of_saved_web_answers_and",
            &[("bytes", &format_bytes(n(stats, "cache_bytes"), true))],
        ),
        &[("clear", tr("security_data.clear_caches_2"), true)],
    ));
    let tokens = n(stats, "tokens") as i64;
    out.push(Fld::actions(
        "sec-tokens",
        &tr("security_data.stored_sign_ins"),
        &if stats["microsoft_login"].as_bool().unwrap_or(false) {
            crate::i18n::t_count("security_data.tokens_stored", tokens, &[])
        } else {
            tr("security_data.microsoft_sign_in_is_off_so")
        },
        &[("forget", tr("security_data.forget_sign_ins"), tokens > 0)],
    ));
    out.push(Fld::actions(
        "sec-diag",
        &tr("security_data.diagnostics"),
        &tr("security_data.a_zip_with_logs_and_system"),
        &[("export", tr("security_data.export_diagnostics"), true)],
    ));
    // these rows say what their button does in words, not with an icon
    let n_rows = out.len();
    for f in out[n_rows - 3..].iter_mut() {
        f.icons = vec![String::new(); f.ids.len()];
    }
    out.push(Fld::head(&tr("security_audit.audit_log")));
    out.push(Fld::note(&tr(
        "security_audit.kept_on_this_computer_only_with",
    )));
    match &st.audit {
        None => out.push(Fld::note("...")),
        Some(Err(e)) => out.push(Fld::banner("danger", "", e)),
        Some(Ok(entries)) => {
            out.push(
                Fld::button("audit-clear", &tr("security_audit.clear_log"), "trash-2")
                    .with_enabled(!entries.is_empty()),
            );
            if !entries.is_empty() {
                out.push(Fld::text(
                    "audit-search",
                    &tr("security_audit.search"),
                    "",
                    &st.query,
                    &tr("security_audit.search"),
                ));
                let mut kinds: Vec<String> = vec![];
                for e in entries {
                    let a = s(e, "action").to_string();
                    if !kinds.contains(&a) {
                        kinds.push(a);
                    }
                }
                let mut opts: Vec<(&str, String)> = vec![("", tr("security_audit.everything"))];
                opts.extend(kinds.iter().map(|k| (k.as_str(), audit_label(k))));
                out.push(Fld::select(
                    "audit-action",
                    &tr("security_audit.filter"),
                    "",
                    &opts,
                    &st.action,
                ));
            }
            let list = shown(entries, &st.action, &st.query);
            if !list.is_empty() {
                for e in list {
                    out.push(Fld::actions(
                        "audit-row",
                        &audit_label(s(e, "action")),
                        &format!(
                            "{} · {}",
                            audit_detail(e),
                            time_ago(n(e, "t") as i64, now, offset)
                        ),
                        &[],
                    ));
                }
            } else if !entries.is_empty() {
                out.push(Fld::note(&tr("security_audit.nothing_matches")));
            } else {
                out.push(Fld::head(&tr("security_audit.nothing_recorded_yet")));
                out.push(Fld::note(&tr(
                    "security_audit.installs_deletions_launches_imports_and_changes",
                )));
            }
        }
    }
    out
}

fn confirm(title: String, body: String, confirm: String, danger: bool, then: Vec<Act>) -> Act {
    Act::Dialog(DialogSpec {
        title,
        body,
        confirm,
        danger,
        input: None,
        ok: Arc::new(move |_| then.clone()),
    })
}

pub fn on_event(key: &str, ev: &Ev) -> Vec<Act> {
    match (key, ev) {
        ("sec-back", Ev::Press) => vec![Act::Go("#/settings?section=security".into())],
        ("sec-retry", Ev::Press) => vec![Act::Reload],
        ("sec-caches", Ev::Choose(_)) => vec![confirm(
            tr("security_data.clear_caches"),
            tr("security_data.saved_web_answers_and_compatibility_checks"),
            tr("security_data.clear_caches_2"),
            false,
            vec![Act::RunThen(
                call("clear_caches", vec![]),
                Done::Say(|r| {
                    (
                        "success",
                        tw(
                            "security_data.freed_bytes",
                            &[("bytes", &format_bytes(n(r, "freed"), true))],
                        ),
                    )
                }),
            )],
        )],
        ("sec-tokens", Ev::Choose(_)) => vec![confirm(
            tr("security_data.forget_stored_sign_ins"),
            tr("security_data.accounts_stay_listed_but_ask_you"),
            tr("security_data.forget_sign_ins"),
            true,
            vec![Act::RunThen(
                call("clear_stored_tokens", vec![]),
                Done::Say(|r| {
                    let c = n(r, "cleared") as i64;
                    (
                        "info",
                        if c > 0 {
                            tw("security.forgot", &[("count", &c.to_string())])
                        } else {
                            tr("security_data.no_sign_ins_were_stored")
                        },
                    )
                }),
            )],
        )],
        ("sec-diag", Ev::Choose(_)) => vec![Act::PreviewDiagnostics],
        ("audit-clear", Ev::Press) => vec![confirm(
            tr("security_audit.clear_the_audit_log"),
            tr("security_audit.every_entry_is_removed_this_cannot"),
            tr("security_audit.clear_the_log"),
            true,
            vec![Act::RunThen(call("clear_audit_log", vec![]), Done::Reload)],
        )],
        ("audit-search", Ev::Text(_)) | ("audit-action", Ev::Choose(_)) => vec![Act::Redraw],
        _ => vec![],
    }
}

/// The calls the page makes on load: the status (with its stats) and the last 200 audit entries.
pub fn status_call() -> super::Call {
    call("get_security_status", vec![])
}
pub fn audit_call() -> super::Call {
    call("list_audit_log", vec![json!(200)])
}

/// The diagnostics preview dialog: exactly what goes into the file, before anything is saved.
pub fn diagnostics_rows(p: &Value) -> Vec<Fld> {
    let mut out = vec![Fld::banner(
        "info",
        &tw(
            "security.redacted",
            &[("count", &(n(p, "redactions") as i64).to_string())],
        ),
        &tr("security_data.tokens_keys_e_mail_addresses_your"),
    )];
    for f in p["files"].as_array().into_iter().flatten() {
        let r = n(f, "redactions") as i64;
        let badge = if r > 0 {
            tw("security_data.hidden", &[("count", &r.to_string())])
        } else {
            tr("security_data.nothing_to_hide")
        };
        out.push(Fld::actions(
            "diag-file",
            s(f, "name"),
            &format!("{} · {badge}", format_bytes(n(f, "size"), true)),
            &[],
        ));
    }
    let notes: Vec<&str> = p["notes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    if !notes.is_empty() {
        out.push(Fld::note(&notes.join(" ")));
    }
    out.push(Fld::head(&tr("security_data.system_information")));
    out.push(Fld::note(s(p, "system")));
    out
}

pub fn save_call(handle: &Value) -> super::Call {
    call("save_diagnostics", vec![handle.clone()])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status() -> Value {
        json!({"worst": "ok", "items": [{"label": "A", "detail": "d", "state": "ok"}, {"label": "B", "detail": "e", "state": "off"}],
               "privacy": ["Nothing is sent"], "stats": {"cache_bytes": 2048, "microsoft_login": true, "tokens": 2}})
    }

    #[test]
    fn verdict_words_follow_the_worst_state() {
        crate::i18n::set_locale("en");
        let (t, sub, kind) = verdict(&status());
        assert_eq!(kind, "success");
        assert_eq!(
            t,
            tr("security.nothing_needs_attention"),
            "one protection is off by choice: calm"
        );
        assert!(sub.contains('1') && sub.contains('2'));
        let mut s2 = status();
        s2["worst"] = json!("bad");
        assert_eq!(verdict(&s2).2, "danger");
        s2["worst"] = json!("warn");
        assert_eq!(verdict(&s2).2, "warning");
    }

    #[test]
    fn data_tools_ask_before_acting() {
        crate::i18n::set_locale("en");
        for (key, call_name) in [
            ("sec-caches", "clear_caches"),
            ("sec-tokens", "clear_stored_tokens"),
            ("audit-clear", "clear_audit_log"),
        ] {
            let ev = if key == "audit-clear" {
                Ev::Press
            } else {
                Ev::Choose("x".into())
            };
            let acts = on_event(key, &ev);
            assert_eq!(acts.len(), 1, "{key}: nothing runs before the confirmation");
            let Act::Dialog(d) = &acts[0] else {
                panic!("{key}: no dialog")
            };
            let ran = (d.ok)("");
            assert!(
                matches!(&ran[0], Act::RunThen(c, _) if c.name == call_name),
                "{key}"
            );
        }
        // forgetting sign-ins and clearing the log are dangerous, clearing caches is not
        let Act::Dialog(d) = &on_event("sec-tokens", &Ev::Choose("x".into()))[0] else {
            panic!()
        };
        assert!(d.danger);
        let Act::Dialog(d) = &on_event("sec-caches", &Ev::Choose("x".into()))[0] else {
            panic!()
        };
        assert!(!d.danger);
    }

    #[test]
    fn forget_is_off_without_tokens() {
        crate::i18n::set_locale("en");
        let mut s2 = status();
        s2["stats"]["tokens"] = json!(0);
        let st = State {
            status: Some(Ok(s2)),
            audit: Some(Ok(vec![])),
            ..Default::default()
        };
        let r = rows(&st, 1_000_000, 0);
        let f = r.iter().find(|f| f.key == "sec-tokens").unwrap();
        assert_eq!(f.flags, vec![false]);
        assert!(r
            .iter()
            .any(|f| f.label == tr("security_audit.nothing_recorded_yet")));
    }

    #[test]
    fn audit_filter_and_search() {
        crate::i18n::set_locale("en");
        let entries = vec![
            json!({"t": 100, "action": "install", "name": "Sodium"}),
            json!({"t": 200, "action": "delete", "instance": "Old"}),
            json!({"t": 300, "action": "weird_action"}),
        ];
        assert_eq!(shown(&entries, "", "").len(), 3);
        assert_eq!(shown(&entries, "delete", "").len(), 1);
        assert_eq!(shown(&entries, "", "sodium").len(), 1);
        assert_eq!(
            audit_label("weird_action"),
            "weird_action",
            "unknown actions show as they are"
        );
        assert_eq!(audit_detail(&entries[0]), "name: Sodium");
        assert_eq!(
            audit_detail(&json!({"t": 1, "action": "x", "jvm_args": ["a"]})),
            "jvm args: [\"a\"]"
        );
    }

    #[test]
    fn diagnostics_preview_lists_every_file_and_the_system_text() {
        crate::i18n::set_locale("en");
        let p = json!({"files": [{"name": "log.txt", "size": 10, "redactions": 2}, {"name": "cfg.json", "size": 5, "redactions": 0}],
                       "redactions": 2, "notes": ["n1"], "system": "OS: x", "handle": "h1"});
        let r = diagnostics_rows(&p);
        assert_eq!(r.iter().filter(|f| f.key == "diag-file").count(), 2);
        assert!(r.iter().any(|f| f.label == "OS: x"));
        assert_eq!(save_call(&p["handle"]).args, vec![json!("h1")]);
    }

    #[test]
    fn calls_match_the_js() {
        for (f, n) in [
            ("pages/security.js", "get_security_status"),
            ("pages/security/audit.js", "list_audit_log"),
            ("pages/security/audit.js", "clear_audit_log"),
            ("pages/security/data.js", "preview_diagnostics"),
            ("pages/security/data.js", "save_diagnostics"),
            ("pages/security/data.js", "clear_caches"),
            ("pages/security/data.js", "clear_stored_tokens"),
            ("pages/security/data.js", "open_folder"),
        ] {
            assert!(crate::u7::testing::js_calls(f, n), "{f} {n}");
        }
        assert_eq!(audit_call().args, vec![json!(200)]);
    }

    #[test]
    fn a_token_never_reaches_a_row() {
        // the page only shows what the backend sent in `stats` (a count), never a token value
        let st = State {
            status: Some(Ok(status())),
            audit: Some(Ok(vec![])),
            ..Default::default()
        };
        for f in rows(&st, 0, 0) {
            assert!(!f.label.contains("access_token") && !f.hint.contains("access_token"));
        }
    }
}
