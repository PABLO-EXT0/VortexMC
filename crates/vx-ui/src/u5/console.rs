//! console_feed.js + console_store.js + pages/instance/console.js. The console's memory lives for the whole app (lines
//! keep arriving while the page is closed); lines are ordered by the session's `seq`, so a dropped event or late reply
//! is repaired by asking the backend for everything after the last line seen. The buffer is bounded (KEEP lines) and the
//! view is virtual: only visible rows exist as widgets.

use super::{call, Call};
use crate::i18n::{t, t_with};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};

pub const KEEP: usize = 5000;
pub const RESYNC_MS: u64 = 2000;
pub const LINE_PX: f32 = 20.0;
pub const SEARCH_MS: u64 = 150;

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub seq: i64,
    pub level: String,
    pub text: String,
}

impl Line {
    pub fn from_value(v: &Value) -> Option<Self> {
        Some(Self {
            seq: v.get("seq")?.as_i64()?,
            level: v
                .get("level")
                .and_then(Value::as_str)
                .unwrap_or("INFO")
                .to_string(),
            text: v
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
        })
    }
}

pub fn parse_lines(v: &Value) -> Vec<Line> {
    v.as_array()
        .map(|a| a.iter().filter_map(Line::from_value).collect())
        .unwrap_or_default()
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct State {
    pub lines: Vec<Line>,
    pub last: i64,
}

#[derive(Debug, PartialEq)]
pub struct Merged {
    pub state: State,
    pub gap: bool,
}

/// `mergeLines`. `replay`: the batch answers `get_console`, so seq 1 in it is old history, not a new session.
pub fn merge_lines(state: &State, batch: &[Line], replay: bool) -> Merged {
    if batch.is_empty() {
        return Merged {
            state: state.clone(),
            gap: false,
        };
    }
    let (mut lines, mut last) = (state.lines.clone(), state.last);
    if !replay && batch[0].seq == 1 && last > 0 {
        lines.clear(); // the game was started again
        last = 0;
    }
    let fresh: Vec<&Line> = batch.iter().filter(|l| l.seq > last).collect();
    let gap = !replay && fresh.first().is_some_and(|f| f.seq > last + 1);
    if fresh.len() == batch.len() && lines.last().is_none_or(|l| batch[0].seq > l.seq) {
        lines.extend(batch.iter().cloned());
    } else {
        // history that arrived after newer live lines: merged by seq, never dropped
        let mut by: BTreeMap<i64, Line> = lines.into_iter().map(|l| (l.seq, l)).collect();
        for l in batch {
            by.insert(l.seq, l.clone());
        }
        lines = by.into_values().collect();
    }
    if lines.len() > KEEP {
        lines.drain(..lines.len() - KEEP);
    }
    let last = last.max(lines.last().map_or(0, |l| l.seq));
    Merged {
        state: State { lines, last },
        gap,
    }
}

#[derive(Default)]
struct Buffer {
    st: State,
    whole: bool,
    session: u64,
    syncing: bool,
    again: bool,
}

/// What the app should do after a feed event: ask the backend for lines after `after`.
#[derive(Debug, Clone, PartialEq)]
pub struct Fetch {
    pub id: String,
    pub after: i64,
    pub session: u64,
}

/// The feed without timers or threads: the caller runs the fetches (`get_console`) and reports the replies.
#[derive(Default)]
pub struct Feed {
    buffers: HashMap<String, Buffer>,
    watchers: HashMap<String, usize>,
}

pub fn get_console(id: &str, after: i64) -> Call {
    call("get_console", vec![id.into(), after.into()])
}
pub fn export_console(id: &str) -> Call {
    call("export_console", vec![id.into()])
}

impl Feed {
    fn buf(&mut self, id: &str) -> &mut Buffer {
        self.buffers.entry(id.to_string()).or_default()
    }

    pub fn lines(&self, id: &str) -> &[Line] {
        self.buffers.get(id).map_or(&[], |b| &b.st.lines)
    }

    /// A live `console` event. Returns a fetch when a hole was found.
    pub fn push(&mut self, id: &str, batch: &[Line]) -> (bool, Option<Fetch>) {
        let b = self.buf(id);
        let m = merge_lines(&b.st, batch, false);
        let changed = m.state != b.st;
        b.st = m.state;
        if m.gap {
            b.whole = false;
            return (changed, self.sync(id));
        }
        (changed, None)
    }

    /// A `game` event with state `preparing`: a new session counts from 1 again.
    pub fn reset(&mut self, id: &str) -> Option<Fetch> {
        let b = self.buf(id);
        b.st = State::default();
        b.whole = false;
        b.session += 1;
        self.sync(id)
    }

    pub fn attach(&mut self, id: &str) -> Option<Fetch> {
        *self.watchers.entry(id.to_string()).or_default() += 1;
        self.sync(id)
    }

    /// Returns true when no watcher is left (the resync timer may stop).
    pub fn detach(&mut self, id: &str) -> bool {
        if let Some(n) = self.watchers.get_mut(id) {
            *n -= 1;
            if *n == 0 {
                self.watchers.remove(id);
            }
        }
        self.watchers.is_empty()
    }

    /// The periodic pass: watched ids whose game is live.
    pub fn resync_due(&mut self, is_live: &dyn Fn(&str) -> bool) -> Vec<Fetch> {
        let ids: Vec<String> = self
            .watchers
            .keys()
            .filter(|k| is_live(k))
            .cloned()
            .collect();
        ids.iter().filter_map(|id| self.sync(id)).collect()
    }

    fn sync(&mut self, id: &str) -> Option<Fetch> {
        let b = self.buf(id);
        if b.syncing {
            b.again = true;
            return None;
        }
        b.syncing = true;
        b.again = false;
        // Until one full reply has landed, or after a hole, ask for everything: `last` may sit above lines never seen.
        Some(Fetch {
            id: id.into(),
            after: if b.whole { b.st.last } else { 0 },
            session: b.session,
        })
    }

    /// The reply to a fetch. Returns the next fetch when one is owed (a stale reply, or events arrived meanwhile).
    pub fn replied(&mut self, f: &Fetch, reply: &[Line]) -> (bool, Option<Fetch>) {
        let b = self.buf(&f.id);
        if f.session != b.session {
            b.syncing = false;
            return (false, self.sync(&f.id)); // the game restarted meanwhile: this reply is the old run's
        }
        let m = merge_lines(&b.st, reply, true);
        let changed = m.state != b.st;
        b.st = m.state;
        if !b.again {
            b.whole = true;
        }
        let again = std::mem::take(&mut b.again);
        b.syncing = false;
        (changed, if again { self.sync(&f.id) } else { None })
    }

    /// A failed fetch: the next pass tries again.
    pub fn failed(&mut self, f: &Fetch) {
        self.buf(&f.id).syncing = false;
    }
}

// ---------- the page ----------

pub fn rank(level: &str) -> u8 {
    match level {
        "TRACE" | "DEBUG" => 0,
        "WARN" => 2,
        "ERROR" | "FATAL" => 3,
        _ => 1,
    }
}

pub fn levels() -> Vec<(&'static str, String)> {
    vec![
        ("1", t("instance_console.all")),
        ("2", t("instance_console.warnings_and_errors")),
        ("3", t("instance_console.errors")),
    ]
}

/// The console tab's filter state.
pub struct View {
    pub min_rank: u8,
    pub needle: String,
    pub follow: bool,
    /// A layout's Clear hides what is already there; the feed keeps it for a later open.
    pub from: i64,
    /// Prism's find (logpage.js): the text to step through, lower-cased, and the row it stopped on.
    pub find: String,
    pub hit: Option<usize>,
}

impl Default for View {
    fn default() -> Self {
        Self {
            min_rank: 1,
            needle: String::new(),
            follow: true,
            from: 0,
            find: String::new(),
            hit: None,
        }
    }
}

/// The next row after `hit` (`step` 1) or before it (-1) that holds `q` (lower-cased), wrapping, the row it started on last.
/// None: no row has it (logpage.js `findNext`).
pub fn find_next(rows: &[&str], q: &str, hit: Option<usize>, step: i32) -> Option<usize> {
    let n = rows.len() as i64;
    if q.is_empty() || n == 0 {
        return None;
    }
    let from = hit.map_or(if step > 0 { -1 } else { n }, |h| h as i64);
    (1..=n)
        .map(|k| (from + i64::from(step) * k).rem_euclid(n) as usize)
        .find(|&i| rows[i].to_lowercase().contains(q))
}

impl View {
    pub fn passes(&self, l: &Line) -> bool {
        l.seq > self.from
            && rank(&l.level) >= self.min_rank
            && (self.needle.is_empty() || l.text.to_lowercase().contains(&self.needle))
    }
    pub fn set_search(&mut self, v: &str) {
        self.needle = v.to_lowercase();
    }
    pub fn view_rows<'a>(&self, lines: &'a [Line]) -> Vec<&'a Line> {
        self.rows(lines)
    }
    pub fn rows<'a>(&self, lines: &'a [Line]) -> Vec<&'a Line> {
        lines.iter().filter(|l| self.passes(l)).collect()
    }
    pub fn clear(&mut self, lines: &[Line]) {
        self.from = lines.last().map_or(self.from, |l| l.seq);
    }
    /// The Copy text of the visible lines.
    pub fn text(&self, lines: &[Line]) -> String {
        self.rows(lines)
            .iter()
            .map(|l| l.text.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }
    pub fn empty(&self, lines: &[Line]) -> Option<(&'static str, String, String)> {
        if !self.rows(lines).is_empty() {
            return None;
        }
        Some(if lines.is_empty() {
            (
                "terminal",
                t("instance_console.no_output_yet"),
                t("instance_console.console_output_appears_here_when_the"),
            )
        } else {
            (
                "search",
                t("instance_console.no_lines_match"),
                t("instance_console.try_another_word"),
            )
        })
    }
}

