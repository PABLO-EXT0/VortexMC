//! Controller and view model for instance save, diagnostics, and settings tabs.
use serde_json::{json, Value};
use vx_ui_bridge::{ApiError, Bridge};

mod fixture;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Row {
    pub id: String,
    pub title: String,
    pub detail: String,
    pub timestamp: i64,
    // Thumbnail source: a file path, or a `bundled:` fixture key. Empty when the row has none.
    pub thumb: String,
    // Backups only: the backup was made automatically when the game closed.
    pub auto: bool,
    // Servers only: the MOTD as coloured runs, and a note such as "Needs 1.21.4" when the version differs.
    pub motd: Vec<MotdSpan>,
    pub badge: String,
}

/// One run of MOTD text with its colour (#RRGGBB) and style.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MotdSpan {
    pub text: String,
    pub color: String,
    pub bold: bool,
    pub italic: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Diagnostics {
    pub findings: Vec<Row>,
    pub ignored: Vec<Row>,
    pub summary: String,
    pub last_check: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    pub name: String,
    pub memory_mb: i64,
    pub java_path: String,
    pub jvm_args: String,
    pub width: i64,
    pub height: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TabData {
    pub rows: Vec<Row>,
    pub diagnostics: Diagnostics,
    pub settings: Settings,
    pub loading: bool,
    pub error: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Worlds,
    Screenshots,
    Servers,
    Backups,
    Diagnostics,
    Settings,
}

impl Tab {
    fn method(self) -> &'static str {
        match self {
            Self::Worlds => "list_worlds",
            Self::Screenshots => "list_screenshots",
            Self::Servers => "list_servers",
            Self::Backups => "list_backups",
            Self::Diagnostics => "check_health",
            Self::Settings => "get_instance",
        }
    }
}

pub use fixture::{fixture, screenshot_states};

/// Load one tab on a bridge worker. The caller should apply `TabData` to Slint on its UI thread.
pub fn load(
    bridge: &Bridge,
    instance_id: &str,
    tab: Tab,
    done: impl FnOnce(Result<TabData, ApiError>) + Send + 'static,
) {
    let id = instance_id.to_owned();
    let args = match tab {
        Tab::Screenshots => vec![json!(instance_id), json!(0)],
        _ => vec![json!(instance_id)],
    };
    bridge.spawn(tab.method(), args, move |result| {
        done(result.map(|value| parse(tab, &id, value)));
    });
}

/// Load a tab and apply its result through Slint's event loop before mutating UI state.
pub fn load_into<T: slint::ComponentHandle + 'static>(
    bridge: &Bridge,
    instance_id: &str,
    tab: Tab,
    weak: slint::Weak<T>,
    apply: impl FnOnce(T, Result<TabData, ApiError>) + Send + 'static,
) {
    load(bridge, instance_id, tab, move |result| {
        vx_ui_core::upgrade_in_event_loop(weak, move |ui| apply(ui, result));
    });
}

