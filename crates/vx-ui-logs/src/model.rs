//! The log viewer's lines, without any Slint types: a capped buffer of (level, text) pairs with a
//! sequence number for the game console, and the case-insensitive filter the sheet shows.

use serde_json::Value;
use std::collections::VecDeque;

/// Lines kept in memory. The oldest go first.
pub const CAP: usize = 5000;
/// Most lines the sheet shows after filtering (the newest matches).
pub const SHOW_CAP: usize = 2000;

/// The level of a launcher log line, read from its text.
pub fn level_of(line: &str) -> &'static str {
    if line.contains("ERROR") {
        "error"
    } else if line.contains("WARN") {
        "warn"
    } else if line.contains("DEBUG") || line.contains("TRACE") {
        "debug"
    } else {
        "info"
    }
}

#[derive(Debug, Default)]
pub struct LogStore {
    lines: VecDeque<(String, String)>,
    /// The newest game console sequence number taken in. Lines at or below it are skipped.
    pub last_seq: u64,
}

impl LogStore {
    fn push(&mut self, level: String, text: String) {
        if self.lines.len() == CAP {
            self.lines.pop_front();
        }
        self.lines.push_back((level, text));
    }

    /// Adds game console lines (`{seq, level, text}`), skipping any whose seq was already taken in.
    pub fn push_game(&mut self, lines: &[Value]) {
        // A batch that starts at seq 1 after seqs were taken in is a new game session: start over.
        if self.last_seq > 0 && lines.first().and_then(|v| v["seq"].as_u64()) == Some(1) {
            self.clear();
        }
        for v in lines {
            let seq = v["seq"].as_u64().unwrap_or(0);
            if seq <= self.last_seq {
                continue;
            }
            self.last_seq = seq;
            let level = v["level"].as_str().unwrap_or("info").to_string();
            let text = v["text"].as_str().unwrap_or("").to_string();
            self.push(level, text);
        }
    }

    /// Replaces every line with the launcher log, oldest first. The level comes from each line's text.
    /// Returns false, and changes nothing, when the lines are the same as the ones held.
    pub fn set_launcher(&mut self, lines: Vec<String>) -> bool {
        let same = self.lines.len() == lines.len()
            && self
                .lines
                .iter()
                .zip(&lines)
                .all(|((_, text), line)| text == line);
        if same {
            return false;
        }
        self.lines.clear();
        for line in lines {
            let level = level_of(&line);
            self.push(level.to_string(), line);
        }
        true
    }

    pub fn clear(&mut self) {
        self.lines.clear();
        self.last_seq = 0;
    }

    pub fn total(&self) -> usize {
        self.lines.len()
    }

    /// The lines whose text contains `filter` (case-insensitive), oldest first. At most the newest
    /// `SHOW_CAP` matches are returned.
    pub fn filtered(&self, filter: &str) -> Vec<(String, String)> {
        let needle = filter.to_lowercase();
        let mut out: Vec<(String, String)> = self
            .lines
            .iter()
            .rev()
            .filter(|(_, text)| text.to_lowercase().contains(&needle))
            .take(SHOW_CAP)
            .cloned()
            .collect();
        out.reverse();
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn game(seq: u64, text: &str) -> Value {
        json!({"seq": seq, "level": "info", "text": text})
    }

    #[test]
    fn cap_drops_the_oldest_lines() {
        let mut s = LogStore::default();
        let batch: Vec<Value> = (1..=CAP as u64 + 10)
            .map(|i| game(i, &format!("line {i}")))
            .collect();
        s.push_game(&batch);
        assert_eq!(s.total(), CAP);
        // The sheet shows at most SHOW_CAP of the kept lines: the newest ones.
        let shown = s.filtered("");
        assert_eq!(shown.len(), SHOW_CAP);
        assert_eq!(
            shown.first().unwrap().1,
            format!("line {}", CAP + 10 - SHOW_CAP + 1)
        );
        assert_eq!(shown.last().unwrap().1, format!("line {}", CAP + 10));
    }

    #[test]
    fn push_game_skips_seq_already_seen() {
        let mut s = LogStore::default();
        s.push_game(&[game(1, "a"), game(2, "b")]);
        s.push_game(&[game(2, "b"), game(3, "c")]);
        assert_eq!(s.total(), 3);
        assert_eq!(s.last_seq, 3);
        s.push_game(&[game(2, "b"), game(3, "c")]);
        assert_eq!(s.total(), 3);
    }

    #[test]
    fn level_is_read_from_launcher_text() {
        assert_eq!(level_of("[12:00] ERROR boom"), "error");
        assert_eq!(level_of("WARN slow disk"), "warn");
        assert_eq!(level_of("DEBUG x"), "debug");
        assert_eq!(level_of("TRACE x"), "debug");
        assert_eq!(level_of("Started"), "info");
        let mut s = LogStore::default();
        s.set_launcher(vec!["ERROR no".into(), "ok".into()]);
        s.set_launcher(vec!["WARN a".into(), "ok".into()]);
        let rows = s.filtered("");
        assert_eq!(rows[0].0, "warn");
        assert_eq!(rows[1].0, "info");
        assert_eq!(s.total(), 2);
    }

    #[test]
    fn set_launcher_reports_whether_lines_changed() {
        let mut s = LogStore::default();
        assert!(s.set_launcher(vec!["a".into(), "b".into()]));
        assert!(!s.set_launcher(vec!["a".into(), "b".into()]));
        assert!(s.set_launcher(vec!["a".into(), "c".into()]));
        assert!(s.set_launcher(vec!["a".into()]));
        assert_eq!(s.total(), 1);
    }

    #[test]
    fn new_game_session_restarts_at_seq_one() {
        let mut s = LogStore::default();
        s.push_game(&[game(1, "old 1"), game(2, "old 2"), game(3, "old 3")]);
        s.push_game(&[game(1, "new 1"), game(2, "new 2")]);
        assert_eq!(s.total(), 2);
        assert_eq!(s.last_seq, 2);
        assert_eq!(s.filtered("")[0].1, "new 1");
    }

    #[test]
    fn clear_empties_and_resets_seq() {
        let mut s = LogStore::default();
        s.push_game(&[game(4, "x")]);
        s.clear();
        assert_eq!(s.total(), 0);
        assert_eq!(s.last_seq, 0);
    }

    #[test]
    fn filter_is_case_insensitive_substring() {
        let mut s = LogStore::default();
        s.set_launcher(vec![
            "Java 21 ready".into(),
            "Skin saved".into(),
            "JAVA warn".into(),
        ]);
        let hits = s.filtered("java");
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].1, "Java 21 ready");
        assert_eq!(s.filtered("SKIN").len(), 1);
        assert!(s.filtered("nothing").is_empty());
    }

    #[test]
    fn filtered_returns_at_most_the_newest_matches() {
        let mut s = LogStore::default();
        let batch: Vec<Value> = (1..=2500u64).map(|i| game(i, &format!("m {i}"))).collect();
        s.push_game(&batch);
        let hits = s.filtered("m");
        assert_eq!(hits.len(), SHOW_CAP);
        assert_eq!(hits.first().unwrap().1, "m 501");
        assert_eq!(hits.last().unwrap().1, "m 2500");
    }
}
