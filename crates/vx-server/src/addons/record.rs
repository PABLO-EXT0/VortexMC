//! addons.json in the server folder: what the launcher installed, so updates and removals know which file is which.
//! A file that is not listed here is a manual add-on (found by scanning the folder).

use super::files;
use serde_json::{json, Value};
use std::path::Path;
use vx_core::fsutil::{read_json, write_json};
use vx_core::{VxError, VxResult};

pub const FILE: &str = "addons.json";
pub const FORMAT: i64 = 1;

#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    pub project_id: String,
    pub version_id: String,
    /// The enabled name, without the ".disabled" suffix.
    pub file_name: String,
    pub title: String,
    pub version_number: String,
    /// Installed because another add-on needs it.
    pub dependency: bool,
    /// Unix seconds.
    pub installed: f64,
}

impl Record {
    pub fn to_json(&self) -> Value {
        json!({
            "project_id": self.project_id,
            "version_id": self.version_id,
            "file_name": self.file_name,
            "title": self.title,
            "version_number": self.version_number,
            "dependency": self.dependency,
            "installed": self.installed,
        })
    }

    /// None when the entry is damaged: no usable file name.
    pub fn from_json(v: &Value) -> Option<Self> {
        let file_name = v["file_name"].as_str()?;
        if !files::safe_jar_name(file_name) {
            return None;
        }
        let text = |k: &str| v[k].as_str().unwrap_or("").to_string();
        Some(Self {
            project_id: text("project_id"),
            version_id: text("version_id"),
            file_name: file_name.to_string(),
            title: text("title"),
            version_number: text("version_number"),
            dependency: v["dependency"].as_bool().unwrap_or(false),
            installed: v["installed"].as_f64().unwrap_or(0.0),
        })
    }
}

fn damaged() -> VxError {
    VxError::error("The add-on list of this server is damaged")
}

/// The recorded add-ons. A missing file is an empty list; a damaged one is an error (never a silent reset, which
/// would forget the files it lists).
pub fn load(server_dir: &Path) -> VxResult<Vec<Record>> {
    let path = server_dir.join(FILE);
    if !path.exists() {
        return Ok(vec![]);
    }
    let v = read_json(&path).ok_or_else(damaged)?;
    v["addons"]
        .as_array()
        .ok_or_else(damaged)?
        .iter()
        .map(|r| Record::from_json(r).ok_or_else(damaged))
        .collect()
}

pub fn save(server_dir: &Path, records: &[Record]) -> VxResult<()> {
    let list: Vec<Value> = records.iter().map(Record::to_json).collect();
    write_json(
        &server_dir.join(FILE),
        &json!({"format": FORMAT, "addons": list}),
        false,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(file: &str) -> Record {
        Record {
            project_id: "alpha".into(),
            version_id: "v1".into(),
            file_name: file.into(),
            title: "Alpha".into(),
            version_number: "1.0.0".into(),
            dependency: false,
            installed: 1.5,
        }
    }

    #[test]
    fn save_then_load_keeps_every_field() {
        let d = tempfile::tempdir().unwrap();
        assert!(load(d.path()).unwrap().is_empty());
        save(d.path(), &[sample("alpha-1.0.0.jar")]).unwrap();
        assert_eq!(load(d.path()).unwrap(), vec![sample("alpha-1.0.0.jar")]);
    }

    #[test]
    fn a_damaged_file_is_an_error_not_an_empty_list() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join(FILE), "{not json").unwrap();
        assert!(load(d.path()).is_err());
    }

    #[test]
    fn an_entry_with_a_path_is_refused() {
        let v = json!({"file_name": "../evil.jar"});
        assert!(Record::from_json(&v).is_none());
    }
}
