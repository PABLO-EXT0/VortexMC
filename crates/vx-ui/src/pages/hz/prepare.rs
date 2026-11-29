//! pages/instance/horizon_prepare.js: "Prepare modded game". Where the build stands, what it costs, the build profile, the
//! ways to build anyway (newest commit, a group's commit, on the base, isolating mods that break), and the build itself with
//! progress and its log. A build starts only from `build`, which takes the `trust::Token` that the trust dialog made.

use super::trust::{estimate_text, profile_name, Token};
use super::{al, bo, fail, st, tc, tr, tw};
use crate::pages::port::{confirm, Api, Tasks, ToastKind, Ui};
use crate::pages::snap::{ActSpec, NoticeSpec, RowSpec};
use serde_json::{json, Map, Value};

pub const LOG_POLL_MS: u64 = 1000;
pub const PROFILES: [&str; 3] = ["performance", "dev", "release"];

fn note_key(p: &str) -> &'static str {
    match p {
        "dev" => "horizon_native.profile_dev_note",
        "release" => "horizon_native.profile_release_note",
        _ => "horizon_native.profile_performance_note",
    }
}

/// `STATES`: (label, badge kind) of `status.state`.
pub fn state_badge(state: &str) -> (String, &'static str) {
    match state {
        "up_to_date" => (tr("horizon_native.up_to_date"), "ok"),
        "needs_rebuild" => (tr("horizon_native.needs_rebuild"), "warn"),
        "not_built" => (tr("horizon_native.not_built"), "warn"),
        "failed" => (tr("horizon_native.build_failed"), "bad"),
        "mismatch" => (tr("horizon_native.cannot_build"), "bad"),
        _ => (tr("horizon_native.plain"), ""),
    }
}

/// How long the last build took: "Built in 57 s (Dev, first build)." or "" without a time.
pub fn built_line(status: &Value) -> String {
    let Some(secs) = status["seconds"].as_f64() else {
        return String::new();
    };
    let when = if secs < 120.0 {
        tc("horizon_native.seconds", secs as i64, &[])
    } else {
        tc("horizon_native.minutes", (secs / 60.0).round() as i64, &[])
    };
    let name = profile_name(st(status, "profile"));
    tw(
        if bo(status, "first") {
            "horizon_native.built_first"
        } else {
            "horizon_native.built_again"
        },
        &[("time", &when), ("profile", &name)],
    )
}

/// The status line under the title.
pub fn line(view: &Value) -> String {
    let status = &view["status"];
    match st(status, "state") {
        "up_to_date" => [
            tw(
                "horizon_native.plays",
                &[
                    ("version", st(status, "version")),
                    ("base", st(status, "base")),
                ],
            ),
            built_line(status),
        ]
        .into_iter()
        .filter(|x| !x.is_empty())
        .collect::<Vec<_>>()
        .join(" "),
        "needs_rebuild" if st(status, "why") == "profile" => tw(
            "horizon_native.profile_changed",
            &[
                ("built", &profile_name(st(status, "built_profile"))),
                ("now", &profile_name(st(view, "profile"))),
            ],
        ),
        "plain" => tr("horizon_native.plain_body"),
        _ => estimate_text(&view["estimate"]),
    }
}

