//! pages/horizon.js and components/horizon.js: where setup stands (a track of real steps), the installed builds, what
//! Horizon supports, and the two tabs (Runtime, Dedicated server). The page state is the last `horizon_status`; the
//! flows are the buttons: install or check for a new build, prepare again, remove a build.

use super::gate::{gate_case, Gate};
use super::{al, bo, fail, st, tr, tw};
use crate::kit::ui::BannerKind;
use crate::pages::port::{Api, ToastKind, Ui};
use crate::pages::snap::{card, ActSpec, NoticeSpec, RowSpec, Snap};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// Task names of ours: `OURS = /^(Installing|Preparing) Horizon/`.
pub fn is_ours(name: &str) -> bool {
    name.starts_with("Installing Horizon") || name.starts_with("Preparing Horizon")
}

fn ours(tasks: &BTreeMap<String, Value>) -> impl Iterator<Item = &Value> {
    tasks.values().filter(|t| is_ours(st(t, "name")))
}

fn finished(t: &Value) -> f64 {
    t["finished"].as_f64().unwrap_or(0.0)
}

/// How many of our tasks have finished: a change reloads the page.
pub fn finished_tasks(tasks: &BTreeMap<String, Value>) -> usize {
    ours(tasks).filter(|t| finished(t) > 0.0).count()
}

pub fn running(tasks: &BTreeMap<String, Value>) -> bool {
    ours(tasks).any(|t| finished(t) <= 0.0)
}

