//! pages/instance/horizon.js, horizon_convert.js and components/channel.js: a Horizon instance's channel (Native or
//! Nightly): which build it plays, updates, auto-update, the mods folder, and the one way across to the other channel,
//! "Convert to a new instance" (the original is never changed).

use super::{al, bo, fail, st, tr, tw};
use crate::pages::port::{confirm, Api, Tasks, ToastKind, Ui};
use crate::pages::snap::{ActSpec, RowSpec};
use serde_json::{json, Value};

pub fn channel_name(channel: &str) -> String {
    tr(if channel == "native" {
        "channel.native"
    } else {
        "channel.nightly"
    })
}
/// `channelBadge`: (kind, text).
pub fn channel_badge(channel: &str) -> (String, String) {
    (
        if channel == "native" {
            "native"
        } else {
            "nightly"
        }
        .into(),
        channel_name(channel),
    )
}

pub fn convert_label(instance: &Value) -> String {
    tr(if st(instance, "horizon_channel") == "native" {
        "channel.convert_to_nightly"
    } else {
        "channel.convert_to_native"
    })
}

/// `convertInstance`: ask, then convert; the new instance is a copy. Returns true when the copy was made (go to Instances).
pub fn convert_instance(api: &dyn Api, ui: &dyn Ui, tasks: &dyn Tasks, instance: &Value) -> bool {
    let native = st(instance, "horizon_channel") != "native"; // converting TO native
    let yes = confirm(
        ui,
        &tr(if native {
            "channel.convert_title_native"
        } else {
            "channel.convert_title_nightly"
        }),
        &tr(if native {
            "channel.convert_body_native"
        } else {
            "channel.convert_body_nightly"
        }),
        &tr("channel.convert_go"),
        false,
    );
    if !yes {
        return false;
    }
    let run = || -> Result<bool, crate::bridge::ApiError> {
        let task = api.call(
            "horizon_convert_instance",
            vec![json!(st(instance, "id")), json!(true)],
        )?;
        let end = tasks.wait(st(&task, "id"));
        Ok(match end.state.as_str() {
            "done" => {
                ui.toast(ToastKind::Success, &tr("channel.converted"));
                ui.navigate("#/instances");
                true
            }
            "error" => {
                ui.toast(ToastKind::Error, end.error.as_deref().unwrap_or(""));
                false
            }
            _ => false,
        })
    };
    run().unwrap_or_else(|e| {
        ui.toast(ToastKind::Error, &e.message);
        false
    })
}

/// The channel card's state.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Card {
    pub instance: Value,
    pub builds: Option<Value>,
    pub mods_line: String,
    pub status: Option<Value>,
    pub checking: bool,
}

impl Card {
    pub fn new(instance: Value) -> Self {
        Card {
            instance,
            ..Card::default()
        }
    }
    pub fn nightly(&self) -> bool {
        st(&self.instance, "horizon_channel") != "native"
    }
    fn id(&self) -> &str {
        st(&self.instance, "id")
    }

    /// Read installed builds and mods without contacting the release source.
    pub fn load_local(&mut self, api: &dyn Api, ui: &dyn Ui) -> bool {
        let run = |s: &mut Self| -> Result<(), crate::bridge::ApiError> {
            let view = api.call("horizon_instance_builds", vec![json!(s.id())])?;
            let found = api.call("horizon_mods", vec![json!(s.id())])?;
            s.builds = Some(view);
            let names: Vec<&str> = found
                .as_array()
                .map(|a| a.iter().filter_map(Value::as_str).collect())
                .unwrap_or_default();
            s.mods_line = if names.is_empty() {
                String::new()
            } else {
                tw(
                    "instance_horizon.mods_here_join",
                    &[("join", &names.join(", "))],
                )
            };
            Ok(())
        };
        if let Err(e) = run(self) {
            fail(ui, &e);
            return false;
        }
        true
    }

    /// Read the Nightly release status separately from local data.
    pub fn check_status(
        &self,
        api: &dyn Api,
        force: bool,
    ) -> Result<Value, crate::bridge::ApiError> {
        api.call(
            "horizon_channel_status",
            vec![json!(self.id()), json!(force)],
        )
    }

    /// Synchronous convenience for headless flows.
    pub fn load(&mut self, api: &dyn Api, ui: &dyn Ui, force: bool) {
        if self.load_local(api, ui) && self.nightly() {
            match self.check_status(api, force) {
                Ok(status) => self.status = Some(status),
                Err(e) => fail(ui, &e),
            }
        }
    }

