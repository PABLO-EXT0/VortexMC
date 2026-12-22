//! Plain view data for the header panels, parsed from bridge JSON. No Slint types here; the
//! page glue maps these rows onto the `Panel*` structs in `ui/pages/panels/types.slint`.

use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct NotificationRow {
    pub id: String,
    pub title: String,
    pub when: String,
    pub body: String,
    pub kind: String,
    /// The small line above the title: "Download, Skyblock" (`notification_meta`).
    pub meta: String,
    /// Icon name from `ui/icons` (see `notification_icon_name`).
    pub icon: &'static str,
    pub tone: String,
    pub action: Value,
    /// Button text for the row's action, or empty when the row has no button (`notification_action_label`).
    pub action_label: &'static str,
    /// The instance an instance-bound action works on; empty when the action has none.
    pub instance_id: String,
    /// True for a "Keep newest" button, which runs its own call instead of the row's action.
    pub keep_newest: bool,
    pub unread: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct NotificationsView {
    pub rows: Vec<NotificationRow>,
    pub unread: usize,
}

/// A transfer that is running right now (`list_live_downloads`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LiveDownloadRow {
    pub id: String,
    pub title: String,
    pub icon: String,
    /// Whole percent when the task reports one; `None` while the size is still unknown.
    pub percent: Option<u8>,
    /// 0.0 to 1.0 for the progress bar.
    pub fraction: f32,
    /// "182 MB of 260 MB", or the task message when no byte counts exist.
    pub detail: String,
}

/// How many failed file names a group row names before it says "…".
const FAILED_NAMES_SHOWN: usize = 2;

/// A queue group that stopped (interrupted, paused or failed) and can be resumed or dismissed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StoppedGroup {
    pub group: String,
    pub title: String,
    pub message: String,
    pub resumable: bool,
    /// Failed files in this group. The backend lists at most 20 errors per group, so this stops at 20.
    pub failed_count: usize,
    /// Names of the first failed files, at most `FAILED_NAMES_SHOWN`.
    pub failed_names: Vec<String>,
    /// "3 files failed: a.jar, b.jar…" (`failed_summary`), or empty when nothing failed.
    pub failed_text: String,
}

