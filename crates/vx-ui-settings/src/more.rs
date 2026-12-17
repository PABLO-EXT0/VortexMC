//! Pushes `SettingsMoreData` (Launcher, Java, Downloads, Storage, Updates, About, Usage, Audit log)
//! into the `SettingsState` properties that `SettingsMorePage` binds to. Missing data keeps the
//! Slint default for that field, except where a section has to show that it failed to load.
use serde_json::Value;
use slint::{ModelRc, SharedString, VecModel};
use vx_ui_settings_more::{SettingsMoreData, StorageReport};
use vx_ui_slint::{AuditEntry, SettingsState};

const DEFAULT_SUBTITLE: &str = "Detected Java runtime";

pub fn push(s: &SettingsState, d: &SettingsMoreData) {
    let flag =
        |key: &str, default: bool| d.setting(key).and_then(Value::as_bool).unwrap_or(default);
    let int = |key: &str, default: i64| d.setting(key).and_then(Value::as_i64).unwrap_or(default);
    let text = |key: &str, default: &str| {
        d.setting(key)
            .and_then(Value::as_str)
            .unwrap_or(default)
            .to_owned()
    };

    s.set_more_cfg_minimize(flag("launcher.minimize_on_launch", false));
    s.set_more_cfg_prefetch(flag("launcher.prefetch", true));
    s.set_more_cfg_tray(flag("launcher.tray", false));
    s.set_more_cfg_close_to_tray(flag("launcher.close_to_tray", false));
    s.set_more_cfg_discord_rpc(flag("launcher.discord_rpc", false));
    s.set_more_cfg_check_updates(flag("launcher.check_updates", true));
    s.set_more_discord_detail(text("launcher.discord_detail", "minimal").into());

    s.set_more_downloads_parallel(int("downloads.max_parallel", 8).to_string().into());
    s.set_more_downloads_resume(text("downloads.resume", "ask").into());
    s.set_more_trash_days(days_label(int("trash.keep_days", 7)).into());
    s.set_more_trash_limit(limit_label(int("trash.max_mb", 2048)).into());

    push_storage(s, &d.storage);

    let runtime = |index: usize| match d.java_runtimes().get(index) {
        Some(row) => runtime_row(row),
        None => (String::new(), String::new(), DEFAULT_SUBTITLE.to_owned()),
    };
    let (name, id, subtitle) = runtime(0);
    s.set_more_java_runtime_one(name.into());
    s.set_more_java_runtime_one_id(id.into());
    s.set_more_java_runtime_one_subtitle(subtitle.into());
    let (name, id, subtitle) = runtime(1);
    s.set_more_java_runtime_two(name.into());
    s.set_more_java_runtime_two_id(id.into());
    s.set_more_java_runtime_two_subtitle(subtitle.into());

    s.set_more_update_status(update_text(d).into());
    s.set_more_update_last_checked(
        d.updates["checked_at"]
            .as_f64()
            .map_or_else(|| "—".to_owned(), format_time)
            .into(),
    );

    s.set_more_app_platform(non_empty(d.app_platform(), "Unknown").into());
    s.set_more_app_version(non_empty(d.app_version(), "Unknown").into());

    let events: Vec<AuditEntry> = d
        .audit_events()
        .iter()
        .map(|row| {
            let action = row["action"]
                .as_str()
                .or_else(|| row["event"].as_str())
                .unwrap_or("event");
            AuditEntry {
                event: humanize(action).into(),
                time: row["t"]
                    .as_f64()
                    .map_or_else(String::new, format_time)
                    .into(),
            }
        })
        .collect();
    s.set_more_audit_events(ModelRc::new(VecModel::from(events)));
}

/// Storage totals and the usage breakdown. Without a loaded report the Slint placeholders stay visible.
fn push_storage(s: &SettingsState, report: &StorageReport) {
    let loaded = *report != StorageReport::default();
    let (used, free, fill) = if loaded {
        let free = report
            .free
            .map_or_else(|| "—".to_owned(), StorageReport::format_bytes);
        // The bar shows VortexMC's share of the whole disk (used + free).
        let fill = match report.free {
            Some(free) if report.total + free > 0 => {
                report.total as f32 / (report.total + free) as f32
            }
            _ => 0.0,
        };
        (StorageReport::format_bytes(report.total), free, fill)
    } else {
        ("—".to_owned(), "—".to_owned(), 0.0)
    };
    s.set_more_storage_used(used.into());
    s.set_more_storage_free(free.into());
    s.set_more_storage_fill(fill);

    // Usage bars show each category's share of VortexMC's own total.
    let all: u64 = report.categories.iter().map(|c| c.bytes).sum();
    let usage = |key: &str| -> (SharedString, f32) {
        if !loaded {
            return ("—".into(), 0.0);
        }
        let bytes = report
            .categories
            .iter()
            .find(|c| c.key == key)
            .map_or(0, |c| c.bytes);
        let fill = if all == 0 {
            0.0
        } else {
            bytes as f32 / all as f32
        };
        (StorageReport::format_bytes(bytes).into(), fill)
    };
    let (text, fill) = usage("instances");
    s.set_more_usage_instances(text);
    s.set_more_usage_instances_fill(fill);
    let (text, fill) = usage("worlds");
    s.set_more_usage_worlds(text);
    s.set_more_usage_worlds_fill(fill);
    let (text, fill) = usage("runtimes");
    s.set_more_usage_java(text);
    s.set_more_usage_java_fill(fill);
    let (text, fill) = usage("backups");
    s.set_more_usage_backups(text);
    s.set_more_usage_backups_fill(fill);
    let (text, fill) = usage("screenshots");
    s.set_more_usage_screenshots(text);
    s.set_more_usage_screenshots_fill(fill);
    let (text, fill) = usage("trash");
    s.set_more_usage_trash(text);
    s.set_more_usage_trash_fill(fill);
}