    /// Choose a build ("" = the newest installed): saved on the instance, then the card reloads.
    pub fn choose_build(&mut self, api: &dyn Api, ui: &dyn Ui, value: &str) {
        if self.choose_build_only(api, ui, value) {
            self.load(api, ui, false);
        }
    }

    pub fn choose_build_only(&mut self, api: &dyn Api, ui: &dyn Ui, value: &str) -> bool {
        match api.call(
            "update_instance",
            vec![json!(self.id()), json!({"horizon_build": value})],
        ) {
            Ok(_) => true,
            Err(e) => {
                fail(ui, &e);
                false
            }
        }
    }

    /// The Update button: the task, a toast, then the card reloads with a forced check.
    pub fn run_update(&mut self, api: &dyn Api, ui: &dyn Ui, tasks: &dyn Tasks) {
        self.run_update_only(api, ui, tasks);
        self.load(api, ui, true);
    }

    pub fn run_update_only(&mut self, api: &dyn Api, ui: &dyn Ui, tasks: &dyn Tasks) {
        let run = || -> Result<(), crate::bridge::ApiError> {
            let task = api.call("horizon_update_instance", vec![json!(self.id())])?;
            let end = tasks.wait(st(&task, "id"));
            match end.state.as_str() {
                "done" => ui.toast(ToastKind::Success, &tr("channel.updated")),
                "error" => ui.toast(ToastKind::Error, end.error.as_deref().unwrap_or("")),
                _ => {}
            }
            Ok(())
        };
        if let Err(e) = run() {
            fail(ui, &e);
        }
    }

    pub fn set_auto(&mut self, api: &dyn Api, ui: &dyn Ui, on: bool) {
        match api.call(
            "update_instance",
            vec![json!(self.id()), json!({"horizon_auto_update": on})],
        ) {
            Ok(_) => {
                self.instance["horizon_auto_update"] = json!(on);
                if let Some(status) = self.status.as_mut() {
                    status["auto_update"] = json!(on);
                }
            }
            Err(e) => fail(ui, &e),
        }
    }

    pub fn open_mods_folder(&self, api: &dyn Api, ui: &dyn Ui) {
        if let Err(e) = api.call("open_horizon_mods", vec![json!(self.id())]) {
            fail(ui, &e);
        }
    }