/// Task errors leave the tray after a while; this one stays until the next attempt: (task name, error).
pub fn last_error(tasks: &BTreeMap<String, Value>) -> Option<(String, String)> {
    let mut done: Vec<&Value> = ours(tasks).filter(|t| finished(t) > 0.0).collect();
    done.sort_by(|a, b| {
        finished(b)
            .partial_cmp(&finished(a))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    done.first()
        .filter(|t| t["state"] == "error")
        .map(|t| (st(t, "name").to_string(), st(t, "error").to_string()))
}

#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub label: String,
    /// done | now | todo
    pub state: &'static str,
}

/// `track(status)`: done is behind the player; only the first step not done is current.
pub fn track(status: &Value) -> Vec<Step> {
    let ready = st(status, "step") == "ready";
    let steps = [
        (tr("horizon.track_player"), bo(status, "owner")),
        (
            tr("horizon.track_install"),
            !al(status, "builds").is_empty(),
        ),
        (tr("horizon.track_prepare"), ready),
        (tr("horizon.track_play"), false),
    ];
    let at = steps.iter().position(|(_, done)| !done);
    steps
        .into_iter()
        .enumerate()
        .map(|(i, (label, done))| Step {
            label,
            state: if done {
                "done"
            } else if Some(i) == at {
                "now"
            } else {
                "todo"
            },
        })
        .collect()
}

/// The buttons of the plate (`plate(status)`).
pub fn plate_acts(status: &Value, busy: bool) -> Vec<ActSpec> {
    let ready = st(status, "step") == "ready";
    let has_build = !al(status, "builds").is_empty();
    let owner = bo(status, "owner");
    let mut v = vec![];
    if bo(status, "supported") {
        if has_build && !ready {
            let mut prep = ActSpec::new(
                "prepare",
                &tr("horizon_native.prepare"),
                if owner { "primary" } else { "secondary" },
            );
            prep.enabled = owner && !busy;
            prep.busy = busy;
            v.push(prep);
            let mut check =
                ActSpec::new("update", &tr("horizon.check_for_a_new_build"), "secondary");
            check.enabled = owner && !busy;
            v.push(check);
        } else {
            let mut a = ActSpec::new(
                "update",
                &tr(if !has_build {
                    "horizon.install_horizon"
                } else {
                    "horizon.check_for_a_new_build"
                }),
                if !has_build && owner {
                    "primary"
                } else {
                    "secondary"
                },
            );
            a.enabled = owner && !busy;
            a.busy = busy;
            v.push(a);
        }
    }
    if ready {
        let mut a = ActSpec::new("prepare", &tr("horizon.prepare_again"), "ghost");
        a.enabled = owner && !busy;
        v.push(a);
        v.push(ActSpec::new("instances", &tr("common.instances"), "ghost"));
    }
    v
}

/// The update button, a failure as a toast.
pub fn update(api: &dyn Api, ui: &dyn Ui, status: &Value) {
    if let Err(e) = try_update(api, ui, status) {
        fail(ui, &e);
    }
}

/// Ask for the latest build; say so when it is already current, else install it.
pub fn try_update(
    api: &dyn Api,
    ui: &dyn Ui,
    status: &Value,
) -> Result<(), crate::bridge::ApiError> {
    let fresh = st(status, "step") != "ready";
    let latest = api.call("horizon_check_update", vec![])?;
    if bo(&latest, "installed") && !fresh {
        ui.toast(
            ToastKind::Success,
            &tw(
                "horizon.title_is_the_current_build",
                &[("title", st(&latest, "title"))],
            ),
        );
    } else {
        api.call("horizon_install", vec![])?;
    }
    Ok(())
}

pub fn prepare_again(api: &dyn Api, ui: &dyn Ui) {
    if let Err(e) = api.call("horizon_prepare", vec![]) {
        fail(ui, &e);
    }
}

/// Remove a build, then the page reloads (the caller). Errors become a toast.
pub fn remove_build(api: &dyn Api, ui: &dyn Ui, id: &str) -> bool {
    match api.call("horizon_remove_build", vec![json!(id)]) {
        Ok(_) => true,
        Err(e) => {
            fail(ui, &e);
            false
        }
    }
}

/// `horizonLimits()`: (term, text) rows. The offline-play text replaces the Multiplayer line when the owner gate is
/// off; the JS compares the translated term with the English word, so another locale keeps the gated text.
pub fn limits(info: &Value) -> Vec<(String, String)> {
    let multiplayer = tr("horizon.multiplayer");
    let mut rows = vec![
        (
            multiplayer.clone(),
            tr("horizon.horizon_needs_a_signed_in_microsoft"),
        ),
        (
            tr("horizon.java_mods"),
            tr("horizon.fabric_quilt_forge_and_neoforge_mods"),
        ),
        (tr("horizon.horizon_mods"), tr("horizon.horizon_mods_body")),
    ];
    if multiplayer == "Multiplayer" && !bo(&info["features"], "owner_gate") {
        rows[0].1 = tr("horizon.singleplayer_lan_and_offline_mode_servers");
    }
    rows
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Runtime {
    pub status: Option<Value>,
    pub tab: String,
}

impl Runtime {
    pub fn new(tab: &str) -> Self {
        Self {
            status: None,
            tab: if tab == "server" { "server" } else { "runtime" }.into(),
        }
    }
    /// `load()`: `horizon_status`.
    pub fn load(&mut self, api: &dyn Api) -> Result<(), crate::bridge::ApiError> {
        self.status = Some(api.call("horizon_status", vec![])?);
        Ok(())
    }
}

/// The notices above the plate, in the JS order: last task error, then the plate's own rows, no-build notice, the gate.
pub fn notices(
    status: &Value,
    tasks: &BTreeMap<String, Value>,
    gate: Option<&Gate>,
) -> Vec<NoticeSpec> {
    let mut v = vec![];
    if let Some((name, error)) = last_error(tasks) {
        v.push(NoticeSpec {
            kind: "danger".into(),
            title: tw("horizon.task_failed", &[("name", &name)]),
            body: error,
            ..NoticeSpec::default()
        });
    }
    if !bo(status, "supported") {
        v.push(NoticeSpec {
            kind: "danger".into(),
            title: tr("horizon.no_horizon_build_for_this_computer"),
            body: tr("horizon.horizon_publishes_builds_for_windows_x64"),
            ..NoticeSpec::default()
        });
    }
    if let Some(g) = gate {
        v.push(NoticeSpec {
            kind: "warning".into(),
            title: g.title.clone(),
            body: g.body.clone(),
            act_id: g
                .action
                .as_ref()
                .map(|_| "gate".to_string())
                .unwrap_or_default(),
            act_label: g.action.clone().unwrap_or_default(),
        });
    }
    v
}

/// The whole page as a snapshot (the Runtime tab; the Server tab is `server::fill`).
pub fn snap(rt: &Runtime, info: &Value, accounts: &Value, tasks: &BTreeMap<String, Value>) -> Snap {
    let mut sn = Snap {
        page: "horizon".into(),
        state: "ready".into(),
        ..Snap::default()
    };
    let Some(status) = &rt.status else {
        sn.state = "loading".into();
        return sn;
    };
    let fresh = st(status, "step") != "ready";
    let owner = bo(status, "owner");
    let gate = (!owner).then(|| gate_case(info, accounts));
    sn.notices = notices(status, tasks, gate.as_ref());
    // the plate: title and one line (acts at the right), then the track; a card of its own
    let mut plate = RowSpec::row(
        "plate",
        &tr(if fresh {
            "horizon.set_up_horizon"
        } else {
            "horizon.horizon_is_ready"
        }),
    );
    plate.sub = tr("horizon.a_community_rewrite_of_minecraft_java");
    plate.acts = plate_acts(status, running(tasks));
    let steps = track(status)
        .into_iter()
        .map(|s| (s.state.to_string(), s.label))
        .collect();
    let mut rows = card(vec![plate, RowSpec::track(steps)]);
    // under the plate, like the web page: the sections
    rows.push(RowSpec::tabs(
        vec![
            ("runtime".into(), tr("horizon.tab_runtime"), 0),
            ("server".into(), tr("horizon_server.dedicated_server"), 0),
        ],
        &rt.tab,
    ));
    if rt.tab == "runtime" {
        let builds = al(status, "builds");
        let mut c = vec![RowSpec::header(&tr("horizon.installed_builds"))];
        if builds.is_empty() {
            c.push(RowSpec::note(&tr(
                "horizon.installs_the_current_signed_nightly_and",
            )));
        }
        for (i, b) in builds.iter().enumerate() {
            let mut r = RowSpec::row(st(b, "id"), st(b, "title"));
            r.sub = tw(
                "horizon.horizon_horizon_minecraft_minecraft_launch_api",
                &[
                    (
                        "horizon",
                        if st(b, "horizon").is_empty() {
                            "unknown"
                        } else {
                            st(b, "horizon")
                        },
                    ),
                    ("minecraft", st(b, "minecraft")),
                    (
                        "launch_api",
                        &b["launch_api"]
                            .as_str()
                            .map_or_else(|| b["launch_api"].to_string(), String::from),
                    ),
                ],
            );
            if st(b, "horizon").is_empty() {
                r.sub = r
                    .sub
                    .replace("Horizon  ", &format!("Horizon {} ", tr("horizon.unknown")));
            }
            if i == 0 {
                r.badges.push(("accent".into(), tr("horizon.newest")));
            }
            r.badges.push(if bo(b, "prepared") {
                ("ok".into(), tr("horizon.prepared"))
            } else {
                (String::new(), tr("horizon.not_prepared"))
            });
            r.acts = vec![ActSpec::new("remove", "", "ghost")
                .icon("trash-2")
                .a11y(&tw("common.remove_name_2", &[("name", st(b, "title"))]))];
            c.push(r);
        }
        c = card(c);
        c.push(RowSpec::note(&tr(
            "horizon.game_files_come_straight_from_mojang",
        )));
        // `.inst-split`: the builds in the main column, what Horizon supports beside them from 820 px up
        c.iter_mut().for_each(|r| r.col = 1);
        rows.extend(c);
        let mut l = vec![RowSpec::header(&tr("horizon.what_horizon_supports"))];
        for (term, text) in limits(info) {
            let mut r = RowSpec::row(&format!("limit-{term}"), &term);
            r.sub = text;
            l.push(r);
        }
        l = card(l);
        l.iter_mut().for_each(|r| r.col = 2);
        rows.extend(l);
    }
    sn.rows = rows;
    sn
}

pub const _KIND: BannerKind = BannerKind::Danger;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::port::testkit::*;

    fn status(step: &str, owner: bool, builds: Value) -> Value {
        json!({"step": step, "owner": owner, "supported": true, "builds": builds})
    }
    fn tasks(v: Value) -> BTreeMap<String, Value> {
        v.as_object()
            .unwrap()
            .iter()
            .map(|(k, x)| (k.clone(), x.clone()))
            .collect()
    }

    #[test]
    fn only_the_first_step_not_done_is_current() {
        crate::i18n::set_locale("en");
        let s = |a: &Value| track(a).into_iter().map(|x| x.state).collect::<Vec<_>>();
        assert_eq!(
            s(&status("none", false, json!([]))),
            ["now", "todo", "todo", "todo"]
        );
        assert_eq!(
            s(&status("none", true, json!([]))),
            ["done", "now", "todo", "todo"]
        );
        assert_eq!(
            s(&status("none", true, json!([{"id": "a"}]))),
            ["done", "done", "now", "todo"]
        );
        assert_eq!(
            s(&status("ready", true, json!([{"id": "a"}]))),
            ["done", "done", "done", "now"]
        );
        assert_eq!(track(&status("none", false, json!([])))[2].label, "Prepare");
    }

    #[test]
    fn our_tasks_are_found_by_name() {
        let t = tasks(json!({
            "1": {"name": "Installing Horizon", "finished": 0},
            "2": {"name": "Preparing Horizon", "finished": 5.0, "state": "done"},
            "3": {"name": "Downloading Fabric", "finished": 6.0},
            "4": {"name": "Preparing Horizon", "finished": 9.0, "state": "error", "error": "boom"}}));
        assert_eq!(finished_tasks(&t), 2);
        assert!(running(&t));
        assert_eq!(
            last_error(&t),
            Some(("Preparing Horizon".into(), "boom".into()))
        );
        let ok =
            tasks(json!({"2": {"name": "Preparing Horizon", "finished": 5.0, "state": "done"}}));
        assert_eq!(last_error(&ok), None);
        assert!(!running(&ok));
    }

    #[test]
    fn the_plate_buttons_follow_the_status() {
        crate::i18n::set_locale("en");
        let fresh = plate_acts(&status("none", true, json!([])), false);
        assert_eq!(
            (
                fresh[0].label.as_str(),
                fresh[0].kind.as_str(),
                fresh[0].enabled
            ),
            ("Install Horizon", "primary", true)
        );
        assert_eq!(fresh.len(), 1);
        let unprepared = plate_acts(&status("prepare", true, json!([{"id": "b1"}])), false);
        assert_eq!(
            unprepared.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(),
            ["prepare", "update"]
        );
        assert_eq!(
            (
                unprepared[0].label.as_str(),
                unprepared[0].kind.as_str(),
                unprepared[0].enabled
            ),
            ("Prepare modded game", "primary", true)
        );
        assert_eq!(unprepared[1].kind, "secondary");
        let ready = plate_acts(&status("ready", true, json!([{"id": "a"}])), false);
        assert_eq!(
            ready.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(),
            ["update", "prepare", "instances"]
        );
        assert_eq!(ready[0].label, "Check for a new build");
        assert_eq!(ready[0].kind, "secondary");
        let no_owner = plate_acts(&status("none", false, json!([])), false);
        assert!(!no_owner[0].enabled && no_owner[0].kind == "secondary");
        let busy = plate_acts(&status("ready", true, json!([])), true);
        assert!(!busy[0].enabled && busy[0].busy && !busy[1].enabled);
        assert!(plate_acts(
            &json!({"step": "none", "owner": true, "supported": false, "builds": []}),
            false
        )
        .is_empty());
    }

    #[test]
    fn update_installs_when_fresh_and_says_so_when_current() {
        crate::i18n::set_locale("en");
        let api = FakeApi::new();
        api.ok(
            "horizon_check_update",
            json!({"installed": true, "title": "Nightly 2026-11-05"}),
        );
        api.ok("horizon_install", json!({"id": "t1"}));
        let ui = FakeUi::default();
        update(&api, &ui, &status("ready", true, json!([])));
        assert_eq!(
            ui.toast_texts(),
            ["Nightly 2026-11-05 is the current build"]
        );
        assert!(api.calls("horizon_install").is_empty());
        update(&api, &ui, &status("none", true, json!([])));
        assert_eq!(
            api.calls("horizon_install").len(),
            1,
            "a first install goes on even when a build exists"
        );
        api.set("horizon_check_update", Err(err("net", "offline")));
        update(&api, &ui, &status("ready", true, json!([])));
        assert_eq!(ui.toast_texts().last().unwrap(), "offline");
    }

    #[test]
    fn remove_and_prepare_use_the_backend_names() {
        let api = FakeApi::new();
        api.ok("horizon_remove_build", json!(true));
        api.ok("horizon_prepare", json!({"id": "t"}));
        let ui = FakeUi::default();
        assert!(remove_build(&api, &ui, "b1"));
        prepare_again(&api, &ui);
        assert_eq!(api.calls("horizon_remove_build"), vec![vec![json!("b1")]]);
        assert_eq!(api.calls("horizon_prepare"), vec![Vec::<Value>::new()]);
        api.set("horizon_remove_build", Err(err("x", "in use")));
        assert!(!remove_build(&api, &ui, "b1"));
        assert_eq!(ui.toast_texts(), ["in use"]);
    }

    #[test]
    fn limits_say_offline_play_works_when_the_owner_gate_is_off() {
        crate::i18n::set_locale("en");
        let gated = limits(&json!({"features": {"owner_gate": true}}));
        assert_eq!(gated.len(), 3);
        assert!(gated[0]
            .1
            .starts_with("Horizon needs a signed-in Microsoft account"));
        let open = limits(&json!({"features": {"owner_gate": false}}));
        assert!(open[0].1.starts_with("Singleplayer, LAN"));
        assert_eq!(open[2].0, "Horizon mods");
    }

    #[test]
    fn the_runtime_page_lists_builds_the_gate_and_the_last_error() {
        crate::i18n::set_locale("en");
        let rt = Runtime {
            status: Some(status(
                "none",
                false,
                json!([
                {"id": "n1", "title": "Nightly 2026-11-04", "horizon": "0.2.41", "minecraft": "26.3", "launch_api": 3, "prepared": true},
                {"id": "n2", "title": "Nightly 2026-11-02", "horizon": "", "minecraft": "26.2", "launch_api": 3, "prepared": false}]),
            )),
            tab: "runtime".into(),
        };
        let info = json!({"features": {"microsoft_login": true}, "configured": {"microsoft_client_id": true}});
        let t = tasks(
            json!({"1": {"name": "Preparing Horizon", "finished": 3.0, "state": "error", "error": "no disk"}}),
        );
        let sn = snap(&rt, &info, &json!({"accounts": []}), &t);
        assert_eq!(sn.notices.len(), 2);
        assert_eq!(sn.notices[0].title, "Preparing Horizon failed");
        assert_eq!(sn.notices[0].body, "no disk");
        assert_eq!(sn.notices[1].act_label, "Sign in with Microsoft");
        assert_eq!(sn.rows[0].title, "Set up Horizon");
        let builds: Vec<_> = sn.rows.iter().filter(|r| r.id.starts_with('n')).collect();
        assert_eq!(builds.len(), 2);
        assert_eq!(
            builds[0].sub,
            "Horizon 0.2.41 · Minecraft 26.3 · Launch API 3"
        );
        assert!(builds[1].sub.contains("unknown"));
        assert_eq!(
            builds[0].badges,
            vec![
                ("accent".to_string(), "Newest".to_string()),
                ("ok".to_string(), "Prepared".to_string())
            ]
        );
        assert_eq!(
            builds[1].badges,
            vec![(String::new(), "Not prepared".to_string())]
        );
        assert_eq!(builds[0].acts[0].a11y, "Remove Nightly 2026-11-04");
        assert_eq!(
            sn.rows
                .iter()
                .find(|r| r.kind == "tabs")
                .map(|r| r.tabs.len()),
            Some(2)
        );
        assert_eq!(
            sn.rows.iter().filter(|r| r.col == 2).count(),
            4,
            "the limits sit in the side column"
        );
        let server = Runtime {
            tab: "server".into(),
            ..rt.clone()
        };
        assert!(!snap(&server, &info, &json!({"accounts": []}), &t)
            .rows
            .iter()
            .any(|r| r.id == "n1"));
        assert_eq!(
            snap(&Runtime::new("x"), &info, &json!({}), &t).state,
            "loading"
        );
    }
}
