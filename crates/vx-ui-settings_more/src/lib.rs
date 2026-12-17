//! Controller and view model for the additional Settings sections.
use serde_json::{json, Value};
use vx_ui_bridge::Bridge;

pub const METHODS: &[&str] = &[
    "get_config",
    "set_config",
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
        data.data_folder =
            read(bridge, &mut data.errors, "get_data_folder", vec![]).unwrap_or(Value::Null);
        data.storage = read(bridge, &mut data.errors, "get_storage_usage", vec![])
            .map(|v| StorageReport::from_value(&v))
            .unwrap_or_default();
        data.security =
            read(bridge, &mut data.errors, "get_security_status", vec![]).unwrap_or(Value::Null);
        data.audit = read(bridge, &mut data.errors, "list_audit_log", vec![json!(200)])
            .unwrap_or(Value::Null);
        data.updates =
            read(bridge, &mut data.errors, "check_for_updates", vec![]).unwrap_or(Value::Null);
        data.app = read(bridge, &mut data.errors, "app_info", vec![]).unwrap_or(Value::Null);
        data.paths = read(bridge, &mut data.errors, "get_paths", vec![]).unwrap_or(Value::Null);
        data.log =
            read(bridge, &mut data.errors, "get_log_tail", vec![json!(200)]).unwrap_or(Value::Null);
        data
    }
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
            json!({"state":"usage","categories":[{"key":"instances","size":41},{"key":"worlds","size":13},{"key":"runtimes","size":7},{"key":"backups","size":6},{"key":"screenshots","size":4},{"key":"trash","size":1400000000u64}],"horizon_parts":{"builds":0,"tools":0,"server":0,"other":0}})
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
}