/// A button of the panel: `id` is what the page sends back to `Panel::press`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Btn {
    pub id: String,
    pub label: String,
    pub enabled: bool,
    pub primary: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Note {
    pub kind: &'static str,
    pub title: String,
    pub body: String,
    pub buttons: Vec<Btn>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct PanelView {
    pub badge: (String, &'static str),
    pub line: String,
    pub profile_visible: bool,
    pub profile_note: String,
    pub profile_enabled: bool,
    pub notes: Vec<Note>,
    /// The "leave out mods that stop the build" box, with the rows that carry it (tries).
    pub tries: Vec<Vec<Btn>>,
    pub isolate: bool,
    /// Mismatch groups: (commit, mod ids, keep button, build button).
    pub groups: Vec<(String, Vec<String>, Btn, Btn)>,
    pub go: Option<Btn>,
    pub base_check: Btn,
    pub running: bool,
}

/// The panel's state: the last `horizon_native_view`, the running build's task, the isolate box.
#[derive(Debug, Clone, PartialEq)]
pub struct Panel {
    pub view: Value,
    pub task_id: Option<String>,
    pub isolate: bool,
    pub log: Vec<String>,
}

impl Default for Panel {
    fn default() -> Self {
        Panel {
            view: Value::Null,
            task_id: None,
            isolate: true,
            log: vec![],
        }
    }
}

impl Panel {
    pub fn building(&self) -> bool {
        bo(&self.view, "building") || self.task_id.is_some()
    }

    /// `draw(view)`.
    pub fn view(&self) -> PanelView {
        let v = &self.view;
        let status = &v["status"];
        let state = st(status, "state");
        let busy = self.building();
        let prereq = v["prerequisites"].as_object().is_some();
        let b = |id: &str, label: String, enabled: bool| Btn {
            id: id.into(),
            label,
            enabled,
            primary: false,
        };
        let mut out = PanelView {
            badge: if bo(v, "building") {
                (tr("horizon_native.building"), "info")
            } else {
                state_badge(state)
            },
            line: line(v),
            profile_visible: state != "plain",
            profile_note: tr(note_key(st(v, "profile"))),
            profile_enabled: !busy,
            isolate: self.isolate,
            running: self.task_id.is_some(),
            base_check: b("base-check", tr("channel.base_check"), true),
            ..PanelView::default()
        };
        let try_btn = |id: &str, label: String| b(id, label, !busy);
        let on_base = try_btn(
            "on-base",
            tw(
                "horizon_native.build_on_base",
                &[(
                    "base",
                    &if st(v, "base_title").is_empty() {
                        tr("horizon_native.base_fallback")
                    } else {
                        st(v, "base_title").to_string()
                    },
                )],
            ),
        );
        if state == "up_to_date" {
            let foreign = al(status, "foreign");
            let left = al(status, "left_out");
            if !foreign.is_empty() {
                out.notes.push(Note {
                    kind: "warning",
                    title: tr("horizon_native.tried_title"),
                    body: tw(
                        "horizon_native.tried_body",
                        &[(
                            "mods",
                            &foreign
                                .iter()
                                .map(|f| st(f, "id"))
                                .collect::<Vec<_>>()
                                .join(", "),
                        )],
                    ),
                    buttons: vec![],
                });
            }
            for m in left {
                let key = if st(m, "reason") == "other_version" {
                    "horizon_native.left_out_other_version"
                } else {
                    "horizon_native.left_out_stopped"
                };
                out.notes.push(Note {
                    kind: "warning",
                    title: tw(key, &[("id", st(m, "id"))]),
                    body: String::new(),
                    buttons: vec![],
                });
            }
            if !foreign.is_empty() || !left.is_empty() {
                out.tries.push(vec![on_base.clone()]);
            }
        }
        if state == "failed" {
            out.notes.push(Note {
                kind: "danger",
                title: tr("horizon_native.failed_title"),
                body: st(status, "error").into(),
                buttons: vec![],
            });
            out.tries.push(vec![
                try_btn("retry-isolating", tr("horizon_native.retry_isolating")),
                on_base.clone(),
            ]);
        }
        if state == "mismatch" {
            out.notes.push(Note {
                kind: "warning",
                title: tr("horizon_native.mismatch_title"),
                body: tr("horizon_native.mismatch_body"),
                buttons: vec![],
            });
            for (i, g) in al(status, "groups").iter().enumerate() {
                out.groups.push((
                    st(g, "commit").into(),
                    al(g, "mods")
                        .iter()
                        .filter_map(|m| m.as_str().map(String::from))
                        .collect(),
                    b(&format!("keep:{i}"), tr("horizon_native.keep_group"), true),
                    b(
                        &format!("pin:{i}"),
                        tr("horizon_native.build_on_group"),
                        !busy,
                    ),
                ));
            }
            out.notes.push(Note {
                kind: "text",
                title: String::new(),
                body: tr("horizon_native.try_intro"),
                buttons: vec![],
            });
            out.tries.push(vec![
                try_btn("try-newest", tr("horizon_native.try_newest")),
                on_base.clone(),
            ]);
        }
        if prereq {
            let p = &v["prerequisites"];
            let buttons = if st(p, "command").is_empty() {
                vec![]
            } else {
                vec![b("copy-command", tr("horizon_native.copy_command"), true)]
            };
            out.notes.push(Note {
                kind: "warning",
                title: tr("horizon_native.prereq_title"),
                body: st(p, "message").into(),
                buttons,
            });
        }
        out.go = (state != "plain").then(|| Btn {
            id: "prepare".into(),
            label: tr(if state == "needs_rebuild" {
                "horizon_native.rebuild"
            } else {
                "horizon_native.prepare"
            }),
            enabled: !(busy || state == "mismatch" || state == "up_to_date" || prereq),
            primary: true,
        });
        out
    }

    /// `horizon_native_view`; the page keeps the answer.
    pub fn load(
        &mut self,
        api: &dyn Api,
        instance_id: &str,
    ) -> Result<(), crate::bridge::ApiError> {
        self.view = api.call("horizon_native_view", vec![json!(instance_id)])?;
        Ok(())
    }

    /// `readLog()`: a convenience; a failure leaves the old text.
    pub fn read_log(&mut self, api: &dyn Api, instance_id: &str) {
        if let Ok(v) = api.call("horizon_native_log", vec![json!(instance_id)]) {
            self.log = al(&v, "lines")
                .iter()
                .filter_map(|l| l.as_str().map(String::from))
                .collect();
        }
    }

    /// The options a build is asked for: `{profile, ...extra}`.
    pub fn options(&self, extra: Value) -> Value {
        let mut m = Map::new();
        m.insert("profile".into(), self.view["profile"].clone());
        if let Some(o) = extra.as_object() {
            for (k, v) in o {
                m.insert(k.clone(), v.clone());
            }
        }
        Value::Object(m)
    }

    /// What each button starts (`start(extra)`), or None for a button that is not a build.
    pub fn extra_for(&self, id: &str) -> Option<Value> {
        let isolate = self.isolate;
        let group = |i: &str| {
            al(&self.view["status"], "groups")
                .get(i.parse::<usize>().ok()?)
                .cloned()
        };
        Some(match id {
            "prepare" => json!({}),
            "retry-isolating" => json!({"isolate": true}),
            "try-newest" => json!({"strategy": "newest", "isolate": isolate}),
            "on-base" => json!({"strategy": "base", "isolate": isolate}),
            i if i.starts_with("pin:") => {
                json!({"strategy": "pin", "commit": group(&i[4..])?["commit"].clone(), "isolate": isolate})
            }
            _ => return None,
        })
    }
}

/// The panel as rows. `progress`: the running build's 0..1 share and message, when there is one.
/// How many log lines the page keeps (the tail); the box draws only the ones in view.
pub const LOG_KEEP: usize = 2000;

pub fn rows(p: &Panel, progress: Option<(Option<f64>, String)>) -> (Vec<NoticeSpec>, Vec<RowSpec>) {
    let v = p.view();
    let mut notices = vec![];
    let mut rows = vec![];
    let mut head = RowSpec::row("prep-head", &tr("horizon_native.prepare_title"));
    head.badges = vec![(v.badge.1.to_string(), v.badge.0.clone())];
    head.sub = v.line.clone();
    if let Some(go) = &v.go {
        let mut a = ActSpec::new(&go.id, &go.label, "primary").icon("wrench");
        a.enabled = go.enabled;
        head.acts.push(a);
    }
    let mut base =
        ActSpec::new(&v.base_check.id, &v.base_check.label, "secondary").icon("refresh-cw");
    base.enabled = v.base_check.enabled;
    head.acts.push(base);
    rows.push(head);
    if v.profile_visible {
        let mut pr = RowSpec::row("prep-profile", &tr("horizon_native.profile_label"));
        pr.sub = v.profile_note.clone();
        pr.segments = crate::u6host::unified();
        for prof in PROFILES {
            let mut a = ActSpec::new(
                &format!("profile:{prof}"),
                &profile_name(prof),
                if st(&p.view, "profile") == prof {
                    "primary"
                } else {
                    "secondary"
                },
            );
            a.enabled = v.profile_enabled;
            pr.acts.push(a);
        }
        rows.push(pr);
    }
    for n in &v.notes {
        notices.push(NoticeSpec {
            kind: if n.kind == "text" { "info" } else { n.kind }.into(),
            title: n.title.clone(),
            body: n.body.clone(),
            act_id: n.buttons.first().map(|b| b.id.clone()).unwrap_or_default(),
            act_label: n
                .buttons
                .first()
                .map(|b| b.label.clone())
                .unwrap_or_default(),
        });
    }
    for (commit, mods, keep, pin) in &v.groups {
        let mut r = RowSpec::row(&format!("group:{commit}"), commit);
        r.sub = mods.join(", ");
        for b in [keep, pin] {
            let mut a = ActSpec::new(&b.id, &b.label, "secondary");
            a.enabled = b.enabled;
            r.acts.push(a);
        }
        rows.push(r);
    }
    for (i, row) in v.tries.iter().enumerate() {
        let mut r = RowSpec::row(&format!("try-{i}"), "");
        for b in row {
            let mut a = ActSpec::new(&b.id, &b.label, "secondary");
            a.enabled = b.enabled;
            r.acts.push(a);
        }
        r.toggle = if v.isolate { "on" } else { "off" }.into();
        r.toggle_label = tr("horizon_native.isolate");
        r.sub = tr("horizon_native.isolate_hint");
        rows.push(r);
    }
    if let Some((share, message)) = progress {
        let mut r = RowSpec::row("prep-running", &message);
        r.acts
            .push(ActSpec::new("cancel", &tr("common.cancel"), "secondary"));
        if let Some(s) = share {
            r.sub = format!("{}%", (s * 100.0).round() as i64);
            r.progress = Some(s as f32);
        }
        rows.push(r);
    }
    if !p.log.is_empty() {
        rows.push(RowSpec::header(&tr("horizon_native.build_log")));
        let skip = p.log.len().saturating_sub(LOG_KEEP);
        rows.push(RowSpec::log(&p.log[skip..]));
    }
    (notices, rows)
}

/// The build itself. Only a `Token` starts it. Returns the final task state ("done" | "error" | "cancelled").
pub fn build(
    api: &dyn Api,
    tasks: &dyn Tasks,
    instance_id: &str,
    token: &Token,
    options: &Value,
    on_task: &mut dyn FnMut(&str),
) -> Result<crate::kit::tasks::Waited, crate::bridge::ApiError> {
    let task = api.call(
        "horizon_native_build",
        vec![json!(instance_id), json!(token.as_str()), options.clone()],
    )?;
    let id = st(&task, "id").to_string();
    on_task(&id);
    Ok(tasks.wait(&id))
}

/// `start(extra)`: review, the trust dialog, the build, the log, a toast. Returns true when a build ran (the page reloads
/// either way).
pub fn start(
    api: &dyn Api,
    ui: &dyn Ui,
    tasks: &dyn Tasks,
    panel: &mut Panel,
    instance_id: &str,
    extra: Value,
    on_task: &dyn Fn(&str),
) -> bool {
    let options = panel.options(extra);
    let review = match api.call(
        "horizon_native_review",
        vec![json!(instance_id), options.clone()],
    ) {
        Ok(r) => r,
        Err(e) => {
            ui.toast(ToastKind::Error, &e.message);
            return false;
        }
    };
    let Some(token) = super::trust::confirm(api, ui, &review) else {
        return false;
    };
    let end = match build(
        api,
        tasks,
        instance_id,
        &token,
        &options,
        &mut |id: &str| {
            panel.task_id = Some(id.to_string());
            on_task(id);
        },
    ) {
        Ok(e) => e,
        Err(e) => {
            panel.task_id = None;
            ui.toast(ToastKind::Error, &e.message);
            return false;
        }
    };
    panel.task_id = None;
    panel.read_log(api, instance_id);
    match end.state.as_str() {
        "done" => ui.toast(ToastKind::Success, &tr("horizon_native.ready")),
        "error" => ui.toast(
            ToastKind::Error,
            &end.error
                .unwrap_or_else(|| tr("horizon_native.build_failed")),
        ),
        _ => {}
    }
    true
}

/// Cancel the running build.
pub fn cancel(api: &dyn Api, ui: &dyn Ui, task_id: &str) {
    if let Err(e) = api.call("cancel_task", vec![json!(task_id)]) {
        ui.toast(ToastKind::Error, &e.message);
    }
}

/// "Keep these, turn off the others": every enabled native mod without hooks that is not in the group goes off.
pub fn turn_off_others(
    api: &dyn Api,
    ui: &dyn Ui,
    panel: &Panel,
    instance_id: &str,
    group_mods: &[String],
) {
    for m in al(&panel.view, "mods") {
        if st(m, "kind") == "native"
            && bo(m, "enabled")
            && m["hooks"].is_null()
            && !group_mods.iter().any(|g| g == st(m, "id"))
        {
            if let Err(e) = api.call(
                "horizon_native_toggle",
                vec![json!(instance_id), json!(st(m, "file")), json!(false)],
            ) {
                ui.toast(ToastKind::Error, &e.message);
                return;
            }
        }
    }
}

/// "Check for new base version".
pub fn check_base(api: &dyn Api, ui: &dyn Ui, tasks: &dyn Tasks, instance_id: &str) {
    let run = || -> Result<(), crate::bridge::ApiError> {
        let s = api.call("horizon_native_base_status", vec![json!(instance_id)])?;
        if !bo(&s, "newer") {
            ui.toast(
                ToastKind::Success,
                &tw("channel.base_same", &[("title", st(&s["base"], "title"))]),
            );
            return Ok(());
        }
        let yes = confirm(
            ui,
            &tw(
                "channel.base_title",
                &[("title", st(&s["latest"], "title"))],
            ),
            &tw("channel.base_body", &[("base", st(&s["base"], "title"))]),
            &tr("channel.base_go"),
            false,
        );
        if !yes {
            return Ok(());
        }
        let task = api.call(
            "horizon_native_move_base",
            vec![json!(instance_id), json!(true)],
        )?;
        let end = tasks.wait(st(&task, "id"));
        if end.state == "error" {
            ui.toast(ToastKind::Error, end.error.as_deref().unwrap_or(""));
        }
        Ok(())
    };
    if let Err(e) = run() {
        fail(ui, &e);
    }
}

pub fn set_profile(api: &dyn Api, ui: &dyn Ui, instance_id: &str, value: &str) {
    if let Err(e) = api.call(
        "horizon_native_set_profile",
        vec![json!(instance_id), json!(value)],
    ) {
        ui.toast(ToastKind::Error, &e.message);
    }
}

#[cfg(test)]
mod tests {
    use super::super::fx::{native_view, A};
    use super::*;
    use crate::pages::port::testkit::*;

    fn panel(status: Value) -> Panel {
        Panel {
            view: native_view(status),
            ..Panel::default()
        }
    }
    fn ids(v: &[Btn]) -> Vec<&str> {
        v.iter().map(|b| b.id.as_str()).collect()
    }

    #[test]
    fn a_plain_instance_has_no_build_button_and_says_so() {
        crate::i18n::set_locale("en");
        let v = panel(json!({"state": "plain"})).view();
        assert_eq!(v.badge, ("No native mods on".to_string(), ""));
        assert_eq!(
            v.line,
            "This instance plays plain Horizon. Turn on a native mod to build a modded game."
        );
        assert!(v.go.is_none() && !v.profile_visible);
    }

    #[test]
    fn not_built_offers_prepare_with_the_estimate_and_the_profile() {
        crate::i18n::set_locale("en");
        let v = panel(json!({"state": "not_built"})).view();
        assert_eq!(v.badge.0, "Not built");
        assert_eq!(
            v.line,
            "About 20 to 30 minutes and 6 GB of disk. 92 GB free."
        );
        assert_eq!(
            v.profile_note,
            "Performance: the everyday build for playing with mods."
        );
        let go = v.go.unwrap();
        assert_eq!(
            (go.label.as_str(), go.enabled),
            ("Prepare modded game", true)
        );
        assert!(v.notes.is_empty() && v.tries.is_empty());
    }

    #[test]
    fn up_to_date_says_what_it_plays_and_how_long_it_took() {
        crate::i18n::set_locale("en");
        let st = json!({"state": "up_to_date", "version": "native-a1b2c3d-0a1b", "base": "Nightly 2026-11-03", "profile": "dev", "seconds": 57, "first": true});
        let v = panel(st.clone()).view();
        assert_eq!(v.line, "Plays native-a1b2c3d-0a1b, built on Nightly 2026-11-03. Built in 57 s (Dev, first build).");
        assert!(!v.go.unwrap().enabled, "nothing to build");
        let mut again = st;
        again["seconds"] = json!(412);
        again["first"] = json!(false);
        assert!(panel(again).view().line.ends_with("Built in 7 min (Dev)."));
        assert_eq!(built_line(&json!({"profile": "release"})), "");
    }

    #[test]
    fn a_profile_change_says_to_build_again_and_the_button_becomes_rebuild() {
        crate::i18n::set_locale("en");
        let v = panel(json!({"state": "needs_rebuild", "why": "profile", "built_profile": "dev"}))
            .view();
        assert_eq!(
            v.line,
            "Built as Dev, and you picked Performance. Build again to use it."
        );
        assert_eq!(v.go.unwrap().label, "Rebuild");
    }

    #[test]
    fn building_try_anyway_and_foreign_mods_show_the_right_rows() {
        crate::i18n::set_locale("en");
        let up = json!({"state": "up_to_date", "version": "v", "base": "b", "foreign": [{"id": "lumen_hud", "commit": "a1b2c3d"}], "left_out": [{"id": "pocket_map", "reason": "stopped"}, {"id": "x", "reason": "other_version"}]});
        let v = panel(up).view();
        assert_eq!(v.notes[0].title, "Built anyway");
        assert!(v.notes[0]
            .body
            .starts_with("lumen_hud was made for another Horizon version"));
        assert_eq!(
            v.notes[1].title,
            "pocket_map was left out: it stopped the build"
        );
        assert_eq!(
            v.notes[2].title,
            "x was left out: made for another Horizon version"
        );
        assert_eq!(ids(&v.tries[0]), ["on-base"]);
        assert_eq!(v.tries[0][0].label, "Build on Nightly 2026-11-03");
        let failed = panel(json!({"state": "failed", "error": "error[E0308]"})).view();
        assert_eq!(
            failed.notes[0].title,
            "The last build failed. Plain Horizon is untouched."
        );
        assert_eq!(failed.notes[0].body, "error[E0308]");
        assert_eq!(ids(&failed.tries[0]), ["retry-isolating", "on-base"]);
        let mism = panel(json!({"state": "mismatch", "groups": [{"commit": "a1b2c3d", "mods": ["lumen_hud"]}, {"commit": "b7c8d9e", "mods": ["pocket_map"]}]})).view();
        assert_eq!(mism.groups.len(), 2);
        assert_eq!(
            (mism.groups[1].2.id.as_str(), mism.groups[1].3.id.as_str()),
            ("keep:1", "pin:1")
        );
        assert_eq!(ids(&mism.tries[0]), ["try-newest", "on-base"]);
        assert!(
            !mism.go.unwrap().enabled,
            "a mismatch cannot be built as it is"
        );
        let mut pre = panel(json!({"state": "not_built"}));
        pre.view["prerequisites"] = json!({"message": "Native mods need pkg-config.", "command": "sudo apt install pkg-config"});
        let v = pre.view();
        assert_eq!(v.notes[0].title, "Your system is missing build tools");
        assert_eq!(ids(&v.notes[0].buttons), ["copy-command"]);
        assert!(!v.go.unwrap().enabled);
    }

    #[test]
    fn a_running_build_puts_everything_else_to_sleep() {
        crate::i18n::set_locale("en");
        let mut p = panel(json!({"state": "failed", "error": "x"}));
        p.task_id = Some("t".into());
        let v = p.view();
        assert!(!v.profile_enabled && v.running);
        assert!(v.tries[0].iter().all(|b| !b.enabled));
        assert!(!v.go.unwrap().enabled);
        let mut b = panel(json!({"state": "not_built"}));
        b.view["building"] = json!(true);
        assert_eq!(b.view().badge, ("Building".to_string(), "info"));
    }

    #[test]
    fn each_build_button_asks_for_exactly_its_options() {
        let mut p = panel(
            json!({"state": "mismatch", "groups": [{"commit": "a1b2c3d", "mods": ["lumen_hud"]}]}),
        );
        assert_eq!(
            p.options(p.extra_for("prepare").unwrap()),
            json!({"profile": "performance"})
        );
        assert_eq!(
            p.extra_for("try-newest").unwrap(),
            json!({"strategy": "newest", "isolate": true})
        );
        assert_eq!(
            p.extra_for("on-base").unwrap(),
            json!({"strategy": "base", "isolate": true})
        );
        assert_eq!(
            p.extra_for("retry-isolating").unwrap(),
            json!({"isolate": true})
        );
        assert_eq!(
            p.extra_for("pin:0").unwrap(),
            json!({"strategy": "pin", "commit": "a1b2c3d", "isolate": true})
        );
        p.isolate = false;
        assert_eq!(
            p.extra_for("on-base").unwrap(),
            json!({"strategy": "base", "isolate": false})
        );
        assert_eq!(p.extra_for("keep:0"), None);
        assert_eq!(p.extra_for("pin:9"), None);
    }

    fn api_for_build() -> FakeApi {
        let api = FakeApi::new();
        api.ok("horizon_native_review", super::super::fx::review());
        api.ok("horizon_native_confirm", json!("token-1"));
        api.ok("horizon_native_build", json!({"id": "t1"}));
        api.ok(
            "horizon_native_log",
            json!({"lines": ["$ Compiling the game", "Finished"], "live": false}),
        );
        api
    }

    #[test]
    fn a_build_runs_review_then_trust_then_build_with_the_token_and_the_same_options() {
        crate::i18n::set_locale("en");
        let api = api_for_build();
        let ui = FakeUi::default();
        ui.ticked("confirm", &["accept"]);
        let tasks = FakeTasks::done();
        tasks.set("t1", "done", None, None);
        let mut p = panel(json!({"state": "not_built"}));
        let heard = std::sync::Mutex::new(vec![]);
        assert!(start(
            &api,
            &ui,
            &tasks,
            &mut p,
            "i1",
            json!({"strategy": "newest", "isolate": true}),
            &|id| heard.lock().unwrap().push(id.to_string())
        ));
        let opts = json!({"profile": "performance", "strategy": "newest", "isolate": true});
        assert_eq!(
            api.calls("horizon_native_review"),
            vec![vec![json!("i1"), opts.clone()]]
        );
        assert_eq!(
            api.calls("horizon_native_build"),
            vec![vec![json!("i1"), json!("token-1"), opts]]
        );
        assert_eq!(
            api.names(),
            [
                "horizon_native_review",
                "horizon_native_confirm",
                "horizon_native_build",
                "horizon_native_log"
            ]
        );
        assert_eq!(*heard.lock().unwrap(), ["t1"]);
        assert_eq!(p.log, ["$ Compiling the game", "Finished"]);
        assert_eq!(p.task_id, None);
        assert_eq!(ui.toast_texts(), ["The modded game is ready"]);
    }

    #[test]
    fn without_a_tick_there_is_no_token_and_no_build() {
        crate::i18n::set_locale("en");
        let api = api_for_build();
        let ui = FakeUi::default();
        let mut p = panel(json!({"state": "not_built"}));
        assert!(
            !start(
                &api,
                &ui,
                &FakeTasks::done(),
                &mut p,
                "i1",
                json!({}),
                &|_| {}
            ),
            "dialog closed"
        );
        ui.press("confirm");
        assert!(
            !start(
                &api,
                &ui,
                &FakeTasks::done(),
                &mut p,
                "i1",
                json!({}),
                &|_| {}
            ),
            "pressed without the tick"
        );
        assert!(api.calls("horizon_native_confirm").is_empty());
        assert!(
            api.calls("horizon_native_build").is_empty(),
            "a native build never starts without explicit consent"
        );
    }

    #[test]
    fn a_failed_build_shows_its_error_and_a_refused_review_is_a_toast() {
        crate::i18n::set_locale("en");
        let api = api_for_build();
        let ui = FakeUi::default();
        ui.ticked("confirm", &["accept"]);
        let tasks = FakeTasks::done();
        tasks.set("t1", "error", Some("Compiling the game failed."), None);
        let mut p = panel(json!({"state": "not_built"}));
        assert!(start(&api, &ui, &tasks, &mut p, "i1", json!({}), &|_| {}));
        assert_eq!(ui.toast_texts(), ["Compiling the game failed."]);
        tasks.set("t1", "error", None, None);
        ui.ticked("confirm", &["accept"]);
        start(&api, &ui, &tasks, &mut p, "i1", json!({}), &|_| {});
        assert_eq!(ui.toast_texts().last().unwrap(), "Build failed");
        api.set(
            "horizon_native_review",
            Err(err(
                "commit_mismatch",
                "These mods were made for different Horizon commits.",
            )),
        );
        assert!(!start(&api, &ui, &tasks, &mut p, "i1", json!({}), &|_| {}));
        assert_eq!(
            ui.toast_texts().last().unwrap(),
            "These mods were made for different Horizon commits."
        );
    }

    #[test]
    fn keeping_a_group_turns_off_the_other_native_mods_without_hooks() {
        let api = FakeApi::new();
        api.ok("horizon_native_toggle", json!(true));
        let p = panel(json!({"state": "mismatch"}));
        turn_off_others(
            &api,
            &FakeUi::default(),
            &p,
            "i1",
            &["lumen_hud".to_string()],
        );
        // pocket_map is native, on, no hooks; fast_climb is off and has hooks; lumen_hud is kept; glow_blocks is content
        assert_eq!(
            api.calls("horizon_native_toggle"),
            vec![vec![
                json!("i1"),
                json!("horizon-native-mods/pocket_map.hnmod"),
                json!(false)
            ]]
        );
        let _ = A;
    }

    #[test]
    fn the_base_check_says_it_is_current_or_asks_before_moving() {
        crate::i18n::set_locale("en");
        let api = FakeApi::new();
        api.ok("horizon_native_base_status", json!({"base": {"title": "Nightly 2026-11-03"}, "latest": {"title": "Nightly 2026-11-05"}, "newer": false}));
        let ui = FakeUi::default();
        check_base(&api, &ui, &FakeTasks::done(), "i1");
        assert_eq!(
            ui.toast_texts(),
            ["Nightly 2026-11-03 is the newest Horizon."]
        );
        api.set("horizon_native_base_status", Ok(json!({"base": {"title": "Nightly 2026-11-03"}, "latest": {"title": "Nightly 2026-11-05"}, "newer": true})));
        api.ok("horizon_native_move_base", json!({"id": "m1"}));
        check_base(&api, &ui, &FakeTasks::done(), "i1");
        assert!(
            api.calls("horizon_native_move_base").is_empty(),
            "declined: nothing moves"
        );
        let asked = ui.asked.lock().unwrap()[0].clone();
        assert_eq!(asked.title, "Move to Nightly 2026-11-05?");
        ui.press("confirm");
        check_base(&api, &ui, &FakeTasks::done(), "i1");
        assert_eq!(
            api.calls("horizon_native_move_base"),
            vec![vec![json!("i1"), json!(true)]]
        );
    }

    #[test]
    fn profile_and_cancel_use_the_backend_names() {
        let api = FakeApi::new();
        api.ok("horizon_native_set_profile", json!({"profile": "dev"}));
        api.ok("cancel_task", json!(true));
        let ui = FakeUi::default();
        set_profile(&api, &ui, "i1", "dev");
        cancel(&api, &ui, "t1");
        assert_eq!(
            api.calls("horizon_native_set_profile"),
            vec![vec![json!("i1"), json!("dev")]]
        );
        assert_eq!(api.calls("cancel_task"), vec![vec![json!("t1")]]);
        api.set(
            "horizon_native_set_profile",
            Err(err("validation", "Unknown build profile.")),
        );
        set_profile(&api, &ui, "i1", "x");
        assert_eq!(ui.toast_texts(), ["Unknown build profile."]);
    }
}
