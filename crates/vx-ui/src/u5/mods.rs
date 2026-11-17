//! pages/instance/mods.js + mods_row.js: the mod manager card. List model (filter chips, search, updates first), each
//! row's text and badges, the bridge calls, and the Undo / update flows. The list is virtual (the 300-mod budget).

use super::{b, call, n, s, Call};
use crate::i18n::{t, t_count, t_with};
use crate::kit::format::{format_bytes, time_ago};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub const FILTER_FROM: usize = 8;
pub const SEARCH_MS: u64 = 200;
/// First guess for a row's height; each row is measured once shown.
pub const ROW_PX: f32 = 64.0;
/// A row whose marks sit on a second line (mods.css container query, a list of 600 px or less).
pub const ROW_PX_WRAPPED: f32 = 104.0;

pub fn list_mods(id: &str) -> Call {
    call("list_mods", vec![id.into()])
}
pub fn set_mod_enabled(id: &str, path: &str, on: bool) -> Call {
    call("set_mod_enabled", vec![id.into(), path.into(), on.into()])
}
pub fn remove_mod(id: &str, path: &str) -> Call {
    call("remove_mod", vec![id.into(), path.into()])
}
/// An empty path list updates everything.
pub fn update_mods(id: &str, paths: &[&str]) -> Call {
    call("update_mods", vec![id.into(), json!(paths)])
}
pub fn check_mod_updates(id: &str) -> Call {
    call("check_mod_updates", vec![id.into()])
}
pub fn undo_mod_change(id: &str, change: &str) -> Call {
    call("undo_mod_change", vec![id.into(), change.into()])
}
pub fn switch_mod_version(id: &str, path: &str, version: &str, force: bool) -> Call {
    call(
        "switch_mod_version",
        vec![id.into(), path.into(), version.into(), force.into()],
    )
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Show {
    All,
    Updates,
    Problems,
    Off,
}

impl Show {
    pub const ALL: [Show; 4] = [Show::All, Show::Updates, Show::Problems, Show::Off];
    pub fn id(self) -> &'static str {
        match self {
            Show::All => "all",
            Show::Updates => "updates",
            Show::Problems => "problems",
            Show::Off => "off",
        }
    }
    pub fn from_id(id: &str) -> Show {
        Show::ALL
            .into_iter()
            .find(|s| s.id() == id)
            .unwrap_or(Show::All)
    }
    pub fn label(self) -> String {
        t(match self {
            Show::All => "instances.filter_all",
            Show::Updates => "instance_mods.show_updates",
            Show::Problems => "instance_mods.show_problems",
            Show::Off => "instance_mods.show_off",
        })
    }
}

#[derive(Default)]
pub struct State {
    pub data: Option<Value>,
    pub updates: BTreeMap<String, Value>,
    pub checked: bool,
    pub filter: String,
    pub show: Option<Show>,
    pub busy: bool,
    pub checking: bool,
}

pub fn problem(m: &Value) -> bool {
    b(m, "damaged") || m.get("level").is_some_and(|l| !l.is_null() && l != "")
}

