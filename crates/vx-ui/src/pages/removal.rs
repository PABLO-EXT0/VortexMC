//! components/removal.js: deleting a whole instance, and a world. An instance can be large, so it is not a plain Undo
//! toast: with a backup (and room in the trash) it moves to the trash at once; without one the person picks "Move to
//! trash" or "Delete permanently" in a dialog that shows the size. Worlds always go to the world trash, with Undo; the one
//! question is when that trash would go over its size limit (nothing is purged early without asking).

use super::port::*;
use crate::i18n::{t, t_count, t_with};
use crate::kit::format::format_bytes;
use serde_json::{json, Value};
use std::sync::Arc;

pub type Changed = Arc<dyn Fn() + Send + Sync>;

fn text(text: String, warn: bool) -> Block {
    Block::Text {
        text,
        dim: !warn,
        warn,
    }
}

fn choose(
    ui: &dyn Ui,
    title: String,
    name: &str,
    info: &Value,
    what: &str,
) -> Option<&'static str> {
    let fits = info["fits"] == json!(true);
    let blocks = vec![
        text(
            t_with(
                "removal.name_is_bytes",
                &[
                    ("name", name),
                    (
                        "bytes",
                        &format_bytes(info["size"].as_f64().unwrap_or(0.0), true),
                    ),
                ],
            ),
            false,
        ),
        if info["backups"].as_i64().unwrap_or(0) > 0 {
            text(
                t_with("removal.a_backup_of_this_what_exists", &[("what", what)]),
                false,
            )
        } else {
            text(
                t_with("removal.there_is_no_backup_of_this", &[("what", what)]),
                true,
            )
        },
        if fits {
            text(
                t_count(
                    "removal.move_to_trash_keeps_it_for",
                    info["keep_days"].as_i64().unwrap_or(0),
                    &[],
                ),
                false,
            )
        } else {
            text(t("removal.it_is_bigger_than_the_trash"), true)
        },
    ];
    let mut buttons = vec![Button::new(
        "permanent",
        t("removal.delete_permanently"),
        ButtonKind::Danger,
    )];
    if fits {
        buttons.push(Button::new(
            "trash",
            t("removal.move_to_trash"),
            ButtonKind::Primary,
        ));
    }
    let r = ui.ask(Ask {
        title,
        blocks,
        buttons,
        has_confirm: true,
    });
    match r.button.as_deref() {
        Some("permanent") => Some("permanent"),
        Some("trash") => Some("trash"),
        _ => None,
    }
}

/// Returns the delete result (`{trash_id}`) when something was removed, or None when the person backed out or it failed.
fn remove(
    ui: &dyn Ui,
    what: &str,
    name: &str,
    title: String,
    info: impl FnOnce() -> Result<Value, crate::bridge::ApiError>,
    run: impl FnOnce(&str) -> Result<Value, crate::bridge::ApiError>,
) -> Option<Value> {
    let details = match info() {
        Ok(d) => d,
        Err(e) => {
            ui.toast(ToastKind::Error, &e.message);
            return None;
        }
    };
    let mut mode = "trash";
    if details["needs_confirm"] == json!(true) || details["fits"] != json!(true) {
        mode = choose(ui, title, name, &details, what)?;
    }
    match run(mode) {
        Ok(v) => Some(v),
        Err(e) => {
            ui.toast(ToastKind::Error, &e.message);
            None
        }
    }
}

pub fn remove_instance(
    api: &Arc<dyn Api>,
    ui: &Arc<dyn Ui>,
    instance: &Value,
    on_undone: Option<Changed>,
) -> Option<Value> {
    let (id, name) = (
        s(instance, "id").to_string(),
        s(instance, "name").to_string(),
    );
    remove(
        ui.as_ref(),
        "instance",
        &name,
        t_with("removal.delete_name", &[("name", &name)]),
        || api.call("instance_delete_info", vec![json!(id)]),
        |mode| {
            let res = api.call("delete_instance", vec![json!(id), json!(mode)])?;
            match res["trash_id"].as_str().filter(|x| !x.is_empty()) {
                Some(trash) => {
                    let (api2, ui2, name2, trash2) =
                        (api.clone(), ui.clone(), name.clone(), trash.to_string());
                    ui.toast_action(
                        ToastKind::Info,
                        &t_with("removal.moved_name_to_the_trash", &[("name", &name)]),
                        &t("common.undo"),
                        Box::new(move || {
                            match api2.call("restore_trash", vec![json!(trash2), json!("copy")]) {
                                Ok(_) => {
                                    ui2.toast(ToastKind::Info, &format!("{name2} restored")); // i18n-ok: the JS has no key for this one
                                    if let Some(f) = &on_undone {
                                        f();
                                    }
                                }
                                Err(e) => ui2.toast(ToastKind::Error, &e.message),
                            }
                        }),
                    );
                }
                None => ui.toast(
                    ToastKind::Info,
                    &t_with("removal.deleted_name", &[("name", &name)]),
                ),
            }
            Ok(res)
        },
    )
}

