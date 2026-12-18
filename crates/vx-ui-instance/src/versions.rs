//! The Change version picker of an installed mod: the builds of its project, the installed one marked, and the
//! confirmation a switch with warnings asks for. The mapping is pure so it can be tested without a bridge; the two
//! calls only name the bridge methods and their arguments.
use crate::{display_label, ContentItem};
use serde_json::{json, Value};
use vx_ui_bridge::ApiError;

/// The message of the error a switch returns while it has warnings and is not forced (vx-content NEEDS_CONFIRMATION).
pub const NEEDS_CONFIRMATION: &str = "This install needs your confirmation first.";

/// The picker lists at most this many of the newest builds, as Crit does.
pub const VERSION_CAP: usize = 150;

#[derive(Clone, Debug, PartialEq)]
pub struct VersionRow {
    pub id: String,
    /// The build's name, or its version number when it has no name.
    pub name: String,
    /// The publish day as yyyy-mm-dd, "" when the build has no date.
    pub date: String,
    /// "beta" or "alpha"; "" for a release.
    pub channel: String,
    pub compatible: bool,
    /// Why the build does not fit this instance; "" when it does.
    pub reason: String,
    /// This is the build the mod is installed from.
    pub installed: bool,
}

/// A mod can switch version only when VortexMC installed it from a project (Modrinth or CurseForge).
pub fn can_change_version(item: &ContentItem) -> bool {
    matches!(item.source.as_str(), "modrinth" | "curseforge") && !item.project_id.is_empty()
}

/// The picker rows: newest first, the installed build marked, incompatible builds only when asked for.
pub fn version_rows(
    list: &Value,
    installed_id: &str,
    mc: &str,
    loader: &str,
    show_incompatible: bool,
) -> Vec<VersionRow> {
    let mut builds: Vec<&Value> = list
        .as_array()
        .into_iter()
        .flatten()
        .filter(|v| v.is_object())
        .collect();
    builds.sort_by_key(|v| std::cmp::Reverse(text(v, "date")));
    builds
        .into_iter()
        .filter(|v| show_incompatible || is_compatible(v))
        .take(VERSION_CAP)
        .map(|v| {
            let id = text(v, "id");
            let compatible = is_compatible(v);
            let name = [text(v, "name"), text(v, "number")]
                .into_iter()
                .find(|n| !n.is_empty())
                .unwrap_or_default();
            let channel = text(v, "channel");
            VersionRow {
                installed: !installed_id.is_empty() && id == installed_id,
                id,
                name,
                date: text(v, "date").chars().take(10).collect(),
                channel: if channel == "release" {
                    String::new()
                } else {
                    channel
                },
                compatible,
                reason: if compatible {
                    String::new()
                } else {
                    reason(v, mc, loader)
                },
            }
        })
        .collect()
}

/// The line above the picker's rows: how many of the listed builds fit this instance.
pub fn fit_note(list: &Value, loader: &str, mc: &str) -> String {
    let builds: Vec<&Value> = list
        .as_array()
        .into_iter()
        .flatten()
        .filter(|v| v.is_object())
        .collect();
    if builds.is_empty() {
        return "No builds of this mod were found.".into();
    }
    let fits = builds.iter().filter(|v| is_compatible(v)).count();
    format!(
        "{fits} of {} builds fit {} {mc}",
        builds.len(),
        display_label(loader)
    )
}

/// The problems a switch asks to confirm, when `err` is that request; None for any other error.
pub fn confirm_problems(err: &ApiError) -> Option<Vec<String>> {
    if err.message != NEEDS_CONFIRMATION {
        return None;
    }
    Some(
        err.details["problems"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|p| p["message"].as_str())
            .filter(|m| !m.is_empty())
            .map(str::to_owned)
            .collect(),
    )
}

/// `list_content_versions` for a mod's project. `all` is always on: the picker filters compatibility itself.
pub fn list_versions_call(
    source: &str,
    project: &str,
    mc: &str,
    loader: &str,
) -> (&'static str, Vec<Value>) {
    (
        "list_content_versions",
        vec![
            json!(source),
            json!(project),
            json!("mod"),
            json!(mc),
            json!(loader),
            json!(true),
        ],
    )
}

/// `switch_mod_version` for one installed mod. `force` answers the confirmation.
pub fn switch_version_call(
    instance_id: &str,
    path: &str,
    version_id: &str,
    force: bool,
) -> (&'static str, Vec<Value>) {
    (
        "switch_mod_version",
        vec![
            json!(instance_id),
            json!(path),
            json!(version_id),
            json!(force),
        ],
    )
}

fn text(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap_or_default().to_owned()
}

fn is_compatible(v: &Value) -> bool {
    v["compatible"].as_bool().unwrap_or(false)
}

