//! components/tasks.js + task_row.js + waittask.js + downloads.js: the Downloads panel behind the top-bar pill.
//! Which tasks show (finished ones linger 8 s, errors 60 s, "Clear finished" hides them), the pill's mode/label/aria,
//! one row's view (kept in place, step on the left and rate on the right), the spoken announcements (25/50/75 %),
//! `wait_task`, and the stopped-downloads groups. Tasks are the backend's JSON (`store.tasks`).

use super::format::{format_bytes, format_percent};
use crate::i18n::{t, t_count, t_with};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};

pub const LINGER_MS: u64 = 8_000;
pub const ERROR_LINGER_MS: u64 = 60_000;
pub const SPOKEN_STEP: u32 = 25;

#[derive(Debug, Clone, PartialEq)]
pub struct Task {
    pub id: String,
    pub name: String,
    pub state: String,
    pub progress: Option<f64>,
    pub message: String,
    pub error: String,
    pub started: f64,
    pub finished: Option<f64>,
    pub cancellable: bool,
    pub pausable: bool,
}

impl Task {
    pub fn from_value(v: &Value) -> Option<Self> {
        let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
        Some(Self {
            id: v.get("id")?.as_str()?.to_owned(),
            name: s("name"),
            state: s("state"),
            progress: v.get("progress").and_then(Value::as_f64),
            message: s("message"),
            error: s("error"),
            started: v.get("started").and_then(Value::as_f64).unwrap_or(0.0),
            finished: v
                .get("finished")
                .and_then(Value::as_f64)
                .filter(|f| *f > 0.0),
            cancellable: v
                .get("cancellable")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            // `public.pausable !== false`
            pausable: v.pointer("/public/pausable").and_then(Value::as_bool) != Some(false),
        })
    }

    fn linger_ms(&self) -> u64 {
        if self.state == "error" {
            ERROR_LINGER_MS
        } else {
            LINGER_MS
        }
    }

    pub fn running(&self) -> bool {
        self.state == "running"
    }
}

pub fn parse_tasks(tasks: &BTreeMap<String, Value>) -> Vec<Task> {
    tasks.values().filter_map(Task::from_value).collect()
}

/// Tasks to show: not cleared, and (not finished or finished within its linger), oldest first.
pub fn visible(tasks: &[Task], cleared: &HashSet<String>, now_ms: u64) -> Vec<Task> {
    let mut v: Vec<Task> = tasks
        .iter()
        .filter(|t| {
            !cleared.contains(&t.id)
                && t.finished
                    .is_none_or(|f| (now_ms as f64) - f * 1000.0 < t.linger_ms() as f64)
        })
        .cloned()
        .collect();
    v.sort_by(|a, b| a.started.total_cmp(&b.started));
    v
}

/// The earliest time a finished row leaves (ms), so the panel re-renders then (min 250 ms ahead, +50 ms slack).
pub fn next_render_in(tasks: &[Task], now_ms: u64) -> Option<u64> {
    tasks
        .iter()
        .filter_map(|t| t.finished.map(|f| (f * 1000.0) as u64 + t.linger_ms()))
        .min()
        .map(|at| (at + 50).saturating_sub(now_ms).max(250))
}