/// When the world trash would go over its limit: delete the oldest, or keep everything over the limit. false: cancelled.
fn make_room(api: &dyn Api, ui: &dyn Ui, info: &Value, title: String) -> bool {
    if info["over_cap"] != json!(true) {
        return true;
    }
    let names: Vec<&str> = arr(info, "make_room_names")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let room = arr(info, "make_room");
    let mut blocks = vec![text(
        t_with(
            "removal.world_trash_full",
            &[(
                "size",
                &format_bytes(info["size"].as_f64().unwrap_or(0.0), true),
            )],
        ),
        false,
    )];
    if !names.is_empty() {
        blocks.push(text(
            t_with("removal.oldest_worlds", &[("names", &names.join(", "))]),
            false,
        ));
    }
    let mut buttons = vec![];
    if !room.is_empty() {
        buttons.push(Button::new(
            "room",
            t_count("removal.delete_oldest", room.len() as i64, &[]),
            ButtonKind::Danger,
        ));
    }
    buttons.push(Button::new(
        "keep",
        t("removal.keep_all_over_the_limit"),
        ButtonKind::Primary,
    ));
    let r = ui.ask(Ask {
        title,
        blocks,
        buttons,
        has_confirm: true,
    });
    match r.button.as_deref() {
        Some("room") => match api.call("purge_world_trash", vec![info["make_room"].clone()]) {
            Ok(_) => true,
            Err(e) => {
                ui.toast(ToastKind::Error, &e.message);
                false
            }
        },
        Some("keep") => true,
        _ => false,
    }
}

fn restore_world(api: &dyn Api, ui: &dyn Ui, id: &str, title: &str, changed: &Option<Changed>) {
    match api.call(
        "restore_world_trash",
        vec![json!(id), json!(""), json!("rename")],
    ) {
        Ok(r) => ui.toast(
            ToastKind::Info,
            &t_with(
                "removal.restored_title",
                &[(
                    "title",
                    Some(s(&r, "name"))
                        .filter(|n| !n.is_empty())
                        .unwrap_or(title),
                )],
            ),
        ),
        Err(e) => ui.toast(ToastKind::Error, &e.message),
    }
    if let Some(f) = changed {
        f();
    }
}

pub fn remove_world(
    api: &Arc<dyn Api>,
    ui: &Arc<dyn Ui>,
    instance: &Value,
    world: &Value,
    changed: Option<Changed>,
) -> Option<Value> {
    let (iid, folder, title) = (
        s(instance, "id"),
        s(world, "folder"),
        s(world, "title").to_string(),
    );
    let info = match api.call("world_delete_info", vec![json!(iid), json!(folder)]) {
        Ok(i) => i,
        Err(e) => {
            ui.toast(ToastKind::Error, &e.message);
            return None;
        }
    };
    if !make_room(
        api.as_ref(),
        ui.as_ref(),
        &info,
        t_with("removal.delete_title", &[("title", &title)]),
    ) {
        return None;
    }
    let res = match api.call(
        "delete_world",
        vec![json!(iid), json!(folder), json!("trash")],
    ) {
        Ok(r) => r,
        Err(e) => {
            ui.toast(ToastKind::Error, &e.message);
            return None;
        }
    };
    let (api2, ui2, ch2, id2, title2) = (
        api.clone(),
        ui.clone(),
        changed.clone(),
        s(&res, "trash_id").to_string(),
        title.clone(),
    );
    ui.toast_action(
        ToastKind::Info,
        &t_count(
            "removal.moved_title_to_the_world_trash",
            info["keep_days"].as_i64().unwrap_or(0),
            &[("title", &title)],
        ),
        &t("common.undo"),
        Box::new(move || restore_world(api2.as_ref(), ui2.as_ref(), &id2, &title2, &ch2)),
    );
    if let Some(f) = &changed {
        f();
    }
    Some(res)
}

