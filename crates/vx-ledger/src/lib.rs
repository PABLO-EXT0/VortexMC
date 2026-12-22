//! The Feature Ledger (docs/rust-rewrite/ledger/*.json): what "nothing lost" means, checked by machine.
//!
//! Rows come from the original generator (branch `python-archive`). A row moves `todo -> done` when Rust code and a test exist,
//! `done -> verified` when that test passes in CI. `n/a` needs a reason in `notes`; `disputed` stops the gate until a
//! human decides.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Phase order from PLAN.md section 5.
pub const PHASES: &[&str] = &[
    "0", "1", "2", "3", "4a", "4b", "5", "6", "7", "8", "9", "10", "11", "12", "13",
];

/// Known phases that sit outside the numbered gate: rows here are checked only by the full (cutover) gate, never by
/// `--upto`. `native-ui` holds the rows that belong to the native UI.
pub const NON_GATING_PHASES: &[&str] = &["native-ui"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Row {
    pub id: String,
    pub kind: String,
    pub source: String,
    pub phase: String,
    pub status: String,
    pub rust_path: Option<String>,
    pub test: Option<String>,
    #[serde(default)]
    pub notes: String,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

impl Row {
    /// The bare method / key name: `api/get_config` -> `get_config` (a `#2` suffix marks a generator duplicate).
    pub fn name(&self) -> &str {
        let rest = self.id.split_once('/').map(|(_, r)| r).unwrap_or(&self.id);
        rest.split('#').next().unwrap_or(rest)
    }
}

pub fn phase_rank(phase: &str) -> usize {
    PHASES
        .iter()
        .position(|p| *p == phase)
        .unwrap_or(PHASES.len())
}

/// Every row of every ledger file, keyed by file stem.
pub fn load(dir: &Path) -> Result<BTreeMap<String, Vec<Row>>, String> {
    let mut out = BTreeMap::new();
    let entries =
        std::fs::read_dir(dir).map_err(|e| format!("cannot read {}: {e}", dir.display()))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let rows: Vec<Row> =
            serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        let stem = path.file_stem().unwrap().to_string_lossy().into_owned();
        out.insert(stem, rows);
    }
    if out.is_empty() {
        return Err(format!("no ledger files in {}", dir.display()));
    }
    Ok(out)
}

pub const STATUSES: &[&str] = &["todo", "done", "verified", "n/a", "disputed"];

/// Gate problems. `upto` limits the gate to rows of phases up to and including that one (None = every row, the
/// cutover gate). `registered` is the Rust handler registry (`vx_shell::registered_methods`).
pub fn check(
    ledger: &BTreeMap<String, Vec<Row>>,
    registered: &[&str],
    upto: Option<&str>,
) -> Vec<String> {
    let limit = upto.map(phase_rank).unwrap_or(usize::MAX);
    let registered: BTreeSet<&str> = registered.iter().copied().collect();
    let mut problems = Vec::new();
    let mut api_names = BTreeSet::new();
    let mut ids = BTreeSet::new();
    for rows in ledger.values() {
        for r in rows {
            if !ids.insert(r.id.as_str()) {
                problems.push(format!("{}: duplicate id", r.id));
            }
            if !STATUSES.contains(&r.status.as_str()) {
                problems.push(format!("{}: unknown status {:?}", r.id, r.status));
            }
            if r.kind == "api" {
                api_names.insert(r.name().to_string());
            }
            // A misspelled phase ranks last, so the `--upto` gate would skip it. Report it, and keep it in every gate.
            let known_phase =
                PHASES.contains(&r.phase.as_str()) || NON_GATING_PHASES.contains(&r.phase.as_str());
            if !known_phase {
                problems.push(format!("{}: unknown phase {:?}", r.id, r.phase));
            } else if phase_rank(&r.phase) > limit {
                continue;
            }
            match r.status.as_str() {
                "todo" => problems.push(format!("{}: todo (phase {})", r.id, r.phase)),
                "disputed" => {
                    problems.push(format!("{}: disputed, needs a human: {}", r.id, r.notes))
                }
                "n/a" if r.notes.trim().is_empty() => {
                    problems.push(format!("{}: n/a without a reason in notes", r.id))
                }
                "done" | "verified" if r.test.as_deref().unwrap_or("").is_empty() => {
                    problems.push(format!("{}: {} without a test", r.id, r.status))
                }
                _ => {}
            }
            if r.kind == "api" && r.status != "n/a" && !registered.contains(r.name()) {
                problems.push(format!("{}: no Rust handler registered", r.id));
            }
        }
    }
    for name in &registered {
        if !api_names.contains(*name) {
            problems.push(format!(
                "registered method {name} has no ledger row (the UI never calls it)"
            ));
        }
    }
    problems
}

/// Counts per kind and status, then per phase and status.
pub fn report(ledger: &BTreeMap<String, Vec<Row>>) -> String {
    let mut by_kind: BTreeMap<&str, BTreeMap<&str, usize>> = BTreeMap::new();
    let mut by_phase: BTreeMap<usize, BTreeMap<&str, usize>> = BTreeMap::new();
    for rows in ledger.values() {
        for r in rows {
            *by_kind
                .entry(&r.kind)
                .or_default()
                .entry(&r.status)
                .or_default() += 1;
            *by_phase
                .entry(phase_rank(&r.phase))
                .or_default()
                .entry(&r.status)
                .or_default() += 1;
        }
    }
    let line = |label: &str, counts: &BTreeMap<&str, usize>| {
        let total: usize = counts.values().sum();
        let cells: Vec<String> = STATUSES
            .iter()
            .map(|s| format!("{s}={}", counts.get(s).copied().unwrap_or(0)))
            .collect();
        format!("{label:<14} {total:>5}  {}\n", cells.join(" "))
    };
    let mut out = String::from("by kind\n");
    for (k, c) in &by_kind {
        out += &line(k, c);
    }
    out += "\nby phase\n";
    for (p, c) in &by_phase {
        out += &line(PHASES.get(*p).copied().unwrap_or("?"), c);
    }
    out
}

/// Set fields on rows matched by id (used by `xtask ledger mark`). Returns how many rows changed.
pub fn mark(
    ledger: &mut BTreeMap<String, Vec<Row>>,
    ids: &[String],
    status: &str,
    rust_path: Option<&str>,
    test: Option<&str>,
    notes: Option<&str>,
) -> usize {
    let mut n = 0;
    for rows in ledger.values_mut() {
        for r in rows.iter_mut() {
            if ids.iter().any(|i| i == &r.id) {
                r.status = status.to_string();
                if let Some(p) = rust_path {
                    r.rust_path = Some(p.to_string());
                }
                if let Some(t) = test {
                    r.test = Some(t.to_string());
                }
                if let Some(t) = notes {
                    r.notes = t.to_string();
                }
                n += 1;
            }
        }
    }
    n
}

pub fn save(dir: &Path, ledger: &BTreeMap<String, Vec<Row>>) -> Result<(), String> {
    for (stem, rows) in ledger {
        let mut buf = Vec::new();
        let fmt = serde_json::ser::PrettyFormatter::with_indent(b" ");
        let mut ser = serde_json::Serializer::with_formatter(&mut buf, fmt);
        serde::Serialize::serialize(rows, &mut ser).map_err(|e| e.to_string())?;
        let mut text = String::from_utf8(buf).map_err(|e| e.to_string())?;
        text.push('\n');
        std::fs::write(dir.join(format!("{stem}.json")), text).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(id: &str, kind: &str, phase: &str, status: &str, test: Option<&str>) -> Row {
        Row {
            id: id.into(),
            kind: kind.into(),
            source: "x".into(),
            phase: phase.into(),
            status: status.into(),
            rust_path: None,
            test: test.map(Into::into),
            notes: String::new(),
            extra: Default::default(),
        }
    }

    #[test]
    fn gate_rules() {
        let mut l = BTreeMap::new();
        l.insert(
            "api".to_string(),
            vec![
                r("api/a", "api", "1", "done", Some("t")),
                r("api/b", "api", "1", "done", None),
                r("api/c", "api", "5", "todo", None),
            ],
        );
        let p = check(&l, &["a", "b", "zzz"], Some("4b"));
        assert!(p.iter().any(|x| x.contains("api/b: done without a test")));
        assert!(p.iter().any(|x| x.contains("zzz has no ledger row")));
        assert!(
            !p.iter().any(|x| x.contains("api/c")),
            "phase 5 is outside --upto 4b"
        );
        let all = check(&l, &["a", "b"], None);
        assert!(all.iter().any(|x| x.contains("api/c: todo")));
        assert!(all.iter().any(|x| x.contains("api/c: no Rust handler")));
    }

    #[test]
    fn misspelled_phase_is_reported_even_under_upto() {
        let mut l = BTreeMap::new();
        l.insert(
            "api".to_string(),
            vec![r("api/x", "api", "4c", "todo", None)],
        );
        let p = check(&l, &["x"], Some("4b"));
        assert!(p.iter().any(|x| x.contains("api/x: unknown phase")));
        assert!(p.iter().any(|x| x.contains("api/x: todo")));
    }

    #[test]
    fn native_ui_is_known_and_skipped_under_upto() {
        let mut l = BTreeMap::new();
        l.insert(
            "api".to_string(),
            vec![r("api/n", "api", "native-ui", "todo", None)],
        );
        let upto = check(&l, &["n"], Some("8"));
        assert!(
            !upto.iter().any(|x| x.contains("unknown phase")),
            "native-ui is a known phase"
        );
        assert!(
            !upto.iter().any(|x| x.contains("api/n")),
            "native-ui is outside --upto 8"
        );
        let all = check(&l, &["n"], None);
        assert!(all.iter().any(|x| x.contains("api/n: todo")));
    }

    #[test]
    fn phase_order() {
        assert!(phase_rank("4a") < phase_rank("4b") && phase_rank("4b") < phase_rank("5"));
    }
}
