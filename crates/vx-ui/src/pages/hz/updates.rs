//! pages/instance/horizon_updates.js: updates for Horizon mods. A changelog preview before anything changes, update-all,
//! and one Undo for the whole run.

use super::{al, bo, fail, md_plain, st, tc, tr, tw};
use crate::kit::ui::BannerKind;
use crate::pages::port::{Api, Ask, Block, Button, ButtonKind, Item, Tasks, ToastKind, Ui};
use serde_json::{json, Value};
use std::sync::Arc;

/// The update run: `horizon_update_mods(id, files)` (`files` None = every mod), then a toast with Undo for the whole run.
pub fn run(
    api: Arc<dyn Api>,
    ui: &dyn Ui,
    tasks: &dyn Tasks,
    instance_id: &str,
    files: Option<&[String]>,
    on_changed: Arc<dyn Fn() + Send + Sync>,
) {
    let go = || -> Result<(), crate::bridge::ApiError> {
        let files = files.map_or(Value::Null, |f| json!(f));
        let task = api.call("horizon_update_mods", vec![json!(instance_id), files])?;
        let end = tasks.wait(st(&task, "id"));
        match end.state.as_str() {
            "done" => {
                let r = end.result.unwrap_or(Value::Null);
                let n = al(&r, "updated").len() as i64;
                let key = if bo(&r, "ready") {
                    "hmods.updated"
                } else {
                    "hmods.updated_prepare"
                };
                let change = r["change_id"].clone();
                let (api2, id2, cb, ui_err) =
                    (api.clone(), instance_id.to_string(), on_changed.clone(), ());
                let _ = ui_err;
                ui.toast_action(
                    ToastKind::Success,
                    &tc(key, n, &[]),
                    &tr("common.undo"),
                    Box::new(move || {
                        // `.then(onChanged, (e) => toast.error(e.message))`: the error has no UI here; the page reloads either way
                        if api2
                            .call("horizon_rollback_mods", vec![json!(id2), change])
                            .is_ok()
                        {
                            cb();
                        }
                    }),
                );
            }
            "error" => ui.toast(ToastKind::Error, end.error.as_deref().unwrap_or("")),
            _ => {}
        }
        Ok(())
    };
    if let Err(e) = go() {
        ui.toast(ToastKind::Error, &e.message);
    }
    on_changed();
}

/// What the preview dialog shows: the updates (narrowed to one file when `only`), which can be applied.
pub fn list(
    api: &dyn Api,
    ui: &dyn Ui,
    instance_id: &str,
    only: Option<&str>,
) -> Option<Vec<Value>> {
    let r = match api.call("horizon_check_updates", vec![json!(instance_id)]) {
        Ok(r) => r,
        Err(e) => {
            ui.toast(ToastKind::Error, &e.message);
            return None;
        }
    };
    let mut l: Vec<Value> = al(&r, "updates").to_vec();
    if let Some(f) = only {
        l.retain(|u| st(u, "file") == f);
    }
    Some(l)
}

pub fn dialog(list: &[Value]) -> Ask {
    let usable: Vec<&Value> = list
        .iter()
        .filter(|u| st(u, "blocked").is_empty())
        .collect();
    let mut blocks = vec![];
    if usable.iter().any(|u| st(u, "kind") == "native") {
        blocks.push(Block::Banner {
            kind: BannerKind::Info,
            title: None,
            body: tr("hmods.native_update_note"),
        });
    }
    for u in list {
        blocks.push(Block::List {
            label: tw(
                "hmods.from_to",
                &[
                    ("name", st(u, "name")),
                    ("from", st(u, "from")),
                    ("to", st(u, "version")),
                ],
            ),
            items: vec![Item {
                title: String::new(),
                sub: if !st(u, "blocked").is_empty() {
                    st(u, "blocked").to_string()
                } else if st(u, "changelog").is_empty() {
                    tr("hmods.no_changelog")
                } else {
                    md_plain(st(u, "changelog"))
                },
                notes: vec![],
                source: String::new(),
                project_id: String::new(),
            }],
        });
    }
    Ask {
        title: tr("hmods.updates_title"),
        blocks,
        buttons: vec![Button::new(
            "confirm",
            tc("hmods.update_n", usable.len() as i64, &[]),
            ButtonKind::Primary,
        )
        .asleep(usable.is_empty())],
        has_confirm: true,
    }
}

