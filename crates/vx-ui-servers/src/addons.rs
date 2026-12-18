//! Mods (Fabric) and plugins (Paper, Purpur): the installed list, search hits and versions, as the page shows them.
//! Shapes follow vx-server addons (`server_addon_list`, `server_addon_search`, `server_addon_versions`).

use serde_json::Value;

/// One installed add-on. `enabled` is false for a jar renamed to .disabled; `missing` when its file is gone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AddonRow {
    pub file_name: String,
    pub title: String,
    pub project_id: String,
    pub version: String,
    pub enabled: bool,
    pub missing: bool,
    /// Put there by another add-on; it stays unless its owner is removed.
    pub dependency: bool,
    /// A jar the launcher did not install (copied in by hand).
    pub manual: bool,
}

impl AddonRow {
    /// The line under the title: version, then what it is.
    pub fn detail(&self) -> String {
        let mut parts = Vec::new();
        if !self.version.is_empty() {
            parts.push(self.version.clone());
        }
        if self.manual {
            parts.push("added by hand".to_string());
        }
        if self.dependency {
            parts.push("needed by another add-on".to_string());
        }
        if self.missing {
            parts.push("file missing".to_string());
        } else if !self.enabled {
            parts.push("off".to_string());
        }
        parts.join("  ·  ")
    }
}

/// The installed list (`server_addon_list`): a JSON array. Missing files stay in the list so they can be removed.
pub fn installed_rows(v: &Value) -> Vec<AddonRow> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| {
            let file_name = a["file_name"]
                .as_str()
                .filter(|s| !s.is_empty())?
                .to_string();
            let title = a["title"]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or(&file_name)
                .to_string();
            Some(AddonRow {
                title,
                file_name,
                project_id: a["project_id"].as_str().unwrap_or("").to_string(),
                version: a["version_number"].as_str().unwrap_or("").to_string(),
                enabled: a["enabled"].as_bool().unwrap_or(false),
                missing: a["missing"].as_bool().unwrap_or(false),
                dependency: a["dependency"].as_bool().unwrap_or(false),
                manual: a["manual"].as_bool().unwrap_or(false),
            })
        })
        .collect()
}

/// One search result (Modrinth, through the bridge).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchHit {
    pub project_id: String,
    pub title: String,
    pub summary: String,
    pub author: String,
    pub downloads: i64,
}

impl SearchHit {
    /// "1.2k downloads" style line.
    pub fn downloads_label(&self) -> String {
        match self.downloads {
            n if n >= 1_000_000 => format!("{:.1}M downloads", n as f64 / 1_000_000.0),
            n if n >= 1_000 => format!("{:.1}k downloads", n as f64 / 1_000.0),
            n => format!("{n} downloads"),
        }
    }
}

/// The hits of `server_addon_search` ({hits, total, offset, stale}); hits without a project id are dropped.
pub fn search_hits(v: &Value) -> Vec<SearchHit> {
    v["hits"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|h| {
            let project_id = h["id"].as_str().filter(|s| !s.is_empty())?.to_string();
            let title = h["title"]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or(&project_id)
                .to_string();
            Some(SearchHit {
                project_id,
                title,
                summary: h["summary"].as_str().unwrap_or("").to_string(),
                author: h["author"].as_str().unwrap_or("").to_string(),
                downloads: h["downloads"].as_i64().unwrap_or(0),
            })
        })
        .collect()
}

/// One version a project offers for this server (`server_addon_versions`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VersionRow {
    pub version_id: String,
    pub number: String,
    pub channel: String,
    pub downloadable: bool,
}

impl VersionRow {
    /// The channel is shown unless it is the plain release.
    pub fn label(&self) -> String {
        if self.channel.is_empty() || self.channel == "release" {
            self.number.clone()
        } else {
            format!("{}  ·  {}", self.number, self.channel)
        }
    }
}

