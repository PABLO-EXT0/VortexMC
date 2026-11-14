//! session.js: remember where you were (page, scroll, chosen instance, tab, search text, filters) in
//! `config.session`, saved after 800 ms of quiet through `save_session`, never blocking and never complaining.
//! "Start on: last page / Home" lives in Settings > Launcher. Time comes from the caller (`now` in ms), so tests
//! drive it without sleeping.

use crate::router::{parse, percent_encode};
use crate::routes::Route;
use serde_json::{json, Map, Value};

pub const SAVE_MS: u64 = 800;
pub const SCROLL_WAIT_MS: u64 = 2000;

fn id_ok(s: &str) -> bool {
    s.len() <= 64
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
}

/// What a page reports it wants remembered (Discover today).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Part {
    pub tab: String,
    pub query: String,
    pub filters: Map<String, Value>,
    pub instance: String,
}

pub struct Session {
    part: Part,
    routes: Vec<Route>,
    due: Option<u64>,
    save: Box<dyn Fn(Value) + Send>,
}

impl Session {
    pub fn new(routes: &[Route], save: Box<dyn Fn(Value) + Send>) -> Self {
        Self {
            part: Part::default(),
            routes: routes.to_vec(),
            due: None,
            save,
        }
    }

    /// A page reports what it wants remembered: `remember(now, |p| p.tab = "mod".into())`.
    pub fn remember(&mut self, now: u64, f: impl FnOnce(&mut Part)) {
        f(&mut self.part);
        self.schedule(now);
    }

    pub fn schedule(&mut self, now: u64) {
        self.due = Some(now + SAVE_MS);
    }

    /// The location changed: the page's own memory starts empty (the `hashchange` handler).
    pub fn navigated(&mut self, now: u64) {
        self.part = Part::default();
        self.schedule(now);
    }

    /// `snapshot()`: the object `save_session` receives. `hash` is the current location, `scroll` the outlet's offset.
    pub fn snapshot(&self, hash: &str, scroll: f64) -> Value {
        let loc = parse(hash);
        let id = loc
            .query
            .get("id")
            .or_else(|| loc.query.get("instance"))
            .cloned()
            .unwrap_or_else(|| self.part.instance.clone());
        let route = if self.routes.iter().any(|r| r.path == loc.path) {
            loc.path.as_str()
        } else {
            ""
        };
        json!({
            "route": route,
            "scroll": scroll.max(0.0).round() as i64,
            "instance": if id_ok(&id) { id } else { String::new() },
            "tab": if id_ok(&self.part.tab) { self.part.tab.clone() } else { String::new() },
            "query": self.part.query.chars().take(100).collect::<String>(),
            "filters": self.part.filters,
        })
    }

    /// Send the pending save now. `config_ready`: nothing is saved before the config exists.
    pub fn flush(&mut self, hash: &str, scroll: f64, config_ready: bool) {
        self.due = None;
        if !config_ready {
            return;
        }
        let s = self.snapshot(hash, scroll);
        if s["route"] == "" {
            return;
        }
        (self.save)(s);
    }

    /// Call on a timer tick: flushes when the quiet period is over. Returns true if it saved.
    pub fn poll(&mut self, now: u64, hash: &str, scroll: f64, config_ready: bool) -> bool {
        if self.due.is_some_and(|d| now >= d) {
            self.flush(hash, scroll, config_ready);
            return true;
        }
        false
    }

    /// When the pending save is due (ms on the caller's clock), if one is pending.
    pub fn deadline(&self) -> Option<u64> {
        self.due
    }

    pub fn pending(&self) -> bool {
        self.due.is_some()
    }
}

/// What the last visit left for this page, or None (another page).
pub fn saved_for<'a>(config: &'a Value, path: &str) -> Option<&'a Value> {
    let s = &config["session"];
    (s["route"] == path).then_some(s)
}

/// Before the router starts: with "Start on: last page" and no explicit link, the hash to open instead of Home.
pub fn start_route(config: &Value, routes: &[Route], hash: &str) -> Option<String> {
    let s = &config["session"];
    let route = s["route"].as_str()?;
    if !hash
        .trim_start_matches('#')
        .trim_start_matches('/')
        .is_empty()
        || config["launcher"]["start_on"] == "home"
        || route.is_empty()
        || !routes.iter().any(|r| r.path == route)
    {
        return None;
    }
    let inst = s["instance"].as_str().filter(|i| !i.is_empty());
    let qs = match (inst, route) {
        (Some(i), "/instance") => format!("?id={}", percent_encode(i)),
        (Some(i), "/discover") => format!("?instance={}", percent_encode(i)),
        _ => String::new(),
    };
    Some(format!("#{route}{qs}"))
}