/// `previewUpdates`: nothing to update is a toast and a reload; otherwise the dialog, then the run.
pub fn preview(
    api: Arc<dyn Api>,
    ui: &dyn Ui,
    tasks: &dyn Tasks,
    instance_id: &str,
    only: Option<&str>,
    on_changed: Arc<dyn Fn() + Send + Sync>,
) {
    let Some(l) = list(api.as_ref(), ui, instance_id, only) else {
        return;
    };
    if l.is_empty() {
        ui.toast(ToastKind::Info, &tr("hmods.no_updates"));
        on_changed();
        return;
    }
    if ui.ask(dialog(&l)).pressed("confirm") {
        let files = only.map(|f| vec![f.to_string()]);
        run(api, ui, tasks, instance_id, files.as_deref(), on_changed);
    }
}

/// What `updatesBar.draw(view)` shows: (ready banner, check button, undo label).
pub struct Bar {
    pub open: i64,
    pub ready: Option<String>,
    pub review_label: String,
    pub check_label: String,
    pub undo: Option<(String, String)>,
}

pub fn bar(view: &Value) -> Bar {
    let open = al(view, "mods")
        .iter()
        .filter(|m| m["update"].is_object() && st(&m["update"], "blocked").is_empty())
        .count() as i64;
    let last = al(view, "history").first().cloned();
    Bar {
        open,
        ready: (open > 0).then(|| tc("hmods.updates_ready", open, &[])),
        review_label: tr("hmods.review_updates"),
        check_label: tr("hmods.check_updates"),
        undo: last.map(|l| {
            (
                st(&l, "id").to_string(),
                tw("hmods.roll_back", &[("label", st(&l, "label"))]),
            )
        }),
    }
}

