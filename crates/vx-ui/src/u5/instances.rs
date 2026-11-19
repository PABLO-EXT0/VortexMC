//! pages/instances.js: the page model. Which chips are offered, the count line, the empty states, the tools row, and
//! the import menu. The cards are `card.rs`; filtering and order are `query.rs`.

use super::query::{filter_counts, matches, sort_instances, Counts, Query};
use super::{call, Call};
use crate::i18n::{t, t_with};
use crate::kit::menu::{Entry, Item};
use serde_json::{Map, Value};

pub const SEARCH_MS: u64 = 150;
/// Past this a filter simply applies: moving hundreds of cards at once would drop frames.
pub const FLIP_LIMIT: usize = 60;
/// Two instances need no search.
pub const TOOLS_FROM: usize = 3;

pub fn list_instances() -> Call {
    call("list_instances", vec![])
}

pub fn filters() -> Vec<(&'static str, String)> {
    vec![
        ("all", t("instances.filter_all")),
        ("running", t("common.running")),
        ("attention", t("instances.filter_attention")),
        ("modded", t("instances.filter_modded")),
        ("vanilla", t("instances.filter_vanilla")),
        ("horizon", t("common.horizon")),
    ]
}

pub fn sort_options() -> Vec<(&'static str, String)> {
    vec![
        ("recent", t("instances.sort_recent")),
        ("name", t("instances.sort_name")),
        ("played", t("instances.sort_played")),
    ]
}

/// Only the chips that would show something different from "all" are offered; fewer than two hides the row.
pub fn offered(counts: &Counts, current: &str) -> (Vec<(String, String, bool)>, String) {
    let mut cur = current.to_string();
    if cur != "all" && counts.of(&cur) == 0 {
        cur = "all".into();
    }
    let chips: Vec<_> = filters()
        .into_iter()
        .filter(|(id, _)| *id == "all" || (counts.of(id) != 0 && counts.of(id) != counts.all))
        .map(|(id, label)| {
            let text = if id == "all" {
                label
            } else {
                format!("{label} {}", counts.of(id))
            };
            (id.to_string(), text, cur == id)
        })
        .collect();
    (chips, cur)
}

pub fn chips_hidden(chips: &[(String, String, bool)]) -> bool {
    chips.len() < 2
}

