//! pages/instance/overview.js: what is happening now, the numbers, and whatever needs a look. Every tile leads to the tab
//! that owns it. (The "now" panel is the launch steps / running clock / failure panel of home/status_panel.js; the model
//! needed here is in `now_panel`.)

use super::health::{sev, sev_icon};
use super::{n, s};
use crate::i18n::{t, t_count, t_with};
use crate::kit::format::{format_memory, format_number_f, format_when};
use crate::kit::play::{clock, loader_name};
use serde_json::Value;

/// A tile that counts something another tab shows: loading, then a number, or "not available" when the count failed.
#[derive(Debug, Clone, PartialEq)]
pub enum Tile {
    Loading,
    Value(String),
    Unavailable(String),
}

pub fn tile_result<E>(r: Result<usize, E>) -> Tile {
    match r {
        Ok(n) => Tile::Value(format_number_f(n as f64, 0)),
        Err(_) => Tile::Unavailable(t("instance_overview.not_available")),
    }
}

pub fn hours(seconds: f64) -> f64 {
    ((seconds / 3600.0) * 10.0).round() / 10.0
}
pub fn format_hours(v: f64) -> String {
    t_with("instance_overview.hours", &[("hours", &super::fixed1(v))])
}

pub struct Tiles {
    pub time_played: (String, String),
    pub sessions: (String, String),
    /// (label, key of the tab it opens); None for Horizon (no Mods tile).
    pub mods: Option<(String, &'static str)>,
    pub worlds: (String, &'static str),
    pub shots: (String, &'static str),
}

pub fn tiles(instance: &Value) -> Tiles {
    let horizon = s(instance, "type") == "horizon";
    Tiles {
        time_played: (
            t("instance_overview.time_played"),
            format_hours(hours(n(instance, "playtime_s"))),
        ),
        sessions: (
            t("instance_overview.sessions"),
            format_number_f(n(instance, "sessions"), 0),
        ),
        mods: (!horizon).then(|| (t("common.mods"), "mods")),
        worlds: (t("instance_overview.worlds"), "worlds"),
        shots: (t("instance_screenshots.screenshots"), "screenshots"),
    }
}

/// The mods tile counts nothing without a loader.
pub fn mods_count_needed(instance: &Value) -> bool {
    !s(instance, "loader").is_empty()
}

pub struct HealthCard {
    pub worst: String,
    pub icon: &'static str,
    pub title: String,
    pub sub: String,
    pub button: String,
    pub quiet_button: bool,
}

pub fn health_card(summary: Option<&Value>) -> HealthCard {
    let worst = summary.map(|v| s(v, "worst")).unwrap_or("");
    let total = summary.map_or(0.0, |v| {
        n(&v["counts"], "red") + n(&v["counts"], "amber") + n(&v["counts"], "blue")
    });
    let label = sev(worst);
    HealthCard {
        worst: if worst.is_empty() {
            "none".into()
        } else {
            worst.into()
        },
        icon: if worst.is_empty() {
            "shield-check"
        } else {
            sev_icon(worst)
        },
        title: if worst.is_empty() {
            t("instance_issues.no_issues_found")
        } else {
            t_count("instance_overview.to_look_at", total as i64, &[])
        },
        sub: label.map_or_else(
            || t("instance_overview.checked_before_every_launch"),
            |l| l.0,
        ),
        button: t("instance_overview.open_health"),
        quiet_button: worst.is_empty(),
    }
}

/// The details list: Minecraft, loader, memory (not for Horizon) and the last played time.
pub fn details(instance: &Value, now: i64, offset: i64) -> (String, Vec<(String, String)>) {
    let horizon = s(instance, "type") == "horizon";
    let mut rows = vec![(t("common.minecraft"), s(instance, "mc_version").to_string())];
    if !horizon {
        rows.push((
            t("common.mod_loader"),
            if s(instance, "loader").is_empty() {
                t("instance_card.vanilla")
            } else {
                format!(
                    "{} {}",
                    loader_name(s(instance, "loader")),
                    s(instance, "loader_version")
                )
            },
        ));
        rows.push((t("common.memory"), format_memory(n(instance, "memory_mb"))));
    }
    rows.push((
        t("instance_overview.last_played"),
        if n(instance, "last_played") > 0.0 {
            format_when(n(instance, "last_played") as i64, now, offset, false)
        } else {
            t("instances.not_played_yet")
        },
    ));
    (t("instance_overview.details"), rows)
}

// ---- the "now" panel (status_panel.js) ----

pub const STEPS_JAVA: [(&str, &str); 4] = [
    ("files", "home_status_panel.verify_files"),
    ("java", "home_status_panel.prepare_java"),
    ("command", "home_status_panel.build_command_line"),
    ("start", "home_status_panel.start"),
];
pub const STEPS_HORIZON: [(&str, &str); 2] = [
    ("files", "home_status_panel.check_resources"),
    ("start", "home_status_panel.start"),
];

#[derive(Debug, PartialEq)]
pub enum Now {
    Idle,
    Preparing {
        steps: Vec<(String, &'static str)>,
    },
    Running {
        clock: String,
        console_hash: String,
        label: String,
    },
    Failed {
        reason: String,
    },
}

/// Steps: done before the furthest reached, active at it, todo after. `furthest` only grows during one launch.
pub fn preparing(horizon: bool, task_step: &str, furthest: &mut usize) -> Now {
    let list: &[(&str, &str)] = if horizon { &STEPS_HORIZON } else { &STEPS_JAVA };
    let at = list
        .iter()
        .position(|(id, _)| *id == task_step)
        .unwrap_or(0);
    *furthest = (*furthest).max(at);
    Now::Preparing {
        steps: list
            .iter()
            .enumerate()
            .map(|(i, (_, key))| {
                (
                    t(key),
                    if i < *furthest {
                        "done"
                    } else if i == *furthest {
                        "active"
                    } else {
                        "todo"
                    },
                )
            })
            .collect(),
    }
}

pub fn running(instance_id: &str, started: f64, now_s: f64) -> Now {
    Now::Running {
        clock: clock(now_s - if started > 0.0 { started } else { now_s }),
        console_hash: format!(
            "#/instance?id={}&focus=console",
            crate::router::percent_encode(instance_id)
        ),
        label: t("common.running"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::u5::testing::js_calls;
    use serde_json::json;

    #[test]
    fn tile_results() {
        crate::i18n::set_locale("en");
        assert_eq!(tile_result::<()>(Ok(1234)), Tile::Value("1,234".into()));
        assert_eq!(
            tile_result::<()>(Err(())),
            Tile::Unavailable(t("instance_overview.not_available"))
        );
        assert_eq!(hours(5400.0), 1.5);
        assert_eq!(hours(3590.0), 1.0);
        assert_eq!(format_hours(1.0), "1.0 h");
    }

    #[test]
    fn tiles_lead_to_the_tab_that_owns_them() {
        crate::i18n::set_locale("en");
        let t = tiles(&json!({"playtime_s": 7200, "sessions": 3}));
        assert_eq!(
            (t.time_played.1.as_str(), t.sessions.1.as_str()),
            ("2.0 h", "3")
        );
        assert_eq!(t.mods.unwrap().1, "mods");
        assert_eq!((t.worlds.1, t.shots.1), ("worlds", "screenshots"));
        assert!(tiles(&json!({"type": "horizon"})).mods.is_none());
        assert!(mods_count_needed(&json!({"loader":"fabric"})) && !mods_count_needed(&json!({})));
    }

    #[test]
    fn health_card_follows_the_worst_severity() {
        crate::i18n::set_locale("en");
        let none = health_card(None);
        assert_eq!(
            (none.worst.as_str(), none.icon, none.quiet_button),
            ("none", "shield-check", true)
        );
        let c = health_card(Some(
            &json!({"worst": "red", "counts": {"red": 2, "amber": 1}}),
        ));
        assert_eq!((c.worst.as_str(), c.icon), ("red", "circle-x"));
        assert!(c.title.contains('3') && !c.quiet_button);
        assert_eq!(c.sub, t("health.will_not_launch"));
    }

    #[test]
    fn details_hide_java_facts_for_horizon() {
        crate::i18n::set_locale("en");
        let (_, rows) = details(
            &json!({"mc_version":"1.21","loader":"quilt","loader_version":"0.2","memory_mb":4096,"last_played":0}),
            0,
            0,
        );
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[1].1, "Quilt 0.2");
        assert_eq!(rows[2].1, "4 GB");
        assert_eq!(rows[3].1, t("instances.not_played_yet"));
        let (_, rows) = details(&json!({"type":"horizon","mc_version":"1.21"}), 0, 0);
        assert_eq!(rows.len(), 2);
        let (_, rows) = details(&json!({"mc_version":"1.21"}), 0, 0);
        assert_eq!(rows[1].1, t("instance_card.vanilla"));
    }

    #[test]
    fn now_panel_steps_only_move_forward() {
        crate::i18n::set_locale("en");
        let mut f = 0;
        let Now::Preparing { steps } = preparing(false, "java", &mut f) else {
            panic!()
        };
        assert_eq!(
            steps.iter().map(|s| s.1).collect::<Vec<_>>(),
            ["done", "active", "todo", "todo"]
        );
        let Now::Preparing { steps } = preparing(false, "files", &mut f) else {
            panic!()
        };
        assert_eq!(steps[1].1, "active"); // never steps back within one launch
        let mut h = 0;
        let Now::Preparing { steps } = preparing(true, "start", &mut h) else {
            panic!()
        };
        assert_eq!(steps.len(), 2);
        let Now::Running {
            clock,
            console_hash,
            ..
        } = running("a b", 10.0, 75.0)
        else {
            panic!()
        };
        assert_eq!(clock, "1:05");
        assert_eq!(console_hash, "#/instance?id=a%20b&focus=console");
        assert!(
            js_calls("pages/instance/overview.js", "list_screenshots")
                && js_calls("pages/instance/overview.js", "list_mods")
                && js_calls("pages/instance/overview.js", "list_worlds")
        );
    }
}
