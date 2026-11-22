//! pages/instance/horizon_config.js: mods' text config files, from the game's config folder. Saving keeps a backup; Undo
//! puts it back. The editor is a multi-line text box (`Block::Input` with `multiline`).

use super::{bo, fmt_bytes, st, tr, tw};
use crate::pages::port::{Api, Ask, Block, Button, ButtonKind, ToastKind, Ui};
use crate::pages::snap::{ActSpec, RowSpec};
use serde_json::{json, Value};
use std::sync::Arc;

pub fn list(api: &dyn Api, ui: &dyn Ui, instance_id: &str) -> Option<Vec<Value>> {
    match api.call("horizon_configs", vec![json!(instance_id)]) {
        Ok(v) => Some(v.as_array().cloned().unwrap_or_default()),
        Err(e) => {
            ui.toast(ToastKind::Error, &e.message);
            None
        }
    }
}

/// The card: title, note, then a row per file or the empty note.
pub fn rows(files: &[Value]) -> Vec<RowSpec> {
    let mut out = vec![
        RowSpec::header(&tr("hmods.configs")),
        RowSpec::note(&tr("hmods.configs_note")),
    ];
    if files.is_empty() {
        out.push(RowSpec::note(&tr("hmods.no_configs")));
    }
    for c in files {
        let mut r = RowSpec::row(&format!("cfg:{}", st(c, "file")), "");
        r.mono = st(c, "file").to_string();
        r.sub = fmt_bytes(c["size"].as_f64().unwrap_or(0.0));
        let editable = bo(c, "editable");
        let mut a = ActSpec::new(
            "edit",
            &tr(if editable {
                "common.edit"
            } else {
                "hmods.config_too_big"
            }),
            "secondary",
        )
        .icon("settings");
        a.enabled = editable;
        r.acts = vec![a];
        out.push(r);
    }
    out
}

/// Edit a file: read it (text and sha), show the editor, write back with the sha it was read with, and offer Undo.
pub fn edit(api: Arc<dyn Api>, ui: &dyn Ui, instance_id: &str, file: &str) -> bool {
    let doc = match api.call("horizon_config_read", vec![json!(instance_id), json!(file)]) {
        Ok(d) => d,
        Err(e) => {
            ui.toast(ToastKind::Error, &e.message);
            return false;
        }
    };
    let r = ui.ask(Ask {
        title: file.to_string(),
        blocks: vec![Block::Area {
            id: "text",
            label: file.to_string(),
            initial: st(&doc, "text").to_string(),
        }],
        buttons: vec![Button::new(
            "confirm",
            tr("common.save"),
            ButtonKind::Primary,
        )],
        has_confirm: true,
    });
    if !r.pressed("confirm") {
        return false;
    }
    let text = r
        .input("text")
        .unwrap_or_else(|| st(&doc, "text"))
        .to_string();
    match api.call(
        "horizon_config_write",
        vec![
            json!(instance_id),
            json!(file),
            json!(text),
            doc["sha"].clone(),
        ],
    ) {
        Ok(done) => {
            let (api2, id2, f2, backup) = (
                api.clone(),
                instance_id.to_string(),
                file.to_string(),
                done["backup"].clone(),
            );
            ui.toast_action(
                ToastKind::Success,
                &tw("hmods.config_saved", &[("file", file)]),
                &tr("common.undo"),
                Box::new(move || {
                    // `.catch((e) => toast.error(e.message))`: nobody to tell from here; the next load shows the file
                    let _ = api2.call("horizon_config_undo", vec![json!(id2), json!(f2), backup]);
                }),
            );
            true
        }
        Err(e) => {
            ui.toast(ToastKind::Error, &e.message);
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::port::testkit::*;
    use crate::pages::port::Reply;

    #[test]
    fn rows_list_files_with_sizes_and_disable_the_big_ones() {
        crate::i18n::set_locale("en");
        assert_eq!(
            rows(&[])[2].title,
            "No config files yet. Mods write theirs when the game runs."
        );
        let r = rows(&[
            json!({"file": "lumen_hud.toml", "size": 2048, "editable": true}),
            json!({"file": "huge.json", "size": 5242880, "editable": false}),
        ]);
        assert_eq!(r[0].title, "Mod settings");
        assert_eq!(
            r[1].title,
            "Text files from the game's config folder. Each save keeps a backup."
        );
        assert_eq!(
            (
                r[2].mono.as_str(),
                r[2].sub.as_str(),
                r[2].acts[0].label.as_str(),
                r[2].acts[0].enabled
            ),
            ("lumen_hud.toml", "2 kB", "Edit", true)
        );
        assert_eq!(
            (r[3].acts[0].label.as_str(), r[3].acts[0].enabled),
            ("Too large", false)
        );
    }

    #[test]
    fn saving_writes_with_the_sha_it_read_and_undo_restores_the_backup() {
        crate::i18n::set_locale("en");
        let api = Arc::new(FakeApi::new());
        api.ok(
            "horizon_config_read",
            json!({"text": "a = 1\n", "sha": "abc123"}),
        );
        api.ok(
            "horizon_config_write",
            json!({"backup": "lumen_hud.toml.bak1"}),
        );
        api.ok("horizon_config_undo", json!(true));
        let ui = FakeUi::default();
        ui.answers.lock().unwrap().push_back(Reply {
            button: Some("confirm".into()),
            inputs: vec![("text".into(), "a = 2\n".into())],
            ..Reply::default()
        });
        assert!(edit(api.clone(), &ui, "i1", "lumen_hud.toml"));
        let a = ui.asked.lock().unwrap()[0].clone();
        assert_eq!(a.title, "lumen_hud.toml");
        assert!(matches!(&a.blocks[0], Block::Area { initial, .. } if initial == "a = 1\n"));
        assert_eq!(
            api.calls("horizon_config_write"),
            vec![vec![
                json!("i1"),
                json!("lumen_hud.toml"),
                json!("a = 2\n"),
                json!("abc123")
            ]]
        );
        assert_eq!(ui.toast_texts(), ["Saved lumen_hud.toml"]);
        let (_, undo) = ui.actions.lock().unwrap().remove(0);
        undo();
        assert_eq!(
            api.calls("horizon_config_undo"),
            vec![vec![
                json!("i1"),
                json!("lumen_hud.toml"),
                json!("lumen_hud.toml.bak1")
            ]]
        );
    }

    #[test]
    fn cancelling_writes_nothing_and_errors_are_toasts() {
        crate::i18n::set_locale("en");
        let api = Arc::new(FakeApi::new());
        api.ok("horizon_config_read", json!({"text": "x", "sha": "s"}));
        let ui = FakeUi::default();
        assert!(!edit(api.clone(), &ui, "i1", "a.toml"));
        assert!(api.calls("horizon_config_write").is_empty());
        api.set(
            "horizon_config_write",
            Err(err("changed", "The file changed since you opened it.")),
        );
        ui.press("confirm");
        assert!(!edit(api.clone(), &ui, "i1", "a.toml"));
        assert_eq!(ui.toast_texts(), ["The file changed since you opened it."]);
        api.set("horizon_config_read", Err(err("x", "gone")));
        assert!(!edit(api.clone(), &ui, "i1", "a.toml"));
        assert_eq!(ui.toast_texts().last().unwrap(), "gone");
        let l = FakeApi::new();
        l.ok("horizon_configs", json!([{"file": "a.toml"}]));
        assert_eq!(list(&l, &ui, "i1").unwrap().len(), 1);
    }
}
