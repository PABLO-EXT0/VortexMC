//! Plain values for the Settings sections. Each function takes bridge JSON and returns the text,
//! numbers or rows a page shows, so the Slint side never parses data and the rules stay testable.
use crate::StorageReport;
use serde_json::Value;

/// Values a stepped setting moves through; a step moves one value and stops at either end.
pub const PARALLEL_DOWNLOADS: &[i64] = &[1, 2, 3, 4, 6, 8, 12, 16, 24, 32];
pub const TRASH_DAYS: &[i64] = &[1, 3, 7, 14, 30, 60, 90];
pub const TRASH_MB: &[i64] = &[256, 512, 1024, 2048, 5120, 10240, 20480, 51200, 102400];
/// Automatic world backups kept per world: the config allows 1 to 20.
pub const AUTO_BACKUPS: &[i64] = &[
    1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20,
];

/// The ladder a stepped setting key moves through, or None for keys that are not stepped.
pub fn ladder_for(key: &str) -> Option<&'static [i64]> {
    match key {
        "downloads.max_parallel" => Some(PARALLEL_DOWNLOADS),
        "trash.keep_days" => Some(TRASH_DAYS),
        "trash.max_mb" => Some(TRASH_MB),
        "world_backups.keep_auto" => Some(AUTO_BACKUPS),
        _ => None,
    }
}

/// The value after `current` on `ladder` in `direction` (1 or -1). Stops at the first and last step:
/// a retention or limit never jumps from its largest value to its smallest.
/// A value that is not on the ladder moves from the closest step below it.
pub fn next_step(ladder: &[i64], current: i64, direction: i64) -> i64 {
    let len = ladder.len() as i64;
    if len == 0 {
        return current;
    }
    let target = match ladder.iter().position(|v| *v == current) {
        Some(index) => index as i64 + direction.signum(),
        // Off the ladder: up goes to the first step above, down to the last step below.
        None => {
            let at_or_below = ladder.iter().filter(|v| **v <= current).count() as i64 - 1;
            if direction > 0 {
                at_or_below + 1
            } else {
                at_or_below
            }
        }
    };
    ladder[target.clamp(0, len - 1) as usize]
}

pub fn days_label(days: i64) -> String {
    if days == 1 {
        "1 day".into()
    } else {
        format!("{days} days")
    }
}

/// Megabytes as the Storage page shows them: "256 MB", "5 GB".
pub fn mb_label(mb: i64) -> String {
    if mb >= 1024 && mb % 1024 == 0 {
        format!("{} GB", mb / 1024)
    } else if mb >= 1024 {
        format!("{:.1} GB", mb as f64 / 1024.0)
    } else {
        format!("{mb} MB")
    }
}

/// Share of the disk that VortexMC uses, 0 to 100, for the Storage bar.
pub fn storage_fill_percent(report: &StorageReport) -> f32 {
    let used = report.total as f64;
    let free = report.free.unwrap_or(0) as f64;
    if used + free <= 0.0 {
        return 0.0;
    }
    (used / (used + free) * 100.0) as f32
}

/// The Downloads and Storage numbers in the form the Slint page stores them.
pub fn trash_days_text(config: &Value) -> String {
    days_label(config["trash"]["keep_days"].as_i64().unwrap_or(30))
}

pub fn trash_limit_text(config: &Value) -> String {
    mb_label(config["trash"]["max_mb"].as_i64().unwrap_or(5120))
}

/// The automatic backup count the Storage page shows, e.g. "3".
pub fn keep_auto_text(config: &Value) -> String {
    config["world_backups"]["keep_auto"]
        .as_i64()
        .unwrap_or(3)
        .to_string()
}

/// Whether the Storage page's backup toggle is on. The config default is on.
pub fn auto_backups_on(config: &Value) -> bool {
    config["world_backups"]["auto_on_exit"]
        .as_bool()
        .unwrap_or(true)
}

