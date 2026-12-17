//! components/palette.js + palette_items.js: the command palette (Ctrl+K). Items are plain data; an item's `Run` is
//! what the shell does after the palette closes. Recent runs (`ui.palette_recent`, 6 ids, `STORABLE` ids only, never
//! quit) come first under "Recent". The input is a combobox over the listbox: Up/Down wrap, Home/End, Enter runs,
//! Esc closes (via the dialog), and the empty query shows group headers.

use super::matching;
use super::play::{instance_label, is_active, Inst};
use serde_json::Value;
use vx_ui_base::i18n::{t, t_count, t_with};
use vx_ui_base::routes::Route;

pub const RECENT_MAX: usize = 6;
pub const SHOWN_MAX: usize = 40;
const NOT_RECENT: [&str; 1] = ["act:quit"];

/// What running an item does.
#[derive(Debug, Clone, PartialEq)]
pub enum Run {
    Goto(String),
    Launch(String),
    Stop(String),
    OpenInstance(String),
    ApplyPreset(String),
    ImportWizard,
    NewInstance,
    ToggleTheme { to: &'static str },
    CheckUpdates,
    OpenFolder(&'static str),
    ToggleRail { compact: bool },
    ShowShortcuts,
    Quit,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PItem {
    pub id: String,
    pub group: String,
    pub label: String,
    pub icon: String,
    pub hint: String,
    pub keywords: String,
    pub run: Run,
}

/// `_PALETTE_ID` in core/config.py: ^[a-z]{2,8}:[A-Za-z0-9_.-]{1,64}$
pub fn storable(id: &str) -> bool {
    let Some((head, tail)) = id.split_once(':') else {
        return false;
    };
    (2..=8).contains(&head.len())
        && head.bytes().all(|b| b.is_ascii_lowercase())
        && (1..=64).contains(&tail.len())
        && tail
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
}

pub fn page_items(routes: &[Route], hidden: &[String]) -> Vec<PItem> {
    routes
        .iter()
        .filter(|r| r.nav)
        .map(|r| PItem {
            id: format!("go:{}", r.id),
            group: t("palette_items.go_to"),
            label: r.label(),
            icon: r.icon.unwrap_or("terminal").into(),
            hint: if hidden.iter().any(|h| h == r.id) {
                t("palette_items.hidden_tab")
            } else {
                String::new()
            },
            keywords: String::new(),
            run: Run::Goto(format!("#{}", r.path)),
        })
        .collect()
}

pub fn instance_items(list: &[(Inst, String)]) -> Vec<PItem> {
    let mut out = vec![];
    for (i, state) in list {
        let active = is_active(state);
        let g = t("common.instances");
        out.push(PItem {
            id: format!("play:{}", i.id),
            group: g.clone(),
            label: format!(
                "{} {}",
                if active {
                    t("common.stop")
                } else {
                    t("common.play")
                },
                i.name
            ),
            icon: if active { "square" } else { "play" }.into(),
            hint: instance_label(i),
            keywords: format!(
                "{} {} {}",
                t("palette.keywords_launch"),
                if active {
                    t("palette.keywords_stop")
                } else {
                    String::new()
                },
                i.name
            ),
            run: if active {
                Run::Stop(i.id.clone())
            } else {
                Run::Launch(i.id.clone())
            },
        });
        out.push(PItem {
            id: format!("open:{}", i.id),
            group: g,
            label: t_with("common.open_name", &[("name", &i.name)]),
            icon: "box".into(),
            hint: t("palette_items.settings_mods_worlds"),
            keywords: t_with("palette_items.instance_manage_name", &[("name", &i.name)]),
            run: Run::OpenInstance(i.id.clone()),
        });
    }
    out
}

/// `presets`: (id, name) of every preset; `current`: the id in use.
pub fn preset_items(presets: &[(String, String)], current: &str) -> Vec<PItem> {
    presets
        .iter()
        .map(|(id, name)| PItem {
            id: format!("preset:{id}"),
            group: t("appearance.presets"),
            label: t_with("appearance.use_preset", &[("name", name)]),
            icon: "palette".into(),
            hint: if id == current {
                t("appearance.in_use")
            } else {
                String::new()
            },
            keywords: t("appearance.preset_keywords"),
            run: Run::ApplyPreset(id.clone()),
        })
        .collect()
}

pub fn action_items(theme_is_dark: bool, nav_compact: bool) -> Vec<PItem> {
    let g = || t("palette_items.actions");
    let a = |id: &str, label: String, icon: &str, kw: String, run: Run| PItem {
        id: format!("act:{id}"),
        group: g(),
        label,
        icon: icon.into(),
        hint: String::new(),
        keywords: kw,
        run,
    };
    vec![
        a(
            "import",
            t("instances.import_from_launcher"),
            "folder-open",
            t("palette_items.import_keywords"),
            Run::ImportWizard,
        ),
        a(
            "new",
            t("common.new_instance"),
            "plus",
            t("palette_items.create_add"),
            Run::NewInstance,
        ),
        a(
            "security",
            t("palette_items.open_security_privacy"),
            "shield-check",
            t("palette_items.safe_privacy_audit_diagnostics_tokens_caches"),
            Run::Goto("#/security".into()),
        ),
        a(
            "trash",
            t("palette_items.open_the_trash"),
            "trash-2",
            t("palette_items.restore_deleted_recover_undo"),
            Run::Goto("#/trash".into()),
        ),
        a(
            "discover",
            t("palette_items.find_mods_and_modpacks"),
            "search",
            t("palette_items.discover_modrinth_curseforge_download"),
            Run::Goto("#/discover".into()),
        ),
        a(
            "theme",
            if theme_is_dark {
                t("palette_items.switch_to_the_light_theme")
            } else {
                t("palette_items.switch_to_the_dark_theme")
            },
            "palette",
            t("palette_items.appearance_mode"),
            Run::ToggleTheme {
                to: if theme_is_dark { "light" } else { "dark" },
            },
        ),
        a(
            "update",
            t("palette_items.check_for_updates"),
            "refresh-cw",
            t("palette_items.upgrade_version"),
            Run::CheckUpdates,
        ),
        a(
            "data",
            t("palette_items.open_the_data_folder"),
            "folder",
            t("palette_items.files_directory"),
            Run::OpenFolder("data"),
        ),
        a(
            "logs",
            t("palette_items.open_the_logs_folder"),
            "folder",
            t("palette_items.debug_diagnostics"),
            Run::OpenFolder("logs"),
        ),
        a(
            "rail",
            if nav_compact {
                t("shell.expand_the_rail")
            } else {
                t("shell.collapse_the_rail")
            },
            "chevron-left",
            t("shell.rail_keywords"),
            Run::ToggleRail {
                compact: !nav_compact,
            },
        ),
        a(
            "keys",
            t("palette_items.keyboard_shortcuts"),
            "circle-help",
            t("palette_items.keys_hotkeys_help"),
            Run::ShowShortcuts,
        ),
        a(
            "quit",
            t("palette_items.quit_vortexmc"),
            "x",
            t("palette_items.exit_close"),
            Run::Quit,
        ),
    ]
}

/// Recent items first, under "Recent"; the rest in order.
pub fn with_recent(items: &[PItem], recent_ids: &[String]) -> Vec<PItem> {
    let recent: Vec<PItem> = recent_ids
        .iter()
        .filter_map(|id| items.iter().find(|i| &i.id == id))
        .map(|i| PItem {
            group: t("palette.recent"),
            ..i.clone()
        })
        .collect();
    let seen: Vec<&str> = recent.iter().map(|i| i.id.as_str()).collect();
    let rest: Vec<PItem> = items
        .iter()
        .filter(|i| !seen.contains(&i.id.as_str()))
        .cloned()
        .collect();
    recent.into_iter().chain(rest).collect()
}

/// The new `palette_recent` after running `id` (None when it must not be remembered).
pub fn remember(id: &str, recent: &[String]) -> Option<Vec<String>> {
    if !storable(id) || NOT_RECENT.contains(&id) {
        return None;
    }
    let mut v = vec![id.to_owned()];
    v.extend(recent.iter().filter(|x| x.as_str() != id).cloned());
    v.truncate(RECENT_MAX);
    Some(v)
}

pub fn recent_from_config(ui: &Value) -> Vec<String> {
    ui.get("palette_recent")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

/// A row of the shown list: group header (only when the query is empty) or an item.
#[derive(Debug, PartialEq)]
pub enum Line {
    Group(String),
    Item(usize),
}

pub struct Palette {
    pub items: Vec<PItem>,
    pub recent: Vec<String>,
    pub query: String,
    pub at: usize,
    /// Instances still loading: a skeleton shows instead of "nothing matches".
    pub loading: bool,
    shown: Vec<usize>,
    all: Vec<PItem>,
}

#[derive(Debug, PartialEq)]
pub enum Out {
    None,
    /// Remember the item (the new recent list, if any) then close and run.
    Run(PItem, Option<Vec<String>>),
}

impl Palette {
    pub fn new(items: Vec<PItem>, recent: Vec<String>) -> Self {
        let mut p = Self {
            items,
            recent,
            query: String::new(),
            at: 0,
            loading: true,
            shown: vec![],
            all: vec![],
        };
        p.redraw();
        p
    }

    /// The instances arrived (or failed): the list is rebuilt, the query and position kept.
    pub fn set_items(&mut self, items: Vec<PItem>) {
        self.items = items;
        self.loading = false;
        self.redraw();
    }

    fn redraw(&mut self) {
        self.all = with_recent(&self.items, &self.recent);
        let m: Vec<matching::Item> = self
            .all
            .iter()
            .map(|i| matching::Item {
                group: i.group.clone(),
                label: i.label.clone(),
                keywords: i.keywords.clone(),
            })
            .collect();
        self.shown = matching::rank(&m, &self.query, SHOWN_MAX);
        self.at = self.at.min(self.shown.len().saturating_sub(1));
    }

    pub fn set_query(&mut self, q: &str) {
        self.query = q.into();
        self.at = 0;
        self.redraw();
    }

    pub fn shown(&self) -> Vec<&PItem> {
        self.shown.iter().map(|&i| &self.all[i]).collect()
    }

    /// Lines to draw: group headers only without a query.
    pub fn lines(&self) -> Vec<Line> {
        let mut out = vec![];
        let mut group: Option<&str> = None;
        for (n, &i) in self.shown.iter().enumerate() {
            if self.query.trim().is_empty() && group != Some(self.all[i].group.as_str()) {
                group = Some(&self.all[i].group);
                out.push(Line::Group(self.all[i].group.clone()));
            }
            out.push(Line::Item(n));
        }
        out
    }

    /// Text for the empty state; None when there are results.
    pub fn empty_text(&self) -> Option<String> {
        self.shown.is_empty().then(|| {
            t_with(
                "palette.nothing_matches_slice",
                &[(
                    "slice",
                    &self.query.trim().chars().take(60).collect::<String>(),
                )],
            )
        })
    }

    /// The skeleton shows when still loading, a query was typed and nothing matched.
    pub fn show_skeleton(&self) -> bool {
        self.loading && !self.query.trim().is_empty() && self.shown.is_empty()
    }

    /// Screen reader status line.
    pub fn status(&self) -> String {
        if self.shown.is_empty() {
            t("palette.no_results")
        } else {
            t_count("palette.results", self.shown.len() as i64, &[])
        }
    }

    pub fn current(&self) -> Option<&PItem> {
        self.shown.get(self.at).map(|&i| &self.all[i])
    }

    pub fn hover(&mut self, n: usize) {
        if n < self.shown.len() {
            self.at = n;
        }
    }

    pub fn key(&mut self, key: &str) -> Out {
        let n = self.shown.len();
        match key {
            "ArrowDown" if n > 0 => self.at = (self.at + 1) % n,
            "ArrowUp" if n > 0 => self.at = (self.at + n - 1) % n,
            "Home" if n > 0 => self.at = 0,
            "End" if n > 0 => self.at = n - 1,
            "Enter" => return self.run(self.at),
            _ => {}
        }
        Out::None
    }

    pub fn run(&mut self, n: usize) -> Out {
        let Some(item) = self.shown.get(n).map(|&i| self.all[i].clone()) else {
            return Out::None;
        };
        let rec = remember(&item.id, &self.recent);
        if let Some(r) = &rec {
            self.recent = r.clone();
        }
        Out::Run(item, rec)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inst(id: &str, name: &str) -> Inst {
        Inst {
            id: id.into(),
            name: name.into(),
            mc_version: "1.21".into(),
            ..Default::default()
        }
    }

    fn palette() -> Palette {
        vx_ui_base::i18n::set_locale("en");
        let mut items = page_items(vx_ui_base::routes::ROUTES, &[]);
        items.extend(instance_items(&[
            (inst("a1", "Alpha"), "idle".into()),
            (inst("b2", "Beta"), "running".into()),
        ]));
        items.extend(action_items(true, false));
        Palette::new(items, vec![])
    }

    #[test]
    fn storable_ids() {
        for ok in ["go:home", "play:abc-1_2.x", "preset:p1", "act:keys"] {
            assert!(storable(ok), "{ok}");
        }
        for bad in [
            "home",
            "g:x",
            "toolongprefix:x",
            "go:",
            "go:a b",
            "GO:x",
            "go:é",
            &format!("go:{}", "a".repeat(65)),
        ] {
            assert!(!storable(bad), "{bad}");
        }
    }

    #[test]
    fn remember_caps_dedups_and_skips_quit() {
        let r: Vec<String> = (0..6).map(|i| format!("go:p{i}")).collect();
        let n = remember("go:new", &r).unwrap();
        assert_eq!(n.len(), 6);
        assert_eq!(n[0], "go:new");
        assert!(!n.contains(&"go:p5".to_string()));
        assert_eq!(
            remember("go:p3", &r).unwrap()[..2],
            ["go:p3".to_string(), "go:p0".to_string()]
        );
        assert_eq!(remember("act:quit", &r), None);
        assert_eq!(remember("bad id", &r), None);
    }

    #[test]
    fn pages_hide_non_nav_and_flag_hidden_tabs() {
        vx_ui_base::i18n::set_locale("en");
        let items = page_items(vx_ui_base::routes::ROUTES, &["settings".to_string()]);
        assert!(items.iter().all(|i| i.id.starts_with("go:")));
        let s = items.iter().find(|i| i.id == "go:settings").unwrap();
        assert!(!s.hint.is_empty());
        assert!(matches!(&s.run, Run::Goto(p) if p.starts_with("#/")));
        assert!(items.len() <= vx_ui_base::routes::ROUTES.len());
    }

    #[test]
    fn instances_play_or_stop() {
        vx_ui_base::i18n::set_locale("en");
        let it = instance_items(&[
            (inst("a1", "Alpha"), "idle".into()),
            (inst("b2", "Beta"), "running".into()),
        ]);
        assert_eq!(
            (it[0].label.as_str(), &it[0].run),
            ("Play Alpha", &Run::Launch("a1".into()))
        );
        assert_eq!(
            (it[2].label.as_str(), &it[2].run, it[2].icon.as_str()),
            ("Stop Beta", &Run::Stop("b2".into()), "square")
        );
        assert_eq!(it[1].run, Run::OpenInstance("a1".into()));
    }

    #[test]
    fn theme_and_rail_actions_flip_with_state() {
        vx_ui_base::i18n::set_locale("en");
        let a = action_items(true, true);
        let theme = a.iter().find(|i| i.id == "act:theme").unwrap();
        assert_eq!(theme.run, Run::ToggleTheme { to: "light" });
        assert_eq!(
            a.iter().find(|i| i.id == "act:rail").unwrap().run,
            Run::ToggleRail { compact: false }
        );
        assert_eq!(
            action_items(false, false)
                .iter()
                .find(|i| i.id == "act:theme")
                .unwrap()
                .run,
            Run::ToggleTheme { to: "dark" }
        );
    }

    #[test]
    fn empty_query_has_group_headers_and_recent_first() {
        let mut p = palette();
        assert!(matches!(&p.lines()[0], Line::Group(_)));
        p.recent = vec!["act:keys".into()];
        p.set_query("");
        assert_eq!(p.shown()[0].id, "act:keys");
        assert_eq!(p.shown()[0].group, "Recent");
        assert_eq!(p.shown().iter().filter(|i| i.id == "act:keys").count(), 1);
        p.set_query("alp");
        assert!(p.lines().iter().all(|l| matches!(l, Line::Item(_))));
    }

    #[test]
    fn typing_ranks_and_keys_wrap() {
        let mut p = palette();
        p.set_query("trash");
        assert_eq!(p.current().unwrap().id, "act:trash");
        let n = p.shown().len();
        p.key("ArrowUp");
        assert_eq!(p.at, n - 1);
        p.key("ArrowDown");
        assert_eq!(p.at, 0);
        p.key("End");
        assert_eq!(p.at, n - 1);
        p.key("Home");
        assert_eq!(p.at, 0);
    }

    #[test]
    fn enter_runs_and_remembers_but_quit_is_not_remembered() {
        let mut p = palette();
        p.set_query("keyboard shortcuts");
        match p.key("Enter") {
            Out::Run(i, Some(r)) => assert_eq!(
                (i.run, r),
                (Run::ShowShortcuts, vec!["act:keys".to_string()])
            ),
            o => panic!("{o:?}"),
        }
        assert_eq!(p.recent, vec!["act:keys".to_string()]);
        p.set_query("quit vortexmc");
        match p.key("Enter") {
            Out::Run(i, None) => assert_eq!(i.run, Run::Quit),
            o => panic!("{o:?}"),
        }
    }

    #[test]
    fn nothing_matches_and_skeleton_while_loading() {
        let mut p = palette();
        p.set_query("zzzzqqq");
        assert!(p.shown().is_empty() && p.loading && p.show_skeleton());
        assert_eq!(p.key("Enter"), Out::None);
        assert_eq!(p.key("ArrowDown"), Out::None);
        assert_eq!(p.status(), vx_ui_base::i18n::t("palette.no_results"));
        p.set_items(vec![]);
        assert!(!p.show_skeleton());
        assert!(p.empty_text().unwrap().contains("zzzzqqq"));
        p.set_query(&"x".repeat(100));
        assert!(!p.empty_text().unwrap().contains(&"x".repeat(61)));
    }

    #[test]
    fn late_instances_keep_the_query() {
        let mut p = palette();
        p.set_query("alp");
        let before = p.shown().len();
        let mut items = p.items.clone();
        items.extend(instance_items(&[(inst("c3", "Alpine"), "idle".into())]));
        p.set_items(items);
        assert!(p.shown().len() >= before && p.query == "alp");
    }

    #[test]
    fn recent_ids_come_from_config() {
        assert_eq!(
            recent_from_config(&serde_json::json!({"palette_recent": ["go:a", 3, "b:c"]})),
            ["go:a", "b:c"]
        );
        assert!(recent_from_config(&serde_json::json!({})).is_empty());
    }
}
