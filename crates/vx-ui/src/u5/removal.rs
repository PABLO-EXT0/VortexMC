//! components/removal.js as the instance page uses it: deleting an instance (trash or permanent, with the size shown) and
//! a world (always the world trash, with a make-room question when the trash would go over its size limit).
//! (The Trash page itself is U6; this is the confirm-and-call part, same wording.)

use super::{b, call, n, s, Call};
use crate::i18n::{t, t_count, t_with};
use crate::kit::format::format_bytes;
use serde_json::{json, Value};

pub fn instance_delete_info(id: &str) -> Call {
    call("instance_delete_info", vec![id.into()])
}
pub fn delete_instance(id: &str, mode: &str) -> Call {
    call("delete_instance", vec![id.into(), mode.into()])
}
pub fn world_delete_info(id: &str, folder: &str) -> Call {
    call("world_delete_info", vec![id.into(), folder.into()])
}
pub fn delete_world(id: &str, folder: &str) -> Call {
    call(
        "delete_world",
        vec![id.into(), folder.into(), "trash".into()],
    )
}
pub fn purge_world_trash(ids: &Value) -> Call {
    call("purge_world_trash", vec![ids.clone()])
}
pub fn restore_world_trash(id: &str) -> Call {
    call(
        "restore_world_trash",
        vec![id.into(), "".into(), "rename".into()],
    )
}
pub fn restore_trash(id: &str) -> Call {
    call("restore_trash", vec![id.into(), "copy".into()])
}

/// Is a question needed? (`details.needs_confirm || !details.fits`.)
pub fn needs_choice(info: &Value) -> bool {
    b(info, "needs_confirm") || !b(info, "fits")
}

pub struct Choice {
    pub title: String,
    pub lines: Vec<(String, bool)>,
    pub cancel: String,
    pub permanent: String,
    pub trash: Option<String>,
}

/// The dialog that asks "Move to trash" or "Delete permanently". `warn` lines are the badge-warn ones.
pub fn choice(name: &str, what: &str, info: &Value) -> Choice {
    let fits = b(info, "fits");
    let mut lines = vec![(
        t_with(
            "removal.name_is_bytes",
            &[
                ("name", name),
                ("bytes", &format_bytes(n(info, "size"), true)),
            ],
        ),
        false,
    )];
    lines.push(if n(info, "backups") > 0.0 || b(info, "backups") {
        (
            t_with("removal.a_backup_of_this_what_exists", &[("what", what)]),
            false,
        )
    } else {
        (
            t_with("removal.there_is_no_backup_of_this", &[("what", what)]),
            true,
        )
    });
    lines.push(if fits {
        (
            t_with(
                "removal.move_to_trash_keeps_it_for",
                &[("keep_days", &(n(info, "keep_days") as i64).to_string())],
            ),
            false,
        )
    } else {
        (t("removal.it_is_bigger_than_the_trash"), true)
    });
    Choice {
        title: t_with("removal.delete_name", &[("name", name)]),
        lines,
        cancel: t("common.cancel"),
        permanent: t("removal.delete_permanently"),
        trash: fits.then(|| t("removal.move_to_trash")),
    }
}

pub fn moved_to_trash_toast(name: &str) -> String {
    t_with("removal.moved_name_to_the_trash", &[("name", name)])
}
pub fn deleted_toast(name: &str) -> String {
    t_with("removal.deleted_name", &[("name", name)])
}
pub fn restored_toast(name: &str) -> String {
    format!("{name} restored")
}

/// World trash over its limit: the person picks, nothing is purged early without asking.
pub struct MakeRoom {
    pub title: String,
    pub body: String,
    pub names: Option<String>,
    pub delete_oldest: Option<String>,
    pub keep_all: String,
}

pub fn make_room(info: &Value, title: &str) -> Option<MakeRoom> {
    if !b(info, "over_cap") {
        return None;
    }
    let names: Vec<&str> = info["make_room_names"]
        .as_array()
        .map_or(vec![], |a| a.iter().filter_map(Value::as_str).collect());
    let room = info["make_room"].as_array().map_or(0, Vec::len);
    Some(MakeRoom {
        title: title.into(),
        body: t_with(
            "removal.world_trash_full",
            &[("size", &format_bytes(n(info, "size"), true))],
        ),
        names: (!names.is_empty())
            .then(|| t_with("removal.oldest_worlds", &[("names", &names.join(", "))])),
        delete_oldest: (room > 0).then(|| t_count("removal.delete_oldest", room as i64, &[])),
        keep_all: t("removal.keep_all_over_the_limit"),
    })
}