pub fn parallel_text(config: &Value) -> String {
    config["downloads"]["max_parallel"]
        .as_i64()
        .unwrap_or(8)
        .to_string()
}

/// One row of the Disk usage bar and legend.
#[derive(Clone, Debug, PartialEq)]
pub struct UsageRow {
    pub label: &'static str,
    pub size: String,
    pub fill: f32,
}

/// Rows in the mockup's order. The bar fills are shares of the rows shown, so they add to one.
/// Categories the bridge does not report show as "—" with no fill.
pub fn usage_rows(report: &StorageReport) -> Vec<UsageRow> {
    let size = |keys: &[&str]| -> Option<u64> {
        let found: Vec<u64> = report
            .categories
            .iter()
            .filter(|c| keys.contains(&c.key.as_str()))
            .map(|c| c.bytes)
            .collect();
        (!found.is_empty()).then(|| found.iter().sum())
    };
    let rows: [(&str, Option<u64>); 6] = [
        ("Instances", size(&["instances"])),
        ("Worlds", size(&["worlds"])),
        ("Java runtimes", size(&["runtimes"])),
        ("Backups", size(&["backups"])),
        ("Screenshots", size(&["screenshots"])),
        ("Trash", size(&["trash", "world_trash"])),
    ];
    let total: u64 = rows.iter().filter_map(|(_, b)| *b).sum();
    rows.into_iter()
        .map(|(label, bytes)| match bytes {
            Some(bytes) => UsageRow {
                label,
                size: StorageReport::format_bytes(bytes),
                fill: if total == 0 {
                    0.0
                } else {
                    bytes as f32 / total as f32
                },
            },
            None => UsageRow {
                label,
                size: "—".into(),
                fill: 0.0,
            },
        })
        .collect()
}

/// A detected or managed Java runtime, one row on the Java page.
#[derive(Clone, Debug, PartialEq)]
pub struct JavaRow {
    pub id: String,
    pub name: String,
    pub subtitle: String,
}

pub fn java_rows(runtimes: &[Value]) -> Vec<JavaRow> {
    runtimes
        .iter()
        .map(|rt| {
            let major = rt["major"].as_i64();
            let name = match major {
                Some(m) => format!("OpenJDK {m}"),
                None => "OpenJDK".into(),
            };
            let origin = if rt["managed"].as_bool().unwrap_or(false) {
                "Launcher"
            } else {
                "System"
            };
            let arch = rt["arch"].as_str().filter(|a| !a.is_empty());
            let subtitle = match arch {
                Some(a) => format!("{origin}  /  {a}"),
                None => origin.into(),
            };
            let id = rt["id"]
                .as_str()
                .or_else(|| rt["path"].as_str())
                .unwrap_or("")
                .to_owned();
            JavaRow { id, name, subtitle }
        })
        .collect()
}

/// Readable label for an audit action, such as "clear_audit" -> "Clear audit".
pub fn audit_label(row: &Value) -> String {
    let action = row["action"]
        .as_str()
        .or_else(|| row["event"].as_str())
        .unwrap_or("event")
        .replace('_', " ");
    let mut chars = action.chars();
    let mut label: String = chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default();
    if let Some(name) = row["name"].as_str().filter(|n| !n.is_empty()) {
        label.push(' ');
        label.push_str(name);
    }
    label
}

/// Distinct labels for the audit filter menu, sorted, after "All events".
pub fn audit_kinds(events: &[Value]) -> Vec<String> {
    let mut kinds: Vec<String> = events.iter().map(audit_label).collect();
    kinds.sort();
    kinds.dedup();
    kinds
}

#[derive(Clone, Debug, PartialEq)]
pub struct AuditRow {
    pub event: String,
    pub time: String,
}