pub fn count_line(shown: usize, total: usize) -> String {
    let (sh, tot) = (shown.to_string(), total.to_string());
    if shown == total {
        crate::i18n::t_count("instances.count", total as i64, &[])
    } else {
        crate::i18n::t_count(
            "instances.count_of",
            total as i64,
            &[("shown", &sh), ("count", &tot)],
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Body {
    /// No instances at all: title, body, and the New / Import actions.
    Empty {
        title: String,
        body: String,
    },
    /// Filters hide everything.
    NoMatch {
        title: String,
        body: String,
        action: String,
    },
    Cards,
}

pub fn body_for(total: usize, shown: usize) -> Body {
    if total == 0 {
        Body::Empty {
            title: t("instances.no_instances_yet"),
            body: t("instances.create_one_pick_a_minecraft_version"),
        }
    } else if shown == 0 {
        Body::NoMatch {
            title: t("instances.no_match_title"),
            body: t("instances.no_match_body"),
            action: t("instances.clear_filters"),
        }
    } else {
        Body::Cards
    }
}

/// The notice about instance folders that could not be read.
pub fn broken_notice(broken: &[String]) -> Option<(String, String)> {
    (!broken.is_empty()).then(|| {
        (
            t("instances.some_instance_folders_could_not_be"),
            broken.join(", "),
        )
    })
}

/// What the search box and the chips do to the list. `running` says whether a game is active for an instance.
pub struct State {
    pub q: String,
    pub filter: String,
    pub sort: String,
    pub view: String,
}

impl State {
    /// From the saved `ui` look: `instances_sort` / `instances_view`.
    pub fn from_ui(ui: &Value) -> Self {
        let g = |k: &str, d: &str| ui.get(k).and_then(Value::as_str).unwrap_or(d).to_string();
        Self {
            q: String::new(),
            filter: "all".into(),
            sort: g("instances_sort", "recent"),
            // Leather's Instances page is a list (Reference/Instances.png)
            view: g(
                "instances_view",
                if crate::layouts::layout_of(ui) == "leatherlayout" {
                    "list"
                } else {
                    "grid"
                },
            ),
        }
    }
    pub fn shown(
        &self,
        list: &[Value],
        health: &Map<String, Value>,
        running: &dyn Fn(&Value) -> bool,
    ) -> Vec<Value> {
        let q = Query {
            q: &self.q,
            filter: &self.filter,
            health,
            running,
        };
        sort_instances(
            &list
                .iter()
                .filter(|i| matches(i, &q))
                .cloned()
                .collect::<Vec<_>>(),
            &self.sort,
        )
    }
    pub fn clear(&mut self) {
        self.q.clear();
        self.filter = "all".into();
    }
    pub fn counts(
        list: &[Value],
        health: &Map<String, Value>,
        running: &dyn Fn(&Value) -> bool,
    ) -> Counts {
        filter_counts(list, health, running)
    }
}

/// Saved with `commit({instances_sort})` / `commit({instances_view})`.
pub fn commit_sort(v: &str) -> Value {
    serde_json::json!({ "instances_sort": v })
}
pub fn commit_view(v: &str) -> Value {
    serde_json::json!({ "instances_view": v })
}

pub fn import_menu() -> Vec<(Entry, ImportKind)> {
    let it = |id: &str, label: String, icon: &str| {
        Entry::Item(Item {
            icon: icon.into(),
            ..Item::new(id, &label)
        })
    };
    vec![
        (
            it(
                "launcher",
                t("instances.import_from_launcher"),
                "folder-open",
            ),
            ImportKind::Launcher,
        ),
        (
            it("zip", t("instances.import_instance_zip"), "upload"),
            ImportKind::InstanceZip,
        ),
        (
            it("pack", t("instances.import_modpack"), "package"),
            ImportKind::Modpack,
        ),
    ]
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ImportKind {
    Launcher,
    InstanceZip,
    Modpack,
}

pub fn import_label() -> String {
    t("instances.import")
}
pub fn new_label() -> String {
    t("common.new_instance")
}
pub fn search_label() -> String {
    t("instances.search")
}

/// Tools row: shown from three instances; sort and view sit with the head actions only then.
pub fn many(total: usize) -> bool {
    total >= TOOLS_FROM
}

/// The twin test: another instance has the same name.
pub fn twin(list: &[Value], i: &Value) -> bool {
    list.iter()
        .any(|o| o != i && o.get("name") == i.get("name"))
}

pub fn filter_group_label() -> String {
    t("instances.filter")
}

pub fn count_with(vars: &[(&str, &str)]) -> String {
    t_with("instances.count", vars)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::u5::testing::{js, js_calls};
    use serde_json::json;

    fn list() -> Vec<Value> {
        vec![
            json!({"id":"a","name":"A","loader":"fabric"}),
            json!({"id":"b","name":"A"}),
            json!({"id":"c","name":"C","type":"horizon"}),
        ]
    }

    #[test]
    fn chips_hide_what_would_not_change_the_list() {
        crate::i18n::set_locale("en");
        let h = Map::new();
        let none = |_: &Value| false;
        let c = filter_counts(&list(), &h, &none);
        let (chips, cur) = offered(&c, "all");
        let ids: Vec<_> = chips.iter().map(|c| c.0.as_str()).collect();
        assert_eq!(ids, ["all", "modded", "vanilla", "horizon"]);
        assert_eq!(cur, "all");
        assert_eq!(chips[1].1, "Modded 1");
        // a filter that no longer has members falls back to All
        let (_, cur) = offered(&c, "attention");
        assert_eq!(cur, "all");
        // everything modded: the modded chip would equal All, so only All is left and the row is hidden
        let only = vec![json!({"id":"a","name":"A","loader":"f"})];
        let (chips, _) = offered(&filter_counts(&only, &h, &none), "all");
        assert!(chips_hidden(&chips));
    }

    #[test]
    fn count_and_bodies() {
        crate::i18n::set_locale("en");
        assert_eq!(count_line(3, 3), "3 instances");
        assert_eq!(count_line(1, 1), "1 instance");
        assert_eq!(count_line(2, 5), "2 of 5 instances");
        assert!(matches!(body_for(0, 0), Body::Empty { .. }));
        assert!(matches!(body_for(4, 0), Body::NoMatch { .. }));
        assert_eq!(body_for(4, 2), Body::Cards);
        assert_eq!(broken_notice(&[]), None);
        assert_eq!(broken_notice(&["x".into(), "y".into()]).unwrap().1, "x, y");
    }

    #[test]
    fn state_reads_and_writes_the_saved_look() {
        let st = State::from_ui(&json!({"instances_sort": "name", "instances_view": "list"}));
        assert_eq!((st.sort.as_str(), st.view.as_str()), ("name", "list"));
        let d = State::from_ui(&json!({}));
        assert_eq!((d.sort.as_str(), d.view.as_str()), ("recent", "grid"));
        assert_eq!(commit_sort("played"), json!({"instances_sort": "played"}));
        assert_eq!(commit_view("grid"), json!({"instances_view": "grid"}));
        let mut s = State {
            q: "x".into(),
            filter: "modded".into(),
            ..d
        };
        s.clear();
        assert_eq!((s.q.as_str(), s.filter.as_str()), ("", "all"));
    }

    #[test]
    fn shown_searches_then_sorts() {
        let h = Map::new();
        let none = |_: &Value| false;
        let mut st = State::from_ui(&json!({}));
        st.sort = "name".into();
        st.q = "c".into();
        let v = st.shown(&list(), &h, &none);
        assert_eq!(v.len(), 2); // "fabric" has a c too
        assert_eq!(
            (v[0]["id"].as_str(), v[1]["id"].as_str()),
            (Some("a"), Some("c"))
        );
        assert!(twin(&list(), &list()[0]) && !twin(&list(), &list()[2]));
    }

    #[test]
    fn page_calls_and_constants_match_the_js() {
        assert_eq!(list_instances().name, "list_instances");
        assert!(js_calls("pages/instances.js", "list_instances"));
        let src = js("pages/instances.js");
        assert!(src.contains(&format!("SEARCH_MS = {SEARCH_MS}")));
        assert!(src.contains(&format!("FLIP_LIMIT = {FLIP_LIMIT}")));
        assert!(src.contains(&format!("TOOLS_FROM = {TOOLS_FROM}")));
        assert!(many(3) && !many(2));
        assert_eq!(import_menu().len(), 3);
        assert_eq!(sort_options().len(), 3);
    }
}