fn parse(tab: Tab, _instance_id: &str, value: Value) -> TabData {
    let mut out = TabData::default();
    match tab {
        Tab::Worlds => {
            out.rows = list_rows(value, "folder", "title", |v| {
                format!(
                    "{}   /   {}",
                    v.get("last_played")
                        .and_then(Value::as_f64)
                        .map(format_relative_age)
                        .unwrap_or_else(|| "Not played".into()),
                    text(v, "mode")
                )
            })
        }
        Tab::Screenshots => {
            out.rows = list_rows(value, "id", "name", |v| {
                format!(
                    "{}   /   {} × {}",
                    v.get("taken")
                        .and_then(Value::as_f64)
                        .map(format_relative_age)
                        .unwrap_or_default(),
                    text(v, "width"),
                    text(v, "height")
                )
            })
        }
        Tab::Servers => out.rows = list_rows(value, "index", "name", |v| text(v, "address")),
        Tab::Backups => {
            out.rows = list_rows(value, "id", "label", |v| {
                let size = v.get("size").and_then(Value::as_u64).unwrap_or(0);
                format!(
                    "{}   /   {}",
                    v.get("created")
                        .and_then(Value::as_f64)
                        .map(format_relative_age)
                        .unwrap_or_default(),
                    format_bytes(size)
                )
            })
        }
        Tab::Diagnostics => {
            out.diagnostics.findings = value
                .get("findings")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .map(|v| Row {
                            id: text(v, "id"),
                            title: text(v, "title"),
                            detail: text(v, "detail"),
                            timestamp: 0,
                            thumb: String::new(),
                            auto: false,
                            motd: Vec::new(),
                            badge: String::new(),
                        })
                        .collect()
                })
                .unwrap_or_default();
            out.diagnostics.ignored = value
                .get("ignored")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .map(|v| Row {
                            id: text(v, "id"),
                            title: text(v, "title"),
                            detail: text(v, "detail"),
                            timestamp: 0,
                            thumb: String::new(),
                            auto: false,
                            motd: Vec::new(),
                            badge: String::new(),
                        })
                        .collect()
                })
                .unwrap_or_default();
            let summary = &value["summary"];
            let counts = &summary["counts"];
            let warnings = counts["amber"].as_u64().unwrap_or(0);
            let errors = counts["red"].as_u64().unwrap_or(0);
            out.diagnostics.summary = if errors > 0 {
                format!("{errors} error{}", if errors == 1 { "" } else { "s" })
            } else if warnings > 0 {
                format!("{warnings} warning{}", if warnings == 1 { "" } else { "s" })
            } else if counts.is_object() {
                "All good".into()
            } else {
                // No check has run: say so rather than claim a clean result.
                "Not checked yet".into()
            };
            out.diagnostics.last_check = summary["checked"]
                .as_f64()
                .map(format_relative_age)
                .unwrap_or_else(|| "Never".into());
        }
        Tab::Settings => {
            out.settings = Settings {
                name: text(&value, "name"),
                memory_mb: value
                    .get("memory_mb")
                    .and_then(Value::as_i64)
                    .unwrap_or(4096),
                java_path: text(&value, "java_path"),
                jvm_args: text(&value, "jvm_args"),
                width: value.get("width").and_then(Value::as_i64).unwrap_or(0),
                height: value.get("height").and_then(Value::as_i64).unwrap_or(0),
            };
        }
    }
    out
}

fn list_rows(
    value: Value,
    id_key: &str,
    title_key: &str,
    detail: impl Fn(&Value) -> String,
) -> Vec<Row> {
    value
        .as_array()
        .or_else(|| value.get("items").and_then(Value::as_array))
        .map(|items| {
            items
                .iter()
                .map(|v| Row {
                    id: scalar(v.get(id_key)),
                    title: scalar(v.get(title_key)),
                    detail: detail(v),
                    timestamp: v
                        .get("last_played")
                        .or_else(|| v.get("taken"))
                        .or_else(|| v.get("created"))
                        .and_then(|t| t.as_i64().or_else(|| t.as_f64().map(|n| n as i64)))
                        .unwrap_or(0),
                    thumb: text(v, "icon"),
                    auto: v.get("auto").and_then(Value::as_bool).unwrap_or(false),
                    motd: Vec::new(),
                    badge: String::new(),
                })
                .collect()
        })
        .unwrap_or_default()
}
fn scalar(v: Option<&Value>) -> String {
    v.and_then(|x| {
        x.as_str()
            .map(str::to_owned)
            .or_else(|| x.as_i64().map(|n| n.to_string()))
    })
    .unwrap_or_default()
}
fn text(v: &Value, key: &str) -> String {
    scalar(v.get(key))
}

pub fn sort_newest(rows: &mut [Row]) {
    rows.sort_by(|a, b| {
        b.timestamp
            .cmp(&a.timestamp)
            .then_with(|| a.title.cmp(&b.title))
    });
}
pub fn filter_title<'a>(rows: &'a [Row], query: &str) -> Vec<&'a Row> {
    let needle = query.trim().to_lowercase();
    rows.iter()
        .filter(|row| row.title.to_lowercase().contains(&needle))
        .collect()
}
pub fn format_relative_age(epoch_seconds: f64) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(epoch_seconds);
    vx_ui_core::age::relative_age((now - epoch_seconds).max(0.0) as u64)
}