impl State {
    pub fn show(&self) -> Show {
        self.show.unwrap_or(Show::All)
    }
    pub fn mods(&self) -> &[Value] {
        self.data
            .as_ref()
            .and_then(|d| d["mods"].as_array())
            .map_or(&[], |v| v)
    }
    pub fn includes(&self, show: Show, m: &Value) -> bool {
        match show {
            Show::All => true,
            Show::Updates => self.updates.contains_key(s(m, "path")),
            Show::Problems => problem(m),
            Show::Off => !b(m, "enabled"),
        }
    }
    pub fn count(&self, show: Show) -> usize {
        self.mods()
            .iter()
            .filter(|m| self.includes(show, m))
            .count()
    }
    /// Chips: All always, the others only when they match something. A chip that no longer matches falls back to All.
    pub fn chips(&mut self) -> Vec<(Show, String, bool)> {
        let offered: Vec<Show> = Show::ALL
            .into_iter()
            .filter(|s| *s == Show::All || self.count(*s) > 0)
            .collect();
        if !offered.contains(&self.show()) {
            self.show = Some(Show::All);
        }
        offered
            .into_iter()
            .map(|sh| {
                let l = if sh == Show::All {
                    sh.label()
                } else {
                    format!("{} {}", sh.label(), self.count(sh))
                };
                (sh, l, self.show() == sh)
            })
            .collect()
    }
    pub fn filter_visible(&self) -> bool {
        self.mods().len() > FILTER_FROM
    }
    /// Rows: mods with an update come first (stable).
    pub fn rows(&self) -> Vec<&Value> {
        let q = self.filter.trim().to_lowercase();
        let mut rows: Vec<&Value> = self
            .mods()
            .iter()
            .filter(|m| {
                self.includes(self.show(), m)
                    && (q.is_empty()
                        || format!("{} {} {}", s(m, "title"), s(m, "file"), s(m, "mod_id"))
                            .to_lowercase()
                            .contains(&q))
            })
            .collect();
        rows.sort_by_key(|m| u8::from(!self.updates.contains_key(s(m, "path"))));
        rows
    }
    pub fn off_count(&self) -> usize {
        self.mods().iter().filter(|m| !b(m, "enabled")).count()
    }
    pub fn tracked_any(&self) -> bool {
        self.mods().iter().any(|m| b(m, "tracked"))
    }
    pub fn last_change(&self) -> Option<&Value> {
        self.data
            .as_ref()
            .and_then(|d| d["history"].as_array())
            .and_then(|h| h.first())
    }
    pub fn set_updates(&mut self, res: &Value) {
        self.updates = res["updates"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|u| (s(u, "path").to_string(), u.clone()))
                    .collect()
            })
            .unwrap_or_default();
        self.checked = true;
    }
    pub fn reset_updates(&mut self) {
        self.updates.clear();
        self.checked = false;
    }
    /// Updates are looked up on their own after a load; installing is still the person's choice.
    pub fn should_check(&self) -> bool {
        self.data.is_some() && !self.checked && !self.checking
    }
}

pub struct Head {
    pub title: String,
    pub sub: String,
    pub update_all: Option<String>,
    pub check_label: String,
    pub check_enabled: bool,
    pub add_label: String,
    pub running_banner: Option<String>,
}

pub fn head(st: &State, running: bool) -> Head {
    let d_len = st.mods().len();
    let off = st.off_count();
    let sub = if d_len == 0 {
        t("instance_mods.nothing_installed_yet")
    } else {
        let mut bits = vec![t_count("common.mods", d_len as i64, &[])];
        if off > 0 {
            bits.push(t_count("mods.turned_off", off as i64, &[]));
        }
        bits.join(" · ")
    };
    let pending = st.updates.len();
    let busy = st.busy || running;
    Head {
        title: t("common.mods"),
        sub,
        update_all: (pending > 0).then(|| {
            t_with(
                "instance_mods.update_all_pending",
                &[("pending", &pending.to_string())],
            )
        }),
        check_label: if st.checking {
            t("instance_mods.checking_for_updates")
        } else {
            t("instance_mods.check_again")
        },
        check_enabled: !busy && !st.checking && st.tracked_any(),
        add_label: t("instance_mods.add_mods"),
        running_banner: running.then(|| t("instance_mods.stop_the_game_to_change_mods")),
    }
}

pub fn last_line(st: &State, now: i64, offset: i64) -> Option<String> {
    st.last_change().map(|l| {
        format!(
            "{} · {}",
            s(l, "label"),
            time_ago(n(l, "time") as i64, now, offset)
        )
    })
}

pub fn empty_list() -> (String, String) {
    (
        t("instance_mods.nothing_installed_yet"),
        t("instance_mods.mods_you_add_from_discover_appear"),
    )
}
pub fn no_match() -> (String, String) {
    (
        t("instance_mods.no_mod_matches_that_filter"),
        t("instance_mods.try_another_word"),
    )
}

pub fn source_label(src: &str) -> String {
    match src {
        "modrinth" => t("common.modrinth"),
        "curseforge" => t("common.curseforge"),
        "manual" => t("instance_mods_row.added_by_hand"),
        o => o.to_string(),
    }
}