/// Events matching the search text (substring, any case) and the chosen kind ("" or "All events" for all).
pub fn audit_rows(events: &[Value], query: &str, kind: &str, now: f64) -> Vec<AuditRow> {
    let query = query.trim().to_lowercase();
    let kind = kind.trim();
    let all = kind.is_empty() || kind == "All events";
    events
        .iter()
        .filter_map(|row| {
            let event = audit_label(row);
            let matches_query = query.is_empty() || event.to_lowercase().contains(&query);
            (matches_query && (all || event == kind)).then(|| AuditRow {
                time: relative_time(row["t"].as_f64().unwrap_or(0.0), now),
                event,
            })
        })
        .collect()
}

/// "12 min ago", "3 hr ago", "Yesterday", "3 days ago", "2 weeks ago".
pub fn relative_time(then: f64, now: f64) -> String {
    if then <= 0.0 {
        return String::new();
    }
    vx_ui_core::age::relative_age((now - then).max(0.0) as u64)
}

/// What the Updates page shows for the updater's last state.
#[derive(Clone, Debug, PartialEq)]
pub struct UpdateView {
    /// Shown with the green check when true.
    pub ok: bool,
    /// Shown in the error colour and with the retry hint when true.
    pub error: bool,
    pub status: String,
    pub last_checked: String,
}

pub fn update_view(status: &Value, now: f64) -> UpdateView {
    let state = status["state"].as_str().unwrap_or("none");
    let message = status["message"].as_str().unwrap_or("").to_owned();
    let latest = status["latest"].as_str().unwrap_or("").to_owned();
    let (ok, error, text) = match state {
        "current" => (true, false, "VortexMC is up to date".to_owned()),
        "available" => (false, false, format!("VortexMC {latest} is available")),
        "error" if message.is_empty() => (false, true, "Could not check for updates".to_owned()),
        "error" => (
            false,
            true,
            format!("Could not check for updates: {message}"),
        ),
        "loading" => (false, false, "Checking for updates…".to_owned()),
        _ if !message.is_empty() => (false, false, message),
        _ => (false, false, "Updates are not checked yet".to_owned()),
    };
    let last_checked = match status["checked_at"].as_f64() {
        Some(t) => clock_label(t, now),
        None => "Never".into(),
    };
    UpdateView {
        ok,
        error,
        status: text,
        last_checked,
    }
}

/// "Today, 16:42" for the current UTC day, otherwise "Dec 14, 09:05".
fn clock_label(then: f64, now: f64) -> String {
    let (y, m, d, hh, mm) = utc_parts(then);
    let (ny, nm, nd, _, _) = utc_parts(now);
    if (y, m, d) == (ny, nm, nd) {
        format!("Today, {hh:02}:{mm:02}")
    } else {
        const MONTHS: [&str; 12] = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ];
        format!("{} {d}, {hh:02}:{mm:02}", MONTHS[(m - 1) as usize])
    }
}

/// Civil date and time (UTC) from Unix seconds (Howard Hinnant's days-from-civil inverse).
fn utc_parts(secs: f64) -> (i64, i64, i64, i64, i64) {
    let s = secs.max(0.0) as i64;
    let days = s.div_euclid(86_400);
    let rem = s.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d, rem / 3600, rem % 3600 / 60)
}

/// "Linux   /   x86_64", "Windows   /   x86_64", "macOS   /   aarch64" for the machine this build runs on (spaced like the mockup).
pub fn platform_label() -> String {
    let os = match std::env::consts::OS {
        "linux" => "Linux",
        "windows" => "Windows",
        "macos" => "macOS",
        other => other,
    };
    format!("{os}   /   {}", std::env::consts::ARCH)
}

/// Whether the Security page shows "All protections active".
pub fn protections_active(security: &Value) -> bool {
    security["worst"].as_str() == Some("ok")
}

/// The line the Settings page shows after an action, and whether it reports a failure.
#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    pub text: String,
    pub error: bool,
}