/// Add a user's explicit server ping response to rows keyed by server index.
pub fn apply_server_pings(rows: &mut [Row], ping: &Value) {
    for row in rows {
        let Some(result) = ping.get(&row.id) else {
            continue;
        };
        let address = row.detail.clone();
        let latency = result
            .get("latency_ms")
            .and_then(Value::as_u64)
            .map(|n| format!("{n} ms"))
            .unwrap_or_else(|| {
                result
                    .get("error")
                    .and_then(Value::as_str)
                    .unwrap_or("Offline")
                    .to_owned()
            });
        let players = match (
            result.get("online").and_then(Value::as_u64),
            result.get("max").and_then(Value::as_u64),
        ) {
            (Some(online), Some(max)) => format!("   /   {online}/{max} players"),
            _ => String::new(),
        };
        row.detail = format!("{address}   /   {latency}{players}");
        row.motd = result
            .get("motd_spans")
            .and_then(Value::as_array)
            .map(|spans| {
                spans
                    .iter()
                    .map(|s| MotdSpan {
                        text: text(s, "text"),
                        color: text(s, "color"),
                        bold: s.get("bold").and_then(Value::as_bool).unwrap_or(false),
                        italic: s.get("italic").and_then(Value::as_bool).unwrap_or(false),
                    })
                    .collect()
            })
            .unwrap_or_default();
        row.badge = if result.get("version_ok").and_then(Value::as_bool) == Some(false) {
            text(result, "version_note")
        } else {
            String::new()
        };
    }
}

pub fn format_bytes(bytes: u64) -> String {
    if bytes >= 1_073_741_824 {
        format!("{:.1} GB", bytes as f64 / 1_073_741_824.0)
    } else if bytes >= 1_048_576 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    } else {
        format!("{} KB", bytes / 1024)
    }
}

pub fn format_memory(mb: i64) -> String {
    format!("{mb} MB")
}
pub fn format_dimensions(width: i64, height: i64) -> String {
    if width <= 0 || height <= 0 {
        "Default".into()
    } else {
        format!("{width} × {height}")
    }
}

pub fn run_check(
    bridge: &Bridge,
    id: &str,
    done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn("check_health", vec![json!(id)], done);
}
/// Reason sent with "Ignore warning". The Warnings row has no reason field, and the health engine
/// rejects an empty reason, so every ignore from the page would fail without this default.
pub const DEFAULT_IGNORE_REASON: &str = "Ignored from the Warnings list";

/// Arguments for `ignore_health_issue`. An empty or blank `reason` becomes `DEFAULT_IGNORE_REASON`.
fn ignore_args(id: &str, finding: &str, reason: &str) -> Vec<Value> {
    let reason = reason.trim();
    let reason = if reason.is_empty() {
        DEFAULT_IGNORE_REASON
    } else {
        reason
    };
    vec![
        json!(id),
        json!(finding),
        json!(reason.chars().take(200).collect::<String>()),
    ]
}

pub fn ignore_warning(
    bridge: &Bridge,
    id: &str,
    finding: &str,
    reason: &str,
    done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn(
        "ignore_health_issue",
        ignore_args(id, finding, reason),
        done,
    );
}
pub fn restore_warning(
    bridge: &Bridge,
    id: &str,
    finding: &str,
    done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn(
        "unignore_health_issue",
        vec![json!(id), json!(finding)],
        done,
    );
}
pub fn save_settings(
    bridge: &Bridge,
    id: &str,
    patch: Value,
    confirmed: bool,
    done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn(
        "update_instance",
        vec![json!(id), patch, json!(confirmed)],
        done,
    );
}

/// Convert edited controls into the patch accepted by `update_instance`.
/// Memory must be a whole number of MB. Width and height may be empty (the game's default),
/// but a value that is not a number is rejected rather than silently replaced.
pub fn settings_patch(
    name: &str,
    memory: &str,
    java_path: &str,
    jvm_args: &str,
    width: &str,
    height: &str,
) -> Result<Value, String> {
    let memory_mb = memory.trim().parse::<i64>().map_err(|_| {
        format!(
            "Memory must be a whole number of MB, such as 4096 (got \"{}\")",
            memory.trim()
        )
    })?;
    Ok(json!({
        "name": name.trim(),
        "memory_mb": memory_mb,
        "java_path": java_path.trim(),
        "jvm_args": jvm_args.trim(),
        "width": parse_dimension(width, "Width")?,
        "height": parse_dimension(height, "Height")?,
    }))
}

