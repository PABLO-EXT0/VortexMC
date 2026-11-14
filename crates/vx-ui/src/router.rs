//! router.js: a location (path + query) with history, back/forward and deep links, page lifecycle (the previous
//! page is cleaned up before the next one is built, so its state is freed on leave), the transition axis, and a
//! token so work started for an older navigation is dropped. Drawing the transition is the shell's job (U3).

use crate::routes::{self, Route};
use std::collections::BTreeMap;

/// A hash location, `#/instance?id=a` -> path `/instance`, query `{id: a}`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Location {
    pub path: String,
    pub query: BTreeMap<String, String>,
}

pub fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() => {
                match u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("zz"), 16)
                {
                    Ok(v) => {
                        out.push(v);
                        i += 2;
                    }
                    Err(_) => out.push(b'%'),
                }
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn percent_encode(s: &str) -> String {
    let mut out = String::new();
    for c in s.bytes() {
        match c {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(c as char)
            }
            _ => out.push_str(&format!("%{c:02X}")),
        }
    }
    out
}

/// `parse()` in router.js and `here()` in session.js.
pub fn parse(raw: &str) -> Location {
    let raw = raw.strip_prefix('#').unwrap_or(raw);
    let raw = if raw.is_empty() { "/" } else { raw };
    let (path, qs) = raw.split_once('?').unwrap_or((raw, ""));
    let trimmed = path.trim_end_matches('/');
    let query = qs
        .split('&')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let (k, v) = p.split_once('=').unwrap_or((p, ""));
            (percent_decode(k), percent_decode(v))
        })
        .collect();
    Location {
        path: if trimmed.is_empty() {
            "/".into()
        } else {
            trimmed.into()
        },
        query,
    }
}

impl Location {
    pub fn to_hash(&self) -> String {
        if self.query.is_empty() {
            return format!("#{}", self.path);
        }
        let q: Vec<String> = self
            .query
            .iter()
            .map(|(k, v)| format!("{}={}", percent_encode(k), percent_encode(v)))
            .collect();
        format!("#{}?{}", self.path, q.join("&"))
    }
}

fn depth(r: Option<&Route>) -> u8 {
    r.is_some_and(|r| r.parent.is_some()) as u8
}

/// The direction of a switch: `forward`/`back` between a page and its child, `next`/`prev` along the nav order,
/// `""` for the first page or siblings that share a slot. `order`: page ids as the nav shows them.
pub fn axis_of(from: Option<&Route>, to: Option<&Route>, order: &[&str]) -> &'static str {
    let (Some(f), Some(t)) = (from, to) else {
        return "";
    };
    if depth(from) != depth(to) {
        return if depth(to) > depth(from) {
            "forward"
        } else {
            "back"
        };
    }
    let pos = |r: &Route| order.iter().position(|i| *i == r.parent.unwrap_or(r.id));
    match (pos(f), pos(t)) {
        (Some(a), Some(b)) if a != b => {
            if b > a {
                "next"
            } else {
                "prev"
            }
        }
        _ => "",
    }
}

/// A page's body. Mounted when the route is shown; `unmount` runs before the next page and must free its state.
pub trait Page: Send {
    fn mount(&mut self, loc: &Location);
    fn unmount(&mut self);
}

/// What the shell is told on every navigation.
#[derive(Debug, Clone, PartialEq)]
pub struct Navigation {
    pub route: Option<&'static Route>,
    pub location: Location,
    pub axis: &'static str,
    /// Grows with every navigation; a result computed for an older one is stale.
    pub token: u64,
}

pub type PageFactory = Box<dyn FnMut(&Route) -> Option<Box<dyn Page>> + Send>;
pub type OnChange = Box<dyn FnMut(&Navigation) + Send>;

pub struct Router {
    history: Vec<Location>,
    at: usize,
    token: u64,
    previous: Option<&'static Route>,
    page: Option<Box<dyn Page>>,
    factory: PageFactory,
    on_change: OnChange,
    order: Box<dyn Fn() -> Vec<String> + Send>,
}

impl Router {
    pub fn new(
        factory: PageFactory,
        on_change: OnChange,
        order: Box<dyn Fn() -> Vec<String> + Send>,
    ) -> Self {
        Self {
            history: Vec::new(),
            at: 0,
            token: 0,
            previous: None,
            page: None,
            factory,
            on_change,
            order,
        }
    }

    /// Open the first location (a deep link such as `#/instance?id=a`, or none for Home).
    pub fn start(&mut self, hash: &str) -> Navigation {
        self.history = vec![parse(hash)];
        self.at = 0;
        self.render()
    }

    pub fn current(&self) -> Location {
        self.history
            .get(self.at)
            .cloned()
            .unwrap_or_else(|| parse(""))
    }

    pub fn token(&self) -> u64 {
        self.token
    }

    pub fn is_current(&self, token: u64) -> bool {
        token == self.token
    }

    /// `go(path)`: a new history entry (the same location again is not one, like setting an unchanged hash).
    pub fn go(&mut self, hash: &str) -> Option<Navigation> {
        let loc = parse(hash);
        if loc == self.current() {
            return None;
        }
        self.history.truncate(self.at + 1);
        self.history.push(loc);
        self.at += 1;
        Some(self.render())
    }