/// The Undo button of the bar: put the previous files back.
pub fn roll_back(api: &dyn Api, ui: &dyn Ui, instance_id: &str, change: &str) -> bool {
    match api.call(
        "horizon_rollback_mods",
        vec![json!(instance_id), json!(change)],
    ) {
        Ok(_) => {
            ui.toast(ToastKind::Info, &tr("hmods.rolled_back"));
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

    fn updates() -> Value {
        json!({"updates": [
            {"file": "horizon-mods/glow_blocks.hmod", "name": "Glow Blocks", "kind": "content", "from": "0.3.1", "version": "0.4.0", "changelog": "**New lamps** and a fix.\n\n- Two more colors", "blocked": null},
            {"file": "horizon-native-mods/lumen_hud.hnmod", "name": "Lumen HUD", "kind": "native", "from": "1.0.0", "version": "1.1.0", "changelog": "", "blocked": null},
            {"file": "horizon-mods/bad.hmod", "name": "Bad", "kind": "content", "from": "1", "version": "2", "changelog": "", "blocked": "The signature does not match."}]})
    }
    fn noop() -> Arc<dyn Fn() + Send + Sync> {
        Arc::new(|| {})
    }

    #[test]
    fn the_dialog_shows_each_change_and_the_native_note_and_counts_only_usable_updates() {
        crate::i18n::set_locale("en");
        let a = dialog(&updates()["updates"].as_array().unwrap().clone());
        assert_eq!(a.title, "Updates");
        assert!(
            matches!(&a.blocks[0], Block::Banner { body, .. } if body.starts_with("Updated native mods need the game prepared again"))
        );
        assert!(
            matches!(&a.blocks[1], Block::List { label, items } if label == "Glow Blocks: 0.3.1 to 0.4.0" && items[0].sub == "New lamps and a fix.\n\n• Two more colors")
        );
        assert!(
            matches!(&a.blocks[2], Block::List { items, .. } if items[0].sub == "No changelog was written for this version.")
        );
        assert!(
            matches!(&a.blocks[3], Block::List { items, .. } if items[0].sub == "The signature does not match.")
        );
        assert_eq!(a.buttons[0].label, "Update 2 mods");
        assert!(a.buttons[0].enabled);
        let none = dialog(&[updates()["updates"][2].clone()]);
        assert!(
            !none.buttons[0].enabled,
            "only blocked updates: the button sleeps"
        );
    }

    #[test]
    fn nothing_to_update_is_a_toast_and_a_reload_and_one_mod_can_be_narrowed() {
        crate::i18n::set_locale("en");
        let api = Arc::new(FakeApi::new());
        api.ok("horizon_check_updates", json!({"updates": []}));
        let ui = FakeUi::default();
        let n = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let n2 = n.clone();
        preview(
            api.clone(),
            &ui,
            &FakeTasks::done(),
            "i1",
            None,
            Arc::new(move || {
                n2.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            }),
        );
        assert_eq!(ui.toast_texts(), ["Everything is up to date"]);
        assert_eq!(n.load(std::sync::atomic::Ordering::SeqCst), 1);
        api.set("horizon_check_updates", Ok(updates()));
        let l = list(
            api.as_ref(),
            &ui,
            "i1",
            Some("horizon-mods/glow_blocks.hmod"),
        )
        .unwrap();
        assert_eq!(l.len(), 1);
        api.set("horizon_check_updates", Err(err("x", "registry down")));
        assert!(list(api.as_ref(), &ui, "i1", None).is_none());
        assert_eq!(ui.toast_texts().last().unwrap(), "registry down");
    }

    #[test]
    fn confirming_updates_the_chosen_files_and_offers_one_undo_for_the_run() {
        crate::i18n::set_locale("en");
        let api = Arc::new(FakeApi::new());
        api.ok("horizon_check_updates", updates());
        api.ok("horizon_update_mods", json!({"id": "t1"}));
        api.ok("horizon_rollback_mods", json!(true));
        let ui = FakeUi::default();
        ui.press("confirm");
        let tasks = FakeTasks::done();
        tasks.set(
            "t1",
            "done",
            None,
            Some(json!({"change_id": "c9", "updated": [{}, {}], "ready": false})),
        );
        let n = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let n2 = n.clone();
        preview(
            api.clone(),
            &ui,
            &tasks,
            "i1",
            Some("horizon-mods/glow_blocks.hmod"),
            Arc::new(move || {
                n2.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            }),
        );
        assert_eq!(
            api.calls("horizon_update_mods"),
            vec![vec![json!("i1"), json!(["horizon-mods/glow_blocks.hmod"])]]
        );
        assert_eq!(
            ui.toast_texts(),
            ["Updated 2 mods. Prepare the game to use them."]
        );
        let (label, run) = ui.actions.lock().unwrap().remove(0);
        assert_eq!(label, "Undo");
        run();
        assert_eq!(
            api.calls("horizon_rollback_mods"),
            vec![vec![json!("i1"), json!("c9")]]
        );
        assert_eq!(
            n.load(std::sync::atomic::Ordering::SeqCst),
            2,
            "reload after the run and after the undo"
        );
    }

    #[test]
    fn update_all_sends_null_and_cancelling_changes_nothing() {
        crate::i18n::set_locale("en");
        let api = Arc::new(FakeApi::new());
        api.ok("horizon_check_updates", updates());
        api.ok("horizon_update_mods", json!({"id": "t1"}));
        let ui = FakeUi::default();
        preview(api.clone(), &ui, &FakeTasks::done(), "i1", None, noop());
        assert!(api.calls("horizon_update_mods").is_empty());
        ui.press("confirm");
        let tasks = FakeTasks::done();
        tasks.set("t1", "error", Some("Download failed"), None);
        preview(api.clone(), &ui, &tasks, "i1", None, noop());
        assert_eq!(
            api.calls("horizon_update_mods"),
            vec![vec![json!("i1"), Value::Null]]
        );
        assert_eq!(ui.toast_texts(), ["Download failed"]);
    }

    #[test]
    fn the_bar_counts_open_updates_and_names_the_last_change() {
        crate::i18n::set_locale("en");
        let view = json!({"mods": [
            {"update": {"version": "1", "blocked": null}}, {"update": {"version": "2", "blocked": "no"}}, {"update": null}],
            "history": [{"id": "c1", "label": "Updated Glow Blocks"}]});
        let b = bar(&view);
        assert_eq!((b.open, b.ready.as_deref()), (1, Some("1 update ready")));
        assert_eq!(
            b.undo,
            Some(("c1".into(), "Undo: Updated Glow Blocks".into()))
        );
        assert!(bar(&json!({"mods": [], "history": []})).ready.is_none());
        let api = FakeApi::new();
        api.ok("horizon_rollback_mods", json!(true));
        let ui = FakeUi::default();
        assert!(roll_back(&api, &ui, "i1", "c1"));
        assert_eq!(ui.toast_texts(), ["Put back the previous files"]);
    }
}