    /// The card as rows: the head with the channel badge, the build choices, the update line, the mods line, and the buttons.
    pub fn rows(&self) -> Vec<RowSpec> {
        let channel = if self.nightly() { "nightly" } else { "native" };
        let mut rows = vec![];
        let mut head = RowSpec::row("channel-head", &tr("common.horizon"));
        head.badges = vec![channel_badge(channel)];
        rows.push(head);
        rows.push(RowSpec::header(&tr("instance_horizon.build")));
        match &self.builds {
            None => {}
            Some(view) if al(view, "options").is_empty() => {
                rows.push(RowSpec::note(&tr("channel.no_builds")))
            }
            Some(view) => {
                let ch = st(view, "channel");
                let group = tr(if ch == "native" {
                    "channel.native_group"
                } else {
                    "channel.nightly_group"
                });
                rows.push(RowSpec::note(&group));
                let current = st(view, "value");
                let newest_meta = if st(view, "newest").is_empty() {
                    String::new()
                } else {
                    tw("channel.newest_is", &[("title", st(view, "newest"))])
                };
                let mut all = vec![("".to_string(), tr("channel.newest"), newest_meta, true)];
                for o in al(view, "options") {
                    let not_prepared = tr("channel.not_prepared");
                    let meta = [
                        st(o, "version"),
                        st(o, "commit"),
                        if bo(o, "prepared") {
                            ""
                        } else {
                            not_prepared.as_str()
                        },
                    ]
                    .iter()
                    .filter(|x| !x.is_empty())
                    .map(|x| x.to_string())
                    .collect::<Vec<_>>()
                    .join(" · ");
                    all.push((
                        st(o, "value").to_string(),
                        st(o, "label").to_string(),
                        meta,
                        bo(o, "prepared"),
                    ));
                }
                for (value, label, meta, enabled) in all {
                    let mut r = RowSpec::row(&format!("build:{value}"), &label);
                    r.sub = meta;
                    r.badges = vec![channel_badge(ch)];
                    if value == current {
                        r.badges.push(("ok".into(), "✓".into()));
                    }
                    let mut a = ActSpec::new("choose", &tr("channel.choose"), "secondary");
                    a.enabled = enabled && value != current;
                    r.acts = vec![a];
                    rows.push(r);
                }
            }
        }
        if self.nightly() {
            if self.checking {
                rows.push(RowSpec::note(&tr("instance_mods.checking_for_updates")));
            }
            if self.status.is_none() {
                let mut r = RowSpec::row("channel-update", &tr("channel.check"));
                r.acts = vec![ActSpec::new("check", &tr("channel.check"), "secondary")];
                r.acts[0].enabled = !self.checking;
                r.toggle = if bo(&self.instance, "horizon_auto_update") {
                    "on"
                } else {
                    "off"
                }
                .into();
                r.toggle_label = tr("channel.auto");
                rows.push(r);
            } else if let Some(s) = &self.status {
                let text = if !st(s, "error").is_empty() {
                    st(s, "error").to_string()
                } else if bo(s, "update_available") {
                    tw(
                        "channel.update_available",
                        &[("title", st(&s["latest"], "title"))],
                    )
                } else {
                    format!(
                        "{}. {}",
                        tr("channel.up_to_date"),
                        tr("channel.update_keeps")
                    )
                };
                let mut r = RowSpec::row("channel-update", &text);
                r.acts = vec![if bo(s, "update_available") {
                    ActSpec::new("update", &tr("channel.update"), "primary").icon("download")
                } else {
                    ActSpec::new("check", &tr("channel.check"), "secondary").icon("refresh-cw")
                }];
                let auto = if s.get("auto_update").is_some() {
                    bo(s, "auto_update")
                } else {
                    bo(&self.instance, "horizon_auto_update")
                };
                r.toggle = if auto { "on" } else { "off" }.into();
                r.toggle_label = tr("channel.auto");
                rows.push(r);
            }
        } else {
            rows.push(RowSpec::note(&tr("channel.pinned")));
        }
        if !self.mods_line.is_empty() {
            rows.push(RowSpec::note(&self.mods_line));
        }
        let mut buttons = RowSpec::row("channel-buttons", "");
        buttons.acts.push(ActSpec::new(
            "setup",
            &tr("instance_horizon.horizon_setup"),
            "secondary",
        ));
        if !self.nightly() {
            buttons.acts.push(
                ActSpec::new(
                    "folder",
                    &tr("instance_horizon.open_mods_folder"),
                    "secondary",
                )
                .icon("folder"),
            );
        }
        buttons.acts.push(
            ActSpec::new("convert", &convert_label(&self.instance), "secondary").icon("copy"),
        );
        rows.push(buttons);
        rows
    }