/// Crit's words: the Minecraft version first when the build names others, else the loader.
fn reason(v: &Value, mc: &str, loader: &str) -> String {
    let builds_for: Vec<&str> = v["mc_versions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    if !builds_for.is_empty() && !builds_for.contains(&mc) {
        format!("Not for Minecraft {mc}")
    } else {
        format!("Not for {} {mc}", display_label(loader))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build(id: &str, date: &str, compatible: bool, mcs: &[&str]) -> Value {
        json!({
            "id": id, "name": format!("Build {id}"), "number": format!("{id}.0"),
            "date": date, "channel": "release", "compatible": compatible,
            "mc_versions": mcs, "loaders": ["fabric"],
        })
    }

    fn list() -> Value {
        json!([
            build("old", "2026-01-05T10:00:00Z", true, &["1.21.1"]),
            build("new", "2026-03-02T09:30:00Z", true, &["1.21.1"]),
            build("future", "2026-04-01T08:00:00Z", false, &["1.21.4"]),
        ])
    }

    #[test]
    fn rows_are_newest_first_and_the_installed_build_is_marked() {
        let rows = version_rows(&list(), "old", "1.21.1", "fabric", false);
        let ids: Vec<&str> = rows.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, ["new", "old"]);
        assert!(!rows[0].installed);
        assert!(rows[1].installed);
        assert_eq!(rows[1].date, "2026-01-05");
        assert_eq!(rows[1].name, "Build old");
        assert_eq!(rows[1].channel, "");
        assert!(rows[0].compatible && rows[0].reason.is_empty());
    }

    #[test]
    fn incompatible_builds_stay_hidden_until_asked_for_and_say_why() {
        let hidden = version_rows(&list(), "", "1.21.1", "fabric", false);
        assert_eq!(hidden.len(), 2);
        let all = version_rows(&list(), "", "1.21.1", "fabric", true);
        assert_eq!(all.len(), 3);
        let future = &all[0];
        assert_eq!(future.id, "future");
        assert!(!future.compatible);
        assert_eq!(future.reason, "Not for Minecraft 1.21.1");
    }

    #[test]
    fn a_loader_mismatch_is_named_after_the_loader() {
        let forge_only = json!([{"id": "f", "date": "2026-02-01", "compatible": false, "mc_versions": ["1.21.1"]}]);
        let rows = version_rows(&forge_only, "", "1.21.1", "neoforge", true);
        assert_eq!(rows[0].reason, "Not for NeoForge 1.21.1");
    }

    #[test]
    fn betas_keep_their_channel_and_no_installed_id_marks_nothing() {
        let list = json!([{"id": "b", "date": "2026-02-01T00:00:00Z", "channel": "beta", "compatible": true, "number": "2.0-beta"}]);
        let rows = version_rows(&list, "", "1.21.1", "fabric", false);
        assert_eq!(rows[0].channel, "beta");
        assert_eq!(rows[0].name, "2.0-beta");
        assert!(!rows[0].installed);
    }

    #[test]
    fn the_note_counts_the_builds_that_fit() {
        assert_eq!(
            fit_note(&list(), "fabric", "1.21.1"),
            "2 of 3 builds fit Fabric 1.21.1"
        );
        assert_eq!(
            fit_note(&json!([]), "fabric", "1.21.1"),
            "No builds of this mod were found."
        );
    }

    #[test]
    fn only_the_confirmation_error_is_a_confirmation() {
        let confirm = ApiError {
            code: "validation".into(),
            message: NEEDS_CONFIRMATION.into(),
            details: json!({"problems": [
                {"level": "warning", "message": "Conflicts with Beta"},
                {"level": "warning", "message": ""},
                {"level": "warning", "message": "Needs Gamma 2"}
            ]}),
        };
        assert_eq!(
            confirm_problems(&confirm),
            Some(vec![
                "Conflicts with Beta".to_string(),
                "Needs Gamma 2".to_string()
            ])
        );
        let no_details = ApiError {
            details: json!({}),
            ..confirm.clone()
        };
        assert_eq!(confirm_problems(&no_details), Some(vec![]));
        let other = ApiError {
            message: "Stop the game first".into(),
            ..confirm
        };
        assert_eq!(confirm_problems(&other), None);
    }

    #[test]
    fn the_bridge_calls_keep_their_argument_order() {
        assert_eq!(
            list_versions_call("modrinth", "alpha", "1.21.1", "fabric"),
            (
                "list_content_versions",
                vec![
                    json!("modrinth"),
                    json!("alpha"),
                    json!("mod"),
                    json!("1.21.1"),
                    json!("fabric"),
                    json!(true)
                ]
            )
        );
        assert_eq!(
            switch_version_call("inst", "mods/a.jar", "v2", false),
            (
                "switch_mod_version",
                vec![
                    json!("inst"),
                    json!("mods/a.jar"),
                    json!("v2"),
                    json!(false)
                ]
            )
        );
    }

    #[test]
    fn only_store_installed_mods_can_change_version() {
        let mut item = ContentItem {
            source: "modrinth".into(),
            project_id: "p".into(),
            ..Default::default()
        };
        assert!(can_change_version(&item));
        item.source = "manual".into();
        assert!(!can_change_version(&item));
        item.source = "curseforge".into();
        item.project_id = String::new();
        assert!(!can_change_version(&item));
    }
}
