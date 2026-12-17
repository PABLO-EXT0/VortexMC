//! components/play.js + instance_status.js + loaderpicker.js (+ home/side.js `chipState`, status_panel.js `clock`):
//! game state, the line under an instance's name, the Play / Preparing / Stop button's phase, what a failed launch
//! does, and the one status table that cards, the instance page and the gallery read.

use serde_json::Value;
use vx_ui_base::i18n::{t, t_with};

pub const LOADER_OPTIONS: [(&str, &str, &str); 5] = [
    ("", "loaderpicker.none", "box"),
    ("fabric", "common.fabric", "puzzle"),
    ("quilt", "loaderpicker.quilt", "layers"),
    ("forge", "loaderpicker.forge", "wrench"),
    ("neoforge", "loaderpicker.neoforge", "zap"),
];

pub fn loader_name(id: &str) -> String {
    LOADER_OPTIONS
        .iter()
        .find(|o| o.0 == id)
        .map_or_else(|| id.to_owned(), |o| t(o.1))
}

/// A loader build row: "1.2.3 Recommended", "0.9 Unstable".
pub fn build_label(version: &str, recommended: bool, stable: bool) -> String {
    [
        version.to_owned(),
        if recommended {
            t("loaderpicker.recommended")
        } else {
            String::new()
        },
        if stable {
            String::new()
        } else {
            t("loaderpicker.unstable")
        },
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join(" ")
}

/// The build to preselect: the current one, else the recommended, else the first. None for an empty list.
pub fn pick_build<'a>(builds: &'a [Value], current: &str) -> Option<&'a Value> {
    let v = |b: &Value| b.get("version").and_then(Value::as_str).map(String::from);
    builds
        .iter()
        .find(|b| v(b).as_deref() == Some(current))
        .or_else(|| {
            builds
                .iter()
                .find(|b| b.get("recommended").and_then(Value::as_bool) == Some(true))
        })
        .or_else(|| builds.first())
}

#[derive(Debug, Clone, Default)]
pub struct Inst {
    pub id: String,
    pub name: String,
    pub state: String,
    pub kind: String,
    pub mc_version: String,
    pub loader: String,
    pub loader_version: String,
    pub horizon_subtitle: String,
}

impl Inst {
    pub fn from_value(v: &Value) -> Self {
        let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
        Self {
            id: s("id"),
            name: s("name"),
            state: s("state"),
            kind: s("type"),
            mc_version: s("mc_version"),
            loader: s("loader"),
            loader_version: s("loader_version"),
            horizon_subtitle: s("horizon_subtitle"),
        }
    }
}

pub fn is_active(state: &str) -> bool {
    matches!(state, "preparing" | "running")
}

/// `store.games[id].state ?? instance.state ?? 'idle'`.
pub fn game_state(games_state: Option<&str>, i: &Inst) -> String {
    games_state
        .map(String::from)
        .or_else(|| (!i.state.is_empty()).then(|| i.state.clone()))
        .unwrap_or_else(|| "idle".into())
}

pub fn state_label(state: &str) -> String {
    match state {
        "preparing" => t("play.preparing"),
        "running" => t("common.running"),
        "stopped" => t("play.stopped"),
        "crashed" => t("common.crashed"),
        _ => t("play.ready"),
    }
}

