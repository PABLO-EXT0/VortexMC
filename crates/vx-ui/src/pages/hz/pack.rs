//! pages/instance/horizon_pack.js: `.hpack`. The import review screen before anything is installed, installing a listed
//! pack from the registry, and export when a set is worth sharing.

use super::{al, fail, st, tc, tr, tw};
use crate::kit::ui::BannerKind;
use crate::pages::port::{Api, Ask, Block, Button, ButtonKind, Tasks, ToastKind, Ui};
use serde_json::{json, Value};

/// `runPackReview`: the review dialog; cancelling discards the staged pack, confirming installs it.
/// True when the pack was installed.
pub fn run_pack_review(
    api: &dyn Api,
    ui: &dyn Ui,
    tasks: &dyn Tasks,
    instance: &Value,
    review: &Value,
) -> bool {
    let handle = review["handle"].clone();
    if ui.review(review).is_none() {
        let _ = api.call("horizon_pack_discard", vec![handle]); // `.catch(() => {})`
        return false;
    }
    let run = || -> Result<bool, crate::bridge::ApiError> {
        let task = api.call(
            "horizon_pack_install",
            vec![json!(st(instance, "id")), handle, json!(true)],
        )?;
        let end = tasks.wait(st(&task, "id"));
        match end.state.as_str() {
            "done" => {
                let r = end.result.unwrap_or(Value::Null);
                let n = r["mods"].as_i64().unwrap_or(0);
                let key = if r["ready"].as_bool().unwrap_or(false) {
                    "hmods.pack_done"
                } else {
                    "hmods.pack_done_prepare"
                };
                ui.toast(ToastKind::Success, &tc(key, n, &[]));
                return Ok(true);
            }
            "error" => ui.toast(ToastKind::Error, end.error.as_deref().unwrap_or("")),
            _ => {}
        }
        Ok(false)
    };
    run().unwrap_or_else(|e| {
        ui.toast(ToastKind::Error, &e.message);
        false
    })
}

/// `installListedPack`: review a pack the registry lists, then the same review dialog.
pub fn install_listed_pack(
    api: &dyn Api,
    ui: &dyn Ui,
    tasks: &dyn Tasks,
    instance: &Value,
    project_id: &str,
) -> bool {
    let run = || -> Result<bool, crate::bridge::ApiError> {
        let task = api.call(
            "horizon_pack_review",
            vec![json!(st(instance, "id")), json!(project_id)],
        )?;
        let end = tasks.wait(st(&task, "id"));
        match end.state.as_str() {
            "done" => {
                return Ok(run_pack_review(
                    api,
                    ui,
                    tasks,
                    instance,
                    &end.result.unwrap_or(Value::Null),
                ))
            }
            "error" => ui.toast(ToastKind::Error, end.error.as_deref().unwrap_or("")),
            _ => {}
        }
        Ok(false)
    };
    run().unwrap_or_else(|e| {
        ui.toast(ToastKind::Error, &e.message);
        false
    })
}