/// The crash banner (Safe mode offer), only for non-Horizon instances whose game crashed.
pub fn crash_banner(instance_type: &str, state: &str) -> Option<(String, String, String)> {
    (instance_type != "horizon" && state == "crashed").then(|| {
        (
            t("instance_console.the_game_crashed"),
            t("instance_console.start_in_safe_mode_to_see"),
            t("common.start_in_safe_mode"),
        )
    })
}

pub fn saved_toast(path: &str) -> String {
    t_with("instance_console.saved_to_value1", &[("value1", path)])
}

/// Level classes of a line: `lv-info` etc. The page tints by it.
pub fn level_class(level: &str) -> String {
    format!("lv-{}", level.to_lowercase())
}

/// Events: `console` {instance_id, lines} and `game` {instance_id, state}.
pub fn on_console(feed: &mut Feed, ev: &Value) -> (bool, Option<Fetch>) {
    let id = ev["instance_id"].as_str().unwrap_or("");
    feed.push(id, &parse_lines(&ev["lines"]))
}
pub fn on_game(feed: &mut Feed, ev: &Value) -> Option<Fetch> {
    (ev["state"] == "preparing")
        .then(|| feed.reset(ev["instance_id"].as_str().unwrap_or("")))
        .flatten()
}
pub fn is_live(state: &str) -> bool {
    matches!(state, "preparing" | "running")
}