pub fn world_title(title: &str) -> String {
    t_with("removal.delete_title", &[("title", title)])
}
pub fn worlds_title(count: usize) -> String {
    t_count("removal.delete_n_worlds", count as i64, &[])
}
pub fn world_moved_toast(title: &str, keep_days: i64) -> String {
    t_count(
        "removal.moved_title_to_the_world_trash",
        keep_days,
        &[("title", title)],
    )
}
pub fn worlds_moved_toast(count: usize) -> String {
    t_count("removal.moved_n_to_the_world_trash", count as i64, &[])
}
pub fn world_restored_toast(title: &str) -> String {
    t_with("removal.restored_title", &[("title", title)])
}

/// Several worlds at once: one size question (the first over-cap answer, with the total size), one Undo for all.
pub fn merged_info(infos: &[Value]) -> Option<Value> {
    let total: f64 = infos.iter().map(|i| n(i, "size")).sum();
    infos.iter().find(|i| b(i, "over_cap")).map(|w| {
        let mut m = w.clone();
        m["size"] = json!(total);
        m
    })
}

pub fn instance_id_of(i: &Value) -> &str {
    s(i, "id")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::u5::testing::{js, js_calls};

    #[test]
    fn choice_wording_follows_the_info() {
        crate::i18n::set_locale("en");
        let info = json!({"size": 1048576, "backups": 1, "fits": true, "keep_days": 14, "needs_confirm": true});
        assert!(needs_choice(&info));
        let c = choice("Pack", "instance", &info);
        assert!(c.lines[0].0.contains("Pack") && c.trash.is_some());
        assert!(!c.lines[1].1 && !c.lines[2].1);
        let big = json!({"size": 1, "fits": false});
        let c = choice("Pack", "instance", &big);
        assert!(c.trash.is_none() && c.lines[1].1 && c.lines[2].1); // no backup, too big: both warned
        assert!(needs_choice(&big) && !needs_choice(&json!({"fits": true})));
    }

    #[test]
    fn make_room_only_over_the_cap() {
        crate::i18n::set_locale("en");
        assert!(make_room(&json!({"over_cap": false}), "T").is_none());
        let m = make_room(&json!({"over_cap": true, "size": 10, "make_room": ["a","b"], "make_room_names": ["A","B"]}), "T").unwrap();
        assert!(m.names.unwrap().contains("A, B") && m.delete_oldest.unwrap().contains('2'));
        let m = make_room(&json!({"over_cap": true, "size": 10}), "T").unwrap();
        assert!(m.names.is_none() && m.delete_oldest.is_none());
        let merged =
            merged_info(&[json!({"size": 5}), json!({"size": 7, "over_cap": true})]).unwrap();
        assert_eq!(merged["size"], json!(12.0));
        assert!(merged_info(&[json!({"size": 5})]).is_none());
    }

    #[test]
    fn calls_match_the_js() {
        let src = js("components/removal.js");
        for c in [
            "instance_delete_info",
            "delete_instance",
            "world_delete_info",
            "delete_world",
            "purge_world_trash",
            "restore_world_trash",
            "restore_trash",
        ] {
            assert!(js_calls("components/removal.js", c), "{c}");
        }
        assert!(src.contains("delete_world(instance.id, world.folder, 'trash')"));
        assert_eq!(
            delete_world("i", "w").args,
            vec![json!("i"), json!("w"), json!("trash")]
        );
        assert_eq!(
            restore_world_trash("t").args,
            vec![json!("t"), json!(""), json!("rename")]
        );
        assert_eq!(restore_trash("t").args, vec![json!("t"), json!("copy")]);
        assert_eq!(
            (
                delete_instance("i", "trash").args.len(),
                instance_delete_info("i").name,
                world_delete_info("i", "w").args.len(),
                purge_world_trash(&json!([])).name
            ),
            (2, "instance_delete_info", 2, "purge_world_trash")
        );
        crate::i18n::set_locale("en");
        assert_eq!(restored_toast("X"), "X restored");
        assert!(
            !moved_to_trash_toast("X").is_empty()
                && !deleted_toast("X").is_empty()
                && !world_title("X").is_empty()
                && !worlds_title(3).is_empty()
        );
        assert!(
            !world_moved_toast("X", 5).is_empty()
                && !worlds_moved_toast(2).is_empty()
                && !world_restored_toast("X").is_empty()
        );
        assert_eq!(instance_id_of(&json!({"id":"a"})), "a");
    }
}
