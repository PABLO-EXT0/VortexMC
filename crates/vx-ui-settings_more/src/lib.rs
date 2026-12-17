//! Controller and view model for the additional Settings sections.
use serde_json::{json, Value};
use vx_ui_bridge::Bridge;

/// Last update-check result. `check_for_updates` forces a network fetch, so Settings runs it once and
/// then reuses this copy on every refresh; "Check now" replaces it.
static LAST_UPDATE: std::sync::Mutex<Option<Value>> = std::sync::Mutex::new(None);

pub const METHODS: &[&str] = &[
    "get_config",
    "set_config",
    "list_downloads",
    "list_java",
    "install_java",
    "remove_java",
    "get_storage_usage",
    "get_data_folder",
    "choose_data_folder",
    "reset_data_folder",
    "list_trash",
    "restore_trash",
    "purge_trash",
    "empty_trash",
    "restart_onboarding",
    "get_security_status",
    "clear_caches",
    "clear_stored_tokens",
    "preview_diagnostics",
    "save_diagnostics",
    "list_audit_log",
    "clear_audit_log",
    "check_for_updates",
    "install_update",
    "get_release_notes",
    "app_info",
    "get_paths",
    "open_folder",
    "get_log_tail",
];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct StorageCategory {
    pub key: String,
    pub bytes: u64,
    pub exact: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct StorageReport {
    pub total: u64,
    pub free: Option<u64>,
    pub categories: Vec<StorageCategory>,
    pub horizon_parts: Vec<StorageCategory>,
}

impl StorageReport {
    pub fn from_value(value: &Value) -> Self {
        fn categories(value: &Value) -> Vec<StorageCategory> {
            value
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|row| {
                    Some(StorageCategory {
                        key: row.get("key")?.as_str()?.to_owned(),
                        bytes: row.get("size")?.as_u64()?,
                        exact: row.get("exact").and_then(Value::as_bool).unwrap_or(false),
                    })
                })
                .collect()
        }
        let horizon = value.get("horizon_parts").unwrap_or(&Value::Null);
        let horizon_parts = ["builds", "tools", "server", "other"]
            .into_iter()
            .filter_map(|key| {
                horizon.get(key)?.as_u64().map(|bytes| StorageCategory {
                    key: key.into(),
                    bytes,
                    exact: true,
                })
            })
            .collect();
        Self {
            total: value.get("total").and_then(Value::as_u64).unwrap_or(0),
            free: value.get("free").and_then(Value::as_u64),
            categories: categories(&value["categories"]),
            horizon_parts,
        }
    }

    pub fn sorted_categories(&self) -> Vec<StorageCategory> {
        let mut rows = self.categories.clone();
        rows.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.key.cmp(&b.key)));
        rows
    }

    pub fn format_bytes(bytes: u64) -> String {
        const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
        let (mut value, mut unit) = (bytes as f64, 0usize);
        while value >= 1024.0 && unit < UNITS.len() - 1 {
            value /= 1024.0;
            unit += 1;
        }
        if unit == 0 {
            format!("{bytes} B")
        } else {
            format!("{value:.1} {}", UNITS[unit])
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct SettingsMoreData {
    pub config: Value,
    pub java: Value,
    pub downloads: Value,
    pub data_folder: Value,
    pub storage: StorageReport,
    pub security: Value,
    pub audit: Value,
    pub updates: Value,
    pub app: Value,
    pub paths: Value,
    pub log: Value,
    pub errors: Vec<String>,
}

impl SettingsMoreData {
    /// Call from a worker thread. Individual section failures remain local to that section.
    pub fn load(bridge: &Bridge) -> Self {
        let mut data = Self::default();
        fn read(
            bridge: &Bridge,
            errors: &mut Vec<String>,
            method: &str,
            args: Vec<Value>,
        ) -> Option<Value> {
            match bridge.call(method, args) {
                Ok(value) => Some(value),
                Err(error) => {
                    errors.push(format!("{method}: {error}"));
                    None
                }
            }
        }
        data.config = read(bridge, &mut data.errors, "get_config", vec![]).unwrap_or(Value::Null);
        data.java = read(bridge, &mut data.errors, "list_java", vec![]).unwrap_or(Value::Null);
        data.downloads =
            read(bridge, &mut data.errors, "list_downloads", vec![]).unwrap_or(Value::Null);
        data.data_folder =
            read(bridge, &mut data.errors, "get_data_folder", vec![]).unwrap_or(Value::Null);
        data.storage = read(bridge, &mut data.errors, "get_storage_usage", vec![])
            .map(|v| StorageReport::from_value(&v))
            .unwrap_or_default();
        data.security =
            read(bridge, &mut data.errors, "get_security_status", vec![]).unwrap_or(Value::Null);
        data.audit = read(bridge, &mut data.errors, "list_audit_log", vec![json!(200)])
            .unwrap_or(Value::Null);
        let cached = LAST_UPDATE.lock().ok().and_then(|last| last.clone());
        data.updates = cached.unwrap_or_else(|| {
            let fresh =
                read(bridge, &mut data.errors, "check_for_updates", vec![]).unwrap_or(Value::Null);
            if let Ok(mut last) = LAST_UPDATE.lock() {
                *last = Some(fresh.clone());
            }
            fresh
        });
        data.app = read(bridge, &mut data.errors, "app_info", vec![]).unwrap_or(Value::Null);
        data.paths = read(bridge, &mut data.errors, "get_paths", vec![]).unwrap_or(Value::Null);
        data.log =
            read(bridge, &mut data.errors, "get_log_tail", vec![json!(200)]).unwrap_or(Value::Null);
        data
    }
}

impl SettingsMoreData {
    /// Read a live nested setting for the Slint property adapter.
    pub fn setting(&self, key: &str) -> Option<&Value> {
        let mut path = key.split('.');
        let (group, field) = (path.next()?, path.next()?);
        if path.next().is_some() {
            return None;
        }
        self.config.get(group)?.get(field)
    }

    pub fn java_runtimes(&self) -> &[Value] {
        self.java.as_array().map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn audit_events(&self) -> &[Value] {
        self.audit.as_array().map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn update_status(&self) -> &str {
        self.updates
            .get("state")
            .and_then(Value::as_str)
            .unwrap_or("loading")
    }

    pub fn app_platform(&self) -> &str {
        self.app
            .get("platform")
            .and_then(Value::as_str)
            .unwrap_or("")
    }

    pub fn app_version(&self) -> &str {
        self.app
            .get("version")
            .and_then(Value::as_str)
            .unwrap_or("")
    }
}

/// Case-insensitive local filter for the loaded audit page; no extra bridge call is needed.
pub fn filter_audit_events(events: &[Value], query: &str, kind: &str) -> Vec<Value> {
    let query = query.trim().to_lowercase();
    events
        .iter()
        .filter(|row| {
            let event = row
                .get("event")
                .or_else(|| row.get("action"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_lowercase();
            let row_kind = row
                .get("kind")
                .or_else(|| row.get("action"))
                .and_then(Value::as_str)
                .unwrap_or("");
            (query.is_empty() || event.contains(&query))
                && (kind == "all" || row_kind.eq_ignore_ascii_case(kind))
        })
        .cloned()
        .collect()
}

fn unsupported(key: &str) -> vx_ui_bridge::ApiError {
    vx_ui_bridge::ApiError {
        code: "unsupported_setting".into(),
        message: format!("unsupported setting: {key}"),
        details: json!({}),
    }
}

/// The `set_config` patch for one typed edit from a settings_more control. `None` for keys outside this schema.
pub fn setting_patch(key: &str, value: &str) -> Option<Value> {
    let (group, field, parsed) = match key {
        "launcher.minimize_on_launch"
        | "launcher.prefetch"
        | "launcher.tray"
        | "launcher.close_to_tray"
        | "launcher.discord_rpc"
        | "launcher.check_updates" => ("launcher", key.split('.').nth(1)?, json!(value == "true")),
        "launcher.discord_detail" if matches!(value, "minimal" | "full") => {
            ("launcher", "discord_detail", json!(value))
        }
        "downloads.max_parallel" => (
            "downloads",
            "max_parallel",
            json!(value.parse::<u8>().unwrap_or(8).clamp(1, 32)),
        ),
        "downloads.resume" if matches!(value, "ask" | "auto" | "off") => {
            ("downloads", "resume", json!(value))
        }
        "trash.keep_days" => {
            let days = value.parse::<u16>().unwrap_or(30).clamp(1, 90);
            return Some(json!({
                "trash": {"keep_days": days},
                "world_trash": {"keep_days": days}
            }));
        }
        "trash.max_mb" => {
            let mb = value.parse::<u32>().unwrap_or(5120).clamp(256, 102400);
            return Some(json!({
                "trash": {"max_mb": mb},
                "world_trash": {"max_gb": ((mb as f64 / 1024.0).ceil() as u32).clamp(1, 2000)}
            }));
        }
        _ => return None,
    };
    Some(json!({ group: { field: parsed } }))
}

/// Split a stepper action `step:<key>:increment|decrement` into its key and direction.
pub fn parse_step(action: &str) -> Option<(&str, i64)> {
    let (key, direction) = action.strip_prefix("step:")?.rsplit_once(':')?;
    Some((key, if direction == "increment" { 1 } else { -1 }))
}

/// The `set_config` patch for one stepper press, computed from the live config. `None` for unknown steppers.
pub fn step_patch(config: &Value, action: &str) -> Option<Value> {
    let (key, direction) = parse_step(action)?;
    let (group, field) = key.split_once('.')?;
    let current = config.get(group)?.get(field)?.as_i64().unwrap_or(0);
    let next = match key {
        "downloads.max_parallel" => current.saturating_add(direction).clamp(1, 32),
        "trash.keep_days" => current.saturating_add(direction).clamp(1, 90),
        "trash.max_mb" => current
            .saturating_add(direction.saturating_mul(1024))
            .clamp(256, 102400),
        _ => return None,
    };
    setting_patch(key, &next.to_string())
}

/// Apply a typed setting edit through the bridge. The UI only sends known schema keys.
pub fn apply_setting(
    bridge: &Bridge,
    key: &str,
    value: &str,
) -> Result<Value, vx_ui_bridge::ApiError> {
    let patch = setting_patch(key, value).ok_or_else(|| unsupported(key))?;
    bridge.call("set_config", vec![patch])
}

/// Move a numeric preference one step and persist the bounded result.
pub fn step_setting(bridge: &Bridge, action: &str) -> Result<Value, vx_ui_bridge::ApiError> {
    let config = bridge.call("get_config", vec![])?;
    let patch = step_patch(&config, action).ok_or_else(|| unsupported(action))?;
    bridge.call("set_config", vec![patch])
}

/// Actions that `run_action` executes against the bridge. Anything else is not this crate's to run.
pub fn is_page_action(action: &str) -> bool {
    matches!(
        action,
        "choose_data_folder"
            | "get_log_tail"
            | "check_for_updates"
            | "get_release_notes"
            | "install_java"
            | "restart_onboarding"
            | "get_security_status"
            | "preview_diagnostics"
            | "open_trash"
            | "list_trash"
            | "empty_trash"
            | "clear_caches"
            | "clear_stored_tokens"
            | "clear_audit_log"
            | "about_slint"
    ) || ["open_folder:", "install_java:", "remove_java:"]
        .iter()
        .any(|prefix| action.starts_with(prefix))
}

/// Translate page actions to registered bridge methods. Confirmation and local
/// presentation actions are surfaced to the caller instead of being executed here.
pub fn run_action(
    bridge: &Bridge,
    action: &str,
    value: Option<Value>,
) -> Result<Option<Value>, vx_ui_bridge::ApiError> {
    if action.starts_with("confirm:") || action == "audit-filter" || action == "about_slint" {
        return Ok(None);
    }
    let result = if action == "choose_data_folder" {
        bridge.call("choose_data_folder", vec![])?
    } else if action.starts_with("open_folder:") {
        bridge.call(
            "open_folder",
            vec![json!(action.trim_start_matches("open_folder:"))],
        )?
    } else if action == "get_log_tail" {
        bridge.call("get_log_tail", vec![json!(200)])?
    } else if action == "check_for_updates" {
        let fresh = bridge.call("check_for_updates", vec![])?;
        if let Ok(mut last) = LAST_UPDATE.lock() {
            *last = Some(fresh.clone());
        }
        fresh
    } else if action == "get_release_notes" {
        bridge.call("get_release_notes", vec![value.unwrap_or(Value::Null)])?
    } else if action.starts_with("install_java:") {
        let major = action
            .trim_start_matches("install_java:")
            .parse::<i64>()
            .unwrap_or(21);
        bridge.call("install_java", vec![json!(major)])?
    } else if action == "install_java" {
        bridge.call("install_java", vec![value.unwrap_or(json!(21))])?
    } else if action.starts_with("remove_java:") {
        bridge.call(
            "remove_java",
            vec![json!(action.trim_start_matches("remove_java:"))],
        )?
    } else if action.starts_with("step:") {
        step_setting(bridge, action)?
    } else if action == "restart_onboarding" {
        bridge.call("restart_onboarding", vec![])?
    } else if action == "get_security_status" {
        bridge.call("get_security_status", vec![])?
    } else if action == "preview_diagnostics" {
        bridge.call("preview_diagnostics", vec![])?
    } else if action == "list_trash" || action == "open_trash" {
        bridge.call("list_trash", vec![])?
    } else if action == "empty_trash" {
        bridge.call("empty_trash", vec![])?
    } else if action == "clear_caches"
        || action == "clear_stored_tokens"
        || action == "clear_audit_log"
    {
        bridge.call(action, vec![])?
    } else if action == "save_diagnostics" {
        bridge.call("save_diagnostics", vec![value.unwrap_or(Value::Null)])?
    } else {
        bridge.call(action, value.into_iter().collect())?
    };
    Ok(Some(result))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScreenshotState {
    Default,
    Empty,
    Loading,
    Error,
    Launcher,
    Java,
    Downloads,
    Storage,
    SecurityPrivacy,
    Updates,
    About,
    AuditLog,
    Usage,
}

impl ScreenshotState {
    pub fn name(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Empty => "empty",
            Self::Loading => "loading",
            Self::Error => "error",
            Self::Launcher => "launcher",
            Self::Java => "java",
            Self::Downloads => "downloads",
            Self::Storage => "storage",
            Self::SecurityPrivacy => "security-privacy",
            Self::Updates => "updates",
            Self::About => "about",
            Self::AuditLog => "audit-log",
            Self::Usage => "usage",
        }
    }
}

pub fn screenshot_states() -> &'static [&'static str] {
    &[
        "default",
        "empty",
        "loading",
        "error",
        "launcher",
        "java",
        "downloads",
        "storage",
        "security-privacy",
        "updates",
        "about",
        "audit-log",
        "usage",
    ]
}

/// Stable screenshot-only fixtures. Production calls always use the bridge data above.
pub fn screenshot_fixture(state: ScreenshotState) -> Value {
    match state {
        ScreenshotState::Loading => json!({"state":"loading"}),
        ScreenshotState::Error => json!({"state":"error","message":"Could not load this section."}),
        ScreenshotState::Empty => json!({"state":"empty","rows":[]}),
        ScreenshotState::Launcher => {
            json!({"state":"launcher","minimize":true,"prefetch":true,"tray":true,"close_to_tray":false,"discord_rpc":true,"discord_detail":"full"})
        }
        ScreenshotState::Java => {
            json!({"state":"java","runtimes":[{"vendor":"OpenJDK","major":21,"origin":"launcher","arch":"x86_64"},{"vendor":"OpenJDK","major":17,"origin":"system","arch":"x86_64"}]})
        }
        ScreenshotState::Downloads => json!({"state":"downloads","parallel":6,"resume":"ask"}),
        ScreenshotState::Storage => {
            json!({"state":"storage","used":72400000000u64,"free":286000000000u64})
        }
        ScreenshotState::SecurityPrivacy => json!({"state":"security-privacy","active":true}),
        ScreenshotState::Updates => {
            json!({"state":"updates","status":"up-to-date","last_checked":"Today, 16:42"})
        }
        ScreenshotState::About => {
            json!({"state":"about","platform":"runtime-provided","version":"runtime-provided"})
        }
        ScreenshotState::AuditLog => {
            json!({"state":"audit-log","events":["Launched Northstar","Installed Sodium","Signed in","Changed Java path","Imported Cherry Grove"]})
        }
        ScreenshotState::Usage => {
            json!({"state":"usage","categories":[{"key":"instances","size":41_000_000_000u64},{"key":"worlds","size":13_000_000_000u64},{"key":"runtimes","size":7_000_000_000u64},{"key":"backups","size":6_000_000_000u64},{"key":"screenshots","size":4_000_000_000u64},{"key":"trash","size":1_400_000_000u64}],"horizon_parts":{"builds":0,"tools":0,"server":0,"other":0}})
        }
        ScreenshotState::Default => json!({"state":"default","section":"Launcher"}),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn storage_report_keeps_real_horizon_parts_and_sorts_report_order() {
        let report = StorageReport::from_value(&json!({"total": 110, "free": 200,
            "categories":[{"key":"worlds","size":13,"exact":true},{"key":"instances","size":41,"exact":true}],
            "horizon_parts":{"builds":3,"tools":2,"server":1,"other":4}}));
        assert_eq!(report.total, 110);
        assert_eq!(
            report
                .categories
                .iter()
                .map(|c| c.key.as_str())
                .collect::<Vec<_>>(),
            ["worlds", "instances"]
        );
        assert_eq!(
            report
                .horizon_parts
                .iter()
                .map(|c| c.bytes)
                .collect::<Vec<_>>(),
            [3, 2, 1, 4]
        );
    }

    #[test]
    fn categories_sort_by_size_then_key() {
        let report = StorageReport::from_value(
            &json!({"categories":[{"key":"worlds","size":2},{"key":"instances","size":8},{"key":"cache","size":8}]}),
        );
        assert_eq!(
            report
                .sorted_categories()
                .iter()
                .map(|row| row.key.as_str())
                .collect::<Vec<_>>(),
            ["cache", "instances", "worlds"]
        );
    }

    #[test]
    fn formats_bytes_with_binary_units() {
        assert_eq!(StorageReport::format_bytes(512), "512 B");
        assert_eq!(StorageReport::format_bytes(1536), "1.5 KB");
        assert_eq!(StorageReport::format_bytes(1_073_741_824), "1.0 GB");
    }

    #[test]
    fn filters_audit_events_case_insensitively_by_text_and_kind() {
        let rows = vec![
            json!({"event":"Launched Northstar","kind":"launch"}),
            json!({"action":"clear_cache","kind":"security"}),
        ];
        assert_eq!(filter_audit_events(&rows, "north", "all").len(), 1);
        assert_eq!(filter_audit_events(&rows, "", "security").len(), 1);
        assert_eq!(filter_audit_events(&rows, "missing", "all").len(), 0);
    }

    #[test]
    fn setting_patch_maps_schema_keys_and_rejects_unknown_ones() {
        assert_eq!(
            setting_patch("launcher.tray", "true"),
            Some(json!({"launcher": {"tray": true}}))
        );
        assert_eq!(
            setting_patch("launcher.discord_detail", "full"),
            Some(json!({"launcher": {"discord_detail": "full"}}))
        );
        assert_eq!(setting_patch("launcher.discord_detail", "bogus"), None);
        assert_eq!(setting_patch("unknown.key", "1"), None);
    }

    #[test]
    fn step_patch_moves_and_clamps_from_live_config() {
        let config =
            json!({"downloads": {"max_parallel": 32}, "trash": {"keep_days": 1, "max_mb": 5120}});
        assert_eq!(
            step_patch(&config, "step:downloads.max_parallel:increment"),
            Some(json!({"downloads": {"max_parallel": 32}}))
        );
        assert_eq!(
            step_patch(&config, "step:downloads.max_parallel:decrement"),
            Some(json!({"downloads": {"max_parallel": 31}}))
        );
        assert_eq!(
            step_patch(&config, "step:trash.keep_days:decrement"),
            Some(json!({"trash": {"keep_days": 1}, "world_trash": {"keep_days": 1}}))
        );
        assert_eq!(step_patch(&config, "step:nope.key:increment"), None);
    }
}