/// The line under an instance's name.
pub fn instance_label(i: &Inst) -> String {
    if i.kind == "horizon" {
        let a = t_with(
            "play.horizon_minecraft_mc_version",
            &[("mc_version", &i.mc_version)],
        );
        return if i.horizon_subtitle.is_empty() {
            a
        } else {
            format!("{a} · {}", i.horizon_subtitle)
        };
    }
    if i.loader.is_empty() {
        t_with(
            "play.minecraft_mc_version",
            &[("mc_version", &i.mc_version)],
        )
    } else {
        t_with(
            "play.loadername_loader_version_minecraft_mc_version",
            &[
                ("loaderName", &loader_name(&i.loader)),
                ("loader_version", &i.loader_version),
                ("mc_version", &i.mc_version),
            ],
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Idle,
    Preparing,
    Running,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlayView {
    pub phase: Phase,
    pub primary: bool,
    pub icon: &'static str,
    pub label: String,
    /// Health severity dot ("amber" / "red") while not active.
    pub sev: String,
    pub aria: String,
}

/// The button: Play -> Preparing -> Stop. `idle_label` defaults to "Play"; `sev_label` is the spoken severity.
pub fn play_view(
    i: &Inst,
    state: &str,
    worst: &str,
    primary: bool,
    idle_label: &str,
    sev_label: &str,
) -> PlayView {
    let phase = match state {
        "preparing" => Phase::Preparing,
        "running" => Phase::Running,
        _ => Phase::Idle,
    };
    let active = is_active(state);
    let sev = if active {
        String::new()
    } else {
        worst.to_owned()
    };
    let label = match phase {
        Phase::Preparing => t("play.preparing"),
        _ if active => t("common.stop"),
        _ => idle_label.to_owned(),
    };
    let aria = if phase == Phase::Preparing {
        t_with("play.cancel_launch_of_name", &[("name", &i.name)])
    } else {
        let base = format!(
            "{} {}",
            if active {
                t("common.stop")
            } else {
                idle_label.to_owned()
            },
            i.name
        );
        if sev.is_empty() {
            base
        } else {
            format!("{base}. {sev_label}")
        }
    };
    PlayView {
        phase,
        primary: primary && !active,
        icon: if active { "square" } else { "play" },
        label,
        sev,
        aria,
    }
}

/// The primary button's click: stop when active, else launch.
pub fn click_action(state: &str) -> &'static str {
    if is_active(state) {
        "stop_instance"
    } else {
        "launch_instance"
    }
}

#[derive(Debug, PartialEq)]
pub enum LaunchFail {
    /// Show the "launch anyway?" dialog with the error's details; on yes launch again with confirmed = true.
    Blocked,
    Toast {
        message: String,
        goto: Option<&'static str>,
    },
}

pub fn launch_failure(code: &str, message: &str) -> LaunchFail {
    if code == "launch_blocked" {
        return LaunchFail::Blocked;
    }
    let goto = match code {
        "no_account" | "owner_required" | "sign_in_expired" => Some("#/accounts"),
        "horizon_setup" => Some("#/horizon"),
        _ => None,
    };
    LaunchFail::Toast {
        message: message.into(),
        goto,
    }
}

/// After a successful launch: an info toast when the health check found amber problems.
pub fn launch_notice(res: &Value) -> Option<String> {
    let h = res.get("health")?;
    (h.get("worst")?.as_str()? == "amber").then(|| {
        let n = h
            .pointer("/counts/amber")
            .and_then(Value::as_i64)
            .unwrap_or(0);
        vx_ui_base::i18n::t_count("play.likely_problems", n, &[])
    })
}

/// The game event: a crash toast fires on the first transition into `crashed`.
pub fn crash_toast(prev: Option<&str>, now: &str) -> Option<String> {
    (now == "crashed" && prev != Some("crashed")).then(|| t("play.the_game_stopped_with_an_error"))
}

// ---- instance_status.js ----

/// Ready, Updating, Needs repair, Issues, Running. (id, badge kind, label)
pub fn chip_state(
    state: &str,
    updating: bool,
    worst: &str,
) -> (&'static str, &'static str, String) {
    if matches!(state, "running" | "preparing") {
        return ("running", "ok", t("common.running"));
    }
    if updating {
        return ("updating", "info", t("home_side.updating"));
    }
    match worst {
        "red" => ("repair", "bad", t("home_side.needs_repair")),
        "amber" => ("issues", "warn", t("home_side.issues")),
        _ => ("ready", "", t("play.ready")),
    }
}

/// A launch and a crash say so; everything else reads as it does on Home.
pub fn status_of(state: &str, updating: bool, worst: &str) -> (&'static str, &'static str, String) {
    match state {
        "preparing" => ("preparing", "info", t("play.preparing")),
        "crashed" => ("crashed", "bad", t("common.crashed")),
        _ => chip_state(state, updating, worst),
    }
}

/// A background task about this instance (not its launch): running and named after it.
pub fn background_work<'a>(
    tasks: &'a [super::tasks::Task],
    instance_name: &str,
) -> Option<&'a super::tasks::Task> {
    tasks.iter().find(|x| {
        x.running() && x.name.contains(instance_name) && !x.name.starts_with("Launching ")
    })
}

