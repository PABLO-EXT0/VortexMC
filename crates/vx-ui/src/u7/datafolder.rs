//! components/datafolder.js: where VortexMC keeps its files, choosing another one (needs a restart), and the way back.

use super::{b, call, s, tr, Act, Ev, Fld};
use serde_json::Value;

/// The panel for the folder view `get_data_folder` answered: `{path, is_default, locked, pending}`.
pub fn rows(view: Option<&Result<Value, String>>, busy: bool) -> Vec<Fld> {
    let mut out = vec![Fld::note(&tr("common.data_folder"))];
    match view {
        None => out.push(Fld::note("...")),
        Some(Err(e)) => out.push(Fld::banner(
            "danger",
            &tr("datafolder.could_not_read_the_data_folder"),
            e,
        )),
        Some(Ok(v)) => {
            let default = b(v, "is_default");
            let mut tile = Fld::actions(
                "folder-current",
                &tr(if default {
                    "datafolder.current_folder_default"
                } else {
                    "datafolder.current_folder"
                }),
                s(v, "path"),
                &[],
            );
            tile.kind = "tile";
            tile.icon = "folder".into();
            out.push(tile);
            if b(v, "locked") {
                out.push(Fld::banner(
                    "info",
                    &tr("datafolder.set_when_vortexmc_was_started"),
                    &tr("datafolder.this_copy_was_started_with_its"),
                ));
            } else {
                out.push(
                    Fld::button(
                        "folder-choose",
                        &tr("datafolder.choose_another_folder"),
                        "folder-open",
                    )
                    .with_enabled(!busy),
                );
            }
            out.push(Fld::button(
                "folder-open",
                &tr("common.open"),
                "external-link",
            ));
            let pending = s(v, "pending");
            if !b(v, "locked") && !(default && pending.is_empty()) {
                out.push(
                    Fld::button(
                        "folder-reset",
                        &tr("datafolder.use_the_default"),
                        "rotate-ccw",
                    )
                    .with_enabled(!busy),
                );
            }
            if !pending.is_empty() {
                out.push(Fld::banner(
                    "warning",
                    &tr("datafolder.restart_to_use_the_new_folder"),
                    &format!("{} {pending} after it restarts. Your settings are copied there; nothing else is moved.", tr("datafolder.vortexmc_will_use")),
                ));
                out.push(
                    Fld::button(
                        "folder-restart",
                        &tr("datafolder.restart_now"),
                        "refresh-cw",
                    )
                    .primary()
                    .with_enabled(!busy),
                );
                out.push(
                    Fld::button("folder-keep", &tr("datafolder.keep_the_current_folder"), "")
                        .with_enabled(!busy),
                );
            }
        }
    }
    out
}

pub fn on_event(key: &str, ev: &Ev) -> Vec<Act> {
    if *ev != Ev::Press {
        return vec![];
    }
    match key {
        "folder-choose" => vec![Act::Folder(call("choose_data_folder", vec![]))],
        "folder-reset" | "folder-keep" => vec![Act::Folder(call("reset_data_folder", vec![]))],
        "folder-open" => vec![Act::Run(call(
            "open_folder",
            vec![serde_json::json!("data")],
        ))],
        "folder-restart" => vec![Act::Run(call("restart_app", vec![]))],
        _ => vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn pending_folder_asks_for_a_restart() {
        crate::i18n::set_locale("en");
        let v = Ok(json!({"path": "/a", "is_default": false, "locked": false, "pending": "/b"}));
        let r = rows(Some(&v), false);
        assert!(r.iter().any(|f| f.key == "folder-restart" && f.primary));
        assert!(r.iter().any(|f| f.key == "folder-keep"));
        assert!(r.iter().any(|f| f.key == "folder-reset"));
    }

    #[test]
    fn locked_folder_cannot_be_chosen() {
        crate::i18n::set_locale("en");
        let v = Ok(json!({"path": "/a", "is_default": true, "locked": true, "pending": ""}));
        let r = rows(Some(&v), false);
        assert!(!r.iter().any(|f| f.key == "folder-choose"));
        assert!(!r.iter().any(|f| f.key == "folder-reset"));
    }

    #[test]
    fn calls_match_the_js() {
        assert!(
            matches!(&on_event("folder-choose", &Ev::Press)[0], Act::Folder(c) if c.name == "choose_data_folder")
        );
        assert!(
            matches!(&on_event("folder-keep", &Ev::Press)[0], Act::Folder(c) if c.name == "reset_data_folder")
        );
        assert!(
            matches!(&on_event("folder-restart", &Ev::Press)[0], Act::Run(c) if c.name == "restart_app")
        );
        for n in [
            "choose_data_folder",
            "reset_data_folder",
            "get_data_folder",
            "restart_app",
            "open_folder",
        ] {
            assert!(
                crate::u7::testing::js_calls("components/datafolder.js", n),
                "{n}"
            );
        }
    }
}
