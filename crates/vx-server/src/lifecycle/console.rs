//! The console: the most recent lines of a server's output. Each line carries a sequence number, so the UI can ask
//! for what it has not seen yet (`since`) instead of the whole buffer.

use serde_json::{json, Value};
use std::collections::VecDeque;

pub const KEEP_LINES: usize = 2000;
pub const MAX_LINE: usize = 8000;

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub seq: u64,
    pub level: String,
    pub text: String,
}

impl Entry {
    pub fn to_json(&self) -> Value {
        json!({"seq": self.seq, "level": self.level, "text": self.text})
    }
}

#[derive(Default)]
pub struct Console {
    lines: VecDeque<Entry>,
    last: u64,
}

impl Console {
    /// Appends a line and returns its sequence number. The oldest line goes once the buffer is full.
    pub fn push(&mut self, level: &str, text: &str) -> u64 {
        self.last += 1;
        if self.lines.len() == KEEP_LINES {
            self.lines.pop_front();
        }
        self.lines.push_back(Entry {
            seq: self.last,
            level: level.to_string(),
            text: text.chars().take(MAX_LINE).collect(),
        });
        self.last
    }

    /// Every kept line with a sequence number above `after`, oldest first. Sequence numbers only grow, so this is a
    /// binary search, not a scan.
    pub fn since(&self, after: u64) -> Vec<Entry> {
        let start = self.lines.partition_point(|e| e.seq <= after);
        self.lines.iter().skip(start).cloned().collect()
    }

    /// The sequence number of the newest line (0 before any line).
    pub fn last_seq(&self) -> u64 {
        self.last
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sequence_numbers_and_polling() {
        let mut c = Console::default();
        assert_eq!(c.push("INFO", "one"), 1);
        assert_eq!(c.push("WARN", "two"), 2);
        assert_eq!(c.push("INFO", "three"), 3);
        let all: Vec<u64> = c.since(0).iter().map(|e| e.seq).collect();
        assert_eq!(all, [1, 2, 3]);
        let rest = c.since(1);
        assert_eq!(rest.len(), 2);
        assert_eq!(rest[0].text, "two");
        assert!(c.since(3).is_empty());
        assert_eq!(c.last_seq(), 3);
    }

    #[test]
    fn the_buffer_keeps_only_the_newest_lines() {
        let mut c = Console::default();
        for i in 0..KEEP_LINES + 5 {
            c.push("INFO", &i.to_string());
        }
        let kept = c.since(0);
        assert_eq!(kept.len(), KEEP_LINES);
        assert_eq!(kept[0].seq, 6, "the first five were dropped");
        assert_eq!(c.last_seq(), (KEEP_LINES + 5) as u64);
        assert_eq!(c.since(KEEP_LINES as u64 + 4).len(), 1);
    }

    #[test]
    fn a_long_line_is_cut() {
        let mut c = Console::default();
        c.push("INFO", &"x".repeat(MAX_LINE + 10));
        assert_eq!(c.since(0)[0].text.chars().count(), MAX_LINE);
    }
}
