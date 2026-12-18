//! The Play button's shared logic: its state, label, click, and what a failed launch or a crash should say.
//!
//! Framework-agnostic. No Slint types here; a page maps the results onto its own properties.
//!
//! How a page uses it:
//! - Keep a `PlayState` per instance. Derive it from the instance view with [`state_from_instance`] (pass the
//!   view's `state`, its `downloading` flag, its `busy_task` name and whether its health check is red as `broken`).
//! - Feed each `"game"` event through [`on_game_event`] and store the result. Subscribe once with
//!   [`subscribe_game`]; filter on `instance_id` in the callback before touching the page.
//! - Show `play_label`, `play_enabled` and `play_kind` on the button. Use `play_kind` to pick colours or icons.
//! - On click, branch on [`click_action`]: `Launch` calls [`launch`] with `confirmed = false`, `Stop` calls [`stop`].
//! - In the launch callback, map an `Err` with [`parse_launch_error`]. `Blocked` opens the "launch anyway?" dialog
//!   (its fixes go through [`apply_fix`]); on yes, call [`launch`] again with `confirmed = true`. `Message` shows a
//!   toast. The callbacks run on a worker thread: hop to the UI thread before touching Slint.
//! - On a crash, [`crash_line`] gives the line to show and the optional fix.
//! - After a file check, [`verify`] starts it and [`verify_report`] fetches the result. [`verify_summary`] turns
//!   the report into one sentence.

use serde_json::{json, Value};
use vx_core::events::Subscription;
use vx_ui_bridge::{ApiError, Bridge};

const CRASH_DEFAULT: &str = "The game stopped with an error.";

/// What the Play button is doing right now.
#[derive(Clone, Debug, PartialEq)]
pub enum PlayState {
    Idle,
    Launching,
    Running,
    Stopping,
    Downloading,
    /// Another task (install, backup, repair…) holds the instance. The string is the label to show.
    Busy(String),
    /// The health check found a problem that will stop the game from starting.
    Broken,
    /// The last run crashed or a launch failed. The string is the line to show.
    Failed(String),
}

/// The button's text.
pub fn play_label(state: &PlayState) -> &str {
    match state {
        PlayState::Idle => "Play",
        PlayState::Launching => "Launching…",
        PlayState::Running => "Stop",
        PlayState::Stopping => "Stopping…",
        PlayState::Downloading => "Downloading…",
        PlayState::Busy(label) => label,
        PlayState::Broken => "Repair needed",
        PlayState::Failed(_) => "Try again",
    }
}

/// Whether a click does anything. Stopping, downloading and other busy tasks are waits; a launch can still be cancelled.
pub fn play_enabled(state: &PlayState) -> bool {
    !matches!(
        state,
        PlayState::Stopping | PlayState::Downloading | PlayState::Busy(_)
    )
}

/// A short key for Slint to switch on.
pub fn play_kind(state: &PlayState) -> &'static str {
    match state {
        PlayState::Idle => "idle",
        PlayState::Launching => "launching",
        PlayState::Running => "running",
        PlayState::Stopping => "stopping",
        PlayState::Downloading => "downloading",
        PlayState::Busy(_) => "busy",
        PlayState::Broken => "broken",
        PlayState::Failed(_) => "failed",
    }
}

/// The label for a busy task, from its name (the backend's `busy_task`). Download tasks give "Downloading…".
pub fn busy_label(task_name: &str) -> String {
    let t = task_name.to_lowercase();
    let label = if t.contains("download") {
        "Downloading…"
    } else if t.contains("install") && t.contains("pack") {
        "Installing pack…"
    } else if t.contains("install") {
        "Installing…"
    } else if t.contains("back") {
        "Backing up…"
    } else if t.contains("repair") || t.contains("verif") || t.contains("fix") {
        "Repairing…"
    } else if t.contains("updat") {
        "Updating…"
    } else {
        "Working…"
    };
    label.to_owned()
}

/// Derive the state from an instance view. A busy task wins (its label says what it is), then the
/// `downloading` flag, then the game's own state, then a red health check.
/// `busy_task_label` is the instance's `busy_task` name, or None when nothing holds it.
pub fn state_from_instance(
    state: &str,
    downloading: bool,
    busy_task_label: Option<&str>,
    broken: bool,
) -> PlayState {
    if let Some(task) = busy_task_label.map(str::trim).filter(|t| !t.is_empty()) {
        let label = busy_label(task);
        return if label == "Downloading…" {
            PlayState::Downloading
        } else {
            PlayState::Busy(label)
        };
    }
    if downloading {
        return PlayState::Downloading;
    }
    match state {
        "running" => PlayState::Running,
        "preparing" => PlayState::Launching,
        "stopping" => PlayState::Stopping,
        _ if broken => PlayState::Broken,
        _ => PlayState::Idle,
    }
}