/// Several at once (the Worlds toolbar): one size question for all of them, one Undo that brings them all back.
pub fn remove_worlds(
    api: &Arc<dyn Api>,
    ui: &Arc<dyn Ui>,
    instance: &Value,
    worlds: &[Value],
    changed: Option<Changed>,
) -> Option<Vec<String>> {
    match worlds.len() {
        0 => return None,
        1 => {
            return remove_world(api, ui, instance, &worlds[0], changed)
                .map(|r| vec![s(&r, "trash_id").to_string()])
        }
        _ => {}
    }
    let iid = s(instance, "id");
    let mut ids: Vec<String> = vec![];
    let mut run = || -> Result<bool, crate::bridge::ApiError> {
        let mut infos = vec![];
        for w in worlds {
            infos.push(api.call("world_delete_info", vec![json!(iid), json!(s(w, "folder"))])?);
        }
        let total: f64 = infos
            .iter()
            .map(|i| i["size"].as_f64().unwrap_or(0.0))
            .sum();
        if let Some(worst) = infos.iter().find(|i| i["over_cap"] == json!(true)) {
            let mut merged = worst.clone();
            merged["size"] = json!(total);
            if !make_room(
                api.as_ref(),
                ui.as_ref(),
                &merged,
                t_count("removal.delete_n_worlds", worlds.len() as i64, &[]),
            ) {
                return Ok(false);
            }
        }
        for w in worlds {
            let r = api.call(
                "delete_world",
                vec![json!(iid), json!(s(w, "folder")), json!("trash")],
            )?;
            ids.push(s(&r, "trash_id").to_string());
        }
        Ok(true)
    };
    match run() {
        Ok(false) => return None,
        Err(e) => ui.toast(ToastKind::Error, &e.message),
        Ok(true) => {}
    }
    if !ids.is_empty() {
        let (api2, ui2, ch2, ids2) = (api.clone(), ui.clone(), changed.clone(), ids.clone());
        ui.toast_action(
            ToastKind::Info,
            &t_count("removal.moved_n_to_the_world_trash", ids.len() as i64, &[]),
            &t("common.undo"),
            Box::new(move || {
                for id in &ids2 {
                    if let Err(e) = api2.call(
                        "restore_world_trash",
                        vec![json!(id), json!(""), json!("rename")],
                    ) {
                        ui2.toast(ToastKind::Error, &e.message);
                    }
                }
                if let Some(f) = &ch2 {
                    f();
                }
            }),
        );
    }
    if let Some(f) = &changed {
        f();
    }
    Some(ids)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::port::testkit::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn env() -> (Arc<FakeApi>, Arc<FakeUi>, Arc<dyn Api>, Arc<dyn Ui>) {
        crate::i18n::set_locale("en");
        let (a, u) = (Arc::new(FakeApi::new()), Arc::new(FakeUi::default()));
        (a.clone(), u.clone(), a, u)
    }
    fn counter() -> (Arc<AtomicUsize>, Changed) {
        let n = Arc::new(AtomicUsize::new(0));
        let n2 = n.clone();
        (
            n,
            Arc::new(move || {
                n2.fetch_add(1, Ordering::SeqCst);
            }),
        )
    }
    const INST: &str = r#"{"id":"i1","name":"Alpha"}"#;

    #[test]
    fn an_instance_with_a_backup_goes_to_the_trash_at_once_with_undo() {
        let (a, u, api, ui) = env();
        a.ok(
            "instance_delete_info",
            json!({"size":5000,"backups":1,"fits":true,"needs_confirm":false,"keep_days":7}),
        );
        a.ok("delete_instance", json!({"trash_id":"tr1"}));
        a.ok("restore_trash", json!({"name":"Alpha"}));
        let (n, cb) = counter();
        let inst: Value = serde_json::from_str(INST).unwrap();
        assert!(remove_instance(&api, &ui, &inst, Some(cb)).is_some());
        assert!(u.asked.lock().unwrap().is_empty());
        assert_eq!(
            a.calls("delete_instance")[0],
            vec![json!("i1"), json!("trash")]
        );
        let (_, run) = u.actions.lock().unwrap().pop().unwrap();
        run();
        assert_eq!(
            a.calls("restore_trash")[0],
            vec![json!("tr1"), json!("copy")]
        );
        assert_eq!(u.toast_texts().last().unwrap(), "Alpha restored");
        assert_eq!(n.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn without_a_backup_the_person_chooses_and_cancelling_removes_nothing() {
        let (a, u, api, ui) = env();
        a.ok(
            "instance_delete_info",
            json!({"size":5000,"backups":0,"fits":true,"needs_confirm":true,"keep_days":7}),
        );
        a.ok("delete_instance", json!({"trash_id":""}));
        let inst: Value = serde_json::from_str(INST).unwrap();
        assert!(
            remove_instance(&api, &ui, &inst, None).is_none(),
            "dismissed"
        );
        assert!(a.calls("delete_instance").is_empty());
        u.press("permanent");
        assert!(remove_instance(&api, &ui, &inst, None).is_some());
        assert_eq!(
            a.calls("delete_instance")[0],
            vec![json!("i1"), json!("permanent")]
        );
        let asked = u.asked.lock().unwrap();
        let Block::Text { warn, .. } = &asked[0].blocks[1] else {
            panic!()
        };
        assert!(*warn, "no backup is a warning");
        assert_eq!(
            asked[0].buttons.iter().map(|b| b.id).collect::<Vec<_>>(),
            ["permanent", "trash"]
        );
        assert_eq!(
            u.toast_texts().last().unwrap(),
            &t_with("removal.deleted_name", &[("name", "Alpha")])
        );
    }

    #[test]
    fn too_big_for_the_trash_offers_only_permanent() {
        let (a, u, api, ui) = env();
        a.ok(
            "instance_delete_info",
            json!({"size":9e9,"backups":1,"fits":false,"needs_confirm":false,"keep_days":7}),
        );
        a.ok("delete_instance", json!({"trash_id":""}));
        u.press("permanent");
        let inst: Value = serde_json::from_str(INST).unwrap();
        remove_instance(&api, &ui, &inst, None);
        assert_eq!(u.asked.lock().unwrap()[0].buttons.len(), 1);
    }

    #[test]
    fn errors_are_toasts() {
        let (a, u, api, ui) = env();
        a.on(
            "instance_delete_info",
            Err(err("busy", "The game is running.")),
        );
        let inst: Value = serde_json::from_str(INST).unwrap();
        assert!(remove_instance(&api, &ui, &inst, None).is_none());
        assert_eq!(u.toast_texts(), ["The game is running."]);
    }

    #[test]
    fn a_world_goes_to_the_world_trash_with_undo() {
        let (a, u, api, ui) = env();
        a.ok(
            "world_delete_info",
            json!({"size":100,"over_cap":false,"keep_days":14}),
        );
        a.ok("delete_world", json!({"trash_id":"w1"}));
        a.ok("restore_world_trash", json!({"name":"Alpha 2"}));
        let (n, cb) = counter();
        let (inst, world): (Value, Value) = (
            serde_json::from_str(INST).unwrap(),
            json!({"folder":"Alpha","title":"My World"}),
        );
        assert!(remove_world(&api, &ui, &inst, &world, Some(cb)).is_some());
        assert_eq!(
            a.calls("delete_world")[0],
            vec![json!("i1"), json!("Alpha"), json!("trash")]
        );
        assert!(u.toast_texts()[0].contains("14"));
        let (_, run) = u.actions.lock().unwrap().pop().unwrap();
        run();
        assert_eq!(
            a.calls("restore_world_trash")[0],
            vec![json!("w1"), json!(""), json!("rename")]
        );
        assert_eq!(
            u.toast_texts().last().unwrap(),
            &t_with("removal.restored_title", &[("title", "Alpha 2")])
        );
        assert_eq!(n.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn nothing_leaves_the_world_trash_early_without_asking() {
        let (a, u, api, ui) = env();
        a.ok("world_delete_info", json!({"size":100,"over_cap":true,"keep_days":14,"make_room":["old1","old2"],"make_room_names":["Old A","Old B"]}));
        a.ok("delete_world", json!({"trash_id":"w1"}));
        a.ok("purge_world_trash", json!(2));
        let (inst, world): (Value, Value) = (
            serde_json::from_str(INST).unwrap(),
            json!({"folder":"Alpha","title":"My World"}),
        );
        assert!(
            remove_world(&api, &ui, &inst, &world, None).is_none(),
            "dismissed: nothing changes"
        );
        assert!(a.calls("delete_world").is_empty() && a.calls("purge_world_trash").is_empty());
        u.press("room");
        assert!(remove_world(&api, &ui, &inst, &world, None).is_some());
        assert_eq!(
            a.calls("purge_world_trash")[0],
            vec![json!(["old1", "old2"])]
        );
        u.press("keep");
        assert!(remove_world(&api, &ui, &inst, &world, None).is_some());
        assert_eq!(a.calls("purge_world_trash").len(), 1);
        let asked = u.asked.lock().unwrap();
        assert_eq!(
            asked[0].buttons.iter().map(|b| b.id).collect::<Vec<_>>(),
            ["room", "keep"]
        );
    }

    #[test]
    fn several_worlds_share_one_question_and_one_undo() {
        let (a, u, api, ui) = env();
        a.ok(
            "world_delete_info",
            json!({"size":100,"over_cap":false,"keep_days":14}),
        );
        a.ok("delete_world", json!({"trash_id":"w1"}));
        a.ok("delete_world", json!({"trash_id":"w2"}));
        a.ok("restore_world_trash", json!({"name":"x"}));
        let inst: Value = serde_json::from_str(INST).unwrap();
        let ws = [
            json!({"folder":"A","title":"A"}),
            json!({"folder":"B","title":"B"}),
        ];
        let ids = remove_worlds(&api, &ui, &inst, &ws, None).unwrap();
        assert_eq!(ids, ["w1", "w2"]);
        assert_eq!(u.actions.lock().unwrap().len(), 1);
        let (_, run) = u.actions.lock().unwrap().pop().unwrap();
        run();
        assert_eq!(a.calls("restore_world_trash").len(), 2);
        assert!(remove_worlds(&api, &ui, &inst, &[], None).is_none());
    }
}
