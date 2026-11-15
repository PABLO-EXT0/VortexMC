//! pages/instance/worlds.js + worlds_tools.js: the Worlds card. Rows, selection, the per-world menu, the selection
//! toolbar, the drop shelf targets, and the task flow (backup → progress → reload). Backups never overwrite: a world
//! comes back as a new folder, an instance as a new instance.

use super::{b, call, s, Call};
use crate::i18n::{t, t_count, t_with};
use crate::kit::menu::{Entry, Item};
use crate::kit::world_row::{world_facts, world_title, Facts};
use serde_json::Value;
use std::collections::BTreeSet;

pub fn list_worlds(id: &str) -> Call {
    call("list_worlds", vec![id.into()])
}
pub fn list_backups(id: &str) -> Call {
    call("list_backups", vec![id.into()])
}
pub fn backup_instance(id: &str) -> Call {
    call("backup_instance", vec![id.into()])
}
pub fn backup_world(id: &str, folder: &str) -> Call {
    call("backup_world", vec![id.into(), folder.into()])
}
pub fn open_backups_folder(id: &str) -> Call {
    call("open_backups_folder", vec![id.into()])
}
pub fn open_world_folder(id: &str, folder: &str) -> Call {
    call("open_world_folder", vec![id.into(), folder.into()])
}
pub fn list_instances() -> Call {
    call("list_instances", vec![])
}

