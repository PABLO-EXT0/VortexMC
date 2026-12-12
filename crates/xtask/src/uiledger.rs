//! `cargo xtask uiledger {report,check [--upto Un],mark}`: the native-UI ledger (docs/native-ui/ledger/*.json, made by
//! the original generator on branch `python-archive`). Same row format and `mark` as the backend ledger; phases are U0..U10.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use vx_ledger::Row;

pub const PHASES: &[&str] = &[
    "U0", "U1", "U2", "U3", "U4", "U5", "U6", "U7", "U8", "U9", "U10",
];
/// Kinds that must have a Rust counterpart file (`rust_path`) unless `n/a`.
const NEEDS_RUST: &[&str] = &["page", "component", "layout"];
const KINDS: &[&str] = &[
    "page",
    "route",
    "component",
    "layout",
    "theme",
    "token",
    "preset",
    "font",
    "locale",
    "shortcut",
    "motion",
    "sound",
    "setting_control",
    "dialog",
    "event_use",
    "bridge_call",
    "test",
];

fn rank(p: &str) -> usize {
    PHASES.iter().position(|x| *x == p).unwrap_or(PHASES.len())
}

pub fn check(l: &BTreeMap<String, Vec<Row>>, root: &Path, upto: Option<&str>) -> Vec<String> {
    let limit = upto.map(rank).unwrap_or(usize::MAX);
    let mut out = Vec::new();
    let mut ids = BTreeSet::new();
    for k in KINDS {
        if l.get(*k).map_or(0, Vec::len) == 0 {
            out.push(format!("ledger file {k}.json is missing or empty"));
        }
    }
    for r in l.values().flatten() {
        if !ids.insert(r.id.as_str()) {
            out.push(format!("{}: duplicate id", r.id));
        }
        if !vx_ledger::STATUSES.contains(&r.status.as_str()) {
            out.push(format!("{}: unknown status {:?}", r.id, r.status));
        }
        if rank(&r.phase) > limit {
            continue;
        }
        let has_rust = r.rust_path.as_deref().is_some_and(|p| !p.is_empty());
        match r.status.as_str() {
            "todo" => out.push(format!("{}: todo (phase {})", r.id, r.phase)),
            "disputed" => out.push(format!("{}: disputed, needs a human: {}", r.id, r.notes)),
            "n/a" if r.notes.trim().is_empty() => {
                out.push(format!("{}: n/a without a reason in notes", r.id))
            }
            "done" | "verified" => {
                if r.test.as_deref().unwrap_or("").is_empty() {
                    out.push(format!("{}: {} without a test", r.id, r.status));
                }
                if NEEDS_RUST.contains(&r.kind.as_str()) && !has_rust {
                    out.push(format!("{}: no Rust counterpart (rust_path empty)", r.id));
                }
                // a row may name several files, separated by ';'
                for p in r
                    .rust_path
                    .as_deref()
                    .unwrap_or("")
                    .split(';')
                    .map(str::trim)
                    .filter(|p| !p.is_empty())
                {
                    if !root.join(p).exists() {
                        out.push(format!("{}: rust_path {p} does not exist", r.id));
                    }
                }
            }
            _ => {}
        }
    }
    out
}

pub fn report(l: &BTreeMap<String, Vec<Row>>) -> String {
    let mut s = String::from("kind              total   todo   done verified    n/a disputed\n");
    for (kind, rows) in l {
        let n = |st: &str| rows.iter().filter(|r| r.status == st).count();
        s += &format!(
            "{kind:16}{:7}{:7}{:7}{:9}{:7}{:9}\n",
            rows.len(),
            n("todo"),
            n("done"),
            n("verified"),
            n("n/a"),
            n("disputed")
        );
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: &str, kind: &str, status: &str, test: Option<&str>, rust: Option<&str>) -> Row {
        Row {
            id: id.into(),
            kind: kind.into(),
            source: "x".into(),
            phase: "U2".into(),
            status: status.into(),
            rust_path: rust.map(Into::into),
            test: test.map(Into::into),
            notes: String::new(),
            extra: Default::default(),
        }
    }

    #[test]
    fn gate() {
        let mut l = BTreeMap::new();
        l.insert(
            "component".into(),
            vec![
                row("component/a", "component", "done", Some("t"), None),
                row("component/b", "component", "todo", None, None),
                row("component/c", "component", "done", None, Some("Cargo.toml")),
            ],
        );
        let p = check(&l, Path::new(env!("CARGO_MANIFEST_DIR")), Some("U2"));
        assert!(p
            .iter()
            .any(|x| x.contains("component/a: no Rust counterpart")));
        assert!(p.iter().any(|x| x.contains("component/b: todo")));
        assert!(p
            .iter()
            .any(|x| x.contains("component/c: done without a test")));
        assert!(check(&l, Path::new("."), Some("U1"))
            .iter()
            .all(|x| !x.contains("component/")));
    }
}
