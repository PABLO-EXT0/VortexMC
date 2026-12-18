//! Sequencing for the polled reads (status and console). A reply from an earlier request, or one for a server the
//! page has since left, must never reach the screen; these types make that a check, not a convention.

use crate::model::State;
use serde_json::Value;

/// Keeps only the newest request. `begin` hands out a token; a reply is shown only while its token is still the
/// newest one. `invalidate` drops everything in flight (the page switched to another server).
#[derive(Clone, Debug, Default)]
pub struct Latest {
    next: u64,
    current: Option<u64>,
}

impl Latest {
    pub fn begin(&mut self) -> u64 {
        self.next += 1;
        self.current = Some(self.next);
        self.next
    }

    pub fn accept(&self, token: u64) -> bool {
        self.current == Some(token)
    }

    pub fn invalidate(&mut self) {
        self.current = None;
    }
}

/// Reads the console incrementally: the bridge returns the lines after `since`, and the newest sequence number.
/// One read at a time; a switch to another server starts over at 0 and makes the read in flight stale.
#[derive(Clone, Debug, Default)]
pub struct ConsoleCursor {
    server: String,
    since: u64,
    gen: u64,
    in_flight: bool,
}

/// A read to send: the server, the sequence to read after, and the token the reply must present.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConsoleRequest {
    pub server: String,
    pub since: u64,
    pub gen: u64,
}

impl ConsoleCursor {
    /// The page now shows `server`'s console. Any read still in flight for the old server is dropped.
    pub fn switch(&mut self, server: &str) {
        self.server = server.to_string();
        self.since = 0;
        self.gen += 1;
        self.in_flight = false;
    }

    /// The next read, or None while one is still waiting for its reply (reads never pile up).
    pub fn next_request(&mut self) -> Option<ConsoleRequest> {
        if self.in_flight || self.server.is_empty() {
            return None;
        }
        self.in_flight = true;
        Some(ConsoleRequest {
            server: self.server.clone(),
            since: self.since,
            gen: self.gen,
        })
    }

    /// Takes a reply. Returns the lines to append, or None when the reply is stale (another server, or an earlier
    /// generation). A reply whose sequence is behind ours means the server's console restarted: the cursor resets
    /// and the reply is returned as the whole console, so the page can clear what it showed.
    pub fn apply(&mut self, req: &ConsoleRequest, reply: &Value) -> Option<(Vec<Value>, bool)> {
        if req.gen != self.gen || req.server != self.server {
            return None;
        }
        self.in_flight = false;
        let seq = reply["seq"].as_u64().unwrap_or(self.since);
        let lines: Vec<Value> = reply["lines"].as_array().cloned().unwrap_or_default();
        if seq < self.since {
            self.since = seq;
            return Some((lines, true));
        }
        self.since = seq;
        Some((lines, false))
    }

    /// A failed read: the next tick may try again.
    pub fn failed(&mut self, req: &ConsoleRequest) {
        if req.gen == self.gen {
            self.in_flight = false;
        }
    }

    pub fn since(&self) -> u64 {
        self.since
    }
}

/// The console lines the page keeps: the newest `cap` only, so a long-running server cannot grow the page without
/// bound. Each entry is (level, text).
#[derive(Clone, Debug)]
pub struct ConsoleBuffer {
    lines: Vec<(String, String)>,
    cap: usize,
}

impl ConsoleBuffer {
    pub fn new(cap: usize) -> Self {
        Self {
            lines: Vec::new(),
            cap: cap.max(1),
        }
    }

    /// Appends the bridge's lines (`{seq, level, text}` objects). `replace` clears first (console restarted).
    pub fn push(&mut self, lines: &[Value], replace: bool) {
        if replace {
            self.lines.clear();
        }
        for l in lines {
            let level = l["level"].as_str().unwrap_or("info").to_string();
            let text = l["text"].as_str().unwrap_or("").to_string();
            self.lines.push((level, text));
        }
        if self.lines.len() > self.cap {
            let drop = self.lines.len() - self.cap;
            self.lines.drain(..drop);
        }
    }

    pub fn clear(&mut self) {
        self.lines.clear();
    }

    pub fn lines(&self) -> &[(String, String)] {
        &self.lines
    }
}

