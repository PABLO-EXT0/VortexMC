//! Controller and view model for the additional Settings sections.
pub mod page;
pub mod view;

use serde_json::{json, Value};
use vx_ui_bridge::Bridge;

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
    "list_tasks",
    "restart_app",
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
}

/// Apply a typed setting edit through the bridge. The UI only sends known schema keys.
pub fn apply_setting(
    bridge: &Bridge,
    key: &str,
    value: &str,
) -> Result<Value, vx_ui_bridge::ApiError> {
    let (group, field, parsed) = match key {
        "launcher.minimize_on_launch"
        | "launcher.prefetch"
        | "launcher.tray"
        | "launcher.close_to_tray"
        | "launcher.discord_rpc"
        | "launcher.check_updates" => (
            "launcher",
            key.split('.').nth(1).unwrap_or(""),
            json!(value == "true"),
        ),
        "launcher.discord_detail" => ("launcher", "discord_detail", json!(value)),
        "downloads.max_parallel" => (
            "downloads",
            "max_parallel",
            json!(value.parse::<u8>().unwrap_or(8).clamp(1, 32)),
        ),
        "downloads.resume" => ("downloads", "resume", json!(value)),
        // The Java page's major lives under the UI config group (ui.home.java_major), not under a top-level "home".
        "home.java_major" => {
            let patch = json!({"ui": {"home": {"java_major": java_major_value(value)}}});
            return bridge.call("set_config", vec![patch]);
        }
        "trash.keep_days" => {
            let days = value.parse::<u16>().unwrap_or(30).clamp(1, 90);
            let patch = json!({
                "trash": {"keep_days": days},
                "world_trash": {"keep_days": days}
            });
            return bridge.call("set_config", vec![patch]);
        }
        "world_backups.auto_on_exit" => ("world_backups", "auto_on_exit", json!(value == "true")),
        "world_backups.keep_auto" => (
            "world_backups",
            "keep_auto",
            json!(value.parse::<i64>().unwrap_or(3).clamp(1, 20)),
        ),
        "trash.max_mb" => {
            let mb = value.parse::<u32>().unwrap_or(5120).clamp(256, 102400);
            let patch = json!({
                "trash": {"max_mb": mb},
                "world_trash": {"max_gb": ((mb as f64 / 1024.0).ceil() as u32).clamp(1, 2000)}
            });
            return bridge.call("set_config", vec![patch]);
        }
        _ => {
            return Err(vx_ui_bridge::ApiError {
                code: "unsupported_setting".into(),
                message: format!("unsupported setting: {key}"),
                details: json!({}),
            })
        }
    };
    let mut group_patch = serde_json::Map::new();
    group_patch.insert(field.to_owned(), parsed);
    let mut patch = serde_json::Map::new();
    patch.insert(group.to_owned(), Value::Object(group_patch));
    bridge.call("set_config", vec![Value::Object(patch)])
}

/// The default Java major for a value from the Java page; anything unreadable falls back to 21.
pub fn java_major_value(value: &str) -> i64 {
    value.parse::<i64>().unwrap_or(21).clamp(8, 99)
}

/// Move a stepped preference to the next value on its ladder and persist it.
pub fn step_setting(
    bridge: &Bridge,
    key: &str,
    direction: i64,
) -> Result<Value, vx_ui_bridge::ApiError> {
    let Some(ladder) = view::ladder_for(key) else {
        return Err(vx_ui_bridge::ApiError {
            code: "unsupported_setting".into(),
            message: format!("unsupported setting: {key}"),
            details: json!({}),
        });
    };
    let config = bridge.call("get_config", vec![])?;
    let mut path = key.split('.');
    let current = path
        .next()
        .zip(path.next())
        .and_then(|(group, field)| config.get(group)?.get(field)?.as_i64())
        .unwrap_or(ladder[0]);
    let next = view::next_step(ladder, current, direction);
    apply_setting(bridge, key, &next.to_string())
}

/// Translate page actions to registered bridge methods. Confirmation and local
/// presentation actions are surfaced to the caller instead of being executed here.
pub fn run_action(
    bridge: &Bridge,
    action: &str,
    value: Option<Value>,
) -> Result<Option<Value>, vx_ui_bridge::ApiError> {
    // Local-only actions: the page handles them (confirmation, menus, links it cannot open here).
    if action.starts_with("confirm:") || action == "noop" || action == "about_slint" {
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
        bridge.call("check_for_updates", vec![])?
    } else if action == "get_release_notes" {
        // The page asks for the running version's notes; the bridge answers null when there are none.
        let version = bridge.call("app_info", vec![])?["version"].clone();
        bridge.call("get_release_notes", vec![version])?
    } else if action == "export_diagnostics" {
        // Preview holds the redacted files; saving writes them to the exports folder.
        let preview = bridge.call("preview_diagnostics", vec![])?;
        bridge.call("save_diagnostics", vec![preview["handle"].clone()])?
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
    } else if let Some(rest) = action.strip_prefix("step:") {
        let (key, direction) = rest.rsplit_once(':').unwrap_or((rest, "increment"));
        step_setting(bridge, key, if direction == "increment" { 1 } else { -1 })?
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn java_major_values_are_clamped_and_default_to_21() {
        assert_eq!(java_major_value("17"), 17);
        assert_eq!(java_major_value("8"), 8);
        assert_eq!(java_major_value("2"), 8);
        assert_eq!(java_major_value("500"), 99);
        assert_eq!(java_major_value("nope"), 21);
    }

    #[test]
    fn java_major_patch_is_accepted_by_the_config_schema() {
        // The Java page saves under ui.home.java_major; a top-level "home" key is rejected by the config.
        let path = std::env::temp_dir().join(format!("vx-java-major-{}.json", std::process::id()));
        let store = vx_core::config::ConfigStore::new(&path);
        store.load();
        let patch = json!({"ui": {"home": {"java_major": java_major_value("8")}}});
        let saved = store.update(&patch).expect("the Java major patch is valid");
        assert_eq!(saved["ui"]["home"]["java_major"], json!(8));
        let _ = std::fs::remove_file(&path);
    }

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
}
