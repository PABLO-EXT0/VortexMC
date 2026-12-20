//! The modpack row's pure rules: read a pack record, pick the newer version an update check found, and
//! write the confirm text for a preview. Slint-free, so the page wiring in vx-ui-pages only calls these.
use serde_json::Value;

/// The most detail lines the confirm text shows.
const DETAIL_LINES: usize = 6;

/// An installed pack, as `get_modpack_info` describes it.
#[derive(Debug, Clone, PartialEq)]
pub struct Pack {
    pub name: String,
    pub version: String,
    pub can_update: bool,
}

/// The pack of an instance. None when it was not installed from a modpack (`get_modpack_info` gives null).
pub fn pack_of(info: &Value) -> Option<Pack> {
    let name = info["name"].as_str().filter(|n| !n.is_empty())?;
    Some(Pack {
        name: name.to_owned(),
        version: info["version"].as_str().unwrap_or("").trim().to_owned(),
        can_update: info["can_update"] == true,
    })
}

/// The newer version a `check_modpack_update` answer found: (version id, label). None when there is none.
/// The label is the version number, or the version name when it has no number.
pub fn available_update(check: &Value) -> Option<(String, String)> {
    if check["available"] != true {
        return None;
    }
    let latest = &check["latest"];
    let id = latest["id"].as_str().filter(|s| !s.is_empty())?;
    let label = [&latest["number"], &latest["name"]]
        .into_iter()
        .find_map(|v| v.as_str().filter(|s| !s.is_empty()))
        .unwrap_or("the newest version");
    Some((id.to_owned(), label.to_owned()))
}

/// The confirm title for a preview: "Update to 1.4.0?". Falls back to the label of the version it came from.
pub fn confirm_title(preview: &Value, fallback: &str) -> String {
    let to = preview["to_version"]
        .as_str()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .unwrap_or(fallback);
    format!("Update to {to}?")
}

/// "Updated: Sodium, Lithium and 3 more", or None when the list is empty.
fn names_line(label: &str, names: &Value, count: u64) -> Option<String> {
    let names: Vec<&str> = names.as_array()?.iter().filter_map(Value::as_str).collect();
    if names.is_empty() {
        return None;
    }
    let more = (count as usize).saturating_sub(names.len());
    let mut line = format!("{label}: {}", names.join(", "));
    if more > 0 {
        line += &format!(" and {more} more");
    }
    Some(line)
}

/// The confirm text for a preview: the summary line, up to six detail lines, then the warning about edits
/// that will be replaced (only when there are some).
pub fn confirm_message(preview: &Value) -> String {
    let mut lines = Vec::new();
    if let Some(line) = preview["line"].as_str().filter(|l| !l.is_empty()) {
        lines.push(line.to_owned());
    }
    let d = &preview["details"];
    let count = |key: &str| preview[key].as_u64().unwrap_or(0);
    let details = [
        names_line("Updated", &d["updated"], count("updated")),
        names_line("Added", &d["added"], count("added")),
        names_line("Removed", &d["removed"], count("removed")),
        names_line("Kept your edits", &d["kept"], count("kept_edits")),
        match count("left_behind") {
            0 => None,
            n => Some(format!("{n} files you removed will stay removed.")),
        },
    ];
    lines.extend(details.into_iter().flatten().take(DETAIL_LINES));
    let replaced = count("overwritten_edits");
    if replaced > 0 {
        lines.push(format!("{replaced} of your edited files will be replaced."));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn pack_of_reads_the_record_and_ignores_plain_instances() {
        let info = json!({"name": "Create Pack", "version": " 1.4.0 ", "can_update": true});
        assert_eq!(
            pack_of(&info),
            Some(Pack {
                name: "Create Pack".into(),
                version: "1.4.0".into(),
                can_update: true
            })
        );
        assert_eq!(pack_of(&Value::Null), None);
        assert_eq!(pack_of(&json!({"name": "", "version": "1"})), None);
    }

    #[test]
    fn available_update_needs_a_flagged_newer_version() {
        let check = json!({"available": true,
            "latest": {"id": "v2", "name": "Pack 2", "number": "2.0.0"}});
        assert_eq!(
            available_update(&check),
            Some(("v2".into(), "2.0.0".into()))
        );
        let unnumbered =
            json!({"available": true, "latest": {"id": "v3", "name": "Pack 3", "number": ""}});
        assert_eq!(
            available_update(&unnumbered),
            Some(("v3".into(), "Pack 3".into()))
        );
        assert_eq!(
            available_update(&json!({"available": false, "latest": {"id": "v2"}})),
            None
        );
        assert_eq!(
            available_update(&json!({"available": true, "latest": null})),
            None
        );
    }

    #[test]
    fn confirm_text_lists_changes_and_warns_about_replaced_edits() {
        let preview = json!({
            "line": "2 mods updated, 1 added, 1 removed", "to_version": "1.5.0",
            "updated": 2, "added": 1, "removed": 1, "kept_edits": 1, "overwritten_edits": 3, "left_behind": 2,
            "details": {"updated": ["Sodium", "Lithium"], "added": ["Iris"], "removed": ["Old"], "kept": ["options.txt"]},
        });
        assert_eq!(confirm_title(&preview, "x"), "Update to 1.5.0?");
        assert_eq!(
            confirm_message(&preview),
            "2 mods updated, 1 added, 1 removed\n\
             Updated: Sodium, Lithium\n\
             Added: Iris\n\
             Removed: Old\n\
             Kept your edits: options.txt\n\
             2 files you removed will stay removed.\n\
             3 of your edited files will be replaced."
        );
    }

    #[test]
    fn confirm_text_says_how_many_names_the_list_leaves_out() {
        // The backend sends at most 50 names; the count says how many changed in all.
        let names: Vec<String> = (0..50).map(|i| format!("mod{i}")).collect();
        let preview = json!({
            "line": "summary", "updated": 60, "added": 0, "removed": 0, "kept_edits": 0, "overwritten_edits": 0,
            "left_behind": 0,
            "details": {"updated": names, "added": [], "removed": [], "kept": []},
        });
        let text = confirm_message(&preview);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[1].ends_with("mod49 and 10 more"));
        assert!(!text.contains("edited files will be replaced"));
    }

    #[test]
    fn confirm_title_falls_back_when_the_preview_has_no_version() {
        assert_eq!(confirm_title(&json!({}), "2.0.0"), "Update to 2.0.0?");
    }
}
