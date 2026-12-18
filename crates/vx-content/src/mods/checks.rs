//! services/mod_checks.py: problems with the mods in one instance. Only one kind is reported: the same mod installed
//! twice. Dependency, conflict and loader checks are left out on purpose (version ranges need the versions).

use super::manager::Mods;
use super::meta::pick;
use crate::content::types::loader_pref;
use crate::notifications::{Add, Notifications};
use serde_json::{json, Value};
use std::cmp::Ordering;
use std::sync::Arc;
use vx_core::VxResult;

/// One mod installed more than once in an instance. `keep` is the newest copy; `older` are the rest, newest first.
#[derive(Debug, Clone, PartialEq)]
pub struct DupGroup {
    pub mod_id: String,
    pub title: String,
    pub keep: String,
    pub older: Vec<String>,
}

impl DupGroup {
    pub fn to_value(&self) -> Value {
        json!({"mod_id": self.mod_id, "title": self.title, "keep": self.keep, "older": self.older})
    }
}

/// Version numbers as the health check reads them: "v1.21.1+build" -> [1, 21, 1]. None when not shaped like a version.
/// Pre-release tails are ignored, the same as the duplicates rule in vx-health.
fn numbers(version: &str) -> Option<Vec<u64>> {
    let t = version.trim().trim_start_matches(['v', 'V']);
    let t = t.split('+').next().unwrap_or("");
    let core = t.split_once('-').map_or(t, |(c, _)| c);
    if core.is_empty() {
        return None;
    }
    core.split('.')
        .map(|p| {
            (!p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) && p.len() < 10)
                .then(|| p.parse::<u64>().unwrap())
        })
        .collect()
}

/// Newest first: a version that parses beats one that does not, then the higher version, then the later file.
fn newest_first(a: &Value, b: &Value) -> Ordering {
    let key = |m: &Value| {
        let v = numbers(m["version"].as_str().unwrap_or(""));
        (
            v.is_some(),
            v.unwrap_or_default(),
            m["mtime"].as_f64().unwrap_or(0.0),
        )
    };
    let (x, y) = (key(a), key(b));
    y.0.cmp(&x.0)
        .then_with(|| y.1.cmp(&x.1))
        .then_with(|| y.2.total_cmp(&x.2))
}

/// `mods`: scan rows (path, title, version, mod_id, enabled, mtime, error). Only turned-on, undamaged mods with an id count.
/// Groups come out in the order their mod first shows up in `mods`.
pub fn duplicate_groups(mods: &[Value]) -> Vec<DupGroup> {
    let mut by_id: Vec<(String, Vec<&Value>)> = vec![];
    for m in mods {
        let id = m["mod_id"].as_str().unwrap_or("");
        if m["enabled"] != true || id.is_empty() || !m["error"].is_null() {
            continue;
        }
        match by_id.iter_mut().find(|(k, _)| k.as_str() == id) {
            Some((_, g)) => g.push(m),
            None => by_id.push((id.to_string(), vec![m])),
        }
    }
    by_id
        .into_iter()
        .filter(|(_, g)| g.len() > 1)
        .map(|(mod_id, mut group)| {
            group.sort_by(|a, b| newest_first(a, b));
            let text = |v: &Value| v.as_str().unwrap_or("").to_string();
            DupGroup {
                mod_id,
                title: text(&group[0]["title"]),
                keep: text(&group[0]["path"]),
                older: group[1..].iter().map(|m| text(&m["path"])).collect(),
            }
        })
        .collect()
}

/// The duplicate groups of one instance, from a fresh scan of its mods folder.
pub fn find(mods: &Mods, instance_id: &str) -> VxResult<Vec<DupGroup>> {
    let instance = mods.instance(instance_id)?;
    let rows = mods.scan(instance_id, instance["loader"].as_str().unwrap_or(""))?;
    Ok(duplicate_groups(&rows))
}

/// Notification (title, body) for the groups, or None when there is nothing to say.
pub fn notice(groups: &[DupGroup]) -> Option<(String, String)> {
    let first = groups.first()?;
    if groups.len() == 1 {
        let name = if first.title.is_empty() {
            &first.mod_id
        } else {
            &first.title
        };
        let copies = first.older.len() + 1;
        let times = if copies == 2 {
            "twice".to_string()
        } else {
            format!("{copies} times")
        };
        Some((
            "Duplicate mods found".into(),
            format!("{name} is installed {times}. Keep the newest copy?"),
        ))
    } else {
        Some((
            "Duplicate mods found".into(),
            format!(
                "{} mods are installed more than once. Keep the newest copies?",
                groups.len()
            ),
        ))
    }
}