/// Name, id (used by remove), and a subtitle for one row of `list_java`.
fn runtime_row(row: &Value) -> (String, String, String) {
    let major = row["major"]
        .as_i64()
        .map_or_else(String::new, |m| m.to_string());
    let vendor = non_empty(row["vendor"].as_str().unwrap_or(""), "Java");
    let name = format!("{vendor} {major}").trim().to_owned();
    let id = row["id"]
        .as_str()
        .or_else(|| row["path"].as_str())
        .unwrap_or("")
        .to_owned();
    let mut parts: Vec<String> = Vec::new();
    if let Some(version) = row["version"].as_str().filter(|v| !v.is_empty()) {
        parts.push(version.to_owned());
    }
    let managed = row["managed"].as_bool().unwrap_or(false);
    parts.push(
        if managed {
            "Managed by VortexMC"
        } else {
            "System install"
        }
        .to_owned(),
    );
    (name, id, parts.join(" · "))
}

/// The status line for the Updates section, from the update state returned by `check_for_updates`.
fn update_text(d: &SettingsMoreData) -> String {
    // `load` leaves the value null when the check call failed.
    if d.updates.is_null() {
        return "Could not check for updates".to_owned();
    }
    let field = |key: &str| d.updates[key].as_str().unwrap_or("").to_owned();
    let message = |fallback: &str| non_empty(&field("message"), fallback).to_owned();
    match d.update_status() {
        "current" => "VortexMC is up to date".to_owned(),
        "available" => format!("Version {} is ready", non_empty(&field("latest"), "update")),
        "managed" => message("Updates are managed by your package manager"),
        "unconfigured" => message("Update checks are not configured"),
        "error" => message("Could not check for updates"),
        "loading" => "Loading updates…".to_owned(),
        _ => "Update status has not been checked".to_owned(),
    }
}

fn days_label(days: i64) -> String {
    format!("{days} day{}", if days == 1 { "" } else { "s" })
}

fn limit_label(mb: i64) -> String {
    if mb % 1024 == 0 {
        format!("{} GB", mb / 1024)
    } else {
        format!("{mb} MB")
    }
}

fn non_empty<'a>(value: &'a str, fallback: &'a str) -> &'a str {
    if value.is_empty() {
        fallback
    } else {
        value
    }
}

/// `clear_audit` → `Clear audit`.
fn humanize(action: &str) -> String {
    let spaced = action.replace('_', " ");
    let mut chars = spaced.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// Seconds since the Unix epoch as `YYYY-MM-DD HH:MM UTC`.
fn format_time(secs: f64) -> String {
    let total = secs.floor() as i64;
    let (days, rem) = (total.div_euclid(86_400), total.rem_euclid(86_400));
    // Civil date from a day count (proleptic Gregorian, Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02} UTC",
        rem / 3600,
        rem % 3600 / 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn formats_epoch_seconds_as_utc() {
        assert_eq!(format_time(0.0), "1970-01-01 00:00 UTC");
        assert_eq!(format_time(1_767_571_200.0), "2026-01-05 00:00 UTC");
    }

    #[test]
    fn labels_days_and_limits() {
        assert_eq!(days_label(1), "1 day");
        assert_eq!(days_label(7), "7 days");
        assert_eq!(limit_label(2048), "2 GB");
        assert_eq!(limit_label(300), "300 MB");
    }

    #[test]
    fn humanizes_audit_actions() {
        assert_eq!(humanize("clear_audit"), "Clear audit");
        assert_eq!(humanize(""), "");
    }

    #[test]
    fn runtime_rows_name_and_describe_each_java() {
        let (name, id, sub) = runtime_row(&json!({
            "vendor": "Temurin", "major": 21, "version": "21.0.4",
            "path": "/opt/java/21", "id": "temurin-21", "managed": true
        }));
        assert_eq!(name, "Temurin 21");
        assert_eq!(id, "temurin-21");
        assert_eq!(sub, "21.0.4 · Managed by VortexMC");
        let (_, id, sub) = runtime_row(&json!({"major": 17, "path": "/usr/lib/jvm/17"}));
        assert_eq!(id, "/usr/lib/jvm/17");
        assert_eq!(sub, "System install");
    }

    #[test]
    fn update_text_follows_state_and_null_load() {
        let mut d = SettingsMoreData::default();
        assert_eq!(update_text(&d), "Could not check for updates");
        d.updates = json!({"state": "current"});
        assert_eq!(update_text(&d), "VortexMC is up to date");
        d.updates = json!({"state": "available", "latest": "1.4.0"});
        assert_eq!(update_text(&d), "Version 1.4.0 is ready");
    }
}
