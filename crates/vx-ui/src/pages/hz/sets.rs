//! pages/instance/horizon_sets.js: mod sets. Named lists of what is on, with one click to switch. Switching back to a
//! set that was built needs no compile.

use super::{al, bo, fail, st, tc, tr, tw};
use crate::pages::port::{Api, Ask, Block, Button, ButtonKind, ToastKind, Ui};
use crate::pages::snap::{ActSpec, RowSpec};
use serde_json::{json, Value};
use std::sync::Arc;

pub fn load(api: &dyn Api, ui: &dyn Ui, instance_id: &str) -> Option<Value> {
    match api.call("horizon_sets", vec![json!(instance_id)]) {
        Ok(v) => Some(v),
        Err(e) => {
            fail(ui, &e);
            None
        }
    }
}

/// The card: the title row with "Save as a set", the note, then one row per set.
pub fn rows(view: &Value) -> Vec<RowSpec> {
    let mut head = RowSpec::row("sets-head", &tr("hmods.sets"));
    head.acts = vec![ActSpec::new("save", &tr("hmods.save_set"), "secondary").icon("plus")];
    let mut out = vec![head, RowSpec::note(&tr("hmods.sets_note"))];
    for s in al(view, "sets") {
        let mut r = RowSpec::row(&format!("set:{}", st(s, "id")), st(s, "name"));
        if bo(s, "active") {
            r.badges.push(("ok".into(), tr("hmods.set_active")));
        }
        if !bo(s, "built") {
            r.badges.push(("warn".into(), tr("hmods.set_needs_build")));
        }
        r.sub = if bo(s, "builtin") {
            tr("hmods.vanilla_note")
        } else {
            tc("hmods.set_count", s["count"].as_i64().unwrap_or(0), &[])
        };
        if !bo(s, "active") {
            r.acts
                .push(ActSpec::new("use", &tr("hmods.use_set"), "secondary"));
        }
        if !bo(s, "builtin") {
            r.acts.push(
                ActSpec::new("delete", "", "ghost")
                    .icon("trash-2")
                    .a11y(&tw("hmods.delete_set", &[("name", st(s, "name"))])),
            );
        }
        out.push(r);
    }
    out
}

/// `use(set)`: switch, say so with an Undo, and name what is no longer installed. `after` reloads the card and the page.
pub fn use_set(
    api: Arc<dyn Api>,
    ui: &dyn Ui,
    instance_id: &str,
    set: &Value,
    after: Arc<dyn Fn() + Send + Sync>,
) {
    match api.call(
        "horizon_set_switch",
        vec![json!(instance_id), json!(st(set, "id"))],
    ) {
        Ok(done) => {
            let key = if bo(&done, "built") {
                "hmods.set_on"
            } else {
                "hmods.set_on_prepare"
            };
            let (api2, id2, after2) = (api.clone(), instance_id.to_string(), after.clone());
            ui.toast_action(
                ToastKind::Success,
                &tw(key, &[("name", st(&done, "name"))]),
                &tr("common.undo"),
                Box::new(move || {
                    if api2.call("horizon_set_undo", vec![json!(id2)]).is_ok() {
                        after2();
                    }
                }),
            );
            let missing: Vec<&str> = al(&done, "missing")
                .iter()
                .filter_map(Value::as_str)
                .collect();
            if !missing.is_empty() {
                ui.toast(
                    ToastKind::Info,
                    &tw("hmods.set_missing", &[("names", &missing.join(", "))]),
                );
            }
        }
        Err(e) => fail(ui, &e),
    }
    after();
}

pub fn remove(api: &dyn Api, ui: &dyn Ui, instance_id: &str, set_id: &str) -> bool {
    match api.call(
        "horizon_set_remove",
        vec![json!(instance_id), json!(set_id)],
    ) {
        Ok(_) => true,
        Err(e) => {
            fail(ui, &e);
            false
        }
    }
}

/// `askName()`: a box for the name; an empty name keeps the dialog open (the JS focused the box). None: cancelled.
pub fn ask_name(ui: &dyn Ui) -> Option<String> {
    loop {
        let r = ui.ask(Ask {
            title: tr("hmods.save_set"),
            blocks: vec![
                Block::Text {
                    text: tr("hmods.save_set_body"),
                    dim: true,
                    warn: false,
                },
                Block::Input {
                    id: "name",
                    label: tr("hmods.set_name"),
                    initial: String::new(),
                },
            ],
            buttons: vec![Button::new(
                "confirm",
                tr("common.save"),
                ButtonKind::Primary,
            )],
            has_confirm: true,
        });
        if !r.pressed("confirm") {
            return None;
        }
        let name = r.input("name").unwrap_or("").trim().to_string();
        if !name.is_empty() {
            return Some(name);
        }
    }
}