pub fn version_rows(v: &Value) -> Vec<VersionRow> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| {
            let version_id = x["id"].as_str().filter(|s| !s.is_empty())?.to_string();
            let number = x["number"]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or(&version_id)
                .to_string();
            Some(VersionRow {
                version_id,
                number,
                channel: x["channel"].as_str().unwrap_or("release").to_string(),
                downloadable: x["downloadable"].as_bool().unwrap_or(false),
            })
        })
        .collect()
}

/// Text for the install result: what was added and what it replaced (`server_addon_install` replies
/// {installed, replaced}; the replaced files are named by file name).
pub fn install_message(title: &str, reply: &Value) -> String {
    let replaced = reply["replaced"].as_array().map(Vec::len).unwrap_or(0);
    match replaced {
        0 => format!("Installed {title}."),
        1 => format!("Installed {title}. It replaced the version you had."),
        n => format!("Installed {title}. It replaced {n} older files."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn installed_rows_read_every_flag() {
        let v = json!([
            {"file_name": "sodium.jar", "title": "Sodium", "project_id": "AANo", "version_number": "0.6.0",
             "enabled": true, "missing": false, "dependency": false, "manual": false},
            {"file_name": "x.jar.disabled", "title": "", "enabled": false, "manual": true, "missing": true, "dependency": true},
            {"title": "no file name"}
        ]);
        let rows = installed_rows(&v);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].title, "Sodium");
        assert!(rows[0].enabled);
        assert_eq!(
            rows[1].title, "x.jar.disabled",
            "a missing title falls back to the file name"
        );
        assert!(rows[1].manual && rows[1].dependency && rows[1].missing);
    }

    #[test]
    fn the_detail_line_says_what_state_an_add_on_is_in() {
        let mut row = installed_rows(&json!([{"file_name": "a.jar", "title": "A", "version_number": "1.0", "enabled": true}]))
            .remove(0);
        assert_eq!(row.detail(), "1.0");
        row.enabled = false;
        assert_eq!(row.detail(), "1.0  ·  off");
        row.missing = true;
        assert_eq!(row.detail(), "1.0  ·  file missing");
    }

    #[test]
    fn search_hits_need_a_project_id() {
        let v = json!({"hits": [
            {"id": "P1", "title": "Lithium", "summary": "Faster", "author": "jelly", "downloads": 1500},
            {"title": "No id"},
            {"id": "P2", "downloads": 3}
        ], "total": 2, "offset": 0, "stale": false});
        let hits = search_hits(&v);
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].title, "Lithium");
        assert_eq!(hits[1].title, "P2");
        assert_eq!(hits[0].downloads_label(), "1.5k downloads");
        assert_eq!(hits[1].downloads_label(), "3 downloads");
        assert!(search_hits(&json!({})).is_empty());
    }

    #[test]
    fn large_download_counts_read_in_millions() {
        let hit = SearchHit {
            project_id: "p".into(),
            title: "t".into(),
            summary: String::new(),
            author: String::new(),
            downloads: 2_500_000,
        };
        assert_eq!(hit.downloads_label(), "2.5M downloads");
    }

    #[test]
    fn versions_show_their_channel_when_not_release() {
        let v = json!([
            {"id": "V1", "number": "2.0.0", "channel": "release", "downloadable": true},
            {"id": "V2", "number": "2.1.0-beta", "channel": "beta", "downloadable": false},
            {"number": "no id"}
        ]);
        let rows = version_rows(&v);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].label(), "2.0.0");
        assert_eq!(rows[1].label(), "2.1.0-beta  ·  beta");
        assert!(!rows[1].downloadable);
    }

    #[test]
    fn install_message_says_what_was_replaced() {
        assert_eq!(
            install_message("Lithium", &json!({"installed": [], "replaced": []})),
            "Installed Lithium."
        );
        assert_eq!(
            install_message("Lithium", &json!({"replaced": ["a.jar"]})),
            "Installed Lithium. It replaced the version you had."
        );
        assert_eq!(
            install_message("Lithium", &json!({"replaced": ["a.jar", "b.jar"]})),
            "Installed Lithium. It replaced 2 older files."
        );
    }
}