/// Apply a `"game"` event. Unknown states leave `current` as it is.
pub fn on_game_event(current: &PlayState, ev: &Value) -> PlayState {
    match ev.get("state").and_then(Value::as_str) {
        Some("preparing") => PlayState::Launching,
        Some("running") => PlayState::Running,
        Some("stopped") => PlayState::Idle,
        Some("crashed") => PlayState::Failed(
            crash_line(ev).map_or_else(|| CRASH_DEFAULT.to_owned(), |(line, _)| line),
        ),
        _ => current.clone(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClickAction {
    Launch,
    Stop,
    None,
}

/// What the button does when clicked.
pub fn click_action(state: &PlayState) -> ClickAction {
    match state {
        PlayState::Idle | PlayState::Broken | PlayState::Failed(_) => ClickAction::Launch,
        PlayState::Launching | PlayState::Running => ClickAction::Stop,
        PlayState::Stopping | PlayState::Downloading | PlayState::Busy(_) => ClickAction::None,
    }
}

/// One fix a person can pick for a finding. `index` is its position in the backend's `fixes` list.
#[derive(Clone, Debug, PartialEq)]
pub struct FixButton {
    pub index: i32,
    pub label: String,
    pub kind: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BlockedFinding {
    pub id: String,
    pub title: String,
    pub detail: String,
    pub severity: String,
    pub fixes: Vec<FixButton>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum LaunchFail {
    /// Problems that stop the game, or risks that need a yes. `total` is the count the backend gave.
    Blocked {
        title: String,
        message: String,
        findings: Vec<BlockedFinding>,
        total: i64,
    },
    Message(String),
}

fn text(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or("").to_owned()
}

fn parse_finding(v: &Value) -> BlockedFinding {
    let fixes = v
        .get("fixes")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .enumerate()
                .filter_map(|(i, f)| {
                    let kind = text(f, "type");
                    let label = text(f, "label");
                    // "find" opens the evidence rather than fixing anything; a fix without a label has no button.
                    if kind == "find" || label.is_empty() {
                        return None;
                    }
                    Some(FixButton {
                        index: i32::try_from(i).ok()?,
                        label,
                        kind,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    BlockedFinding {
        id: text(v, "id"),
        title: text(v, "title"),
        detail: text(v, "detail"),
        severity: text(v, "severity"),
        fixes,
    }
}

fn parse_list(list: Option<&Value>) -> Vec<BlockedFinding> {
    list.and_then(Value::as_array)
        .map(|a| a.iter().map(parse_finding).collect())
        .unwrap_or_default()
}

/// Turn a launch error into what the page should show.
pub fn parse_launch_error(err: &ApiError) -> LaunchFail {
    let (title, key) = match err.code.as_str() {
        "launch_blocked" => ("The game may not start", "findings"),
        "confirm_required" => ("This launch needs your OK", "risks"),
        _ => return LaunchFail::Message(err.message.clone()),
    };
    let findings = parse_list(err.details.get(key));
    let total = err
        .details
        .get("total")
        .and_then(Value::as_i64)
        .unwrap_or(findings.len() as i64);
    LaunchFail::Blocked {
        title: title.into(),
        message: err.message.clone(),
        findings,
        total,
    }
}

/// A crash event's line to show, and the optional fix. None unless the state is `crashed`.
pub fn crash_line(ev: &Value) -> Option<(String, Option<Value>)> {
    if ev.get("state")?.as_str()? != "crashed" {
        return None;
    }
    let reason = ev.get("reason");
    let line = reason
        .and_then(|r| r.get("line"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .unwrap_or(CRASH_DEFAULT)
        .to_owned();
    let fix = reason
        .and_then(|r| r.get("fix"))
        .filter(|f| !f.is_null())
        .cloned();
    Some((line, fix))
}

// ---- bridge wrappers ----

/// `launch_instance`. Pass `confirmed = true` only after the person has said yes to the risks.
pub fn launch(
    bridge: &Bridge,
    id: &str,
    confirmed: bool,
    done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn(
        "launch_instance",
        vec![json!(id), json!(confirmed), Value::Null],
        done,
    );
}

/// `stop_instance`.
pub fn stop(
    bridge: &Bridge,
    id: &str,
    done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn("stop_instance", vec![json!(id)], done);
}

/// `fix_health_issue`. The result has `message`, `undo`, `task` and `recheck`.
pub fn apply_fix(
    bridge: &Bridge,
    id: &str,
    finding_id: &str,
    fix_index: i32,
    done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn(
        "fix_health_issue",
        vec![json!(id), json!(finding_id), json!(fix_index)],
        done,
    );
}

/// `verify_instance_files`. The result is a task.
pub fn verify(
    bridge: &Bridge,
    id: &str,
    done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn("verify_instance_files", vec![json!(id)], done);
}

/// `get_verify_report`. The result is the report, or null when no check has run.
pub fn verify_report(
    bridge: &Bridge,
    id: &str,
    done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn("get_verify_report", vec![json!(id)], done);
}

/// Subscribe to the `"game"` event. Keep the returned subscription alive as long as the page needs it.
pub fn subscribe_game(bridge: &Bridge, f: impl Fn(&Value) + Send + Sync + 'static) -> Subscription {
    bridge.on("game", f)
}

// ---- verify report ----

/// Digits with a comma every three places: 1234 becomes "1,234".
fn group(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 {
        format!("-{out}")
    } else {
        out
    }
}

/// "library" becomes "libraries" for more than one; other kinds take an "s".
fn plural(noun: &str, n: i64) -> String {
    if n == 1 {
        return noun.to_owned();
    }
    match noun.strip_suffix('y') {
        Some(stem) if !noun.ends_with("ay") && !noun.ends_with("ey") && !noun.ends_with("oy") => {
            format!("{stem}ies")
        }
        _ => format!("{noun}s"),
    }
}

/// Counts per damaged kind, in the order they first appear: "2 libraries, 1 asset".
fn kind_breakdown(list: &[Value]) -> String {
    let mut counts: Vec<(String, i64)> = Vec::new();
    for item in list {
        let kind = match text(item, "kind") {
            k if k.is_empty() => "other".to_owned(),
            k => k,
        };
        match counts.iter_mut().find(|(k, _)| *k == kind) {
            Some((_, n)) => *n += 1,
            None => counts.push((kind, 1)),
        }
    }
    counts
        .iter()
        .map(|(k, n)| format!("{} {}", group(*n), plural(k, *n)))
        .collect::<Vec<_>>()
        .join(", ")
}

/// One sentence about a verify report, e.g. "All 1,234 game files are fine." or
/// "3 files are damaged (2 libraries, 1 asset)." A null report means no check has run yet.
pub fn verify_summary(report: &Value) -> String {
    if report.is_null() {
        return "No file check has run yet.".into();
    }
    let files = report.get("files");
    let checked = files
        .and_then(|f| f.get("checked"))
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let damaged_list = files
        .and_then(|f| f.get("damaged"))
        .and_then(Value::as_array);
    let damaged = files
        .and_then(|f| f.get("damaged_count"))
        .and_then(Value::as_i64)
        .or_else(|| damaged_list.map(|l| l.len() as i64))
        .unwrap_or(0);
    let modified = report
        .pointer("/mods/modified_count")
        .and_then(Value::as_i64)
        .unwrap_or(0);

    if damaged == 0 && modified == 0 {
        if report.get("ok").and_then(Value::as_bool) == Some(false) {
            return "The file check found problems.".into();
        }
        return if checked > 0 {
            format!("All {} game files are fine.", group(checked))
        } else {
            "All game files are fine.".into()
        };
    }

    let mut parts = Vec::new();
    if damaged > 0 {
        let verb = if damaged == 1 { "is" } else { "are" };
        let mut s = format!(
            "{} {} {verb} damaged",
            group(damaged),
            plural("file", damaged)
        );
        let breakdown = damaged_list.map(|l| kind_breakdown(l)).unwrap_or_default();
        if !breakdown.is_empty() {
            s.push_str(&format!(" ({breakdown})"));
        }
        parts.push(format!("{s}."));
    }
    if modified > 0 {
        let verb = if modified == 1 { "was" } else { "were" };
        parts.push(format!(
            "{} {} {verb} modified.",
            group(modified),
            plural("mod", modified)
        ));
    }
    parts.join(" ")
}
#[cfg(test)]
mod tests;