/// `exportPack`: the plan, the dialog (version, include settings), then the export. Returns true when a file was written.
pub fn export_pack(api: &dyn Api, ui: &dyn Ui, instance: &Value) -> bool {
    let id = st(instance, "id");
    let plan = match api.call("horizon_pack_export_plan", vec![json!(id)]) {
        Ok(p) => p,
        Err(e) => {
            ui.toast(ToastKind::Error, &e.message);
            return false;
        }
    };
    let mods = al(&plan, "mods").len() as i64;
    let left = al(&plan, "left_out");
    let mut blocks = vec![Block::Text {
        text: tc("hmods.export_counts", mods, &[]),
        dim: true,
        warn: false,
    }];
    if !left.is_empty() {
        blocks.push(Block::Banner {
            kind: BannerKind::Warning,
            title: Some(tc("hmods.left_out", left.len() as i64, &[])),
            body: left
                .iter()
                .map(|m| st(m, "name"))
                .collect::<Vec<_>>()
                .join(", "),
        });
    }
    blocks.push(Block::Input {
        id: "version",
        label: tr("hmods.version"),
        initial: "1.0.0".into(),
    });
    blocks.push(Block::Check {
        id: "settings",
        label: tr("hmods.include_settings"),
        hint: String::new(),
        required: false,
    });
    let r = ui.ask(Ask {
        title: tr("hmods.export_pack"),
        blocks,
        buttons: vec![
            Button::new("confirm", tr("common.export"), ButtonKind::Primary).asleep(mods == 0),
        ],
        has_confirm: true,
    });
    if !r.pressed("confirm") {
        return false;
    }
    let version = r.input("version").unwrap_or("1.0.0").trim().to_string();
    match api.call(
        "horizon_pack_export",
        vec![json!(id), json!(version), json!(r.ticked("settings"))],
    ) {
        Ok(done) => {
            ui.toast(
                ToastKind::Success,
                &tw("hmods.exported", &[("file", st(&done, "file"))]),
            );
            true
        }
        Err(e) => {
            fail(ui, &e);
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::port::testkit::*;
    use crate::pages::port::Reply;

    fn inst() -> Value {
        json!({"id": "i1", "type": "horizon", "horizon_channel": "native"})
    }

    #[test]
    fn cancelling_the_review_discards_the_staged_pack_and_installs_nothing() {
        crate::i18n::set_locale("en");
        let api = FakeApi::new();
        api.ok("horizon_pack_discard", json!(true));
        let ui = FakeUi::default();
        run_pack_review(
            &api,
            &ui,
            &FakeTasks::done(),
            &inst(),
            &json!({"handle": "h1"}),
        );
        assert_eq!(api.calls("horizon_pack_discard"), vec![vec![json!("h1")]]);
        assert!(api.calls("horizon_pack_install").is_empty());
        api.set("horizon_pack_discard", Err(err("x", "gone")));
        run_pack_review(
            &api,
            &ui,
            &FakeTasks::done(),
            &inst(),
            &json!({"handle": "h2"}),
        );
        assert!(ui.toast_texts().is_empty(), "a failed discard is silent");
    }

    #[test]
    fn confirming_installs_with_the_confirm_flag_and_counts_the_mods() {
        crate::i18n::set_locale("en");
        let api = FakeApi::new();
        api.ok("horizon_pack_install", json!({"id": "t1"}));
        let ui = FakeUi::default();
        *ui.review_answer.lock().unwrap() = Some(json!({"name": "x"}));
        let tasks = FakeTasks::done();
        tasks.set("t1", "done", None, Some(json!({"mods": 3, "ready": true})));
        run_pack_review(&api, &ui, &tasks, &inst(), &json!({"handle": "h1"}));
        assert_eq!(
            api.calls("horizon_pack_install"),
            vec![vec![json!("i1"), json!("h1"), json!(true)]]
        );
        assert_eq!(ui.toast_texts(), ["Installed a pack of 3 mods"]);
        tasks.set("t1", "done", None, Some(json!({"mods": 1, "ready": false})));
        *ui.review_answer.lock().unwrap() = Some(json!({"name": "x"}));
        run_pack_review(&api, &ui, &tasks, &inst(), &json!({"handle": "h1"}));
        assert_eq!(
            ui.toast_texts().last().unwrap(),
            "Installed a pack of 1 mod. Prepare the game to use it."
        );
        tasks.set("t1", "error", Some("bad archive"), None);
        *ui.review_answer.lock().unwrap() = Some(json!({"name": "x"}));
        run_pack_review(&api, &ui, &tasks, &inst(), &json!({"handle": "h1"}));
        assert_eq!(ui.toast_texts().last().unwrap(), "bad archive");
    }

    #[test]
    fn a_listed_pack_is_reviewed_by_task_then_by_dialog() {
        crate::i18n::set_locale("en");
        let api = FakeApi::new();
        api.ok("horizon_pack_review", json!({"id": "r1"}));
        api.ok("horizon_pack_discard", json!(true));
        let ui = FakeUi::default();
        let tasks = FakeTasks::done();
        tasks.set(
            "r1",
            "done",
            None,
            Some(json!({"handle": "H", "name": "Pack"})),
        );
        install_listed_pack(&api, &ui, &tasks, &inst(), "starter");
        assert_eq!(
            api.calls("horizon_pack_review"),
            vec![vec![json!("i1"), json!("starter")]]
        );
        assert_eq!(ui.reviewed.lock().unwrap().len(), 1);
        assert_eq!(
            api.calls("horizon_pack_discard").len(),
            1,
            "closed without an answer: discarded"
        );
        tasks.set("r1", "error", Some("Pack is too new"), None);
        install_listed_pack(&api, &ui, &tasks, &inst(), "starter");
        assert_eq!(ui.toast_texts().last().unwrap(), "Pack is too new");
    }

    #[test]
    fn export_shows_what_goes_in_and_what_is_left_out_then_writes_the_file() {
        crate::i18n::set_locale("en");
        let api = FakeApi::new();
        api.ok(
            "horizon_pack_export_plan",
            json!({"mods": [{"id": "a"}, {"id": "b"}], "left_out": [{"name": "Local mod"}]}),
        );
        api.ok("horizon_pack_export", json!({"file": "mods-1.1.0.hpack"}));
        let ui = FakeUi::default();
        ui.answers.lock().unwrap().push_back(Reply {
            button: Some("confirm".into()),
            inputs: vec![("version".into(), " 1.1.0 ".into())],
            checks: vec!["settings".into()],
            ..Reply::default()
        });
        assert!(export_pack(&api, &ui, &inst()));
        let ask = ui.asked.lock().unwrap()[0].clone();
        assert_eq!(ask.title, "Export as .hpack");
        assert!(
            matches!(&ask.blocks[0], Block::Text { text, .. } if text == "2 mods from Horizon's registry go in the pack.")
        );
        assert!(
            matches!(&ask.blocks[1], Block::Banner { title: Some(t), body, .. } if t == "1 mod is left out" && body == "Local mod")
        );
        assert!(matches!(&ask.blocks[2], Block::Input { initial, .. } if initial == "1.0.0"));
        assert!(
            matches!(
                &ask.blocks[3],
                Block::Check {
                    required: false,
                    ..
                }
            ),
            "game settings are never included by default"
        );
        assert_eq!(
            api.calls("horizon_pack_export"),
            vec![vec![json!("i1"), json!("1.1.0"), json!(true)]]
        );
        assert_eq!(
            ui.toast_texts(),
            ["Saved mods-1.1.0.hpack in the exports folder"]
        );
    }

    #[test]
    fn export_with_nothing_to_export_has_a_sleeping_button_and_a_failed_plan_is_a_toast() {
        crate::i18n::set_locale("en");
        let api = FakeApi::new();
        api.ok(
            "horizon_pack_export_plan",
            json!({"mods": [], "left_out": []}),
        );
        let ui = FakeUi::default();
        assert!(!export_pack(&api, &ui, &inst()));
        assert!(!ui.asked.lock().unwrap()[0].buttons[0].enabled);
        api.set("horizon_pack_export_plan", Err(err("x", "no instance")));
        assert!(!export_pack(&api, &ui, &inst()));
        assert_eq!(ui.toast_texts(), ["no instance"]);
    }
}