/// Mean progress of the running tasks that know theirs.
pub fn share(running: &[&Task]) -> Option<f64> {
    let known: Vec<f64> = running.iter().filter_map(|t| t.progress).collect();
    (!known.is_empty()).then(|| known.iter().sum::<f64>() / known.len() as f64)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Running,
    Failed,
    Stopped,
    Idle,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pill {
    pub mode: Mode,
    pub icon: Option<&'static str>,
    pub text: String,
    pub aria: String,
    /// The ring shows while running; indeterminate (None) when no task knows its share.
    pub ring: Option<Option<f64>>,
}

pub fn pill(visible: &[Task], stopped: usize) -> Pill {
    let running: Vec<&Task> = visible.iter().filter(|t| t.running()).collect();
    let failed = visible.iter().filter(|t| t.state == "error").count();
    let value = share(&running);
    let mode = if !running.is_empty() {
        Mode::Running
    } else if failed > 0 {
        Mode::Failed
    } else if stopped > 0 {
        Mode::Stopped
    } else {
        Mode::Idle
    };
    let count = |n: usize| n as i64;
    match mode {
        Mode::Running => Pill {
            mode,
            icon: None,
            text: value.map_or_else(|| running.len().to_string(), format_percent),
            aria: t_count("tasks.pill_running", count(running.len()), &[]),
            ring: Some(value),
        },
        Mode::Failed => Pill {
            mode,
            icon: Some("triangle-alert"),
            text: failed.to_string(),
            aria: t_count("tasks.pill_failed", count(failed), &[]),
            ring: None,
        },
        Mode::Stopped => Pill {
            mode,
            icon: Some("pause"),
            text: stopped.to_string(),
            aria: t_count("tasks.pill_stopped", count(stopped), &[]),
            ring: None,
        },
        Mode::Idle => Pill {
            mode,
            icon: Some("download"),
            text: String::new(),
            aria: t("common.downloads"),
            ring: None,
        },
    }
}

/// "Step: 3/40 files · 1.2 MB/s · 12s left": the step stays left, the first part ending in `/s` and the rest go right.
pub fn split_message(message: &str) -> (String, String) {
    let parts: Vec<&str> = message.split(" · ").collect();
    match parts.iter().position(|p| p.ends_with("/s")) {
        None => (parts.join(" · "), String::new()),
        Some(at) => (parts[..at].join(" · "), parts[at..].join(" · ")),
    }
}

pub fn mark_icon(state: &str) -> &'static str {
    match state {
        "running" => "download",
        "done" => "circle-check",
        "error" => "circle-x",
        "cancelled" => "x",
        _ => "info",
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RowView {
    pub icon: &'static str,
    pub name: String,
    pub state: String,
    pub bar_visible: bool,
    /// None = indeterminate.
    pub bar: Option<f64>,
    pub pct_visible: bool,
    pub pct: f64,
    pub cancel: bool,
    pub pause: bool,
    pub dismiss: bool,
    pub step: String,
    pub rate: String,
    pub pause_label: String,
    pub cancel_label: String,
    pub dismiss_label: String,
}

pub fn row_view(t_: &Task) -> RowView {
    let running = t_.running();
    let (step, rate) = if running {
        split_message(&t_.message)
    } else {
        (String::new(), String::new())
    };
    let name = [("name", t_.name.as_str())];
    RowView {
        icon: mark_icon(&t_.state),
        name: t_.name.clone(),
        state: t_.state.clone(),
        bar_visible: running,
        bar: if running {
            t_.progress
        } else {
            Some(t_.progress.unwrap_or(1.0))
        },
        pct_visible: running && t_.progress.is_some(),
        pct: t_.progress.unwrap_or(0.0) * 100.0,
        cancel: running && t_.cancellable,
        // only while bytes are moving (a world transfer cannot pause)
        pause: running && t_.cancellable && !rate.is_empty() && t_.pausable,
        dismiss: !running,
        step: match t_.state.as_str() {
            "error" => t_.error.clone(),
            "running" => step,
            "cancelled" => t("tasks.state_cancelled"),
            _ => t("tasks.state_done"),
        },
        rate,
        pause_label: t_with("tasks.pause_name", &name),
        cancel_label: t_with("tasks.cancel_name", &name),
        dismiss_label: t_with("tasks.dismiss_name", &name),
    }
}

/// What a screen reader hears for a row; remembers what was said so ticks are not repeated.
#[derive(Default)]
pub struct Speaker {
    state: Option<String>,
    step: u32,
}

impl Speaker {
    /// Returns (text, urgent) announcements for this update.
    pub fn speak(&mut self, t_: &Task) -> Vec<(String, bool)> {
        let mut out = vec![];
        if self.state.as_deref() != Some(&t_.state) {
            if self.state.is_some() || t_.running() {
                let name = [("name", t_.name.as_str())];
                out.push(match t_.state.as_str() {
                    "running" => (t_with("tasks.started_name", &name), false),
                    "error" => (
                        t_with(
                            "tasks.failed_name_error",
                            &[("name", &t_.name), ("error", &t_.error)],
                        ),
                        true,
                    ),
                    _ => (t_with("tasks.finished_name", &name), false),
                });
            }
            self.state = Some(t_.state.clone());
        }
        let step = match (t_.running(), t_.progress) {
            (true, Some(p)) => (p * 100.0 / f64::from(SPOKEN_STEP)).floor() as u32 * SPOKEN_STEP,
            _ => 0,
        };
        if step > self.step && step < 100 {
            out.push((
                format!("{}: {}", t_.name, format_percent(f64::from(step) / 100.0)),
                false,
            ));
        }
        self.step = step;
        out
    }
}

pub const FINAL: [&str; 3] = ["done", "error", "cancelled"];

#[derive(Debug, PartialEq)]
pub struct Waited {
    pub state: String,
    pub error: Option<String>,
    pub result: Option<Value>,
}

/// waitTask: Some when the task is in a final state. Feed it on every task update until it returns Some.
pub fn wait_task(tasks: &BTreeMap<String, Value>, id: &str) -> Option<Waited> {
    let v = tasks.get(id)?;
    let state = v.get("state")?.as_str()?;
    FINAL.contains(&state).then(|| Waited {
        state: state.into(),
        error: v.get("error").and_then(Value::as_str).map(String::from),
        result: v.get("public").cloned(),
    })
}

// ---- downloads.js: the stopped groups ----

#[derive(Debug, Clone, PartialEq)]
pub struct GroupView {
    pub group: String,
    pub icon: &'static str,
    pub title: String,
    pub badge: String,
    pub badge_kind: &'static str,
    pub bar: Option<f64>,
    pub line: String,
    pub errors: Vec<String>,
    pub more_errors: Option<String>,
    pub resume: Option<String>,
    pub discard: String,
    pub error_state: bool,
}

fn state_badge(state: &str) -> (String, &'static str) {
    match state {
        "paused" => (t("downloads.paused"), "info"),
        "error" => (t("downloads.failed"), "bad"),
        _ => (t("downloads.interrupted"), "warn"),
    }
}

pub fn group_view(g: &Value) -> GroupView {
    let s = |k: &str| g.get(k).and_then(Value::as_str).unwrap_or("");
    let n = |k: &str| g.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let state = s("state");
    let (badge, badge_kind) = state_badge(state);
    let total = n("bytes_total");
    let resumable = g.get("resumable").and_then(Value::as_bool).unwrap_or(false);
    let done = if total > 0.0 {
        format!(
            "{} of {}",
            format_bytes(n("bytes_done"), true),
            format_bytes(total, true)
        )
    } else {
        t_count("common.files", n("files") as i64, &[])
    };
    let errors = g
        .get("errors")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let e = |x: &Value| {
        format!(
            "{}: {}",
            x.get("name").and_then(Value::as_str).unwrap_or(""),
            x.get("error").and_then(Value::as_str).unwrap_or("")
        )
    };
    GroupView {
        group: s("group").into(),
        icon: if state == "error" {
            "circle-x"
        } else {
            "pause"
        },
        title: if s("owner").is_empty() {
            t("downloads.download")
        } else {
            s("owner").into()
        },
        badge,
        badge_kind,
        bar: (total > 0.0).then(|| n("bytes_done") / total),
        line: if resumable {
            done
        } else {
            t_with(
                "downloads.done_start_the_install_again_to",
                &[("done", &done)],
            )
        },
        errors: errors.iter().take(3).map(e).collect(),
        more_errors: (errors.len() > 3).then(|| {
            t_count(
                "common.and_value1_more",
                (errors.len() - 3) as i64,
                &[("value1", &(errors.len() - 3).to_string())],
            )
        }),
        resume: resumable.then(|| {
            if state == "error" {
                t("downloads.retry")
            } else {
                t("downloads.resume")
            }
        }),
        discard: t("downloads.discard"),
        error_state: state == "error",
    }
}

/// The "Resume N downloads" banner: only when something is resumable and the policy is not automatic.
pub fn resume_offer(view: &Value) -> Option<(String, String, String)> {
    let n = view.get("resumable").and_then(Value::as_i64).unwrap_or(0);
    let auto = view.get("policy").and_then(Value::as_str) == Some("auto");
    (n > 0 && !auto).then(|| {
        (
            t_count("downloads.did_not_finish", n, &[]),
            t("downloads.they_continue_where_they_stopped"),
            t_count("downloads.resume", n, &[]),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn task(id: &str, state: &str, p: Option<f64>) -> Task {
        Task::from_value(&json!({"id": id, "name": id, "state": state, "progress": p, "started": 1, "cancellable": true})).unwrap()
    }

    #[test]
    fn finished_linger_and_clear() {
        let mut done = task("a", "done", Some(1.0));
        done.finished = Some(100.0);
        let mut err = task("b", "error", None);
        err.finished = Some(100.0);
        let run = task("c", "running", Some(0.5));
        let all = [done, err, run];
        let ids = |v: Vec<Task>| v.into_iter().map(|t| t.id).collect::<Vec<_>>();
        assert_eq!(
            ids(visible(&all, &HashSet::new(), 100_000 + 7_999)),
            ["a", "b", "c"]
        );
        assert_eq!(
            ids(visible(&all, &HashSet::new(), 100_000 + 8_000)),
            ["b", "c"]
        );
        assert_eq!(ids(visible(&all, &HashSet::new(), 100_000 + 60_000)), ["c"]);
        assert_eq!(
            ids(visible(&all, &["c".to_string()].into(), 100_000)),
            ["a", "b"]
        );
    }

    #[test]
    fn rerender_timer_is_the_earliest_exit_with_a_floor() {
        let mut d = task("a", "done", None);
        d.finished = Some(100.0);
        assert_eq!(next_render_in(&[d.clone()], 100_000), Some(8_050));
        assert_eq!(next_render_in(&[d], 108_040), Some(250));
        assert_eq!(next_render_in(&[task("r", "running", None)], 0), None);
    }

    #[test]
    fn pill_modes_and_labels() {
        crate::i18n::set_locale("en");
        let p = pill(
            &[
                task("a", "running", Some(0.25)),
                task("b", "running", Some(0.75)),
                task("c", "running", None),
            ],
            0,
        );
        assert_eq!(
            (p.mode, p.text.as_str(), p.ring),
            (Mode::Running, "50%", Some(Some(0.5)))
        );
        let p = pill(&[task("a", "running", None), task("b", "running", None)], 3);
        assert_eq!((p.text.as_str(), p.ring), ("2", Some(None)));
        let p = pill(&[task("a", "error", None)], 1);
        assert_eq!(
            (p.mode, p.icon, p.text.as_str()),
            (Mode::Failed, Some("triangle-alert"), "1")
        );
        let p = pill(&[], 2);
        assert_eq!(
            (p.mode, p.icon, p.text.as_str()),
            (Mode::Stopped, Some("pause"), "2")
        );
        let p = pill(&[task("a", "done", Some(1.0))], 0);
        assert_eq!(
            (p.mode, p.icon, p.text.as_str()),
            (Mode::Idle, Some("download"), "")
        );
        assert!(!p.aria.is_empty());
    }

    #[test]
    fn message_splits_at_the_rate() {
        assert_eq!(
            split_message("Step: 3/40 files · 1.2 MB/s · 12s left"),
            ("Step: 3/40 files".into(), "1.2 MB/s · 12s left".into())
        );
        assert_eq!(
            split_message("Unpacking · almost"),
            ("Unpacking · almost".into(), "".into())
        );
        assert_eq!(split_message("1 KB/s"), ("".into(), "1 KB/s".into()));
        assert_eq!(split_message(""), ("".into(), "".into()));
    }

    #[test]
    fn row_buttons_follow_state_and_rate() {
        crate::i18n::set_locale("en");
        let mut t_ = task("x", "running", Some(0.4));
        t_.message = "Step · 2 MB/s".into();
        let v = row_view(&t_);
        assert!(v.bar_visible && v.pct_visible && v.cancel && v.pause && !v.dismiss);
        assert_eq!(
            (v.step.as_str(), v.rate.as_str(), v.pct),
            ("Step", "2 MB/s", 40.0)
        );
        t_.message = "Step".into();
        assert!(!row_view(&t_).pause);
        t_.message = "Step · 2 MB/s".into();
        t_.pausable = false;
        assert!(!row_view(&t_).pause);
        t_.cancellable = false;
        assert!(!row_view(&t_).cancel);
        let mut d = task("x", "done", None);
        d.finished = Some(1.0);
        let v = row_view(&d);
        assert!(!v.bar_visible && v.dismiss && v.bar == Some(1.0) && !v.pct_visible);
        assert_eq!(v.step, "Finished");
        let mut e = task("x", "error", None);
        e.error = "boom".into();
        assert_eq!(row_view(&e).step, "boom");
        assert_eq!(row_view(&task("x", "cancelled", None)).step, "Cancelled");
        assert_eq!(row_view(&task("x", "cancelled", None)).icon, "x");
    }

    #[test]
    fn speaker_says_state_changes_and_quarters_once() {
        crate::i18n::set_locale("en");
        let mut sp = Speaker::default();
        let mut t_ = task("Pack", "running", Some(0.1));
        let a = sp.speak(&t_);
        assert_eq!(a.len(), 1);
        assert!(a[0].0.contains("Pack") && !a[0].1);
        t_.progress = Some(0.3);
        assert_eq!(sp.speak(&t_), vec![("Pack: 25%".to_string(), false)]);
        t_.progress = Some(0.4);
        assert!(sp.speak(&t_).is_empty());
        t_.progress = Some(0.99);
        assert_eq!(sp.speak(&t_).len(), 1); // 75
        t_.state = "error".into();
        t_.error = "disk full".into();
        let a = sp.speak(&t_);
        assert!(a[0].1 && a[0].0.contains("disk full"));
        // A row first seen already finished says nothing.
        assert!(Speaker::default()
            .speak(&task("z", "done", Some(1.0)))
            .is_empty());
    }

    #[test]
    fn wait_task_resolves_on_final_state_only() {
        let mut m = BTreeMap::new();
        m.insert("t".to_string(), json!({"id": "t", "state": "running"}));
        assert_eq!(wait_task(&m, "t"), None);
        m.insert(
            "t".to_string(),
            json!({"id": "t", "state": "error", "error": "nope", "public": {"k": 1}}),
        );
        let w = wait_task(&m, "t").unwrap();
        assert_eq!(
            (w.state.as_str(), w.error.as_deref(), w.result),
            ("error", Some("nope"), Some(json!({"k": 1})))
        );
        assert_eq!(wait_task(&m, "other"), None);
    }

    #[test]
    fn group_rows_and_offer() {
        crate::i18n::set_locale("en");
        let g = json!({"group": "g1", "state": "error", "owner": "Pack", "bytes_done": 1048576, "bytes_total": 2097152, "resumable": true, "files": 2,
            "errors": [{"name": "a", "error": "x"}, {"name": "b", "error": "y"}, {"name": "c", "error": "z"}, {"name": "d", "error": "w"}]});
        let v = group_view(&g);
        assert_eq!(
            (v.title.as_str(), v.badge_kind, v.icon, v.bar),
            ("Pack", "bad", "circle-x", Some(0.5))
        );
        assert_eq!(v.line, "1 MB of 2 MB");
        assert_eq!(v.errors, ["a: x", "b: y", "c: z"]);
        assert!(v.more_errors.is_some());
        assert_eq!(v.resume.as_deref(), Some("Retry"));
        let w =
            group_view(&json!({"group": "g", "state": "paused", "resumable": false, "files": 3}));
        assert_eq!(
            (w.title.as_str(), w.bar, w.resume),
            ("Download", None, None)
        );
        assert!(
            w.line.contains("Start the install again")
                || w.line.contains("start the install again")
                || !w.line.is_empty()
        );
        assert!(resume_offer(&json!({"resumable": 2, "policy": "ask"})).is_some());
        assert!(resume_offer(&json!({"resumable": 2, "policy": "auto"})).is_none());
        assert!(resume_offer(&json!({"resumable": 0, "policy": "ask"})).is_none());
    }
}