pub fn lines_json(v: &[(i64, &str, &str)]) -> Value {
    json!(v
        .iter()
        .map(|(s, l, t)| json!({"seq": s, "level": l, "text": t}))
        .collect::<Vec<_>>())
}

pub fn title() -> String {
    t("instance_console.console")
}
pub fn follow_label() -> String {
    t("instance_console.follow")
}
pub fn search_label() -> String {
    t("instance_console.search")
}
#[cfg(test)]
mod find_tests {
    use super::find_next;

    #[test]
    fn find_steps_and_wraps() {
        let rows = ["boot", "ERROR one", "ok", "error two", "done"];
        assert_eq!(find_next(&rows, "error", None, 1), Some(1));
        assert_eq!(find_next(&rows, "error", Some(1), 1), Some(3));
        assert_eq!(find_next(&rows, "error", Some(3), 1), Some(1), "wraps");
        assert_eq!(
            find_next(&rows, "error", Some(1), -1),
            Some(3),
            "Shift+F3 wraps back"
        );
        assert_eq!(find_next(&rows, "error", None, -1), Some(3));
        assert_eq!(find_next(&rows, "nope", Some(1), 1), None);
        assert_eq!(find_next(&rows, "", None, 1), None);
        assert_eq!(
            find_next(&rows, "two", Some(3), 1),
            Some(3),
            "the only hit is found again"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::u5::testing::{js, js_calls};

    fn l(seq: i64, level: &str, text: &str) -> Line {
        Line {
            seq,
            level: level.into(),
            text: text.into(),
        }
    }
    fn many(a: i64, b: i64) -> Vec<Line> {
        (a..=b).map(|i| l(i, "INFO", &format!("l{i}"))).collect()
    }

    #[test]
    fn keep_matches_the_js() {
        assert!(js("console_feed.js").contains(&format!("KEEP = {KEEP}")));
        assert!(js("console_feed.js").contains(&format!("RESYNC_MS = {RESYNC_MS}")));
        assert!(js("pages/instance/console.js").contains(&format!("LINE_PX = {}", LINE_PX as i32)));
    }

    #[test]
    fn appends_in_order_and_flags_a_hole() {
        let s = merge_lines(&State::default(), &many(1, 3), false).state;
        assert_eq!((s.lines.len(), s.last), (3, 3));
        let m = merge_lines(&s, &many(5, 6), false); // 4 never arrived
        assert!(m.gap);
        assert_eq!(m.state.last, 6);
        let m = merge_lines(&s, &many(4, 5), false);
        assert!(!m.gap);
    }

    #[test]
    fn restart_clears_and_replay_does_not() {
        let s = merge_lines(&State::default(), &many(1, 5), false).state;
        let again = merge_lines(&s, &many(1, 2), false).state; // seq 1 after 5: a new game
        assert_eq!((again.lines.len(), again.last), (2, 2));
        let replay = merge_lines(&s, &many(1, 2), true).state; // history: nothing new, nothing lost
        assert_eq!(replay.lines.len(), 5);
    }

    #[test]
    fn late_history_merges_by_seq_and_never_drops() {
        let live = merge_lines(&State::default(), &many(10, 12), true).state;
        let m = merge_lines(&live, &many(1, 12), true).state;
        let seqs: Vec<_> = m.lines.iter().map(|x| x.seq).collect();
        assert_eq!(seqs, (1..=12).collect::<Vec<_>>());
    }

    #[test]
    fn buffer_is_bounded() {
        let m = merge_lines(&State::default(), &many(1, KEEP as i64 + 500), true).state;
        assert_eq!(m.lines.len(), KEEP);
        assert_eq!(m.lines[0].seq, 501);
        assert_eq!(m.last, KEEP as i64 + 500);
        // streaming a million lines stays bounded
        let mut s = State::default();
        for chunk in 0..50 {
            s = merge_lines(&s, &many(chunk * 1000 + 1, chunk * 1000 + 1000), false).state;
            assert!(s.lines.len() <= KEEP);
        }
    }

    #[test]
    fn feed_attach_sync_and_stale_replies() {
        let mut f = Feed::default();
        let fetch = f.attach("i").unwrap();
        assert_eq!(
            fetch,
            Fetch {
                id: "i".into(),
                after: 0,
                session: 0
            }
        );
        // a second sync while one is out is remembered, not duplicated
        assert!(f.attach("i").is_none());
        let (changed, next) = f.replied(&fetch, &many(1, 3));
        assert!(changed);
        let n = next.unwrap(); // the owed pass: no full reply has landed yet, so it asks for everything
        assert_eq!(n.after, 0);
        let (_, next) = f.replied(&n, &[]);
        assert!(next.is_none());
        // a restart makes the reply of the old run stale
        let old = f.push("i", &many(4, 5)).1;
        assert!(old.is_none());
        let fetch = f.reset("i").unwrap();
        assert_eq!(f.lines("i").len(), 0);
        let mut stale = fetch.clone();
        stale.session = 0;
        let (changed, next) = f.replied(&stale, &many(1, 9));
        assert!(!changed && next.is_some());
        assert_eq!(f.lines("i").len(), 0);
    }

    #[test]
    fn a_hole_triggers_a_full_refetch() {
        let mut f = Feed::default();
        let fe = f.attach("i").unwrap();
        f.replied(&fe, &many(1, 2));
        let (_, fetch) = f.push("i", &many(5, 6));
        let fetch = fetch.unwrap();
        assert_eq!(fetch.after, 0); // everything: last sits above lines never seen
    }

    #[test]
    fn lines_survive_the_page_closing() {
        let mut f = Feed::default();
        let fe = f.attach("i").unwrap();
        f.replied(&fe, &many(1, 10));
        assert!(f.detach("i"));
        f.push("i", &many(11, 12)); // nothing is showing them: they still land
        assert_eq!(f.lines("i").len(), 12);
        let fe = f.attach("i").unwrap();
        f.replied(&fe, &many(1, 20));
        let seqs: Vec<i64> = f.lines("i").iter().map(|l| l.seq).collect();
        assert_eq!(
            seqs,
            (1..=20).collect::<Vec<_>>(),
            "no duplicates, nothing lost"
        );
    }

    #[test]
    fn events_and_resync() {
        let mut f = Feed::default();
        let fe = f.attach("i").unwrap();
        f.replied(&fe, &[]);
        let ev =
            json!({"instance_id": "i", "lines": lines_json(&[(1, "INFO", "a"), (2, "WARN", "b")])});
        let (changed, _) = on_console(&mut f, &ev);
        assert!(changed && f.lines("i").len() == 2);
        assert!(on_game(&mut f, &json!({"instance_id":"i","state":"running"})).is_none());
        assert!(on_game(&mut f, &json!({"instance_id":"i","state":"preparing"})).is_some());
        assert!(f.resync_due(&|_| false).is_empty());
        assert!(f.detach("i"));
    }

    #[test]
    fn filter_search_follow_and_clear() {
        crate::i18n::set_locale("en");
        let lines = vec![
            l(1, "INFO", "Loading Sodium"),
            l(2, "WARN", "slow tick"),
            l(3, "ERROR", "boom"),
            l(4, "DEBUG", "x"),
        ];
        let mut v = View::default();
        assert_eq!(v.rows(&lines).len(), 3); // debug is below INFO
        v.min_rank = 2;
        assert_eq!(v.rows(&lines).len(), 2);
        v.min_rank = 1;
        v.set_search("SODIUM");
        assert_eq!(v.text(&lines), "Loading Sodium");
        assert!(v.follow);
        v.set_search("nothing");
        assert_eq!(
            v.empty(&lines).unwrap().1,
            t("instance_console.no_lines_match")
        );
        assert_eq!(
            View::default().empty(&[]).unwrap().1,
            t("instance_console.no_output_yet")
        );
        let mut v = View::default();
        v.clear(&lines);
        assert!(v.rows(&lines).is_empty());
        assert_eq!(rank("FATAL"), 3);
        assert_eq!(rank("whatever"), 1);
        assert_eq!(level_class("WARN"), "lv-warn");
    }

    #[test]
    fn crash_banner_and_calls() {
        crate::i18n::set_locale("en");
        assert!(crash_banner("java", "crashed").is_some());
        assert!(crash_banner("horizon", "crashed").is_none());
        assert!(crash_banner("java", "running").is_none());
        assert_eq!(get_console("i", 7).args, vec![json!("i"), json!(7)]);
        assert_eq!(export_console("i").name, "export_console");
        assert!(
            js_calls("console_store.js", "get_console")
                && js_calls("pages/instance/console.js", "export_console")
        );
        assert!(saved_toast("/x").contains("/x"));
        assert!(is_live("running") && !is_live("crashed"));
        assert_eq!(levels().len(), 3);
    }
}