/// Add a notification when an instance has duplicate mods. Runs after an install or update, so it logs and ignores errors:
/// a failed check must never fail the install.
pub fn notify_duplicates(mods: &Mods, notes: &Notifications, instance_id: &str) {
    let groups = match find(mods, instance_id) {
        Ok(g) => g,
        Err(e) => {
            tracing::warn!("Could not check for duplicate mods: {}", e.message);
            return;
        }
    };
    let Some((title, body)) = notice(&groups) else {
        return;
    };
    notes.add(
        "duplicate",
        &title,
        &body,
        Add {
            tone: "warning",
            action: json!({"type": "keep_newest", "instance_id": instance_id}),
            key: &format!("dupes:{instance_id}"),
            once: true,
        },
    );
}

/// The hook the services set on the content facade: runs `notify_duplicates` for an instance.
pub fn after_change(mods: Arc<Mods>, notes: Arc<Notifications>) -> Box<dyn Fn(&str) + Send + Sync> {
    Box::new(move |instance_id| notify_duplicates(&mods, &notes, instance_id))
}

/// Move every older copy to the trash and keep the newest. Groups are worked out again at click time.
/// On a failure, the change ids made so far come back in the error details, so they can still be undone.
pub fn keep_newest(mods: &Mods, instance_id: &str) -> VxResult<Value> {
    mods.idle(instance_id)?;
    let groups = find(mods, instance_id)?;
    let (mut removed, mut ids) = (0usize, Vec::<String>::new());
    for g in &groups {
        for p in &g.older {
            match mods.delete(instance_id, &json!(p)) {
                Ok(id) => {
                    ids.push(id);
                    removed += 1;
                }
                Err(e) => {
                    return Err(e.with_details(json!({"removed": removed, "change_ids": ids})));
                }
            }
        }
    }
    let message = match removed {
        0 => "No duplicate mods to remove.".to_string(),
        1 => "Removed 1 older copy.".to_string(),
        n => format!("Removed {n} older copies."),
    };
    Ok(json!({
        "removed": removed,
        "kept": groups.iter().map(|g| g.title.clone()).collect::<Vec<_>>(),
        "change_ids": ids,
        "message": message,
    }))
}

