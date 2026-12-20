//! The choices behind the Settings tab dropdowns: the appearance presets (`list_appearance_presets`) and the Java
//! paths (`list_java`). The dropdowns show names; the saved value is the preset id ("" means the global appearance).
use serde_json::Value;
use vx_ui_bridge::{ApiError, Bridge};

/// The label of the default appearance (no preset id).
pub const AUTOMATIC: &str = "Automatic";

/// `list_appearance_presets`: loads the presets and the reply's (id, name) pairs.
pub fn list_appearance_presets(
    bridge: &Bridge,
    done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn("list_appearance_presets", vec![], done);
}

/// (id, name) for each preset in a `list_appearance_presets` reply (`{"presets":[{"name","file"}]}`).
/// The id is the file name, which is what `update_instance` accepts as `appearance_preset`.
pub fn preset_pairs(reply: &Value) -> Vec<(String, String)> {
    reply["presets"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| {
            let file = p["file"].as_str().unwrap_or_default();
            let id = std::path::Path::new(file)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or_default();
            (
                id.to_owned(),
                p["name"].as_str().unwrap_or_default().to_owned(),
            )
        })
        .collect()
}

/// The dropdown label for a saved preset id: the preset's name, or "Automatic" for "" and unknown ids.
pub fn appearance_name(pairs: &[(String, String)], id: &str) -> String {
    pairs
        .iter()
        .find(|(pid, _)| !id.is_empty() && pid == id)
        .map_or_else(|| AUTOMATIC.to_owned(), |(_, name)| name.clone())
}

/// The preset id to save for a dropdown label: "" for "Automatic", otherwise the matching preset's id.
pub fn appearance_id(pairs: &[(String, String)], name: &str) -> String {
    pairs
        .iter()
        .find(|(_, pname)| pname == name)
        .map_or_else(String::new, |(id, _)| id.clone())
}

/// The dropdown labels, "Automatic" first.
pub fn appearance_labels(pairs: &[(String, String)]) -> Vec<String> {
    std::iter::once(AUTOMATIC.to_owned())
        .chain(pairs.iter().map(|(_, name)| name.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn presets_map_file_stems_to_ids_and_names() {
        let reply = json!({"presets": [
            {"name": "Night Cherry", "file": "night-cherry.json"},
            {"name": "Dim", "file": "dim_2.json"},
        ]});
        let pairs = preset_pairs(&reply);
        assert_eq!(
            pairs[0],
            ("night-cherry".to_owned(), "Night Cherry".to_owned())
        );
        assert_eq!(pairs[1], ("dim_2".to_owned(), "Dim".to_owned()));
        assert!(preset_pairs(&json!({})).is_empty());
    }

    #[test]
    fn automatic_is_the_empty_id_and_unknown_ids_fall_back_to_it() {
        let pairs = vec![("dim".to_owned(), "Dim".to_owned())];
        assert_eq!(appearance_name(&pairs, ""), AUTOMATIC);
        assert_eq!(appearance_name(&pairs, "gone"), AUTOMATIC);
        assert_eq!(appearance_name(&pairs, "dim"), "Dim");
        assert_eq!(appearance_id(&pairs, AUTOMATIC), "");
        assert_eq!(appearance_id(&pairs, "Dim"), "dim");
        assert_eq!(appearance_labels(&pairs), [AUTOMATIC, "Dim"]);
    }
}
