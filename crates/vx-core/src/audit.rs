//! Local audit log (core/audit.py): one JSON line per delete, restore, purge or similar action.

use crate::pyjson;
use serde_json::{Map, Value};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

pub const MAX_LINES: usize = 2000;
pub const TRIM_AT: usize = MAX_LINES + 200;
pub const FIELD_LIMIT: usize = 160;

fn clean(v: &Value) -> Value {
    match v {
        Value::String(s) => Value::String(
            s.replace(['\n', '\r'], " ")
                .chars()
                .take(FIELD_LIMIT)
                .collect(),
        ),
        Value::Number(_) | Value::Bool(_) | Value::Null => v.clone(),
        other => Value::String(
            crate::config::rules::py_str(other)
                .chars()
                .take(FIELD_LIMIT)
                .collect(),
        ),
    }
}

pub struct AuditLog {
    pub path: PathBuf,
    lines: Mutex<usize>,
}

impl AuditLog {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let n = std::fs::read(&path)
            .map(|b| b.split(|c| *c == b'\n').filter(|l| !l.is_empty()).count())
            .unwrap_or(0);
        Self {
            path,
            lines: Mutex::new(n),
        }
    }

    /// Never breaks the action it records: a failure is only logged.
    pub fn record(&self, action: &str, fields: &[(&str, Value)]) {
        let t = (crate::now() * 10.0).round() / 10.0;
        let mut entry = Map::new();
        entry.insert("t".into(), Value::from(t));
        entry.insert("action".into(), clean(&Value::String(action.into())));
        for (k, v) in fields {
            entry.insert((*k).into(), clean(v));
        }
        let line = pyjson::dumps(&Value::Object(entry), pyjson::Style::Compact) + "\n";
        let mut lines = self.lines.lock().unwrap();
        let result = (|| -> std::io::Result<()> {
            if let Some(p) = self.path.parent() {
                std::fs::create_dir_all(p)?;
            }
            std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&self.path)?
                .write_all(line.as_bytes())?;
            *lines += 1;
            if *lines > TRIM_AT {
                self.trim(&mut lines);
            }
            Ok(())
        })();
        if let Err(e) = result {
            tracing::warn!("Could not write the audit log: {e}");
        }
    }

    fn trim(&self, lines: &mut usize) {
        let result = (|| -> std::io::Result<usize> {
            let text = std::fs::read_to_string(&self.path)?;
            let all: Vec<&str> = text.lines().collect();
            let keep = &all[all.len().saturating_sub(MAX_LINES)..];
            let tmp = crate::fsutil::with_suffix(&self.path, ".tmp");
            std::fs::write(&tmp, keep.join("\n") + "\n")?;
            std::fs::rename(&tmp, &self.path)?;
            Ok(keep.len())
        })();
        match result {
            Ok(n) => *lines = n,
            Err(e) => tracing::warn!("Could not trim the audit log: {e}"),
        }
    }

    /// Newest first. Lines that are not valid JSON objects are skipped.
    pub fn tail(&self, limit: usize) -> Vec<Value> {
        let _g = self.lines.lock().unwrap();
        let Ok(text) = std::fs::read_to_string(&self.path) else {
            return vec![];
        };
        let all: Vec<&str> = text.lines().collect();
        let take = limit.max(1);
        all[all.len().saturating_sub(take)..]
            .iter()
            .rev()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .filter(Value::is_object)
            .collect()
    }

    /// Remove every entry. Returns how many there were.
    pub fn clear(&self) -> usize {
        let mut lines = self.lines.lock().unwrap();
        match std::fs::remove_file(&self.path) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                tracing::warn!("Could not clear the audit log: {e}");
                return 0;
            }
        }
        std::mem::take(&mut *lines)
    }
}