pub fn head(horizon: bool) -> (String, String) {
    (
        t("instance_worlds.worlds_and_backups"),
        t(if horizon {
            "instance_worlds.horizon_worlds_hint"
        } else {
            "instance_worlds.a_backup_is_a_zip_you"
        }),
    )
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WorldAction {
    Copy,
    Move,
    Backup,
    Folder,
    Trash,
}

/// `worldMenuItems`: busy blocks everything that writes, a running game blocks move/backup/trash, a damaged world
/// cannot be copied or moved.
pub fn menu(w: &Value, busy: bool, locked: bool) -> Vec<(Entry, Option<WorldAction>)> {
    let damaged = b(w, "damaged");
    let it = |id: &str, label: String, icon: &str, disabled: bool, danger: bool| {
        Entry::Item(Item {
            icon: icon.into(),
            disabled,
            danger,
            ..Item::new(id, &label)
        })
    };
    vec![
        (
            it(
                "copy",
                t("worlds_move.copy_to"),
                "copy",
                busy || damaged,
                false,
            ),
            Some(WorldAction::Copy),
        ),
        (
            it(
                "move",
                t("worlds_move.move_to"),
                "folder-open",
                busy || locked || damaged,
                false,
            ),
            Some(WorldAction::Move),
        ),
        (Entry::Separator, None),
        (
            it(
                "backup",
                t("instance_worlds.back_up"),
                "hard-drive",
                busy || locked,
                false,
            ),
            Some(WorldAction::Backup),
        ),
        (
            it(
                "folder",
                t("worlds_move.open_folder"),
                "folder",
                false,
                false,
            ),
            Some(WorldAction::Folder),
        ),
        (Entry::Separator, None),
        (
            it(
                "trash",
                t("worlds_move.move_to_trash"),
                "trash-2",
                busy || locked,
                true,
            ),
            Some(WorldAction::Trash),
        ),
    ]
}

/// The selection toolbar's buttons and what is disabled.
pub struct Toolbar {
    pub count: String,
    pub copy_disabled: bool,
    pub move_disabled: bool,
    pub trash_disabled: bool,
    pub label: String,
}

pub fn selection_bar(count: usize, busy: bool, locked: bool) -> Option<Toolbar> {
    (count > 0).then(|| Toolbar {
        count: t_count("worlds_move.n_selected", count as i64, &[]),
        copy_disabled: busy,
        move_disabled: busy || locked,
        trash_disabled: busy || locked,
        label: t("worlds_move.selected_worlds"),
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub folder: String,
    pub title: String,
    pub meta: String,
    pub icon: String,
    pub selected: bool,
    pub pick_label: String,
    pub more_label: String,
    pub hardcore: Option<String>,
    pub damaged: Option<String>,
    pub can_drag: bool,
    pub back_up_disabled: bool,
}

#[derive(Default)]
pub struct State {
    pub worlds: Option<Vec<Value>>,
    pub backups: Vec<Value>,
    pub working: bool,
    pub selected: BTreeSet<String>,
}

impl State {
    pub fn set_worlds(&mut self, w: Vec<Value>) {
        let known: BTreeSet<String> = w.iter().map(|x| s(x, "folder").to_string()).collect();
        self.selected.retain(|f| known.contains(f));
        self.worlds = Some(w);
    }
    pub fn toggle(&mut self, folder: &str, on: bool) {
        if on {
            self.selected.insert(folder.into());
        } else {
            self.selected.remove(folder);
        }
    }
    /// The page reloads everything after a transfer or a delete.
    pub fn reload(&mut self) {
        self.selected.clear();
    }
    pub fn rows(&self, locked: bool, now: i64, offset: i64) -> Vec<Row> {
        self.worlds
            .iter()
            .flatten()
            .map(|w| {
                let title = world_title(w);
                let folder = s(w, "folder").to_string();
                Row {
                    meta: crate::kit::world_row::world_meta(w, now, offset),
                    icon: s(w, "icon").into(),
                    selected: self.selected.contains(&folder),
                    pick_label: t_with("worlds_move.select_title", &[("title", &title)]),
                    more_label: t_with("worlds_move.actions_for_title", &[("title", &title)]),
                    hardcore: b(w, "hardcore").then(|| t("instance_worlds.hardcore")),
                    damaged: b(w, "damaged").then(|| t("instance_worlds.cannot_read_level_dat")),
                    can_drag: !b(w, "damaged"),
                    back_up_disabled: self.working || locked,
                    title,
                    folder,
                }
            })
            .collect()
    }
    pub fn selected_worlds(&self) -> Vec<&Value> {
        self.worlds
            .iter()
            .flatten()
            .filter(|w| self.selected.contains(s(w, "folder")))
            .collect()
    }
}

pub fn empty() -> (String, String) {
    (
        t("instance_worlds.no_worlds_title"),
        t("instance_worlds.no_worlds_yet_worlds_you_create"),
    )
}

pub fn facts(w: &Value, now: i64, offset: i64) -> String {
    world_facts(w, &Facts::default(), now, offset)
}

pub fn backed_up_toast(title: &str) -> String {
    t_with("instance_worlds.backed_up_title", &[("title", title)])
}
pub fn instance_backed_up_toast() -> String {
    t("instance_worlds.instance_backed_up")
}
pub fn not_finished() -> String {
    t("instance_worlds.that_did_not_finish")
}

/// The other instances as drop targets: not this one; Horizon instances count like any other.
pub fn shelf_targets(instances: &[Value], this: &str) -> Vec<(String, String, &'static str)> {
    instances
        .iter()
        .filter(|i| s(i, "id") != this)
        .map(|i| {
            (
                s(i, "id").to_string(),
                s(i, "name").to_string(),
                if s(i, "type") == "horizon" {
                    "zap"
                } else {
                    "box"
                },
            )
        })
        .collect()
}

/// A drop opens the Transfer sheet: Shift = move, otherwise copy.
pub fn drop_mode(shift: bool) -> &'static str {
    if shift {
        "move"
    } else {
        "copy"
    }
}

pub fn shelf_hint() -> String {
    t("worlds_move.drop_on_an_instance")
}
pub fn no_other_instances() -> String {
    t("transfer.no_other_instances")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::u5::testing::{js, js_calls};
    use serde_json::json;

    fn worlds() -> Vec<Value> {
        vec![
            json!({"folder":"w1","title":"Survival","mode":"Survival","version":"1.21","size":1048576,"hardcore":true}),
            json!({"folder":"w2","title":"Broken","damaged":true}),
        ]
    }

    #[test]
    fn menu_disables_like_the_js() {
        crate::i18n::set_locale("en");
        let flags = |m: Vec<(Entry, Option<WorldAction>)>| -> Vec<bool> {
            m.into_iter()
                .filter_map(|(e, _)| {
                    if let Entry::Item(i) = e {
                        Some(i.disabled)
                    } else {
                        None
                    }
                })
                .collect()
        };
        let w = worlds();
        assert_eq!(
            flags(menu(&w[0], false, false)),
            [false, false, false, false, false]
        );
        assert_eq!(
            flags(menu(&w[0], false, true)),
            [false, true, true, false, true]
        ); // game running
        assert_eq!(
            flags(menu(&w[0], true, false)),
            [true, true, true, false, true]
        ); // busy
        assert_eq!(
            flags(menu(&w[1], false, false)),
            [true, true, false, false, false]
        ); // damaged
        let m = menu(&w[0], false, false);
        assert!(matches!(m[2].0, Entry::Separator) && matches!(m[5].0, Entry::Separator));
        let Entry::Item(i) = &m[6].0 else { panic!() };
        assert!(i.danger);
    }

    #[test]
    fn rows_and_selection() {
        crate::i18n::set_locale("en");
        let mut st = State::default();
        st.set_worlds(worlds());
        st.toggle("w1", true);
        st.toggle("gone", true);
        st.set_worlds(worlds()); // a reload drops what no longer exists
        assert_eq!(st.selected.len(), 1);
        let rows = st.rows(false, 0, 0);
        assert_eq!(rows.len(), 2);
        assert!(rows[0].selected && rows[0].hardcore.is_some() && rows[0].can_drag);
        assert!(rows[1].damaged.is_some() && !rows[1].can_drag);
        assert_eq!(rows[0].pick_label, "Select Survival");
        assert!(st.rows(true, 0, 0)[0].back_up_disabled);
        assert_eq!(st.selected_worlds().len(), 1);
        st.reload();
        assert!(st.selected.is_empty());
    }

    #[test]
    fn toolbar_only_with_a_selection() {
        crate::i18n::set_locale("en");
        assert!(selection_bar(0, false, false).is_none());
        let t = selection_bar(2, false, true).unwrap();
        assert!(!t.copy_disabled && t.move_disabled && t.trash_disabled);
        assert_eq!(t.count, "2 selected");
    }

    #[test]
    fn shelf_and_drop_mode() {
        let inst = vec![
            json!({"id":"a","name":"A"}),
            json!({"id":"b","name":"B","type":"horizon"}),
        ];
        let t = shelf_targets(&inst, "a");
        assert_eq!(t, vec![("b".to_string(), "B".to_string(), "zap")]);
        assert_eq!(drop_mode(true), "move");
        assert_eq!(drop_mode(false), "copy");
    }

    #[test]
    fn calls_match_the_js() {
        assert_eq!(backup_world("i", "w").args, vec![json!("i"), json!("w")]);
        assert_eq!(
            open_world_folder("i", "w").args,
            vec![json!("i"), json!("w")]
        );
        for (c, f) in [
            (backup_instance("i"), "worlds.js"),
            (open_backups_folder("i"), "worlds.js"),
            (backup_world("i", "w"), "worlds.js"),
            (open_world_folder("i", "w"), "worlds.js"),
            (list_worlds("i"), "worlds.js"),
            (list_backups("i"), "worlds.js"),
            (list_instances(), "worlds_tools.js"),
        ] {
            assert!(
                js_calls(&format!("pages/instance/{f}"), c.name),
                "{}",
                c.name
            );
        }
        assert!(
            js("pages/instance/worlds_tools.js").contains("'copy', 'move'")
                || js("pages/instance/worlds_tools.js").contains("e.shiftKey ? 'move' : 'copy'")
        );
    }
}