/// `mods`: scan results (path, title, enabled, variants, mtime). Only turned-on mods are checked.
pub fn analyze(mods: &[Value], loader: &str) -> Vec<Value> {
    let accepted = loader_pref(loader);
    let mut by_id: Vec<(String, Vec<&Value>)> = vec![];
    for m in mods {
        if m["enabled"] != true || !m["error"].is_null() {
            continue;
        }
        if let Some(meta) = pick(&m["variants"], &accepted) {
            let id = meta["id"].as_str().unwrap_or("").to_string();
            match by_id.iter_mut().find(|(k, _)| *k == id) {
                Some((_, g)) => g.push(m),
                None => by_id.push((id, vec![m])),
            }
        }
    }
    let mut out = vec![];
    for (mod_id, mut group) in by_id {
        if group.len() > 1 {
            group.sort_by(|a, b| {
                a["mtime"]
                    .as_f64()
                    .partial_cmp(&b["mtime"].as_f64())
                    .unwrap()
            });
            let names: Vec<String> = group
                .iter()
                .take(3)
                .map(|x| {
                    format!(
                        "{} {}",
                        x["title"].as_str().unwrap_or(""),
                        x["version"].as_str().unwrap_or("")
                    )
                    .trim()
                    .to_string()
                })
                .collect();
            out.push(json!({"level": "warning", "code": "duplicate", "basis": "declared", "paths": group.iter().map(|x| x["path"].clone()).collect::<Vec<_>>(),
                "message": format!("{} are the same mod ({mod_id}), so the game may refuse to start.", names.join(" and ")),
                "fix": {"type": "disable", "path": group[0]["path"]}}));
        }
    }
    for (n, f) in out.iter_mut().enumerate() {
        f["id"] = json!(n)
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(path: &str, id: &str, version: &str, mtime: f64) -> Value {
        json!({"path": path, "title": id, "version": version, "mod_id": id, "enabled": true, "mtime": mtime, "error": null})
    }

    #[test]
    fn keeps_the_highest_version_and_lists_the_rest_newest_first() {
        let mods = vec![
            row("mods/a-1.2.0.jar", "sodium", "1.2.0", 1.0),
            row("mods/a-1.10.0.jar", "sodium", "1.10.0", 1.0),
            row("mods/a-1.9.9.jar", "sodium", "1.9.9", 9.0),
        ];
        let groups = duplicate_groups(&mods);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].keep, "mods/a-1.10.0.jar");
        assert_eq!(
            groups[0].older,
            vec!["mods/a-1.9.9.jar", "mods/a-1.2.0.jar"]
        );
        assert_eq!(groups[0].title, "sodium");
        assert_eq!(groups[0].mod_id, "sodium");
    }

    #[test]
    fn same_version_goes_to_the_newer_file() {
        let mods = vec![
            row("mods/x-old.jar", "lithium", "2.0.0", 100.0),
            row("mods/x-new.jar", "lithium", "2.0.0", 200.0),
        ];
        let g = &duplicate_groups(&mods)[0];
        assert_eq!(g.keep, "mods/x-new.jar");
        assert_eq!(g.older, vec!["mods/x-old.jar"]);
    }

    #[test]
    fn v_prefix_and_build_suffix_are_ignored_and_unparseable_versions_lose() {
        let mods = vec![
            row("mods/odd.jar", "m", "beta", 500.0),
            row("mods/plain.jar", "m", "1.0.0", 1.0),
            row("mods/v.jar", "m", "v1.0.1+build7", 1.0),
        ];
        let g = &duplicate_groups(&mods)[0];
        assert_eq!(g.keep, "mods/v.jar");
        assert_eq!(g.older, vec!["mods/plain.jar", "mods/odd.jar"]);
    }

    #[test]
    fn numbers_compare_by_parts_not_text() {
        assert!(numbers("1.10") > numbers("1.9"));
        assert_eq!(numbers("1.2-rc1"), Some(vec![1, 2]));
        assert_eq!(numbers(""), None);
        assert_eq!(numbers("1.x"), None);
        assert_eq!(numbers("12345678901"), None);
    }

    #[test]
    fn ignores_disabled_damaged_and_id_less_mods() {
        let mut off = row("mods/off.jar", "iris", "2.0", 1.0);
        off["enabled"] = json!(false);
        let mut broken = row("mods/broken.jar", "iris", "3.0", 1.0);
        broken["error"] = json!("bad zip");
        let mut no_id = row("mods/a.jar", "", "1.0", 1.0);
        no_id["mod_id"] = json!("");
        let mods = vec![
            off,
            broken,
            no_id.clone(),
            no_id,
            row("mods/iris.jar", "iris", "1.0", 1.0),
        ];
        assert!(duplicate_groups(&mods).is_empty());
    }

    #[test]
    fn one_copy_is_not_a_duplicate_and_groups_keep_first_seen_order() {
        let mods = vec![
            row("mods/b1.jar", "b", "1", 1.0),
            row("mods/a1.jar", "a", "1", 1.0),
            row("mods/b2.jar", "b", "2", 1.0),
            row("mods/c.jar", "c", "1", 1.0),
        ];
        let groups = duplicate_groups(&mods);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].mod_id, "b");
        assert_eq!(groups[0].to_value()["keep"], "mods/b2.jar");
    }

    #[test]
    fn notice_text_for_one_group_and_several() {
        let two = DupGroup {
            mod_id: "sodium".into(),
            title: "Sodium".into(),
            keep: "mods/new.jar".into(),
            older: vec!["mods/old.jar".into()],
        };
        let (t, b) = notice(std::slice::from_ref(&two)).unwrap();
        assert_eq!(t, "Duplicate mods found");
        assert_eq!(b, "Sodium is installed twice. Keep the newest copy?");

        let mut three = two.clone();
        three.older.push("mods/older.jar".into());
        assert_eq!(
            notice(&[three]).unwrap().1,
            "Sodium is installed 3 times. Keep the newest copy?"
        );
        assert_eq!(
            notice(&[two.clone(), two]).unwrap().1,
            "2 mods are installed more than once. Keep the newest copies?"
        );
        assert_eq!(notice(&[]), None);
    }
}