/// An empty dimension means the game's default (0); anything else must be a whole number.
fn parse_dimension(value: &str, label: &str) -> Result<i64, String> {
    let v = value.trim();
    if v.is_empty() {
        return Ok(0);
    }
    v.parse::<i64>().map_err(|_| {
        format!("{label} must be a whole number of pixels, or empty for the default (got \"{v}\")")
    })
}
pub fn settings_need_confirmation(java_path: &str, jvm_args: &str) -> bool {
    !java_path.trim().is_empty() || !jvm_args.trim().is_empty()
}
pub fn list_java(bridge: &Bridge, done: impl FnOnce(Result<Value, ApiError>) + Send + 'static) {
    bridge.spawn("list_java", vec![], done);
}
/// Launch the instance and connect to `address` (launch_instance takes it as its fourth argument).
pub fn join_server(
    bridge: &Bridge,
    id: &str,
    address: &str,
    done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn(
        "launch_instance",
        vec![json!(id), json!(false), Value::Null, json!(address)],
        done,
    );
}
/// The address part of a server row detail such as "play.example.net / 42 ms / 3/20 players".
pub fn server_address(detail: &str) -> &str {
    detail.split('/').next().unwrap_or(detail).trim()
}
pub fn launch_safe_mode(
    bridge: &Bridge,
    id: &str,
    done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn("launch_safe_mode", vec![json!(id)], done);
}
/// Dropdown choices for Java: "Automatic" first, then each detected path.
pub fn java_options(value: &Value) -> Vec<String> {
    let items = value
        .as_array()
        .or_else(|| value.get("items").and_then(Value::as_array));
    let paths = items.into_iter().flatten().filter_map(|v| {
        v.as_str()
            .or_else(|| v.get("path").and_then(Value::as_str))
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(str::to_owned)
    });
    std::iter::once("Automatic".to_owned())
        .chain(paths)
        .collect()
}
pub fn repair_instance(
    bridge: &Bridge,
    id: &str,
    done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn("repair_instance", vec![json!(id)], done);
}
pub fn verify_instance_files(
    bridge: &Bridge,
    id: &str,
    done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn("verify_instance_files", vec![json!(id)], done);
}
/// Status line shown from the moment "Verify game files" starts, before the task reports anything.
pub const VERIFY_START: &str = "Checking game files…";
/// `list_tasks`: every task the app knows about, newest last.
pub fn list_tasks(bridge: &Bridge, done: impl FnOnce(Result<Value, ApiError>) + Send + 'static) {
    bridge.spawn("list_tasks", vec![], done);
}
/// The entry for `id` in a `list_tasks` answer.
pub fn task_from_list(list: &Value, id: &str) -> Option<Value> {
    list.as_array()?
        .iter()
        .find(|t| t["id"].as_str() == Some(id))
        .cloned()
}
/// True once a task has stopped (done, error or cancelled).
pub fn task_ended(task: &Value) -> bool {
    task["state"].as_str().is_some_and(|s| s != "running")
}
/// The line under "Verify game files" while it runs: the task message, with its percentage when it has one.
pub fn verify_progress_line(event: &Value) -> String {
    let Some(message) = event["message"]
        .as_str()
        .map(str::trim)
        .filter(|m| !m.is_empty())
    else {
        return VERIFY_START.into();
    };
    match event["progress"].as_f64() {
        Some(p) => format!("{message} ({:.0}%)", (p * 100.0).clamp(0.0, 100.0)),
        None => message.into(),
    }
}
/// The one-line result once the check ends. A finished check shows the task's own summary
/// ("All 1234 files are fine"); a failed one shows its error. Always ends with a full stop.
pub fn verify_result_line(event: &Value) -> String {
    match event["state"].as_str() {
        Some("done") => sentence(event["message"].as_str(), "Game files checked."),
        Some("cancelled") => "The file check was cancelled.".into(),
        _ => sentence(event["error"].as_str(), "The file check failed."),
    }
}
fn sentence(text: Option<&str>, fallback: &str) -> String {
    let text = text.map(str::trim).unwrap_or("");
    if text.is_empty() {
        fallback.into()
    } else if text.ends_with(['.', '!', '?']) {
        text.into()
    } else {
        format!("{text}.")
    }
}
pub fn upload_instance_icon(
    bridge: &Bridge,
    id: &str,
    image: Value,
    done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn("upload_instance_icon", vec![json!(id), image], done);
}
pub fn delete_world(
    bridge: &Bridge,
    id: &str,
    folder: &str,
    done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn(
        "delete_world",
        vec![json!(id), json!(folder), json!("trash")],
        done,
    );
}
pub fn delete_screenshot(
    bridge: &Bridge,
    id: &str,
    shot_id: &str,
    done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn("delete_screenshot", vec![json!(id), json!(shot_id)], done);
}
pub fn update_server(
    bridge: &Bridge,
    id: &str,
    index: i64,
    name: &str,
    address: &str,
    done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn(
        "update_server",
        vec![json!(id), json!(index), json!(name), json!(address)],
        done,
    );
}
pub fn remove_server(
    bridge: &Bridge,
    id: &str,
    index: i64,
    done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn("remove_server", vec![json!(id), json!(index)], done);
}