/// The scroll to put back for the saved page: only for the page that was saved, and never with "Start on: Home".
pub fn scroll_to_restore(config: &Value, path: &str) -> Option<f64> {
    let s = saved_for(config, path)?;
    let y = s["scroll"].as_f64().filter(|y| *y > 0.0)?;
    (config["launcher"]["start_on"] != "home").then_some(y)
}

#[derive(Debug, PartialEq)]
pub enum Scroll {
    /// Set the offset now (content is tall enough, or the wait is over).
    Apply(f64),
    /// Content (cards, search results) is still arriving: ask again next frame.
    Wait,
}

pub fn restore_step(y: f64, elapsed_ms: u64, max_scroll: f64) -> Scroll {
    if max_scroll >= y || elapsed_ms > SCROLL_WAIT_MS {
        Scroll::Apply(y)
    } else {
        Scroll::Wait
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routes::ROUTES;
    use std::sync::{Arc, Mutex};

    fn session() -> (Session, Arc<Mutex<Vec<Value>>>) {
        let sent = Arc::new(Mutex::new(vec![]));
        let s2 = sent.clone();
        (
            Session::new(ROUTES, Box::new(move |v| s2.lock().unwrap().push(v))),
            sent,
        )
    }

    #[test]
    fn debounced_save_with_snapshot() {
        let (mut s, sent) = session();
        s.remember(0, |p| {
            p.tab = "mod".into();
            p.query = "sodium".into();
            p.filters.insert("sort".into(), json!("relevance"));
        });
        assert!(!s.poll(799, "#/discover?instance=a1", 120.4, true));
        s.remember(500, |p| p.query = "x".repeat(150)); // another change restarts the quiet period
        assert!(!s.poll(1299, "#/discover?instance=a1", 120.4, true));
        assert!(s.poll(1300, "#/discover?instance=a1", 120.4, true));
        let v = sent.lock().unwrap()[0].clone();
        assert_eq!(v["route"], "/discover");
        assert_eq!(v["scroll"], 120);
        assert_eq!(v["instance"], "a1");
        assert_eq!(v["tab"], "mod");
        assert_eq!(v["query"].as_str().unwrap().len(), 100);
        assert_eq!(v["filters"], json!({"sort": "relevance"}));
        assert!(!s.pending());
    }

    #[test]
    fn nothing_saved_for_unknown_route_before_config_or_with_bad_ids() {
        let (mut s, sent) = session();
        s.flush("#/nowhere", 0.0, true);
        s.flush("#/instance?id=a1", 0.0, false);
        assert!(sent.lock().unwrap().is_empty());
        s.flush("#/instance?id=../../etc", -5.0, true);
        let v = sent.lock().unwrap()[0].clone();
        assert_eq!(
            (
                v["instance"].as_str().unwrap(),
                v["scroll"].as_i64().unwrap()
            ),
            ("", 0)
        );
        s.remember(0, |p| p.tab = "bad tab".into());
        s.navigated(10); // hashchange clears the page's memory
        assert_eq!(s.snapshot("#/", 0.0)["tab"], "");
    }

    #[test]
    fn start_route_rules() {
        let cfg = json!({"launcher": {"start_on": "last"}, "session": {"route": "/instance", "instance": "my pack", "scroll": 40}});
        assert_eq!(
            start_route(&cfg, ROUTES, "").as_deref(),
            Some("#/instance?id=my%20pack")
        );
        assert_eq!(
            start_route(&cfg, ROUTES, "#/"),
            start_route(&cfg, ROUTES, "")
        );
        assert_eq!(
            start_route(&cfg, ROUTES, "#/accounts"),
            None,
            "an explicit link wins"
        );
        let home = json!({"launcher": {"start_on": "home"}, "session": cfg["session"]});
        assert_eq!(start_route(&home, ROUTES, ""), None);
        let gone = json!({"launcher": {"start_on": "last"}, "session": {"route": "/gone"}});
        assert_eq!(start_route(&gone, ROUTES, ""), None);
        let disc = json!({"launcher": {"start_on": "last"}, "session": {"route": "/discover", "instance": "a"}});
        assert_eq!(
            start_route(&disc, ROUTES, "").as_deref(),
            Some("#/discover?instance=a")
        );
        assert_eq!(scroll_to_restore(&cfg, "/instance"), Some(40.0));
        assert_eq!(scroll_to_restore(&cfg, "/home"), None);
        assert_eq!(scroll_to_restore(&home, "/instance"), None);
    }

    #[test]
    fn scroll_waits_for_content_then_gives_up() {
        assert_eq!(restore_step(500.0, 100, 200.0), Scroll::Wait);
        assert_eq!(restore_step(500.0, 100, 600.0), Scroll::Apply(500.0));
        assert_eq!(restore_step(500.0, 2001, 200.0), Scroll::Apply(500.0));
    }
}
