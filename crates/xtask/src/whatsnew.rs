//! `cargo xtask whatsnew [--check]`: write `crates/vx-ui/assets/web/changelog.json` (the Home card's bundled notes) from
//! CHANGELOG.md, so a release is written once. `cargo xtask package` runs it first; the Flatpak build uses the
//! committed file, and the test below keeps that file in step with CHANGELOG.md.
//! Versions up to `LEGACY_LAST` keep their hand-written entries in `vx-ui/src/whatsnew.rs`.

use std::path::Path;

const LEGACY_LAST: &str = "1.0.7";
const MAX_ITEMS: usize = 4;
const MAX_CHARS: usize = 220;
pub const OUT: &str = "crates/vx-ui/assets/web/changelog.json";

/// `1.2.3` (a leading `v` and a `-pre` or `+build` suffix are ignored) -> (1, 2, 3); None when it is not three numbers.
fn parse_version(v: &str) -> Option<(u64, u64, u64)> {
    let core = v.trim().trim_start_matches('v').split(['-', '+']).next()?;
    let mut p = core.split('.');
    let t = (
        p.next()?.parse().ok()?,
        p.next()?.parse().ok()?,
        p.next()?.parse().ok()?,
    );
    p.next().is_none().then_some(t)
}

/// `## [1.2.3] - 2026-01-02` -> ("1.2.3", "2026-01-02"); the date is "" unless it is YYYY-MM-DD.
fn heading(line: &str) -> Option<(&str, &str)> {
    let rest = line.strip_prefix("## [")?;
    let (v, tail) = rest.split_once(']')?;
    let date = tail
        .trim_start()
        .strip_prefix('-')
        .map(|d| d.trim_start())
        .and_then(|d| d.split_whitespace().next())
        .unwrap_or("");
    let ok = date.len() == 10
        && date.bytes().enumerate().all(|(i, b)| match i {
            4 | 7 => b == b'-',
            _ => b.is_ascii_digit(),
        });
    Some((v, if ok { date } else { "" }))
}

struct Entry {
    version: String,
    date: String,
    items: Vec<String>,
}

fn entries(text: &str) -> Vec<Entry> {
    let legacy = parse_version(LEGACY_LAST);
    let mut out: Vec<Entry> = Vec::new();
    let mut open = false;
    for line in text.lines() {
        if let Some((v, date)) = heading(line) {
            let newer = parse_version(v).is_some_and(|p| Some(p) > legacy);
            open = newer;
            if newer {
                out.push(Entry {
                    version: v.into(),
                    date: date.into(),
                    items: vec![],
                });
            }
        } else if open && line.starts_with("- ") {
            let cur = out.last_mut().expect("an open entry");
            if cur.items.len() < MAX_ITEMS {
                let s: String = line[2..]
                    .chars()
                    .filter(|c| !matches!(c, '`' | '*'))
                    .collect();
                let s = s.trim();
                cur.items.push(if s.chars().count() <= MAX_CHARS {
                    s.to_string()
                } else {
                    let cut: String = s.chars().take(MAX_CHARS - 1).collect();
                    format!("{}…", cut.trim_end())
                });
            }
        }
    }
    out.retain(|e| !e.items.is_empty());
    out
}

fn q(s: &str) -> String {
    serde_json::to_string(s).expect("a string is JSON")
}

/// The file's text: a JSON list, one space of indent per level, a final newline.
pub fn render(text: &str) -> String {
    let list = entries(text);
    if list.is_empty() {
        return "[]\n".into();
    }
    let body: Vec<String> = list
        .iter()
        .map(|e| {
            let items: Vec<String> = e.items.iter().map(|i| format!("   {}", q(i))).collect();
            format!(
                " {{\n  \"version\": {},\n  \"date\": {},\n  \"items\": [\n{}\n  ]\n }}",
                q(&e.version),
                q(&e.date),
                items.join(",\n")
            )
        })
        .collect();
    format!("[\n{}\n]\n", body.join(",\n"))
}

pub fn run(root: &Path, check: bool) -> Result<(), String> {
    let log = std::fs::read_to_string(root.join("CHANGELOG.md"))
        .map_err(|e| format!("CHANGELOG.md: {e}"))?;
    let want = render(&log);
    let out = root.join(OUT);
    if check {
        let have = std::fs::read_to_string(&out).unwrap_or_default();
        return if have == want {
            Ok(())
        } else {
            Err(format!(
                "{OUT} is out of step with CHANGELOG.md: run `cargo xtask whatsnew`"
            ))
        };
    }
    std::fs::write(&out, want).map_err(|e| format!("{OUT}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_committed_notes_follow_the_changelog() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        run(&root, true).unwrap();
    }

    #[test]
    fn the_newest_entry_is_the_running_version() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let log = std::fs::read_to_string(root.join("CHANGELOG.md")).unwrap();
        assert_eq!(entries(&log)[0].version, vx_core::release_info::VERSION);
    }

    #[test]
    fn old_and_malformed_headings_are_skipped_and_items_are_cut() {
        let long = "x".repeat(300);
        let log = format!(
            "# Log\n\n## [Unreleased]\n- no\n\n## [1.2.0] - 2026-01-02\n- `one` **two**\n- b\n- c\n- d\n- e\n\n## [1.1.0]\n- {long}\n\n## [1.0.7] - 2026-11-08\n- old\n"
        );
        let e = entries(&log);
        assert_eq!(e.len(), 2);
        assert_eq!(
            (e[0].version.as_str(), e[0].date.as_str()),
            ("1.2.0", "2026-01-02")
        );
        assert_eq!(e[0].items, ["one two", "b", "c", "d"]);
        assert_eq!(e[1].date, "");
        assert_eq!(e[1].items[0].chars().count(), MAX_CHARS);
        assert!(e[1].items[0].ends_with('…'));
    }
}