    /// `rows()` as the VortexMC layout draws it: one list of builds under the head, the one in use marked instead of offered.
    pub fn grouped_rows(&self) -> Vec<RowSpec> {
        let dropped = [
            "channel.native_group",
            "channel.nightly_group",
            "channel.pinned",
        ]
        .map(tr);
        let mut rows = self.rows();
        rows.retain(|r| r.kind != "header" && !(r.kind == "note" && dropped.contains(&r.title)));
        let current = self.builds.as_ref().map_or("", |v| st(v, "value"));
        for r in &mut rows {
            if r.id == "channel-head" {
                if !self.nightly() {
                    r.sub = tr("channel.pinned");
                }
            } else if let Some(value) = r.id.strip_prefix("build:") {
                if value == current {
                    r.badges = vec![("ok".into(), tr("appearance.in_use"))];
                    r.acts.clear();
                } else {
                    r.badges.clear();
                    r.acts[0].label = tr("packs.use");
                }
            }
        }
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::port::testkit::*;

    fn native() -> Value {
        json!({"id": "i1", "name": "Mods", "type": "horizon", "horizon_channel": "native"})
    }
    fn nightly() -> Value {
        json!({"id": "i2", "name": "Plain", "type": "horizon", "horizon_channel": "nightly"})
    }
    fn builds_native() -> Value {
        json!({"channel": "native", "value": "", "newest": "Built on Nightly 2026-11-03",
            "options": [{"value": "native-a1b2c3d", "label": "Built on Nightly 2026-11-03", "version": "native-a1b2c3d", "commit": "a1b2c3d", "prepared": true}]})
    }

    #[test]
    fn a_native_card_is_pinned_and_lists_builds_and_the_mods_folder() {
        crate::i18n::set_locale("en");
        let api = FakeApi::new();
        api.ok("horizon_instance_builds", builds_native());
        api.ok("horizon_mods", json!(["lumen_hud", "pocket_map"]));
        let ui = FakeUi::default();
        let mut c = Card::new(native());
        c.load(&api, &ui, false);
        assert!(
            api.calls("horizon_channel_status").is_empty(),
            "only Nightly checks for updates"
        );
        let rows = c.rows();
        assert_eq!(
            rows[0].badges,
            vec![("native".to_string(), "Native".to_string())]
        );
        assert!(rows.iter().any(|r| r.title == "Native builds"));
        let newest = rows.iter().find(|r| r.id == "build:").unwrap();
        assert_eq!(
            (newest.title.as_str(), newest.sub.as_str()),
            ("Newest installed", "Now Built on Nightly 2026-11-03")
        );
        assert!(
            newest.badges.iter().any(|b| b.1 == "✓"),
            "the saved value is marked"
        );
        assert!(!newest.acts[0].enabled);
        let b = rows
            .iter()
            .find(|r| r.id == "build:native-a1b2c3d")
            .unwrap();
        assert_eq!(b.sub, "native-a1b2c3d · a1b2c3d");
        assert!(b.acts[0].enabled);
        assert!(rows
            .iter()
            .any(|r| r.title == "Pinned. It changes only when you rebuild it."));
        assert!(rows
            .iter()
            .any(|r| r.title == "Mods here: lumen_hud, pocket_map"));
        let last = rows.last().unwrap();
        assert_eq!(
            last.acts
                .iter()
                .map(|a| a.label.as_str())
                .collect::<Vec<_>>(),
            [
                "Horizon setup",
                "Open mods folder",
                "Convert to a new Nightly instance"
            ]
        );
        c.open_mods_folder(
            &{
                let a = FakeApi::new();
                a.ok("open_horizon_mods", json!(true));
                a
            },
            &ui,
        );
    }

    #[test]
    fn the_grouped_card_marks_the_build_in_use_and_offers_the_others() {
        crate::i18n::set_locale("en");
        let api = FakeApi::new();
        api.ok("horizon_instance_builds", builds_native());
        api.ok("horizon_mods", json!(["lumen_hud"]));
        let mut c = Card::new(native());
        c.load(&api, &FakeUi::default(), false);
        let rows = c.grouped_rows();
        assert_eq!(
            rows.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
            [
                "channel-head",
                "build:",
                "build:native-a1b2c3d",
                "",
                "channel-buttons"
            ]
        );
        assert_eq!(rows[0].sub, "Pinned. It changes only when you rebuild it.");
        assert_eq!(rows[1].badges, [("ok".to_string(), "In use".to_string())]);
        assert!(rows[1].acts.is_empty());
        assert!(rows[2].badges.is_empty());
        let a = &rows[2].acts[0];
        assert_eq!(
            (a.id.as_str(), a.label.as_str(), a.enabled),
            ("choose", "Use", true)
        );
        assert_eq!(rows[3].title, "Mods here: lumen_hud");
        assert_eq!(rows[4], c.rows().pop().unwrap(), "same buttons");
    }

    #[test]
    fn nightly_local_data_does_not_wait_for_release_status() {
        crate::i18n::set_locale("en");
        let api = FakeApi::new();
        api.ok(
            "horizon_instance_builds",
            json!({"channel": "nightly", "options": []}),
        );
        api.ok("horizon_mods", json!([]));
        api.ok("horizon_channel_status", json!({"update_available": true}));
        let mut c = Card::new(nightly());
        assert!(c.load_local(&api, &FakeUi::default()));
        assert!(c.builds.is_some());
        assert!(c.status.is_none());
        assert!(api.calls("horizon_channel_status").is_empty());
        assert_eq!(
            c.check_status(&api, true).unwrap()["update_available"],
            true
        );
        assert_eq!(
            api.calls("horizon_channel_status"),
            vec![vec![json!("i2"), json!(true)]]
        );
    }

    #[test]
    fn a_nightly_card_checks_for_updates_and_offers_update_and_auto() {
        crate::i18n::set_locale("en");
        let api = FakeApi::new();
        api.ok("horizon_instance_builds", json!({"channel": "nightly", "value": "", "newest": "Nightly 2026-11-04 · 6475f62",
            "options": [{"value": "n1", "label": "Nightly 2026-11-04 · 6475f62", "version": "0.2.41", "commit": "6475f62", "prepared": true},
                        {"value": "n2", "label": "Nightly 2026-11-02 · 1a2b3c4", "version": "0.2.40", "commit": "1a2b3c4", "prepared": false}]}));
        api.ok("horizon_mods", json!([]));
        api.ok("horizon_channel_status", json!({"channel": "nightly", "auto_update": true, "update_available": true, "latest": {"title": "Nightly 2026-11-05 · 9f8e7d6"}, "error": ""}));
        let ui = FakeUi::default();
        let mut c = Card::new(nightly());
        c.load(&api, &ui, true);
        assert_eq!(
            api.calls("horizon_channel_status"),
            vec![vec![json!("i2"), json!(true)]]
        );
        let rows = c.rows();
        let up = rows.iter().find(|r| r.id == "channel-update").unwrap();
        assert_eq!(up.title, "Update available: Nightly 2026-11-05 · 9f8e7d6");
        assert_eq!(
            (
                up.acts[0].id.as_str(),
                up.toggle.as_str(),
                up.toggle_label.as_str()
            ),
            ("update", "on", "Auto-update on launch")
        );
        let unprepared = rows.iter().find(|r| r.id == "build:n2").unwrap();
        assert!(!unprepared.acts[0].enabled);
        assert!(unprepared.sub.ends_with("Not prepared"));
        assert!(
            rows.last().unwrap().acts.iter().all(|a| a.id != "folder"),
            "no mods folder on Nightly"
        );
        c.status = Some(json!({"update_available": false, "auto_update": false, "error": ""}));
        let r2 = c.rows();
        let up = r2.iter().find(|r| r.id == "channel-update").unwrap();
        assert_eq!(
            up.title,
            "Up to date. Updating keeps your worlds and settings."
        );
        assert_eq!(
            (up.acts[0].id.as_str(), up.toggle.as_str()),
            ("check", "off")
        );
        c.status = Some(json!({"error": "offline"}));
        assert_eq!(
            c.rows()
                .iter()
                .find(|r| r.id == "channel-update")
                .unwrap()
                .title,
            "offline"
        );
    }

    #[test]
    fn choosing_a_build_updating_and_auto_use_update_instance_and_the_update_task() {
        crate::i18n::set_locale("en");
        let api = FakeApi::new();
        api.ok("update_instance", json!({}));
        api.ok(
            "horizon_instance_builds",
            json!({"channel": "nightly", "options": []}),
        );
        api.ok("horizon_mods", json!([]));
        api.ok("horizon_channel_status", json!({}));
        api.ok("horizon_update_instance", json!({"id": "u1"}));
        let ui = FakeUi::default();
        let tasks = FakeTasks::done();
        tasks.set("u1", "done", None, None);
        let mut c = Card::new(nightly());
        c.choose_build(&api, &ui, "n1");
        c.set_auto(&api, &ui, true);
        c.run_update(&api, &ui, &tasks);
        assert_eq!(
            api.calls("update_instance"),
            vec![
                vec![json!("i2"), json!({"horizon_build": "n1"})],
                vec![json!("i2"), json!({"horizon_auto_update": true})]
            ]
        );
        assert_eq!(ui.toast_texts(), ["Horizon is up to date"]);
        assert_eq!(
            api.calls("horizon_channel_status").last().unwrap(),
            &vec![json!("i2"), json!(true)],
            "an update re-checks with force"
        );
    }

    #[test]
    fn convert_asks_in_the_right_words_and_goes_to_instances_when_done() {
        crate::i18n::set_locale("en");
        let api = FakeApi::new();
        api.ok("horizon_convert_instance", json!({"id": "c1"}));
        let ui = FakeUi::default();
        let tasks = FakeTasks::done();
        assert!(
            !convert_instance(&api, &ui, &tasks, &native()),
            "declined: nothing happens"
        );
        assert!(api.calls("horizon_convert_instance").is_empty());
        assert_eq!(ui.asked.lock().unwrap()[0].title, "Make a Nightly copy?");
        ui.press("confirm");
        tasks.set("c1", "done", None, None);
        assert!(convert_instance(&api, &ui, &tasks, &native()));
        assert_eq!(
            api.calls("horizon_convert_instance"),
            vec![vec![json!("i1"), json!(true)]]
        );
        assert_eq!(ui.toast_texts(), ["The new instance is ready"]);
        assert_eq!(*ui.hashes.lock().unwrap(), ["#/instances"]);
        ui.press("confirm");
        tasks.set("c1", "error", Some("Disk full"), None);
        assert!(!convert_instance(&api, &ui, &tasks, &nightly()));
        assert_eq!(ui.asked.lock().unwrap()[2].title, "Make a Native copy?");
        assert_eq!(ui.toast_texts().last().unwrap(), "Disk full");
        assert_eq!(
            convert_label(&native()),
            "Convert to a new Nightly instance"
        );
        assert_eq!(
            convert_label(&nightly()),
            "Convert to a new Native instance"
        );
    }
}
