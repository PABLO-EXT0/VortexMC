//! Controller and view model for instance save, diagnostics, and settings tabs.
use serde_json::{json, Value};
use vx_ui_bridge::{ApiError, Bridge};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Row {
    pub id: String,
    pub title: String,
    pub detail: String,
    pub timestamp: i64,
    // Thumbnail source: a file path, or a `bundled:` fixture key. Empty when the row has none.
    pub thumb: String,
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

/// Data fixture names are stable identifiers consumed by screenshot rendering.
pub fn screenshot_states() -> &'static [&'static str] {
    &[
        "default",
        "empty",
        "loading",
        "error",
        "31-northstar-worlds",
        "32-northstar-screenshots",
        "33-northstar-servers",
        "34-northstar-backups",
        "35-northstar-diagnostics",
        "36-northstar-settings",
        "50-northstar-ignored-warnings",
    ]
}

/// Screenshot-only fixtures. Production loading never calls this function.
pub fn fixture(state: &str) -> Option<TabData> {
    let mut data = TabData::default();
    match state {
        "loading" => {
            data.loading = true;
            return Some(data);
        }
        "error" => {
            data.error = Some("Could not load this instance data.".into());
            return Some(data);
        }
        "empty" => return Some(data),
        "31-northstar-worlds" => {
            data.rows = rows(&[
                ("Lake house", "12 min ago  /  Survival", "bundled:lakeside"),
                (
                    "East ridge",
                    "Yesterday  /  Survival",
                    "bundled:cherry-dusk",
                ),
                (
                    "The orchard",
                    "3 days ago  /  Survival",
                    "bundled:tropical-cove",
                ),
            ])
        }
        "32-northstar-screenshots" => {
            data.rows = rows(&[
                (
                    "Capture 128",
                    "12 min ago  /  1920 × 1080",
                    "bundled:lakeside",
                ),
                (
                    "Capture 127",
                    "Yesterday  /  1920 × 1080",
                    "bundled:cherry-dusk",
                ),
                (
                    "Capture 126",
                    "3 days ago  /  1920 × 1080",
                    "bundled:tropical-cove",
                ),
            ])
        }
        "33-northstar-servers" => {
            data.rows = rows(&[
                (
                    "Lake house SMP",
                    "12 min ago  /  Multiplayer",
                    "bundled:lakeside",
                ),
                (
                    "East ridge SMP",
                    "Yesterday  /  Multiplayer",
                    "bundled:cherry-dusk",
                ),
                (
                    "The orchard SMP",
                    "3 days ago  /  Multiplayer",
                    "bundled:tropical-cove",
                ),
            ])
        }
        "34-northstar-backups" => {
            data.rows = rows(&[
                (
                    "Lake house backup",
                    "12 min ago  /  1.2 GB",
                    "bundled:lakeside",
                ),
                (
                    "East ridge backup",
                    "Yesterday  /  1.2 GB",
                    "bundled:cherry-dusk",
                ),
                (
                    "The orchard backup",
                    "3 days ago  /  1.2 GB",
                    "bundled:tropical-cove",
                ),
            ])
        }
        "35-northstar-diagnostics" | "50-northstar-ignored-warnings" => {
            data.diagnostics.summary = "1 warning".into();
            data.diagnostics.findings = rows(&[(
                "Map Markers targets Minecraft 1.21.1",
                "Northstar runs 1.21.4. Keep this mod disabled until a compatible update is available.",
                "",
            )]);
            data.diagnostics.ignored = rows(&[(
                "Duplicate resource pack",
                "Two copies of Soft Leaves were found.",
                "",
            )]);
            data.diagnostics.last_check = "12 min ago".into();
        }
        "36-northstar-settings" => {
            data.settings = Settings {
                name: "Northstar".into(),
                memory_mb: 6144,
                java_path: String::new(),
                jvm_args: String::new(),
                width: 1280,
                height: 720,
            }
        }
        "default" => return Some(data),
        _ => return None,
    }
    Some(data)
}

/// Fixture rows: title, detail line and a `bundled:` thumbnail key (or "" for none).
fn rows(items: &[(&str, &str, &str)]) -> Vec<Row> {
    items
        .iter()
        .map(|(title, detail, thumb)| Row {
            id: (*title).into(),
            title: (*title).into(),
            detail: (*detail).into(),
            timestamp: 0,
            thumb: (*thumb).into(),
        })
        .collect()
}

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
                    "{} / {}",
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
                    "{} / {} × {}",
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
                    "{} / {}",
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
                .unwrap_or_default();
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
    let seconds = (now - epoch_seconds).max(0.0) as u64;
    if seconds < 60 {
        "Just now".into()
    } else if seconds < 3600 {
        format!("{} min ago", seconds / 60)
    } else if seconds < 86_400 {
        format!("{} hr ago", seconds / 3600)
    } else {
        format!("{} days ago", seconds / 86_400)
    }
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
            (Some(online), Some(max)) => format!(" / {online}/{max} players"),
            _ => String::new(),
        };
        row.detail = format!("{address} / {latency}{players}");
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
pub fn ignore_warning(
    bridge: &Bridge,
    id: &str,
    finding: &str,
    reason: &str,
    done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn(
        "ignore_health_issue",
        vec![
            json!(id),
            json!(finding),
            json!(reason.chars().take(200).collect::<String>()),
        ],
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
pub fn settings_patch(
    name: &str,
    memory: &str,
    java_path: &str,
    jvm_args: &str,
    width: &str,
    height: &str,
) -> Value {
    json!({
        "name": name.trim(),
        "memory_mb": memory.trim().parse::<i64>().unwrap_or(4096),
        "java_path": java_path.trim(),
        "jvm_args": jvm_args.trim(),
        "width": width.trim().parse::<i64>().unwrap_or(0),
        "height": height.trim().parse::<i64>().unwrap_or(0),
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
    detail.split(" / ").next().unwrap_or(detail).trim()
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
        let patch = settings_patch("  Northstar ", "6144", "", "", "1280", "720");
        assert_eq!(patch["name"], "Northstar");
        assert_eq!(patch["memory_mb"], 6144);
        assert!(!settings_need_confirmation("", ""));
        assert!(settings_need_confirmation("/custom/java", ""));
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
}