/// One row, ready to draw.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub path: String,
    pub title: String,
    pub sub: String,
    pub enabled: bool,
    pub toggle_label: String,
    pub damaged: Option<String>,
    pub problem: Option<(String, String, String)>,
    pub update: Option<String>,
    pub dependency: Option<String>,
    pub prov: Option<Prov>,
    pub can_versions: bool,
    pub versions_label: String,
    pub remove_label: String,
    pub icon_key: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Prov {
    pub label: String,
    pub reason: String,
    pub kind: &'static str,
    pub icon: &'static str,
    /// Good results are only a mark on a long list; the words belong to what needs reading.
    pub quiet: bool,
}

pub fn provenance(p: &Value, quiet: bool) -> Option<Prov> {
    let (label, kind, icon) = match s(p, "state") {
        "verified" => (t("instance_mods_row.hash_verified"), "ok", "circle-check"),
        "modified" => (
            t("instance_mods_row.modified_since_install"),
            "warn",
            "triangle-alert",
        ),
        "unverified" => (t("instance_mods_row.no_hash_to_check"), "", "info"),
        "manual" => (
            t("instance_mods_row.not_from_modrinth_or_curseforge"),
            "warn",
            "triangle-alert",
        ),
        _ => return None,
    };
    Some(Prov {
        quiet: quiet && s(p, "state") == "verified",
        label,
        reason: s(p, "reason").to_string(),
        kind,
        icon,
    })
}

/// Worst severity for this mod (badge, tooltip lines, aria label).
pub fn problem_mark(m: &Value) -> Option<(String, String, String)> {
    let level = s(m, "level");
    let (label, _) = super::health::sev(level)?;
    let titles: Vec<&str> = m["problems"]
        .as_array()
        .map_or(vec![], |a| a.iter().map(|p| s(p, "title")).collect());
    Some((
        label,
        titles.join("\n"),
        format!("{}: {}", super::health::sev(level)?.0, titles.join(". ")),
    ))
}

pub fn row(m: &Value, update: Option<&Value>) -> Row {
    let path = s(m, "path");
    let file = s(m, "file");
    let own_file = path.get(5..).unwrap_or("");
    let sub = [
        source_label(s(m, "source")),
        s(m, "version").to_string(),
        if file != own_file {
            file.to_string()
        } else {
            String::new()
        },
        if n(m, "size") > 0.0 {
            format_bytes(n(m, "size"), true)
        } else {
            String::new()
        },
    ]
    .into_iter()
    .filter(|p| !p.is_empty())
    .collect::<Vec<_>>()
    .join(" · ");
    let title = s(m, "title");
    let on = b(m, "enabled");
    Row {
        path: path.into(),
        title: title.into(),
        sub,
        enabled: on,
        toggle_label: format!("{title} is {}", if on { "on" } else { "off" }),
        damaged: b(m, "damaged").then(|| t("instance_mods_row.damaged")),
        problem: if b(m, "damaged") {
            None
        } else {
            problem_mark(m)
        },
        update: update.map(|u| {
            t_with(
                "instance_mods_row.update_to_version",
                &[("version", s(u, "version"))],
            )
        }),
        dependency: (s(m, "role") == "dependency").then(|| t("instance_mods_row.dependency")),
        prov: m.get("prov").and_then(|p| provenance(p, true)),
        can_versions: b(m, "tracked"),
        versions_label: t_with(
            "instance_mods_row.change_version_of_title",
            &[("title", title)],
        ),
        remove_label: t_with("instance_mods_row.remove_title", &[("title", title)]),
        icon_key: if s(m, "project_id").is_empty() {
            path.into()
        } else {
            s(m, "project_id").into()
        },
    }
}