/// One failed file from the downloads view's `errors` list (up to 20, across every group).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FailedFile {
    pub group: String,
    pub name: String,
    pub error: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DownloadsView {
    pub live: Vec<LiveDownloadRow>,
    pub stopped: Vec<StoppedGroup>,
    /// Number of groups `resume_downloads` can finish; drives the "Resume all" action.
    pub resumable: usize,
    /// Failed files across every group; drives the top-level "Retry failed" link.
    pub failed_count: usize,
    pub errors: Vec<FailedFile>,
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

pub fn now_secs() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

pub fn notifications_view(data: &Value) -> NotificationsView {
    notifications_view_at(data, now_secs())
}

pub fn notifications_view_at(data: &Value, now: f64) -> NotificationsView {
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
            let kind = string(&item["kind"]);
            let action_label = notification_action_label(&item["action"]);
            Some(NotificationRow {
                id,
                title,
                when: relative_time(item["time"].as_f64().unwrap_or(0.0), now),
                body: string(&item["body"]),
                meta: notification_meta(&kind, &string(&item["source"])),
                icon: notification_icon_name(&kind),
                kind,
                tone: string(&item["tone"]),
                keep_newest: action_label == "Keep newest",
                action_label,
                instance_id: string(&item["action"]["instance_id"]),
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

/// `live` is the `list_live_downloads` result, `stopped` the `list_downloads` result.
pub fn downloads_view(live: &Value, stopped: &Value) -> DownloadsView {
    let stopped_rows = stopped["groups"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|g| {
            let group = string(&g["group"]);
            if group.is_empty() {
                return None;
            }
            let state = string(&g["state"]);
            let message = match state.as_str() {
                "paused" => "Paused",
                "interrupted" => "Interrupted",
                "error" => "Could not finish",
                _ => "Stopped",
            };
            let errors = g["errors"].as_array().cloned().unwrap_or_default();
            let failed_names: Vec<String> = errors
                .iter()
                .take(FAILED_NAMES_SHOWN)
                .map(|e| string(&e["name"]))
                .collect();
            let failed_count = errors.len();
            Some(StoppedGroup {
                title: string(&g["name"]).if_empty_then(group.as_str()),
                group,
                message: message.into(),
                resumable: g["resumable"] == true,
                failed_text: failed_summary(failed_count, &failed_names),
                failed_count,
                failed_names,
            })
        })
        .collect();
    let errors = stopped["errors"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|e| FailedFile {
            group: string(&e["group"]),
            name: string(&e["name"]),
            error: string(&e["error"]),
        })
        .collect();
    DownloadsView {
        live: live_download_rows(live),
        stopped: stopped_rows,
        resumable: stopped["resumable"].as_u64().unwrap_or(0) as usize,
        failed_count: stopped["failed_count"].as_u64().unwrap_or(0) as usize,
        errors,
    }
}

/// "1 file failed: a.jar", "3 files failed: a.jar, b.jar…". The "…" appears when more files failed than
/// the names shown. Empty when nothing failed.
pub fn failed_summary(count: usize, names: &[String]) -> String {
    if count == 0 {
        return String::new();
    }
    let noun = if count == 1 { "file" } else { "files" };
    let shown: Vec<&str> = names
        .iter()
        .take(FAILED_NAMES_SHOWN)
        .map(String::as_str)
        .collect();
    if shown.is_empty() {
        return format!("{count} {noun} failed");
    }
    let more = if count > shown.len() { "…" } else { "" };
    format!("{count} {noun} failed: {}{more}", shown.join(", "))
}

pub fn live_download_rows(data: &Value) -> Vec<LiveDownloadRow> {
    data.as_array()
        .into_iter()
        .flatten()
        .filter_map(|task| {
            let id = string(&task["id"]);
            if id.is_empty() {
                return None;
            }
            let done = task["bytes_done"].as_u64();
            let total = task["bytes_total"].as_u64().filter(|t| *t > 0);
            let detail = match (done, total) {
                (Some(d), Some(t)) => format!("{} of {}", format_bytes(d), format_bytes(t)),
                (Some(d), None) => format_bytes(d),
                _ => string(&task["message"]),
            };
            let percent = task["percent"]
                .as_f64()
                .map(|p| p.round().clamp(0.0, 100.0) as u8);
            Some(LiveDownloadRow {
                title: string(&task["name"]).if_empty_then("Download"),
                icon: string(&task["icon"]),
                fraction: percent.map_or(0.0, |p| f32::from(p) / 100.0),
                percent,
                detail,
                id,
            })
        })
        .collect()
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

pub fn relative_time(timestamp: f64, now: f64) -> String {
    vx_ui_core::age::relative_age((now - timestamp).max(0.0) as u64)
}

/// Binary units; whole numbers print without a trailing ".0" ("4 MB", "1.2 MB").
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut amount = bytes as f64;
    let mut unit = 0;
    while amount >= 1024.0 && unit < UNITS.len() - 1 {
        amount /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        return format!("{bytes} B");
    }
    let text = format!("{amount:.1}");
    format!(
        "{} {}",
        text.strip_suffix(".0").unwrap_or(text.as_str()),
        UNITS[unit]
    )
}

pub fn account_label(name: &str, kind: &str) -> String {
    let provider = match kind {
        "microsoft" => "Microsoft",
        "elyby" => "Ely.by",
        "offline" => "Offline",
        other if !other.is_empty() => other,
        _ => "Account",
    };
    format!("{name} · {provider}")
}

pub fn update_status(data: &Value) -> String {
    match string(&data["state"]).as_str() {
        "available" => format!(
            "Version {} is ready",
            string(&data["latest"]).if_empty_then("update")
        ),
        "current" => "VortexMC is up to date".into(),
        "managed" => "Updates are managed by your package manager".into(),
        "unconfigured" => "Update checks are not configured".into(),
        "error" => string(&data["message"]).if_empty_then("Could not check for updates"),
        _ => "Update status has not been checked".into(),
    }
}

/// Icon names from `ui/icons` (Lucide set), one per notification kind.
pub fn notification_icon_name(kind: &str) -> &'static str {
    match kind {
        "download" => "download",
        "update" => "refresh-cw",
        "crash" => "triangle-exclamation-point",
        "repair" => "wrench",
        "trash" => "trash",
        "duplicate" => "copy",
        _ => "bell",
    }
}

/// The word for a notification's kind in its meta line. An unknown kind shows its own name, capitalised.
pub fn notification_kind_word(kind: &str) -> String {
    match kind {
        "download" => "Download".into(),
        "update" => "Update".into(),
        "crash" => "Crash".into(),
        "repair" => "Repair".into(),
        "trash" => "Trash".into(),
        "duplicate" => "Duplicate mods".into(),
        other => {
            let mut chars = other.chars();
            chars
                .next()
                .map(|c| c.to_uppercase().chain(chars).collect())
                .unwrap_or_default()
        }
    }
}

/// "Download, Skyblock": the kind and the instance or source. Without a source there is no comma.
pub fn notification_meta(kind: &str, source: &str) -> String {
    let word = notification_kind_word(kind);
    match (word.is_empty(), source.is_empty()) {
        (_, true) => word,
        (true, false) => source.to_string(),
        (false, false) => format!("{word}, {source}"),
    }
}

/// The button text for a notification action, or "" when the action has no button in the panel.
pub fn notification_action_label(action: &Value) -> &'static str {
    match action["type"].as_str() {
        Some("analyze") => "See what went wrong",
        Some("repair") => "Open repair",
        Some("view_update") => "View update",
        Some("open_instance") => "Open instance",
        Some("open_world_trash") => "Open trash",
        Some("keep_newest") if !string(&action["instance_id"]).is_empty() => "Keep newest",
        _ => "",
    }
}

/// The line shown under the notifications after "Keep newest": the bridge's message, or a plain fallback.
pub fn keep_newest_notice(result: &Value) -> String {
    string(&result["message"]).if_empty_then("Older copies were moved to the trash.")
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NotificationIntent {
    Analyze(String),
    Repair(String),
    ViewUpdate,
    OpenInstance(String),
    OpenWorldTrash,
    KeepNewest(String),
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
        "keep_newest" => {
            let instance_id = string(&action["instance_id"]);
            (!instance_id.is_empty()).then_some(NotificationIntent::KeepNewest(instance_id))
        }
        _ => None,
    }
}

pub(crate) fn string(v: &Value) -> String {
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
    use serde_json::json;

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
        assert_eq!(view.rows[0].icon, "refresh-cw");
        assert!(view.rows[0].unread);
    }

    #[test]
    fn notification_timestamps_stay_attached_after_malformed_rows_are_filtered() {
        let view = notifications_view_at(
            &json!({"items":[
                {"id":"bad","title":""},
                {"id":"good","title":"Ready","time":940}
            ]}),
            1000.0,
        );
        assert_eq!(view.rows.len(), 1);
        assert_eq!(view.rows[0].id, "good");
        assert_eq!(view.rows[0].when, "1 min ago");
    }

    #[test]
    fn relative_time_uses_readable_launcher_labels() {
        assert_eq!(relative_time(0.0, 60.0), "1 min ago");
        assert_eq!(relative_time(0.0, 7_200.0), "2 hr ago");
        assert_eq!(relative_time(0.0, 86_400.0), "Yesterday");
        assert_eq!(relative_time(0.0, 604_800.0), "1 week ago");
        assert_eq!(relative_time(0.0, 1_209_600.0), "2 weeks ago");
    }

    #[test]
    fn stopped_downloads_are_not_mislabeled_as_live_progress() {
        let view = downloads_view(
            &json!([]),
            &json!({"groups":[{"group":"packs","name":"Northstar","state":"interrupted","resumable":true}],"resumable":1}),
        );
        assert!(view.live.is_empty());
        assert_eq!(view.stopped[0].message, "Interrupted");
        assert_eq!(view.stopped[0].title, "Northstar");
        assert!(view.stopped[0].resumable);
        assert_eq!(view.resumable, 1);
        assert_eq!(view.failed_count, 0);
        assert_eq!(view.stopped[0].failed_count, 0);
        assert_eq!(view.stopped[0].failed_text, "");
    }

    #[test]
    fn stopped_groups_count_failed_files_and_name_the_first_few() {
        let view = downloads_view(
            &json!([]),
            &json!({
                "groups": [
                    {"group":"packs","name":"Northstar","state":"error","resumable":false,
                     "errors":[
                        {"name":"a.jar","error":"404"},
                        {"name":"b.jar","error":"timeout"},
                        {"name":"c.jar","error":"404"}
                     ]},
                    {"group":"maps","name":"","state":"paused","resumable":true,"errors":[]}
                ],
                "resumable":1,
                "failed_count":3,
                "errors":[
                    {"group":"packs","name":"a.jar","error":"404"},
                    {"group":"packs","name":"b.jar","error":"timeout"},
                    {"group":"packs","name":"c.jar","error":"404"}
                ]
            }),
        );
        assert_eq!(view.failed_count, 3);
        assert_eq!(view.errors.len(), 3);
        assert_eq!(
            view.errors[1],
            FailedFile {
                group: "packs".into(),
                name: "b.jar".into(),
                error: "timeout".into()
            }
        );
        let packs = &view.stopped[0];
        assert_eq!(packs.message, "Could not finish");
        assert_eq!(packs.failed_count, 3);
        assert_eq!(packs.failed_names, vec!["a.jar", "b.jar"]);
        assert_eq!(packs.failed_text, "3 files failed: a.jar, b.jar…");
        assert!(!packs.resumable);
        assert_eq!(view.stopped[1].title, "maps");
        assert_eq!(view.stopped[1].failed_count, 0);
        assert_eq!(view.stopped[1].failed_text, "");
    }

    #[test]
    fn failed_summary_reads_as_a_plain_sentence() {
        let names = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(failed_summary(0, &[]), "");
        assert_eq!(
            failed_summary(1, &names(&["a.jar"])),
            "1 file failed: a.jar"
        );
        assert_eq!(
            failed_summary(2, &names(&["a.jar", "b.jar"])),
            "2 files failed: a.jar, b.jar"
        );
        assert_eq!(
            failed_summary(3, &names(&["a.jar", "b.jar", "c.jar"])),
            "3 files failed: a.jar, b.jar…"
        );
        assert_eq!(failed_summary(4, &[]), "4 files failed");
    }

    #[test]
    fn live_downloads_use_byte_counts_and_percent_from_the_backend() {
        let rows = live_download_rows(&json!([
            {"id":"a","name":"Better Adventures","icon":"mod","percent":70.0,
             "bytes_done":190840832,"bytes_total":272629760,"message":"ignored"},
            {"id":"b","name":"","percent":null,"bytes_done":4096,"bytes_total":0},
            {"id":"","name":"Dropped"}
        ]));
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].detail, "182 MB of 260 MB");
        assert_eq!(rows[0].percent, Some(70));
        assert!((rows[0].fraction - 0.7).abs() < 0.001);
        assert_eq!(rows[1].title, "Download");
        assert_eq!(rows[1].percent, None);
        assert_eq!(rows[1].detail, "4 KB");
    }

    #[test]
    fn bytes_use_binary_units_and_trim_empty_account_lists() {
        assert_eq!(format_bytes(1_258_291), "1.2 MB");
        assert_eq!(format_bytes(4_194_304), "4 MB");
        assert_eq!(account_label("Pablo", "microsoft"), "Pablo · Microsoft");
        assert!(accounts_view(&json!({"accounts":[],"active":null}))
            .rows
            .is_empty());
    }

    #[test]
    fn updater_result_states_are_presented_without_treating_errors_as_success() {
        assert_eq!(
            update_status(&json!({"state":"current"})),
            "VortexMC is up to date"
        );
        assert_eq!(
            update_status(&json!({"state":"error","message":"offline"})),
            "offline"
        );
    }

    #[test]
    fn notification_actions_are_limited_to_backend_whitelisted_routes() {
        assert_eq!(
            notification_intent(&json!({"type":"view_update"})),
            Some(NotificationIntent::ViewUpdate)
        );
        assert_eq!(notification_intent(&json!({"type":"unknown"})), None);
    }

    #[test]
    fn keep_newest_rows_get_a_button_bound_to_their_instance() {
        let view = notifications_view_at(
            &json!({"items":[
                {"id":"d","title":"Duplicate mods found","kind":"duplicate","time":990,"read":false,
                 "action":{"type":"keep_newest","instance_id":"north"}},
                {"id":"u","title":"Update","kind":"update","time":990,"read":false,
                 "action":{"type":"view_update"}},
                {"id":"x","title":"Bad","kind":"duplicate","time":990,"read":false,
                 "action":{"type":"keep_newest"}}
            ]}),
            1000.0,
        );
        assert_eq!(view.rows[0].icon, "copy");
        assert_eq!(view.rows[0].action_label, "Keep newest");
        assert_eq!(view.rows[0].instance_id, "north");
        assert_eq!(view.rows[1].action_label, "View update");
        assert_eq!(view.rows[2].action_label, "");
        assert_eq!(
            notification_intent(&view.rows[0].action),
            Some(NotificationIntent::KeepNewest("north".into()))
        );
        assert_eq!(notification_intent(&view.rows[2].action), None);
    }

    #[test]
    fn every_action_has_its_panel_button_label() {
        let label = |t: &str| notification_action_label(&json!({"type": t, "instance_id": "n"}));
        assert_eq!(label("analyze"), "See what went wrong");
        assert_eq!(label("repair"), "Open repair");
        assert_eq!(label("view_update"), "View update");
        assert_eq!(label("open_instance"), "Open instance");
        assert_eq!(label("open_world_trash"), "Open trash");
        assert_eq!(label("keep_newest"), "Keep newest");
        assert_eq!(label("unknown"), "");
        assert_eq!(notification_action_label(&Value::Null), "");
    }

    #[test]
    fn meta_line_names_the_kind_and_the_source() {
        assert_eq!(
            notification_meta("download", "Skyblock"),
            "Download, Skyblock"
        );
        assert_eq!(notification_meta("download", ""), "Download");
        assert_eq!(
            notification_meta("duplicate", "Skyblock"),
            "Duplicate mods, Skyblock"
        );
        assert_eq!(notification_meta("news", "Skyblock"), "News, Skyblock");
        assert_eq!(notification_meta("", "Skyblock"), "Skyblock");
        let view = notifications_view_at(
            &json!({"items":[
                {"id":"a","title":"Done","kind":"download","source":"Skyblock","time":990,"read":false},
                {"id":"b","title":"Done","kind":"trash","time":990,"read":false}
            ]}),
            1000.0,
        );
        assert_eq!(view.rows[0].meta, "Download, Skyblock");
        assert_eq!(view.rows[1].meta, "Trash");
    }

    #[test]
    fn keep_newest_notice_uses_the_bridge_message() {
        assert_eq!(
            keep_newest_notice(&json!({"removed":2,"message":"Removed 2 older copies."})),
            "Removed 2 older copies."
        );
        assert_eq!(
            keep_newest_notice(&json!({})),
            "Older copies were moved to the trash."
        );
    }
}