    pub fn can_back(&self) -> bool {
        self.at > 0
    }

    pub fn can_forward(&self) -> bool {
        self.at + 1 < self.history.len()
    }

    pub fn back(&mut self) -> Option<Navigation> {
        self.can_back().then(|| {
            self.at -= 1;
            self.render()
        })
    }

    pub fn forward(&mut self) -> Option<Navigation> {
        self.can_forward().then(|| {
            self.at += 1;
            self.render()
        })
    }

    pub fn reload(&mut self) -> Navigation {
        self.render()
    }

    /// Free the open page (the window is closing).
    pub fn shutdown(&mut self) {
        if let Some(mut p) = self.page.take() {
            p.unmount();
        }
    }

    fn render(&mut self) -> Navigation {
        self.token += 1;
        let location = self.current();
        let route = routes::find(&location.path);
        let order = (self.order)();
        let order: Vec<&str> = order.iter().map(String::as_str).collect();
        let axis = axis_of(self.previous, route, &order);
        self.previous = route;
        if let Some(mut p) = self.page.take() {
            p.unmount(); // the old page's state is freed before the next is built
        }
        if let Some(r) = route {
            self.page = (self.factory)(r);
            if let Some(p) = self.page.as_mut() {
                p.mount(&location);
            }
        }
        let nav = Navigation {
            route,
            location,
            axis,
            token: self.token,
        };
        (self.on_change)(&nav);
        nav
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[test]
    fn parse_matches_the_js() {
        assert_eq!(
            parse(""),
            Location {
                path: "/".into(),
                query: Default::default()
            }
        );
        assert_eq!(parse("#/instances/").path, "/instances");
        assert_eq!(parse("#///").path, "/");
        let l = parse("#/instance?id=a%20b&x=1+2&flag");
        assert_eq!(l.path, "/instance");
        assert_eq!(l.query["id"], "a b");
        assert_eq!(l.query["x"], "1 2");
        assert_eq!(l.query["flag"], "");
        assert_eq!(parse(&l.to_hash()), l);
        assert_eq!(percent_decode("100%"), "100%");
        assert_eq!(percent_decode("%zz%41"), "%zzA");
    }

    #[test]
    fn axis() {
        let g = |id| routes::by_id(id);
        let order = ["home", "instances", "discover", "accounts", "settings"];
        assert_eq!(axis_of(None, g("home"), &order), "");
        assert_eq!(axis_of(g("home"), g("instances"), &order), "next");
        assert_eq!(axis_of(g("settings"), g("home"), &order), "prev");
        assert_eq!(axis_of(g("instances"), g("instance"), &order), "forward");
        assert_eq!(axis_of(g("instance"), g("instances"), &order), "back");
        assert_eq!(axis_of(g("instance"), g("packs"), &order), "");
        assert_eq!(axis_of(g("horizon"), g("home"), &["home"]), "");
    }

    struct Probe(Arc<Mutex<Vec<String>>>, String);
    impl Page for Probe {
        fn mount(&mut self, l: &Location) {
            self.0.lock().unwrap().push(format!(
                "mount {}{}",
                self.1,
                l.query
                    .get("id")
                    .map(|i| format!("?{i}"))
                    .unwrap_or_default()
            ));
        }
        fn unmount(&mut self) {
            self.0.lock().unwrap().push(format!("unmount {}", self.1));
        }
    }

    fn router(log: &Arc<Mutex<Vec<String>>>) -> Router {
        let l = log.clone();
        let l2 = log.clone();
        Router::new(
            Box::new(move |r| Some(Box::new(Probe(l.clone(), r.id.into())))),
            Box::new(move |n| {
                l2.lock().unwrap().push(format!(
                    "change {} {}",
                    n.route.map_or("-", |r| r.id),
                    n.axis
                ))
            }),
            Box::new(|| ["home", "instances", "settings"].map(String::from).to_vec()),
        )
    }

    #[test]
    fn lifecycle_history_and_stale_tokens() {
        let log = Arc::new(Mutex::new(vec![]));
        let mut r = router(&log);
        let first = r.start("#/instance?id=abc");
        assert_eq!(first.route.unwrap().id, "instance");
        assert!(
            r.go("#/instance?id=abc").is_none(),
            "same location is no new entry"
        );
        let n = r.go("#/instances").unwrap();
        assert_eq!(n.axis, "back");
        assert!(!r.is_current(first.token) && r.is_current(n.token));
        r.go("#/settings").unwrap();
        assert!(r.can_back() && !r.can_forward());
        assert_eq!(r.back().unwrap().location.path, "/instances");
        assert!(r.can_forward());
        r.go("#/nowhere").unwrap(); // unknown route: no page, notFound state is the shell's
        assert!(!r.can_forward(), "a new entry drops the forward history");
        assert_eq!(r.current().path, "/nowhere");
        r.shutdown();
        let log = log.lock().unwrap();
        // the page leaves before the next one is built
        let i = log.iter().position(|e| e == "unmount instance").unwrap();
        assert_eq!(log[i + 1], "mount instances");
        assert_eq!(log[0], "mount instance?abc");
        assert!(log.contains(&"change - ".to_string()));
        assert_eq!(log.last().unwrap(), "change - "); // no page for an unknown route, so nothing left to unmount
    }
}