pub fn instance_delete_info(
    bridge: &Bridge,
    id: &str,
    done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn("instance_delete_info", vec![json!(id)], done);
}
pub fn delete_instance_to_trash(
    bridge: &Bridge,
    id: &str,
    done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn("delete_instance", vec![json!(id), json!("trash")], done);
}

/// Start a world backup using the world folder key returned by `list_worlds`.
pub fn backup_world(
    bridge: &Bridge,
    id: &str,
    world_folder: &str,
    done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn("backup_world", vec![json!(id), json!(world_folder)], done);
}
pub fn create_instance_backup(
    bridge: &Bridge,
    id: &str,
    done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn("backup_instance", vec![json!(id)], done);
}
pub fn restore_backup(
    bridge: &Bridge,
    id: &str,
    backup_id: &str,
    done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn("restore_backup", vec![json!(id), json!(backup_id)], done);
}
/// The `world_backups` settings the Backups tab explains: whether a backup is made when the game closes,
/// and how many automatic backups are kept per world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BackupPolicy {
    pub auto_on_exit: bool,
    pub keep_auto: i64,
}

impl Default for BackupPolicy {
    fn default() -> Self {
        Self {
            auto_on_exit: true,
            keep_auto: 3,
        }
    }
}

impl BackupPolicy {
    /// Reads the group from `get_config`. Missing fields take the config defaults; the count stays in 1..=20.
    pub fn from_config(config: &Value) -> Self {
        let group = &config["world_backups"];
        let defaults = Self::default();
        Self {
            auto_on_exit: group["auto_on_exit"]
                .as_bool()
                .unwrap_or(defaults.auto_on_exit),
            keep_auto: group["keep_auto"]
                .as_i64()
                .unwrap_or(defaults.keep_auto)
                .clamp(1, 20),
        }
    }
}

/// The one-line hint at the top of the Backups tab.
pub fn backup_hint(policy: BackupPolicy) -> String {
    if policy.auto_on_exit {
        format!(
            "Worlds are backed up automatically when the game closes (last {} kept).",
            policy.keep_auto
        )
    } else {
        "Automatic backups are off. Worlds are only backed up when you choose Create backup.".into()
    }
}

/// Reads the backup settings on a worker. `None` when the config could not be read, so the hint stays hidden.
pub fn load_backup_policy(
    bridge: &Bridge,
    done: impl FnOnce(Option<BackupPolicy>) + Send + 'static,
) {
    bridge.spawn("get_config", vec![], move |result| {
        done(result.ok().map(|config| BackupPolicy::from_config(&config)));
    });
}

pub fn delete_backup(
    bridge: &Bridge,
    id: &str,
    backup_id: &str,
    done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn("delete_backup", vec![json!(id), json!(backup_id)], done);
}
pub fn add_server(
    bridge: &Bridge,
    id: &str,
    name: &str,
    address: &str,
    done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn(
        "add_server",
        vec![json!(id), json!(name), json!(address)],
        done,
    );
}
pub fn ping_servers(
    bridge: &Bridge,
    id: &str,
    done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn("ping_servers", vec![json!(id)], done);
}
pub fn save_screenshot(
    bridge: &Bridge,
    id: &str,
    shot_id: &str,
    done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn("save_screenshot_as", vec![json!(id), json!(shot_id)], done);
}
pub fn open_screenshots_folder(
    bridge: &Bridge,
    id: &str,
    done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn("open_screenshots_folder", vec![json!(id)], done);
}
pub fn open_backups_folder(
    bridge: &Bridge,
    id: &str,
    done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn("open_backups_folder", vec![json!(id)], done);
}
pub fn open_world_folder(
    bridge: &Bridge,
    id: &str,
    folder: &str,
    done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn("open_world_folder", vec![json!(id), json!(folder)], done);
}

