//! pages/modpacks/flow.js: modpack install flows, from a file on this computer or from Modrinth/CurseForge.
//! Download -> review -> install as a new instance. A held archive is always discarded when the flow ends without
//! installing it, and the review's confirmations are checked again here before anything is sent.

use super::discover::enc;
use super::port::*;
use crate::i18n::{t, t_with};
use serde_json::{json, Value};

fn forget(api: &dyn Api, handle: &str) {
    let _ = api.call("discard_modpack", vec![json!(handle)]); // already gone
}

/// The unsafe-archive gate, second line: the options must carry the confirmations the review asks for.
pub fn gate_open(review: &Value, options: &Value) -> bool {
    (arr(review, "skipped").is_empty() || options["accept_skipped"] == json!(true))
        && (review["program_count"].as_i64().unwrap_or(0) == 0
            || options["accept_programs"] == json!(true))
}

/// Review a downloaded/picked archive, then install it. Returns true when an instance was created.
pub fn review_and_install(
    api: &dyn Api,
    ui: &dyn Ui,
    tasks: &dyn Tasks,
    handle: &str,
    kind: &str,
    on_task: &dyn Fn(&str),
) -> bool {
    let inst = kind == "instance";
    let review = match api.call(
        if inst {
            "review_instance_import"
        } else {
            "review_modpack"
        },
        vec![json!(handle)],
    ) {
        Ok(r) => r,
        Err(e) => {
            forget(api, handle);
            ui.toast(ToastKind::Error, &e.message);
            return false;
        }
    };
    let Some(options) = ui.review(&review) else {
        forget(api, handle);
        return false;
    };
    if !gate_open(&review, &options) {
        forget(api, handle);
        return false;
    }
    let made = match api.call(
        if inst {
            "install_instance_import"
        } else {
            "install_modpack"
        },
        vec![json!(handle), options],
    ) {
        Ok(m) => m,
        Err(e) => {
            forget(api, handle);
            ui.toast(ToastKind::Error, &e.message);
            return false;
        }
    };
    let name = s(&made["instance"], "name");
    ui.toast(
        ToastKind::Info,
        &t_with("modpacks_flow.installing_name", &[("name", name)]),
    );
    on_task(s(&made["task"], "id"));
    let w = tasks.wait(s(&made["task"], "id"));
    match w.state.as_str() {
        "done" => {
            ui.toast(
                ToastKind::Success,
                &t_with("modpacks_flow.name_is_ready", &[("name", name)]),
            );
            ui.navigate(&format!(
                "#/instance?id={}",
                enc(s(&made["instance"], "id"))
            ));
            return true;
        }
        "error" => ui.toast(
            ToastKind::Error,
            &w.error.filter(|e| !e.is_empty()).unwrap_or_else(|| {
                if inst {
                    t("modpacks_flow.the_instance_could_not_be_imported")
                } else {
                    t("modpacks_flow.the_modpack_could_not_be_installed")
                }
            }),
        ),
        _ => {}
    }
    false
}

/// An instance exported as a .zip (VortexMC backup, Prism or MultiMC export, or a bare game folder).
pub fn import_instance_zip(api: &dyn Api, ui: &dyn Ui, tasks: &dyn Tasks) {
    match api.call("pick_instance_zip", vec![]) {
        Ok(p) if !p.is_null() => {
            review_and_install(api, ui, tasks, s(&p, "handle"), "instance", &|_| {});
        }
        Ok(_) => {}
        Err(e) => ui.toast(ToastKind::Error, &e.message),
    }
}

pub fn import_from_file(api: &dyn Api, ui: &dyn Ui, tasks: &dyn Tasks) {
    match api.call("pick_modpack_file", vec![]) {
        Ok(p) if !p.is_null() => {
            review_and_install(api, ui, tasks, s(&p, "handle"), "modpack", &|_| {});
        }
        Ok(_) => {}
        Err(e) => ui.toast(ToastKind::Error, &e.message),
    }
}