/// "Save as a set": ask for a name, then `horizon_set_save`. Returns true when saved.
pub fn save(api: &dyn Api, ui: &dyn Ui, instance_id: &str) -> bool {
    let Some(name) = ask_name(ui) else {
        return false;
    };
    match api.call("horizon_set_save", vec![json!(instance_id), json!(name)]) {
        Ok(_) => true,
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

    fn view() -> Value {
        json!({"sets": [
            {"id": "plain", "name": "Vanilla", "active": false, "built": true, "builtin": true, "count": 0},
            {"id": "s1", "name": "Daily", "active": true, "built": true, "builtin": false, "count": 3},
            {"id": "s2", "name": "Big", "active": false, "built": false, "builtin": false, "count": 1}]})
    }

    #[test]
    fn rows_show_active_built_counts_and_what_can_be_done() {
        crate::i18n::set_locale("en");
        let r = rows(&view());
        assert_eq!(r[0].acts[0].label, "Save as a set");
        assert_eq!(
            r[1].title,
            "A set that was built before switches back with no compile."
        );
        let (plain, daily, big) = (&r[2], &r[3], &r[4]);
        assert_eq!(plain.sub, "Every mod off. Plays the plain base build.");
        assert_eq!(
            plain.acts.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(),
            ["use"],
            "the plain set cannot be deleted"
        );
        assert_eq!(daily.badges, vec![("ok".to_string(), "In use".to_string())]);
        assert_eq!(daily.sub, "3 mods");
        assert_eq!(
            daily.acts.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(),
            ["delete"],
            "the active set has no Use button"
        );
        assert_eq!(daily.acts[0].a11y, "Delete Daily");
        assert_eq!(
            big.badges,
            vec![("warn".to_string(), "Needs preparing".to_string())]
        );
        assert_eq!(big.sub, "1 mod");
    }

    #[test]
    fn switching_says_whether_a_build_is_needed_and_undo_puts_it_back() {
        crate::i18n::set_locale("en");
        let api = Arc::new(FakeApi::new());
        api.ok(
            "horizon_set_switch",
            json!({"name": "Big", "built": false, "missing": ["old_mod", "gone"]}),
        );
        api.ok("horizon_set_undo", json!(true));
        let ui = FakeUi::default();
        let n = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let n2 = n.clone();
        use_set(
            api.clone(),
            &ui,
            "i1",
            &json!({"id": "s2"}),
            Arc::new(move || {
                n2.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            }),
        );
        assert_eq!(
            api.calls("horizon_set_switch"),
            vec![vec![json!("i1"), json!("s2")]]
        );
        assert_eq!(
            ui.toast_texts(),
            [
                "Switched to Big. Prepare the game to play it.",
                "Not installed any more: old_mod, gone"
            ]
        );
        assert_eq!(n.load(std::sync::atomic::Ordering::SeqCst), 1);
        let (label, run) = ui.actions.lock().unwrap().remove(0);
        assert_eq!(label, "Undo");
        run();
        assert_eq!(api.calls("horizon_set_undo"), vec![vec![json!("i1")]]);
        assert_eq!(n.load(std::sync::atomic::Ordering::SeqCst), 2);
        api.set(
            "horizon_set_switch",
            Ok(json!({"name": "Daily", "built": true, "missing": []})),
        );
        use_set(
            api.clone(),
            &ui,
            "i1",
            &json!({"id": "s1"}),
            Arc::new(|| {}),
        );
        assert_eq!(ui.toast_texts().last().unwrap(), "Switched to Daily");
    }

    #[test]
    fn saving_a_set_asks_for_a_name_and_an_empty_name_keeps_asking() {
        crate::i18n::set_locale("en");
        let api = FakeApi::new();
        api.ok("horizon_set_save", json!({}));
        let ui = FakeUi::default();
        for name in ["   ", " Weekend "] {
            ui.answers.lock().unwrap().push_back(Reply {
                button: Some("confirm".into()),
                inputs: vec![("name".into(), name.into())],
                ..Reply::default()
            });
        }
        assert!(save(&api, &ui, "i1"));
        assert_eq!(
            ui.asked.lock().unwrap().len(),
            2,
            "the empty name asked again"
        );
        assert_eq!(
            api.calls("horizon_set_save"),
            vec![vec![json!("i1"), json!("Weekend")]]
        );
        assert!(!save(&api, &ui, "i1"), "cancelled");
        assert_eq!(api.calls("horizon_set_save").len(), 1);
        let a = ui.asked.lock().unwrap()[0].clone();
        assert_eq!(a.title, "Save as a set");
        assert!(matches!(&a.blocks[1], Block::Input { label, .. } if label == "Set name"));
    }

    #[test]
    fn remove_and_load_report_errors() {
        let api = FakeApi::new();
        api.ok("horizon_set_remove", json!(true));
        api.set("horizon_sets", Err(err("x", "no sets")));
        let ui = FakeUi::default();
        assert!(remove(&api, &ui, "i1", "s1"));
        assert_eq!(
            api.calls("horizon_set_remove"),
            vec![vec![json!("i1"), json!("s1")]]
        );
        assert!(load(&api, &ui, "i1").is_none());
        assert_eq!(ui.toast_texts(), ["no sets"]);
    }
}