pub fn removed_toast(title: &str) -> String {
    t_with("instance_mods.removed_title", &[("title", title)])
}
pub fn updating_toast(title: &str) -> String {
    t_with("instance_mods.updating_title", &[("title", title)])
}
pub fn updated_toast(title: &str) -> String {
    t_with("instance_mods.updated_title", &[("title", title)])
}
pub fn switched_toast(title: &str, number: &str) -> String {
    t_with(
        "instance_mods.title_is_now_number",
        &[("title", title), ("number", number)],
    )
}
pub fn undone_toast() -> String {
    t("instance_mods.change_undone")
}
pub fn up_to_date_toast(checked: usize) -> String {
    t_with(
        "instance_mods.all_checked_mods_are_up_to",
        &[("checked", &checked.to_string())],
    )
}
pub fn check_failed_toast(count: usize, message: &str) -> String {
    t_count(
        "mods.could_not_check",
        count as i64,
        &[("message", message)],
    )
}

/// After a task: Undo is offered with the latest history entry. `done` says the task finished.
pub fn undo_offer(st: &State) -> Option<(String, String)> {
    st.last_change()
        .map(|l| (s(l, "id").to_string(), s(l, "label").to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::u5::testing::js_calls;

    fn mods() -> Vec<Value> {
        vec![
            json!({"path":"mods/a.jar","file":"a.jar","title":"Alpha","mod_id":"alpha","enabled":true,"tracked":true,"source":"modrinth","version":"1.0","size":2048,"prov":{"state":"verified"},"project_id":"P1"}),
            json!({"path":"mods/b.jar.disabled","file":"b.jar.disabled","title":"Beta","mod_id":"beta","enabled":false,"source":"manual","prov":{"state":"manual","reason":"hand"}}),
            json!({"path":"mods/c.jar","file":"renamed.jar","title":"Gamma","mod_id":"gamma","enabled":true,"level":"amber","problems":[{"title":"Needs X"},{"title":"Old"}],"role":"dependency"}),
            json!({"path":"mods/d.jar","file":"d.jar","title":"Delta","mod_id":"delta","enabled":true,"damaged":true}),
        ]
    }
    fn state() -> State {
        State {
            data: Some(
                json!({"mods": mods(), "history": [{"id":"h1","label":"Updated X","time":100}], "mc_version":"1.21","loader":"fabric"}),
            ),
            ..Default::default()
        }
    }

    #[test]
    fn chips_offer_only_what_matches_and_fall_back() {
        crate::i18n::set_locale("en");
        let mut st = state();
        let ids: Vec<_> = st.chips().iter().map(|c| c.0.id()).collect();
        assert_eq!(ids, ["all", "problems", "off"]); // no updates yet
        st.show = Some(Show::Updates);
        st.chips();
        assert_eq!(st.show(), Show::All);
        st.set_updates(&json!({"updates": [{"path": "mods/c.jar", "version": "2.0"}]}));
        let chips = st.chips();
        assert_eq!(chips[1].1, "Updates 1");
        assert_eq!(Show::from_id("off"), Show::Off);
        assert_eq!(Show::from_id("zzz"), Show::All);
    }

    #[test]
    fn rows_search_and_updates_first() {
        let mut st = state();
        st.set_updates(&json!({"updates": [{"path": "mods/c.jar", "version": "2.0"}]}));
        let r = st.rows();
        assert_eq!(s(r[0], "title"), "Gamma"); // updates first, the rest keep their order
        assert_eq!(s(r[1], "title"), "Alpha");
        st.filter = " RENAMED ".into();
        assert_eq!(st.rows().len(), 1); // matches the file name
        st.filter = "beta".into();
        st.show = Some(Show::Off);
        assert_eq!(st.rows().len(), 1);
        st.show = Some(Show::Problems);
        assert_eq!(st.rows().len(), 0);
        assert!(!st.filter_visible());
    }

    #[test]
    fn the_300_mod_list_filters_in_microseconds_not_widgets() {
        let big: Vec<Value> = (0..300).map(|i| json!({"path": format!("mods/m{i}.jar"), "file": format!("m{i}.jar"), "title": format!("Mod {i}"), "enabled": i % 7 != 0})).collect();
        let mut st = State {
            data: Some(json!({"mods": big, "history": []})),
            ..Default::default()
        };
        assert!(st.filter_visible());
        assert_eq!(st.rows().len(), 300);
        st.show = Some(Show::Off);
        assert_eq!(st.rows().len(), 43);
        st.show = Some(Show::All);
        st.filter = "mod 29".into();
        assert_eq!(st.rows().len(), 11);
    }

    #[test]
    fn head_texts_and_gates() {
        crate::i18n::set_locale("en");
        let mut st = state();
        let h = head(&st, false);
        assert_eq!(h.sub, "4 mods · 1 turned off");
        assert!(h.check_enabled && h.update_all.is_none() && h.running_banner.is_none());
        st.set_updates(&json!({"updates": [{"path": "mods/a.jar", "version": "2"}, {"path": "mods/b.jar", "version": "3"}]}));
        assert_eq!(head(&st, false).update_all.unwrap(), "Update all (2)");
        let h = head(&st, true);
        assert!(!h.check_enabled && h.running_banner.is_some());
        assert_eq!(
            head(&State::default(), false).sub,
            t("instance_mods.nothing_installed_yet")
        );
    }

    #[test]
    fn rows_describe_each_mod() {
        crate::i18n::set_locale("en");
        let m = mods();
        let a = row(&m[0], None);
        assert_eq!(a.sub, "Modrinth · 1.0 · 2 kB");
        assert!(a.enabled && a.can_versions && a.toggle_label == "Alpha is on");
        assert!(a.prov.as_ref().unwrap().quiet);
        assert_eq!(a.icon_key, "P1");
        let b_ = row(&m[1], None);
        assert!(!b_.enabled && !b_.prov.as_ref().unwrap().quiet);
        assert_eq!(b_.prov.unwrap().kind, "warn");
        assert_eq!(b_.icon_key, "mods/b.jar.disabled");
        let c = row(&m[2], Some(&json!({"version":"2.0"})));
        assert!(c.sub.contains("renamed.jar"));
        assert_eq!(c.update.unwrap(), "Update to 2.0");
        assert!(c.dependency.is_some());
        let (label, tip, aria) = c.problem.unwrap();
        assert_eq!(label, t("health.likely_problem"));
        assert_eq!(tip, "Needs X\nOld");
        assert!(aria.ends_with("Needs X. Old"));
        let d = row(&m[3], None);
        assert!(d.damaged.is_some() && d.problem.is_none());
    }

    #[test]
    fn calls_have_the_js_order() {
        assert_eq!(
            set_mod_enabled("i", "p", true).args,
            vec![json!("i"), json!("p"), json!(true)]
        );
        assert_eq!(update_mods("i", &[]).args, vec![json!("i"), json!([])]);
        assert_eq!(
            update_mods("i", &["p"]).args,
            vec![json!("i"), json!(["p"])]
        );
        assert_eq!(switch_mod_version("i", "p", "v", true).args.len(), 4);
        assert_eq!(undo_mod_change("i", "c").args, vec![json!("i"), json!("c")]);
        for (c, js) in [
            (list_mods("i"), "pages/instance/mods.js"),
            (set_mod_enabled("i", "p", true), "pages/instance/mods.js"),
            (remove_mod("i", "p"), "pages/instance/mods.js"),
            (update_mods("i", &[]), "pages/instance/mods.js"),
            (check_mod_updates("i"), "pages/instance/mods.js"),
            (undo_mod_change("i", "c"), "pages/instance/mods.js"),
            (
                switch_mod_version("i", "p", "v", false),
                "pages/instance/mods.js",
            ),
        ] {
            assert!(js_calls(js, c.name), "{}", c.name);
        }
    }

    #[test]
    fn toasts_and_undo() {
        crate::i18n::set_locale("en");
        let st = state();
        assert_eq!(undo_offer(&st).unwrap().0, "h1");
        assert_eq!(removed_toast("X"), "Removed X");
        assert!(last_line(&st, 160, 0).unwrap().starts_with("Updated X · "));
        assert!(st.should_check());
        assert!(check_failed_toast(2, "bad").contains("bad"));
        assert!(!up_to_date_toast(3).is_empty() && !switched_toast("A", "2").is_empty());
    }
}
