//! pages/instances/query.js: which instances show and in what order. Pure.

use super::{n, s};
use serde_json::{Map, Value};

pub fn kind_of(i: &Value) -> &'static str {
    if s(i, "type") == "horizon" {
        "horizon"
    } else if !s(i, "loader").is_empty() {
        "modded"
    } else {
        "vanilla"
    }
}

fn worst_of<'a>(health: &'a Map<String, Value>, i: &Value) -> &'a str {
    health
        .get(s(i, "id"))
        .and_then(|h| h.get("worst"))
        .and_then(Value::as_str)
        .unwrap_or("")
}

pub fn needs_look(health: &Map<String, Value>, i: &Value) -> bool {
    matches!(worst_of(health, i), "red" | "amber")
}

pub struct Query<'a> {
    pub q: &'a str,
    pub filter: &'a str,
    pub health: &'a Map<String, Value>,
    pub running: &'a dyn Fn(&Value) -> bool,
}

pub fn matches(i: &Value, q: &Query) -> bool {
    let needle = q.q.trim().to_lowercase();
    if !needle.is_empty() {
        let hay =
            format!("{} {} {}", s(i, "name"), s(i, "mc_version"), s(i, "loader")).to_lowercase();
        if !hay.contains(&needle) {
            return false;
        }
    }
    match q.filter {
        "all" | "" => true,
        "attention" => needs_look(q.health, i),
        "running" => (q.running)(i),
        f => kind_of(i) == f,
    }
}

/// localeCompare(.., {sensitivity:'base', numeric:true}): case-insensitive, digit runs compare as numbers.
pub fn by_name(a: &str, b: &str) -> std::cmp::Ordering {
    fn chunks(x: &str) -> Vec<(bool, String)> {
        let mut out: Vec<(bool, String)> = vec![];
        for c in x.to_lowercase().chars() {
            let d = c.is_ascii_digit();
            match out.last_mut() {
                Some((ld, s)) if *ld == d => s.push(c),
                _ => out.push((d, c.to_string())),
            }
        }
        out
    }
    let (x, y) = (chunks(a), chunks(b));
    for (p, q) in x.iter().zip(&y) {
        let o = if p.0 && q.0 {
            let (a, b) = (p.1.trim_start_matches('0'), q.1.trim_start_matches('0'));
            a.len().cmp(&b.len()).then_with(|| a.cmp(b))
        } else {
            p.1.cmp(&q.1)
        };
        if o.is_ne() {
            return o;
        }
    }
    x.len().cmp(&y.len())
}

pub fn sort_instances(list: &[Value], sort: &str) -> Vec<Value> {
    let mut v = list.to_vec();
    let name = |a: &Value, b: &Value| by_name(s(a, "name"), s(b, "name"));
    match sort {
        "name" => v.sort_by(name),
        "played" => v.sort_by(|a, b| {
            n(b, "playtime_s")
                .total_cmp(&n(a, "playtime_s"))
                .then_with(|| name(a, b))
        }),
        _ => v.sort_by(|a, b| {
            n(b, "last_played")
                .total_cmp(&n(a, "last_played"))
                .then_with(|| n(b, "created").total_cmp(&n(a, "created")))
                .then_with(|| name(a, b))
        }),
    }
    v
}

#[derive(Debug, PartialEq, Default)]
pub struct Counts {
    pub all: usize,
    pub modded: usize,
    pub vanilla: usize,
    pub horizon: usize,
    pub attention: usize,
    pub running: usize,
}

impl Counts {
    pub fn of(&self, id: &str) -> usize {
        match id {
            "modded" => self.modded,
            "vanilla" => self.vanilla,
            "horizon" => self.horizon,
            "attention" => self.attention,
            "running" => self.running,
            _ => self.all,
        }
    }
}

pub fn filter_counts(
    list: &[Value],
    health: &Map<String, Value>,
    running: &dyn Fn(&Value) -> bool,
) -> Counts {
    let c = |k| list.iter().filter(|i| kind_of(i) == k).count();
    Counts {
        all: list.len(),
        modded: c("modded"),
        vanilla: c("vanilla"),
        horizon: c("horizon"),
        attention: list.iter().filter(|i| needs_look(health, i)).count(),
        running: list.iter().filter(|i| running(i)).count(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn list() -> Vec<Value> {
        vec![
            json!({"id":"a","name":"Alpha 10","mc_version":"1.20","loader":"fabric","last_played":5,"playtime_s":100}),
            json!({"id":"b","name":"alpha 9","mc_version":"1.21","loader":null,"last_played":9,"playtime_s":50}),
            json!({"id":"c","name":"Zed","type":"horizon","mc_version":"1.21","created":3}),
        ]
    }
    fn health() -> Map<String, Value> {
        json!({"a": {"worst": "amber"}, "b": {"worst": "blue"}})
            .as_object()
            .unwrap()
            .clone()
    }

    #[test]
    fn kinds() {
        let l = list();
        assert_eq!(kind_of(&l[0]), "modded");
        assert_eq!(kind_of(&l[1]), "vanilla");
        assert_eq!(kind_of(&l[2]), "horizon");
    }

    #[test]
    fn search_and_filters() {
        let h = health();
        let none = |_: &Value| false;
        let l = list();
        let q = |text, filter| Query {
            q: text,
            filter,
            health: &h,
            running: &none,
        };
        assert!(matches(&l[0], &q("  FABRIC ", "all")));
        assert!(!matches(&l[1], &q("fabric", "all")));
        assert!(matches(&l[1], &q("1.21", "vanilla")));
        assert!(matches(&l[0], &q("", "attention")));
        assert!(!matches(&l[1], &q("", "attention"))); // blue is a tip, not attention
        assert!(!matches(&l[0], &q("", "running")));
        let on = |i: &Value| s(i, "id") == "b";
        let r = Query {
            q: "",
            filter: "running",
            health: &h,
            running: &on,
        };
        assert!(matches(&l[1], &r) && !matches(&l[0], &r));
    }

    #[test]
    fn sorts_like_the_js() {
        let l = list();
        let names = |v: Vec<Value>| v.iter().map(|i| s(i, "id").to_string()).collect::<Vec<_>>();
        assert_eq!(names(sort_instances(&l, "recent")), ["b", "a", "c"]);
        assert_eq!(names(sort_instances(&l, "played")), ["a", "b", "c"]);
        // numeric, case-insensitive: "alpha 9" < "Alpha 10" < "Zed"
        assert_eq!(names(sort_instances(&l, "name")), ["b", "a", "c"]);
        assert_eq!(
            names(sort_instances(&l, "nonsense")),
            names(sort_instances(&l, "recent"))
        );
    }

    #[test]
    fn counts_only_what_would_differ() {
        let h = health();
        let none = |_: &Value| false;
        let c = filter_counts(&list(), &h, &none);
        assert_eq!(
            c,
            Counts {
                all: 3,
                modded: 1,
                vanilla: 1,
                horizon: 1,
                attention: 1,
                running: 0
            }
        );
        assert_eq!(c.of("attention"), 1);
    }
}