#[cfg(test)]
mod tests {
    use super::*;
    fn timed(items: &[(&str, i64)]) -> Vec<Row> {
        items
            .iter()
            .map(|(title, timestamp)| Row {
                id: (*title).into(),
                title: (*title).into(),
                timestamp: *timestamp,
                ..Row::default()
            })
            .collect()
    }
    #[test]
    fn newest_sort_is_stable_on_ties() {
        let mut r = timed(&[("z", 1), ("a", 4), ("b", 4)]);
        sort_newest(&mut r);
        assert_eq!(
            r.iter().map(|x| x.title.as_str()).collect::<Vec<_>>(),
            ["a", "b", "z"]
        );
    }
    #[test]
    fn ignore_from_the_page_always_sends_a_reason() {
        // The page has no reason field; an empty reason is rejected by the engine.
        let args = ignore_args("inst", "jvm_xmx", "");
        assert_eq!(args[2], DEFAULT_IGNORE_REASON);
        assert_eq!(
            ignore_args("inst", "jvm_xmx", "   ")[2],
            DEFAULT_IGNORE_REASON
        );
        assert_eq!(ignore_args("inst", "jvm_xmx", " old mod ")[2], "old mod");
        assert_eq!(args[0], "inst");
        assert_eq!(args[1], "jvm_xmx");
    }
    #[test]
    fn backup_policy_reads_config_and_clamps_the_count() {
        assert_eq!(
            BackupPolicy::from_config(&json!({})),
            BackupPolicy::default()
        );
        let off = json!({"world_backups": {"auto_on_exit": false, "keep_auto": 7}});
        assert_eq!(
            BackupPolicy::from_config(&off),
            BackupPolicy {
                auto_on_exit: false,
                keep_auto: 7
            }
        );
        let wild = json!({"world_backups": {"keep_auto": 99}});
        assert_eq!(BackupPolicy::from_config(&wild).keep_auto, 20);
        let zero = json!({"world_backups": {"keep_auto": 0}});
        assert_eq!(BackupPolicy::from_config(&zero).keep_auto, 1);
    }
    #[test]
    fn backup_hint_follows_the_settings() {
        assert_eq!(
            backup_hint(BackupPolicy::default()),
            "Worlds are backed up automatically when the game closes (last 3 kept)."
        );
        let off = BackupPolicy {
            auto_on_exit: false,
            keep_auto: 3,
        };
        assert!(backup_hint(off).starts_with("Automatic backups are off."));
    }
    #[test]
    fn title_filter_ignores_case_and_outer_space() {
        let r = timed(&[("East Ridge", 1), ("Lake", 2)]);
        assert_eq!(filter_title(&r, " ridge ").len(), 1);
    }
    #[test]
    fn settings_formatters_handle_defaults() {
        assert_eq!(format_memory(6144), "6144 MB");
        assert_eq!(format_bytes(1_288_490_189), "1.2 GB");
        assert_eq!(format_dimensions(1280, 720), "1280 × 720");
        assert_eq!(format_dimensions(0, 0), "Default");
        let patch = settings_patch("  Northstar ", "6144", "", "", "1280", "720").unwrap();
        assert_eq!(patch["name"], "Northstar");
        assert_eq!(patch["memory_mb"], 6144);
        let blank = settings_patch("A", "4096", "", "", "", "").unwrap();
        assert_eq!(blank["width"], 0);
        assert_eq!(blank["height"], 0);
        assert!(!settings_need_confirmation("", ""));
        assert!(settings_need_confirmation("/custom/java", ""));
    }
    #[test]
    fn settings_patch_rejects_unparsable_memory_instead_of_defaulting() {
        assert!(settings_patch("A", "8 GB", "", "", "", "").is_err());
        assert!(settings_patch("A", "8192 MB", "", "", "", "").is_err());
        assert!(settings_patch("A", "", "", "", "", "").is_err());
        assert!(settings_patch("A", "4096", "", "", "wide", "").is_err());
    }
    #[test]
    fn relative_age_says_yesterday_for_one_day() {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs_f64();
        assert_eq!(format_relative_age(now - 90_000.0), "Yesterday");
        assert_eq!(format_relative_age(now - 3.0 * 86_400.0), "3 days ago");
    }
    #[test]
    fn ping_result_fills_motd_and_badge_only_on_a_mismatch() {
        let mut rows = vec![
            Row {
                id: "0".into(),
                detail: "mc.example.net".into(),
                ..Default::default()
            },
            Row {
                id: "1".into(),
                detail: "old.example.net".into(),
                ..Default::default()
            },
        ];
        let ping = json!({
            "0": {"ok": true, "latency_ms": 12, "online": 2, "max": 20, "version_ok": false,
                  "version_note": "Needs 1.21.4",
                  "motd_spans": [{"text": "Hi ", "color": "#FFAA00", "bold": true, "italic": false}, {"text": "there", "color": "#FFFFFF", "bold": false, "italic": true}]},
            "1": {"ok": false, "error": "Could not find that address.", "version_ok": true, "version_note": ""}
        });
        apply_server_pings(&mut rows, &ping);
        assert_eq!(
            rows[0].detail,
            "mc.example.net   /   12 ms   /   2/20 players"
        );
        assert_eq!(rows[0].badge, "Needs 1.21.4");
        assert_eq!(rows[0].motd.len(), 2);
        assert_eq!(
            rows[0].motd[0],
            MotdSpan {
                text: "Hi ".into(),
                color: "#FFAA00".into(),
                bold: true,
                italic: false
            }
        );
        assert!(rows[1].badge.is_empty() && rows[1].motd.is_empty());
        assert_eq!(
            rows[1].detail,
            "old.example.net   /   Could not find that address."
        );
    }
    #[test]
    fn server_address_drops_ping_suffix() {
        assert_eq!(
            server_address("play.example.net / 42 ms / 3/20 players"),
            "play.example.net"
        );
        assert_eq!(server_address("play.example.net"), "play.example.net");
    }
    #[test]
    fn java_options_put_automatic_first_and_skip_blanks() {
        let value = json!(["/usr/lib/jvm/java-21/bin/java", "", {"path": "/opt/java/bin/java"}]);
        assert_eq!(
            java_options(&value),
            [
                "Automatic",
                "/usr/lib/jvm/java-21/bin/java",
                "/opt/java/bin/java"
            ]
        );
        assert_eq!(java_options(&json!({"items": []})), ["Automatic"]);
    }
    #[test]
    fn verify_progress_shows_message_and_percentage() {
        let running =
            json!({"state": "running", "progress": 0.426, "message": "Downloading 3 files again"});
        assert_eq!(
            verify_progress_line(&running),
            "Downloading 3 files again (43%)"
        );
        let no_progress =
            json!({"state": "running", "progress": null, "message": "Unpacking native libraries"});
        assert_eq!(
            verify_progress_line(&no_progress),
            "Unpacking native libraries"
        );
        assert_eq!(
            verify_progress_line(&json!({"state": "running", "message": "  "})),
            VERIFY_START
        );
    }
    #[test]
    fn verify_result_uses_task_summary_or_error() {
        let fine = json!({"state": "done", "message": "All 1234 files are fine"});
        assert_eq!(verify_result_line(&fine), "All 1234 files are fine.");
        let repaired = json!({"state": "done", "message": "Checked 1234 files, repaired 3."});
        assert_eq!(
            verify_result_line(&repaired),
            "Checked 1234 files, repaired 3."
        );
        assert_eq!(
            verify_result_line(&json!({"state": "done", "message": ""})),
            "Game files checked."
        );
        let failed = json!({"state": "error", "error": "Stop the game first"});
        assert_eq!(verify_result_line(&failed), "Stop the game first.");
        assert_eq!(
            verify_result_line(&json!({"state": "error", "error": ""})),
            "The file check failed."
        );
        assert_eq!(
            verify_result_line(&json!({"state": "cancelled"})),
            "The file check was cancelled."
        );
    }
    #[test]
    fn task_lookup_and_end_state() {
        let list = json!([
            {"id": "a1", "state": "done"},
            {"id": "b2", "state": "running"}
        ]);
        assert_eq!(task_from_list(&list, "b2").unwrap()["state"], "running");
        assert!(task_from_list(&list, "zz").is_none());
        assert!(task_ended(&json!({"state": "done"})));
        assert!(task_ended(&json!({"state": "error"})));
        assert!(!task_ended(&json!({"state": "running"})));
    }
}