/// status_panel.js `clock`: m:ss, or h:mm:ss from an hour.
pub fn clock(seconds: f64) -> String {
    let s = seconds.max(0.0).floor() as u64;
    let m = s / 60;
    if m >= 60 {
        format!("{}:{:02}:{:02}", m / 60, m % 60, s % 60)
    } else {
        format!("{m}:{:02}", s % 60)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Status {
    pub id: &'static str,
    pub kind: &'static str,
    pub label: String,
    pub step: String,
    pub progress: Option<f64>,
    pub started: f64,
    /// Badge shows a dot unless ready; it breathes while running.
    pub dot: bool,
    pub live: bool,
}

pub fn instance_status(
    i: &Inst,
    games_state: Option<&str>,
    started: f64,
    worst: &str,
    tasks: &[super::tasks::Task],
) -> Status {
    let state = game_state(games_state, i);
    let work = background_work(tasks, &i.name);
    let (id, kind, label) = status_of(&state, work.is_some(), worst);
    let launch = || {
        let n = format!("Launching {}", i.name);
        tasks
            .iter()
            .filter(|t| t.name == n)
            .max_by(|a, b| a.started.total_cmp(&b.started))
    };
    let task = if id == "preparing" { launch() } else { work };
    Status {
        id,
        kind,
        label,
        step: if id == "preparing" {
            task.map(|t| t.message.clone()).unwrap_or_default()
        } else {
            String::new()
        },
        progress: if id == "preparing" || id == "updating" {
            task.and_then(|t| t.progress)
        } else {
            None
        },
        started,
        dot: id != "ready",
        live: id == "running",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn inst() -> Inst {
        Inst {
            id: "i1".into(),
            name: "Pack".into(),
            mc_version: "1.21".into(),
            ..Default::default()
        }
    }

    #[test]
    fn labels_for_vanilla_loader_and_horizon() {
        vx_ui_base::i18n::set_locale("en");
        assert_eq!(instance_label(&inst()), "Minecraft 1.21");
        let mut f = inst();
        f.loader = "fabric".into();
        f.loader_version = "0.15".into();
        assert_eq!(instance_label(&f), "Fabric 0.15 · Minecraft 1.21");
        let mut h = inst();
        h.kind = "horizon".into();
        h.horizon_subtitle = "Sub".into();
        assert!(instance_label(&h).ends_with(" · Sub"));
        h.horizon_subtitle.clear();
        assert_eq!(instance_label(&h), "Horizon · Minecraft 1.21");
        assert_eq!(loader_name("weird"), "weird");
        assert_eq!(loader_name("quilt"), "Quilt");
    }

    #[test]
    fn game_state_precedence() {
        let mut i = inst();
        assert_eq!(game_state(None, &i), "idle");
        i.state = "stopped".into();
        assert_eq!(game_state(None, &i), "stopped");
        assert_eq!(game_state(Some("running"), &i), "running");
    }

    #[test]
    fn build_pick_and_labels() {
        vx_ui_base::i18n::set_locale("en");
        let b = [
            json!({"version": "1"}),
            json!({"version": "2", "recommended": true}),
            json!({"version": "3"}),
        ];
        assert_eq!(pick_build(&b, "3").unwrap()["version"], "3");
        assert_eq!(pick_build(&b, "9").unwrap()["version"], "2");
        assert_eq!(pick_build(&b[..1], "9").unwrap()["version"], "1");
        assert!(pick_build(&[], "").is_none());
        assert_eq!(build_label("2", true, true), "2 (recommended)");
        assert_eq!(build_label("3", false, false), "3 (unstable)");
        assert_eq!(build_label("1", false, true), "1");
    }

    #[test]
    fn play_button_phases_and_accessible_names() {
        vx_ui_base::i18n::set_locale("en");
        let i = inst();
        let v = play_view(&i, "idle", "", true, "Play", "");
        assert_eq!(
            (
                v.phase,
                v.primary,
                v.icon,
                v.label.as_str(),
                v.aria.as_str()
            ),
            (Phase::Idle, true, "play", "Play", "Play Pack")
        );
        let v = play_view(&i, "idle", "amber", false, "Play", "Likely problems");
        assert_eq!(
            (v.sev.as_str(), v.aria.as_str(), v.primary),
            ("amber", "Play Pack. Likely problems", false)
        );
        let v = play_view(&i, "preparing", "amber", true, "Play", "x");
        assert_eq!(
            (v.phase, v.primary, v.icon, v.sev.as_str()),
            (Phase::Preparing, false, "square", "")
        );
        assert!(v.aria.contains("Pack") && v.label == "Preparing");
        let v = play_view(&i, "running", "", true, "Play", "");
        assert_eq!((v.label.as_str(), v.aria.as_str()), ("Stop", "Stop Pack"));
        assert_eq!(click_action("running"), "stop_instance");
        assert_eq!(click_action("crashed"), "launch_instance");
    }

    #[test]
    fn launch_failures_route() {
        assert_eq!(launch_failure("launch_blocked", "m"), LaunchFail::Blocked);
        assert_eq!(
            launch_failure("no_account", "m"),
            LaunchFail::Toast {
                message: "m".into(),
                goto: Some("#/accounts")
            }
        );
        assert_eq!(
            launch_failure("sign_in_expired", "m"),
            LaunchFail::Toast {
                message: "m".into(),
                goto: Some("#/accounts")
            }
        );
        assert_eq!(
            launch_failure("owner_required", "m"),
            LaunchFail::Toast {
                message: "m".into(),
                goto: Some("#/accounts")
            }
        );
        assert_eq!(
            launch_failure("horizon_setup", "m"),
            LaunchFail::Toast {
                message: "m".into(),
                goto: Some("#/horizon")
            }
        );
        assert_eq!(
            launch_failure("other", "m"),
            LaunchFail::Toast {
                message: "m".into(),
                goto: None
            }
        );
    }

    #[test]
    fn launch_notice_and_crash_toast() {
        vx_ui_base::i18n::set_locale("en");
        assert!(
            launch_notice(&json!({"health": {"worst": "amber", "counts": {"amber": 2}}})).is_some()
        );
        assert!(
            launch_notice(&json!({"health": {"worst": "red", "counts": {"amber": 2}}})).is_none()
        );
        assert!(launch_notice(&json!({})).is_none());
        assert!(crash_toast(Some("running"), "crashed").is_some());
        assert!(crash_toast(Some("crashed"), "crashed").is_none());
        assert!(crash_toast(None, "crashed").is_some());
        assert!(crash_toast(Some("running"), "stopped").is_none());
    }

    #[test]
    fn status_table_walk() {
        vx_ui_base::i18n::set_locale("en");
        assert_eq!(chip_state("running", true, "red").0, "running");
        assert_eq!(chip_state("idle", true, "red").0, "updating");
        assert_eq!(
            chip_state("idle", false, "red"),
            ("repair", "bad", "Needs repair".into())
        );
        assert_eq!(chip_state("idle", false, "amber").0, "issues");
        assert_eq!(chip_state("idle", false, "").0, "ready");
        assert_eq!(status_of("preparing", false, "").0, "preparing");
        assert_eq!(status_of("crashed", true, "").0, "crashed");
        assert_eq!(status_of("stopped", false, "amber").0, "issues");
    }

    #[test]
    fn instance_status_reads_launch_and_background_tasks() {
        vx_ui_base::i18n::set_locale("en");
        let mk = |name: &str, p: Option<f64>, msg: &str, started: f64| {
            super::super::tasks::Task::from_value(&json!({"id": name, "name": name, "state": "running", "progress": p, "message": msg, "started": started})).unwrap()
        };
        let tasks = [
            mk("Launching Pack", Some(0.2), "old", 1.0),
            mk("Launching Pack", Some(0.6), "Assets", 2.0),
        ];
        let s = instance_status(&inst(), Some("preparing"), 5.0, "", &tasks);
        assert_eq!(
            (s.id, s.step.as_str(), s.progress, s.dot, s.live),
            ("preparing", "Assets", Some(0.6), true, false)
        );
        let up = [mk("Updating Pack mods", Some(0.3), "", 1.0)];
        let s = instance_status(&inst(), Some("idle"), 0.0, "", &up);
        assert_eq!(
            (s.id, s.progress, s.step.as_str()),
            ("updating", Some(0.3), "")
        );
        let s = instance_status(&inst(), Some("running"), 9.0, "", &[]);
        assert_eq!((s.id, s.live, s.started), ("running", true, 9.0));
        let s = instance_status(&inst(), None, 0.0, "", &[]);
        assert!(!s.dot && s.id == "ready");
        // a launch task never counts as background work
        assert!(background_work(&tasks, "Pack").is_none());
    }

    #[test]
    fn clock_formats() {
        assert_eq!(clock(5.0), "0:05");
        assert_eq!(clock(125.7), "2:05");
        assert_eq!(clock(3600.0), "1:00:00");
        assert_eq!(clock(3725.0), "1:02:05");
        assert_eq!(clock(-4.0), "0:00");
    }
}