/// The result of a page action in words. Actions whose answer is shown elsewhere (or is not a result) give None.
pub fn action_notice(action: &str, result: &Value) -> Option<Notice> {
    let text = match action {
        "get_security_status" => {
            let items = result["items"].as_array()?;
            let attention: Vec<&str> = items
                .iter()
                .filter(|item| item["state"] != "ok")
                .filter_map(|item| item["label"].as_str())
                .collect();
            if attention.is_empty() {
                format!("All {} protection checks pass.", items.len())
            } else {
                format!(
                    "{} of {} checks need attention: {}.",
                    attention.len(),
                    items.len(),
                    attention.join(", ")
                )
            }
        }
        "open_trash" => {
            let items = result["items"].as_array().map_or(0, Vec::len);
            match items {
                0 => "The trash is empty.".to_owned(),
                1 => "1 item is in the trash.".to_owned(),
                n => format!("{n} items are in the trash."),
            }
        }
        "export_diagnostics" => format!(
            "Saved {} to the exports folder.",
            result["name"].as_str().unwrap_or("the diagnostics")
        ),
        "get_release_notes" if result.is_null() => "No release notes for this version.".into(),
        "get_release_notes" => format!(
            "Release notes for {}: {} sections.",
            result["version"].as_str().unwrap_or("this version"),
            result["sections"].as_array().map_or(0, Vec::len)
        ),
        _ => return None,
    };
    Some(Notice { text, error: false })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::StorageCategory;
    use serde_json::json;

    #[test]
    fn automatic_backup_count_steps_through_one_to_twenty_and_stops_at_the_ends() {
        let ladder = ladder_for("world_backups.keep_auto").unwrap();
        assert_eq!(ladder.first(), Some(&1));
        assert_eq!(ladder.last(), Some(&20));
        assert_eq!(next_step(ladder, 3, 1), 4);
        assert_eq!(next_step(ladder, 20, 1), 20);
        assert_eq!(next_step(ladder, 1, -1), 1);
    }

    #[test]
    fn automatic_backup_text_and_toggle_read_the_config_defaults() {
        assert_eq!(keep_auto_text(&json!({})), "3");
        assert_eq!(
            keep_auto_text(&json!({"world_backups": {"keep_auto": 12}})),
            "12"
        );
        assert!(auto_backups_on(&json!({})));
        assert!(!auto_backups_on(
            &json!({"world_backups": {"auto_on_exit": false}})
        ));
    }

    fn cat(key: &str, bytes: u64) -> StorageCategory {
        StorageCategory {
            key: key.into(),
            bytes,
            exact: true,
        }
    }

    #[test]
    fn stepping_stops_at_both_ends_and_snaps_off_ladder_values() {
        assert_eq!(next_step(TRASH_DAYS, 30, 1), 60);
        // one click at the top must not jump to the bottom of the ladder (BE-SHELL-06)
        assert_eq!(next_step(TRASH_DAYS, 90, 1), 90);
        assert_eq!(next_step(TRASH_DAYS, 1, -1), 1);
        assert_eq!(next_step(TRASH_MB, 102400, 1), 102400);
        assert_eq!(next_step(TRASH_MB, 256, -1), 256);
        // 20 is between 14 and 30, so the next step up is 30 and down is 14
        assert_eq!(next_step(TRASH_DAYS, 20, 1), 30);
        assert_eq!(next_step(TRASH_DAYS, 20, -1), 14);
        assert_eq!(next_step(&[], 5, 1), 5);
        assert_eq!(next_step(TRASH_DAYS, 200, -1), 90);
    }

    #[test]
    fn labels_match_the_mockup_copy() {
        assert_eq!(days_label(30), "30 days");
        assert_eq!(days_label(1), "1 day");
        assert_eq!(mb_label(5120), "5 GB");
        assert_eq!(mb_label(256), "256 MB");
        assert_eq!(mb_label(1536), "1.5 GB");
    }

    #[test]
    fn storage_fill_is_the_used_share_of_the_disk() {
        let report = StorageReport {
            total: 72_400_000_000,
            free: Some(286_000_000_000),
            ..Default::default()
        };
        let fill = storage_fill_percent(&report);
        assert!((fill - 20.2).abs() < 0.1, "{fill}");
        assert_eq!(storage_fill_percent(&StorageReport::default()), 0.0);
    }

    #[test]
    fn usage_rows_are_ordered_and_fills_add_to_one() {
        let report = StorageReport {
            categories: vec![
                cat("instances", 50),
                cat("worlds", 20),
                cat("runtimes", 10),
                cat("trash", 5),
                cat("world_trash", 5),
                cat("backups", 10),
            ],
            ..Default::default()
        };
        let rows = usage_rows(&report);
        let labels: Vec<_> = rows.iter().map(|r| r.label).collect();
        assert_eq!(
            labels,
            [
                "Instances",
                "Worlds",
                "Java runtimes",
                "Backups",
                "Screenshots",
                "Trash"
            ]
        );
        assert_eq!(rows[4].size, "—");
        assert_eq!(rows[5].size, "10 B");
        let sum: f32 = rows.iter().map(|r| r.fill).sum();
        assert!((sum - 1.0).abs() < 1e-6, "{sum}");
        assert!((rows[0].fill - 0.5).abs() < 1e-6);
    }

    #[test]
    fn java_rows_name_the_major_and_origin() {
        let rows = java_rows(&[
            json!({"path": "/opt/j21", "major": 21, "arch": "x86_64", "managed": true}),
            json!({"path": "/usr/lib/j17", "major": 17, "arch": "x86_64", "managed": false}),
        ]);
        assert_eq!(rows[0].name, "OpenJDK 21");
        assert_eq!(rows[0].subtitle, "Launcher  /  x86_64");
        assert_eq!(rows[0].id, "/opt/j21");
        assert_eq!(rows[1].subtitle, "System  /  x86_64");
    }

    #[test]
    fn audit_rows_filter_by_substring_and_kind() {
        let now = 1_000_000.0;
        let events = vec![
            json!({"action": "launch", "name": "Northstar", "t": now - 720.0}),
            json!({"action": "clear_audit", "t": now - 90_000.0}),
            json!({"action": "set_config", "t": now - 3.0 * 86_400.0}),
        ];
        let all = audit_rows(&events, "", "", now);
        assert_eq!(all.len(), 3);
        assert_eq!(all[0].event, "Launch Northstar");
        assert_eq!(all[0].time, "12 min ago");
        assert_eq!(all[1].time, "Yesterday");
        assert_eq!(all[2].time, "3 days ago");
        // substring, not exact match: "north" finds "Launch Northstar"
        assert_eq!(audit_rows(&events, "north", "", now).len(), 1);
        assert_eq!(audit_rows(&events, "AUDIT", "", now).len(), 1);
        assert_eq!(audit_rows(&events, "", "Set config", now).len(), 1);
        assert!(audit_rows(&events, "missing", "", now).is_empty());
        assert_eq!(audit_kinds(&events).len(), 3);
    }

    #[test]
    fn update_view_maps_each_updater_state() {
        let now = 1_765_000_000.0;
        let current = update_view(&json!({"state": "current", "checked_at": now - 60.0}), now);
        assert!(current.ok);
        assert_eq!(current.status, "VortexMC is up to date");
        assert!(current.last_checked.starts_with("Today, "));
        let failed = update_view(&json!({"state": "error"}), now);
        assert!(failed.error);
        assert_eq!(failed.last_checked, "Never");
        let unset = update_view(
            &json!({"state": "unconfigured", "message": "No source"}),
            now,
        );
        assert_eq!(unset.status, "No source");
    }

    #[test]
    fn utc_date_parts_are_correct() {
        // 2026-12-17 16:42:00 UTC
        let t = 1_797_525_720.0;
        assert_eq!(utc_parts(t), (2026, 12, 17, 16, 42));
        assert_eq!(utc_parts(0.0), (1970, 1, 1, 0, 0));
    }

    #[test]
    fn platform_label_uses_the_running_os() {
        let label = platform_label();
        assert!(label.contains(std::env::consts::ARCH));
        assert!(!label.is_empty());
    }
}