/// Should a server's status be read again on the next tick? Live servers only; a stopped one is read once when it
/// is shown or after an action, not every 2 seconds.
pub fn status_wanted(state: State) -> bool {
    state.is_live()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_the_newest_request_is_accepted() {
        let mut g = Latest::default();
        let first = g.begin();
        let second = g.begin();
        assert!(!g.accept(first), "an older reply is stale");
        assert!(g.accept(second));
        g.invalidate();
        assert!(!g.accept(second), "invalidate drops what is in flight");
    }

    #[test]
    fn out_of_order_replies_are_dropped() {
        let mut g = Latest::default();
        let a = g.begin();
        let b = g.begin();
        // b arrives first and is shown; a arrives later and must not overwrite it.
        assert!(g.accept(b));
        assert!(!g.accept(a));
    }

    #[test]
    fn console_reads_one_at_a_time_from_the_last_seq() {
        let mut c = ConsoleCursor::default();
        assert!(c.next_request().is_none(), "no server shown yet");
        c.switch("alpha");
        let r1 = c.next_request().unwrap();
        assert_eq!((r1.since, r1.server.as_str()), (0, "alpha"));
        assert!(
            c.next_request().is_none(),
            "the first read is still waiting"
        );
        let (lines, reset) = c
            .apply(
                &r1,
                &json!({"seq": 5, "lines": [{"seq": 5, "level": "info", "text": "hi"}]}),
            )
            .unwrap();
        assert_eq!(lines.len(), 1);
        assert!(!reset);
        let r2 = c.next_request().unwrap();
        assert_eq!(r2.since, 5);
    }

    #[test]
    fn a_reply_for_the_old_server_is_stale() {
        let mut c = ConsoleCursor::default();
        c.switch("alpha");
        let old = c.next_request().unwrap();
        c.switch("beta");
        assert!(c
            .apply(&old, &json!({"seq": 9, "lines": [{"text": "x"}]}))
            .is_none());
        assert_eq!(c.since(), 0, "the stale reply moves nothing");
        let new = c.next_request().unwrap();
        assert_eq!(new.server, "beta");
    }

    #[test]
    fn a_reply_from_an_earlier_generation_is_stale_even_for_the_same_server() {
        let mut c = ConsoleCursor::default();
        c.switch("alpha");
        let old = c.next_request().unwrap();
        c.switch("alpha");
        assert!(c.apply(&old, &json!({"seq": 3, "lines": []})).is_none());
    }

    #[test]
    fn a_restarted_console_resets_the_cursor() {
        let mut c = ConsoleCursor::default();
        c.switch("alpha");
        let r = c.next_request().unwrap();
        c.apply(&r, &json!({"seq": 40, "lines": []})).unwrap();
        let r = c.next_request().unwrap();
        let (lines, reset) = c
            .apply(&r, &json!({"seq": 2, "lines": [{"text": "fresh"}]}))
            .unwrap();
        assert!(reset, "the page must clear what it showed");
        assert_eq!(lines.len(), 1);
        assert_eq!(c.since(), 2);
    }

    #[test]
    fn a_failed_read_can_be_retried() {
        let mut c = ConsoleCursor::default();
        c.switch("alpha");
        let r = c.next_request().unwrap();
        c.failed(&r);
        assert!(c.next_request().is_some());
    }

    #[test]
    fn the_buffer_keeps_only_the_newest_lines() {
        let mut b = ConsoleBuffer::new(3);
        b.push(
            &[
                json!({"level": "info", "text": "a"}),
                json!({"level": "warn", "text": "b"}),
            ],
            false,
        );
        b.push(&[json!({"text": "c"}), json!({"text": "d"})], false);
        let texts: Vec<&str> = b.lines().iter().map(|(_, t)| t.as_str()).collect();
        assert_eq!(texts, ["b", "c", "d"]);
        assert_eq!(b.lines()[0].0, "warn");
        b.push(&[json!({"text": "e"})], true);
        assert_eq!(b.lines().len(), 1);
        b.clear();
        assert!(b.lines().is_empty());
    }

    #[test]
    fn status_is_read_again_only_while_live() {
        assert!(status_wanted(State::Running));
        assert!(status_wanted(State::Starting));
        assert!(!status_wanted(State::Stopped));
        assert!(!status_wanted(State::Crashed));
    }
}