/// `version_id` "" picks the newest release that can be downloaded from here.
pub fn install_from_site(
    api: &dyn Api,
    ui: &dyn Ui,
    tasks: &dyn Tasks,
    hit: &Value,
    version_id: &str,
    on_task: &dyn Fn(&str),
) -> bool {
    let title = s(hit, "title");
    let run = || -> Result<bool, crate::bridge::ApiError> {
        let mut id = version_id.to_string();
        if id.is_empty() {
            let versions = api.call(
                "list_content_versions",
                vec![
                    json!(s(hit, "source")),
                    json!(s(hit, "id")),
                    json!("modpack"),
                    json!(""),
                    json!(""),
                    json!(true),
                ],
            )?;
            let vs = versions.as_array().cloned().unwrap_or_default();
            let down = |v: &Value| v["downloadable"].as_bool() == Some(true);
            let pick = vs
                .iter()
                .find(|v| down(v) && s(v, "channel") == "release")
                .or_else(|| vs.iter().find(|v| down(v)));
            let Some(p) = pick else {
                ui.toast(
                    ToastKind::Error,
                    &t_with(
                        "modpacks_flow.title_can_only_be_downloaded_from",
                        &[("title", title)],
                    ),
                );
                return Ok(false);
            };
            id = s(p, "id").into();
        }
        let got = api.call(
            "fetch_modpack",
            vec![json!(s(hit, "source")), json!(s(hit, "id")), json!(id)],
        )?;
        let handle = s(&got, "handle");
        ui.toast(
            ToastKind::Info,
            &t_with("modpacks_flow.downloading_title", &[("title", title)]),
        );
        let task = s(&got["task"], "id");
        on_task(task);
        let w = tasks.wait(task);
        if w.state != "done" {
            forget(api, handle);
            if w.state == "error" {
                ui.toast(
                    ToastKind::Error,
                    &w.error
                        .filter(|e| !e.is_empty())
                        .unwrap_or_else(|| t("modpacks_flow.the_modpack_could_not_be_downloaded")),
                );
            }
            return Ok(false);
        }
        Ok(review_and_install(
            api, ui, tasks, handle, "modpack", on_task,
        ))
    };
    run().unwrap_or_else(|e| {
        ui.toast(ToastKind::Error, &e.message);
        false
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::port::testkit::*;
    use crate::pages::review::{sample, ReviewForm};

    fn made() -> Value {
        json!({"instance":{"id":"i 1","name":"Quiet"},"task":{"id":"t9"}})
    }

    #[test]
    fn review_then_install_navigates_to_the_new_instance() {
        let (api, ui, tasks) = (FakeApi::new(), FakeUi::default(), FakeTasks::done());
        api.ok("review_modpack", sample(json!({})));
        api.ok("install_modpack", made());
        *ui.review_answer.lock().unwrap() = Some(ReviewForm::new(&sample(json!({}))).answer());
        assert!(review_and_install(
            &api,
            &ui,
            &tasks,
            "h1",
            "modpack",
            &|_| {}
        ));
        assert_eq!(*ui.hashes.lock().unwrap(), ["#/instance?id=i%201"]);
        assert_eq!(api.calls("install_modpack")[0][0], json!("h1"));
        assert!(api.calls("discard_modpack").is_empty());
    }

    #[test]
    fn cancelling_or_failing_discards_the_held_archive() {
        let (api, ui, tasks) = (FakeApi::new(), FakeUi::default(), FakeTasks::done());
        api.ok("review_modpack", sample(json!({})));
        api.ok("discard_modpack", json!(true));
        assert!(
            !review_and_install(&api, &ui, &tasks, "h1", "modpack", &|_| {}),
            "no answer = cancelled"
        );
        assert_eq!(api.calls("discard_modpack").len(), 1);
        let api = FakeApi::new();
        api.on(
            "review_instance_import",
            Err(err("validation", "That is not an instance.")),
        );
        api.ok("discard_modpack", json!(true));
        assert!(!review_and_install(
            &api,
            &ui,
            &tasks,
            "h2",
            "instance",
            &|_| {}
        ));
        assert_eq!(ui.toast_texts(), ["That is not an instance."]);
        assert_eq!(api.calls("discard_modpack").len(), 1);
    }

    #[test]
    fn the_gate_is_checked_again_before_anything_is_sent() {
        let (api, ui, tasks) = (FakeApi::new(), FakeUi::default(), FakeTasks::done());
        let r = sample(
            json!({"skipped":[{"title":"x","reason":"y","page":""}],"program_count":1,"programs":["a.sh"]}),
        );
        api.ok("review_modpack", r.clone());
        api.ok("discard_modpack", json!(true));
        // a (buggy) view answers without the confirmations
        *ui.review_answer.lock().unwrap() = Some(ReviewForm::new(&r).answer_unconfirmed());
        assert!(!review_and_install(
            &api,
            &ui,
            &tasks,
            "h1",
            "modpack",
            &|_| {}
        ));
        assert!(api.calls("install_modpack").is_empty());
        assert_eq!(api.calls("discard_modpack").len(), 1);
        assert!(!gate_open(
            &r,
            &json!({"accept_skipped":true,"accept_programs":false})
        ));
        assert!(gate_open(
            &r,
            &json!({"accept_skipped":true,"accept_programs":true})
        ));
    }

    #[test]
    fn install_failure_shows_the_task_error_or_the_default() {
        let (api, ui, tasks) = (FakeApi::new(), FakeUi::default(), FakeTasks::done());
        api.ok("review_instance_import", sample(json!({"kind":"instance"})));
        api.ok("install_instance_import", made());
        *ui.review_answer.lock().unwrap() = Some(
            json!({"name":"q","optional":[],"accept_skipped":false,"accept_programs":false,"use_args":false,"mc_version":""}),
        );
        tasks.set("t9", "error", None, None);
        assert!(!review_and_install(
            &api,
            &ui,
            &tasks,
            "h1",
            "instance",
            &|_| {}
        ));
        assert_eq!(
            ui.toast_texts().last().unwrap(),
            &t("modpacks_flow.the_instance_could_not_be_imported")
        );
    }

    #[test]
    fn site_install_picks_the_newest_downloadable_release() {
        let (api, ui, tasks) = (FakeApi::new(), FakeUi::default(), FakeTasks::done());
        let hit = json!({"source":"modrinth","id":"qa","title":"Quiet"});
        api.ok("list_content_versions", json!([{"id":"b","channel":"beta","downloadable":true},{"id":"x","channel":"release","downloadable":false},{"id":"r","channel":"release","downloadable":true}]));
        api.ok("fetch_modpack", json!({"handle":"s1","task":{"id":"t1"}}));
        api.ok("review_modpack", sample(json!({})));
        api.ok("install_modpack", made());
        *ui.review_answer.lock().unwrap() = Some(ReviewForm::new(&sample(json!({}))).answer());
        assert!(install_from_site(&api, &ui, &tasks, &hit, "", &|_| {}));
        assert_eq!(
            api.calls("list_content_versions")[0],
            vec![
                json!("modrinth"),
                json!("qa"),
                json!("modpack"),
                json!(""),
                json!(""),
                json!(true)
            ]
        );
        assert_eq!(
            api.calls("fetch_modpack")[0],
            vec![json!("modrinth"), json!("qa"), json!("r")]
        );
    }

    #[test]
    fn site_install_without_a_download_and_failed_download() {
        let (api, ui, tasks) = (FakeApi::new(), FakeUi::default(), FakeTasks::done());
        let hit = json!({"source":"curseforge","id":"qa","title":"Quiet"});
        api.ok(
            "list_content_versions",
            json!([{"id":"x","channel":"release","downloadable":false}]),
        );
        assert!(!install_from_site(&api, &ui, &tasks, &hit, "", &|_| {}));
        assert!(ui.toast_texts()[0].contains("Quiet"));
        let api = FakeApi::new();
        api.ok("fetch_modpack", json!({"handle":"s1","task":{"id":"t1"}}));
        api.ok("discard_modpack", json!(true));
        tasks.set("t1", "error", Some("disk full"), None);
        assert!(!install_from_site(&api, &ui, &tasks, &hit, "v1", &|_| {}));
        assert_eq!(ui.toast_texts().last().unwrap(), "disk full");
        assert_eq!(api.calls("discard_modpack").len(), 1);
    }

    #[test]
    fn pickers() {
        let (api, ui, tasks) = (FakeApi::new(), FakeUi::default(), FakeTasks::done());
        api.ok("pick_modpack_file", json!(null));
        import_from_file(&api, &ui, &tasks);
        assert_eq!(api.names(), ["pick_modpack_file"]);
        let api = FakeApi::new();
        api.on("pick_instance_zip", Err(err("filesystem", "no")));
        import_instance_zip(&api, &ui, &tasks);
        assert_eq!(ui.toast_texts(), ["no"]);
    }
}
