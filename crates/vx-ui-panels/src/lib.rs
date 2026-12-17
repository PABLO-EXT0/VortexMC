//! View models and bridge actions for header and Home overlay panels.
//! Bridge callbacks run on worker threads; callers must use
//! `vx_ui_core::upgrade_in_event_loop` before changing Slint properties.

use serde_json::{json, Value};
use vx_ui_bridge::{ApiError, Bridge};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct NotificationRow {
    pub id: String,
    pub title: String,
    pub when: String,
    pub body: String,
    pub kind: String,
    pub tone: String,
    pub action: Value,
    pub unread: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct NotificationsView {
    pub rows: Vec<NotificationRow>,
    pub unread: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DownloadRow {
    pub group: String,
    pub title: String,
    pub state: String,
    pub message: String,
    pub resumable: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DownloadsView {
    /// Only interrupted, paused, or failed queue groups are exposed by list_downloads.
    pub stopped: Vec<DownloadRow>,
    pub resumable: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AccountRow {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub active: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AccountsView {
    pub rows: Vec<AccountRow>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct InstanceRow {
    pub id: String,
    pub name: String,
}

#[derive(Clone)]
pub struct PanelController {
    bridge: Bridge,
}

impl PanelController {
    pub fn new(bridge: Bridge) -> Self {
        Self { bridge }
    }

    pub fn load_notifications(
        &self,
        done: impl FnOnce(Result<NotificationsView, ApiError>) + Send + 'static,
    ) {
        self.bridge
            .spawn("list_notifications", vec![], move |result| {
                done(result.map(|v| notifications_view(&v)));
            });
    }

    pub fn load_downloads(
        &self,
        done: impl FnOnce(Result<DownloadsView, ApiError>) + Send + 'static,
    ) {
        self.bridge.spawn("list_downloads", vec![], move |result| {
            done(result.map(|v| downloads_view(&v)));
        });
    }

    pub fn load_accounts(
        &self,
        done: impl FnOnce(Result<AccountsView, ApiError>) + Send + 'static,
    ) {
        self.bridge.spawn("list_accounts", vec![], move |result| {
            done(result.map(|v| accounts_view(&v)));
        });
    }

    pub fn load_instances(
        &self,
        done: impl FnOnce(Result<Vec<InstanceRow>, ApiError>) + Send + 'static,
    ) {
        self.bridge.spawn("list_instances", vec![], move |result| {
            done(result.map(|v| instances_view(&v)));
        });
    }

    pub fn mark_all_read(&self, done: impl FnOnce(Result<Value, ApiError>) + Send + 'static) {
        self.bridge
            .spawn("mark_all_notifications_read", vec![], done);
    }

    pub fn mark_read(&self, id: &str, done: impl FnOnce(Result<Value, ApiError>) + Send + 'static) {
        self.bridge
            .spawn("mark_notification_read", vec![json!(id)], done);
    }

    pub fn dismiss_notification(
        &self,
        id: &str,
        done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
    ) {
        self.bridge
            .spawn("dismiss_notification", vec![json!(id)], done);
    }

    pub fn activate_account(
        &self,
        id: &str,
        done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
    ) {
        self.bridge
            .spawn("set_active_account", vec![json!(id)], done);
    }

    pub fn resume_downloads(&self, done: impl FnOnce(Result<Value, ApiError>) + Send + 'static) {
        self.bridge
            .spawn("resume_downloads", vec![Value::Null], done);
    }

    pub fn resume_download_group(
        &self,
        group: &str,
        done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
    ) {
        self.bridge
            .spawn("resume_downloads", vec![json!(group)], done);
    }

    pub fn dismiss_download_group(
        &self,
        group: &str,
        done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
    ) {
        self.bridge
            .spawn("dismiss_downloads", vec![json!(group)], done);
    }

    pub fn pause_download(
        &self,
        task_id: &str,
        done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
    ) {
        self.bridge
            .spawn("pause_download", vec![json!(task_id)], done);
    }

    pub fn check_for_updates(&self, done: impl FnOnce(Result<Value, ApiError>) + Send + 'static) {
        self.bridge.spawn("check_for_updates", vec![], done);
    }
}

pub fn notifications_view(data: &Value) -> NotificationsView {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0);
    let rows = data["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            let id = string(&item["id"]);
            let title = string(&item["title"]);
            if id.is_empty() || title.is_empty() {
                return None;
            }
            Some(NotificationRow {
                id,
                title,
                when: relative_time(item["time"].as_f64().unwrap_or(0.0), now),
                body: string(&item["body"]),
                kind: string(&item["kind"]),
                tone: string(&item["tone"]),
                action: item["action"].clone(),
                unread: item["read"] != true,
            })
        })
        .collect::<Vec<_>>();
    let unread = data["unread"]
        .as_u64()
        .unwrap_or_else(|| rows.iter().filter(|r| r.unread).count() as u64)
        as usize;
    NotificationsView { rows, unread }
}

pub fn notifications_view_at(data: &Value, now: f64) -> NotificationsView {
    let mut view = notifications_view(data);
    for (row, item) in view
        .rows
        .iter_mut()
        .zip(data["items"].as_array().into_iter().flatten())
    {
        row.when = relative_time(item["time"].as_f64().unwrap_or(0.0), now);
    }
    view
}

pub fn downloads_view(data: &Value) -> DownloadsView {
    let stopped = data["groups"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|g| {
            let group = string(&g["group"]);
            if group.is_empty() {
                return None;
            }
            let state = string(&g["state"]);
            let resumable = g["resumable"] == true;
            Some(DownloadRow {
                title: string(&g["name"]).if_empty_then(&group),
                group,
                message: match state.as_str() {
                    "paused" => "Paused".into(),
                    "interrupted" => "Interrupted".into(),
                    "error" => "Could not finish".into(),
                    _ => "Stopped".into(),
                },
                state,
                resumable,
            })
        })
        .collect();
    DownloadsView {
        stopped,
        resumable: data["resumable"].as_u64().unwrap_or(0) as usize,
    }
}

pub fn accounts_view(data: &Value) -> AccountsView {
    let active = string(&data["active"]);
    let rows = data["accounts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| {
            let id = string(&a["id"]);
            let name = string(&a["name"]);
            if id.is_empty() || name.is_empty() {
                return None;
            }
            Some(AccountRow {
                active: id == active,
                id,
                name,
                kind: string(&a["type"]),
            })
        })
        .collect();
    AccountsView { rows }
}

pub fn instances_view(data: &Value) -> Vec<InstanceRow> {
    data["instances"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|instance| {
            let id = string(&instance["id"]);
            let name = string(&instance["name"]);
            if id.is_empty() || name.is_empty() {
                return None;
            }
            Some(InstanceRow { id, name })
        })
        .collect()
}

/// Move worker results back to Slint before mutating component properties.
pub fn on_ui<T: slint::ComponentHandle + 'static>(
    weak: slint::Weak<T>,
    f: impl FnOnce(T) + 'static,
) {
    vx_ui_core::upgrade_in_event_loop(weak, f);
}

pub fn relative_time(timestamp: f64, now: f64) -> String {
    let seconds = (now - timestamp).max(0.0) as u64;
    if seconds < 60 {
        return "Just now".into();
    }
    let minutes = seconds / 60;
    if minutes < 60 {
        return format!("{minutes} min ago");
    }
    let hours = minutes / 60;
    if hours < 24 {
        return format!("{} hr ago", hours);
    }
    let days = hours / 24;
    if days == 1 {
        "Yesterday".into()
    } else if days < 7 {
        format!("{days} days ago")
    } else {
        format!(
            "{} week{} ago",
            days / 7,
            if days / 7 == 1 { "" } else { "s" }
        )
    }
}

pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut amount = bytes as f64;
    let mut unit = 0;
    while amount >= 1024.0 && unit < UNITS.len() - 1 {
        amount /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{amount:.1} {}", UNITS[unit])
    }
}

pub fn notification_icon(kind: &str) -> &'static str {
    match kind {
        "download" => "↓",
        "update" => "↻",
        "crash" => "!",
        "repair" => "⌁",
        "trash" => "▤",
        _ => "•",
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NotificationIntent {
    Analyze(String),
    Repair(String),
    ViewUpdate,
    OpenInstance(String),
    OpenWorldTrash,
}

pub fn notification_intent(action: &Value) -> Option<NotificationIntent> {
    let kind = action["type"].as_str()?;
    match kind {
        "analyze" => Some(NotificationIntent::Analyze(string(&action["instance_id"]))),
        "repair" => Some(NotificationIntent::Repair(string(&action["instance_id"]))),
        "view_update" => Some(NotificationIntent::ViewUpdate),
        "open_instance" => Some(NotificationIntent::OpenInstance(string(
            &action["instance_id"],
        ))),
        "open_world_trash" => Some(NotificationIntent::OpenWorldTrash),
        _ => None,
    }
}

pub fn screenshot_states() -> &'static [&'static str] {
    &[
        "default",
        "empty",
        "loading",
        "error",
        "04-choose-instance",
        "05-downloads",
        "06-notifications",
        "account",
        "settings",
        "refresh",
    ]
}

/// Deterministic view data intended only for screenshot capture, never wired into production bridge responses.
pub fn screenshot_fixture(state: &str) -> Option<Value> {
    let value = match state {
        "empty" => {
            json!({"notifications":{"items":[],"unread":0},"downloads":{"groups":[],"resumable":0},"accounts":{"accounts":[],"active":null}})
        }
        "loading" => json!({"loading":true}),
        "error" => json!({"error":"Could not load panel data"}),
        "default" | "04-choose-instance" | "05-downloads" | "06-notifications" | "account"
        | "settings" | "refresh" => json!({
            "notifications":{"unread":2,"items":[
                {"id":"n1","kind":"update","title":"Launcher update available","body":"A new version is ready","time":999880,"read":false,"tone":"info","action":{"type":"view_update"}},
                {"id":"n2","kind":"download","title":"Sodium finished downloading","body":"Ready to use","time":999160,"read":false,"tone":"success","action":null},
                {"id":"n3","kind":"download","title":"Better Adventures added","body":"Installed","time":913600,"read":true,"tone":"success","action":null}]},
            "fixture_now":1000000,
            "downloads":{"groups":[{"group":"mods","name":"Better Adventures","state":"paused","resumable":true}],"resumable":1},
            "download_screenshot_rows":[
                {"name":"Better Adventures","done":190840832,"total":272629760,"percent":70},
                {"name":"Complementary Shaders","done":4194304,"total":16777216,"percent":25},
                {"name":"Sodium","done":1258291,"total":1258291,"percent":100}],
            "accounts":{"active":"a1","accounts":[{"id":"a1","name":"Pablo","type":"microsoft"},{"id":"a2","name":"Mika","type":"elyby"}]},
            "instances":["Northstar","Cherry Grove","Better Adventures","Sky Factory","Winterhold","Create Workshop"]
        }),
        _ => return None,
    };
    Some(value)
}

fn string(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}

trait OrElseEmpty {
    fn if_empty_then(self, other: &str) -> String;
}
impl OrElseEmpty for String {
    fn if_empty_then(self, other: &str) -> String {
        if self.is_empty() {
            other.into()
        } else {
            self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notifications_ignore_malformed_items_and_preserve_unread_state() {
        let view = notifications_view_at(
            &json!({"unread":1,"items":[
                {"id":"a","title":"New update","kind":"update","time":940,"read":false},
                {"id":"b","title":"","time":900,"read":true}
            ]}),
            1000.0,
        );
        assert_eq!(view.unread, 1);
        assert_eq!(view.rows.len(), 1);
        assert_eq!(view.rows[0].when, "1 min ago");
        assert!(view.rows[0].unread);
    }

    #[test]
    fn relative_time_uses_readable_launcher_labels() {
        assert_eq!(relative_time(0.0, 60.0), "1 min ago");
        assert_eq!(relative_time(0.0, 86_400.0), "Yesterday");
        assert_eq!(relative_time(0.0, 604_800.0), "1 week ago");
    }

    #[test]
    fn stopped_downloads_are_not_mislabeled_as_live_progress() {
        let view = downloads_view(
            &json!({"groups":[{"group":"packs","name":"Northstar","state":"interrupted","resumable":true}],"resumable":1}),
        );
        assert_eq!(view.stopped[0].message, "Interrupted");
        assert!(view.stopped[0].resumable);
        assert_eq!(view.resumable, 1);
    }

    #[test]
    fn bytes_use_binary_units_and_trim_empty_account_lists() {
        assert_eq!(format_bytes(1_258_291), "1.2 MB");
        assert!(accounts_view(&json!({"accounts":[],"active":null}))
            .rows
            .is_empty());
    }

    #[test]
    fn picker_instances_keep_live_ids_and_names() {
        assert_eq!(
            instances_view(&json!({"instances":[{"id":"a","name":"Northstar"}]})),
            vec![InstanceRow {
                id: "a".into(),
                name: "Northstar".into()
            }]
        );
    }

    #[test]
    fn screenshot_states_have_fixture_data() {
        for state in screenshot_states() {
            assert!(screenshot_fixture(state).is_some(), "{state}");
        }
    }

    #[test]
    fn notification_actions_are_limited_to_backend_whitelisted_routes() {
        assert_eq!(
            notification_intent(&json!({"type":"view_update"})),
            Some(NotificationIntent::ViewUpdate)
        );
        assert_eq!(notification_intent(&json!({"type":"unknown"})), None);
    }
}
