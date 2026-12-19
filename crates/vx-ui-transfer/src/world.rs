//! Copy or move one world to other instances. The Worlds card menu opens `WorldDialog`
//! (ui/pages/transfer/world.slint). This file picks the targets, shows the backend's plan (blocks,
//! name conflicts, world flags) and starts the transfer task. Undo runs the saved undo id.
use super::tasks;
use serde_json::{json, Value};
use slint::{ComponentHandle, Model};
use std::cell::Cell;
use vx_ui_bridge::Bridge;
use vx_ui_core::model;
use vx_ui_instance_more::format_bytes;
use vx_ui_slint::{AppWindow, InstanceMoreState, Nav, TransferItem, TransferState};

thread_local! {
    /// Counts the plan requests. Only the answer to the newest request may fill the dialog.
    static PLAN_SEQ: Cell<u64> = const { Cell::new(0) };
}

/// Starts a new plan request (older answers are ignored) and returns its number.
fn next_plan() -> u64 {
    PLAN_SEQ.with(|c| {
        let n = c.get() + 1;
        c.set(n);
        n
    })
}

fn is_latest(seq: u64) -> bool {
    PLAN_SEQ.with(|c| c.get() == seq)
}

pub(crate) fn attach(ui: &AppWindow, bridge: &Bridge) {
    let s = ui.global::<TransferState>();
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_open_world(move |folder, mode| {
        if let Some(ui) = w.upgrade() {
            open_world(&ui, &b, folder.as_str(), mode.as_str());
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_set_world_mode(move |mode| {
        if let Some(ui) = w.upgrade() {
            set_world_mode(&ui, &b, mode.as_str());
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_toggle_target(move |id| {
        if let Some(ui) = w.upgrade() {
            toggle_target(&ui, &b, id.as_str());
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_start_world(move || {
        if let Some(ui) = w.upgrade() {
            start(&ui, &b);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_undo_world(move || {
        if let Some(ui) = w.upgrade() {
            undo(&ui, &b);
        }
    });
}

/// The instance whose Worlds list is open (the source of the copy or move).
fn open_id(ui: &AppWindow) -> String {
    ui.global::<Nav>().get_instance_id().to_string()
}

fn open_world(ui: &AppWindow, bridge: &Bridge, folder: &str, mode: &str) {
    tasks::forget();
    next_plan();
    let s = ui.global::<TransferState>();
    let title = ui
        .global::<InstanceMoreState>()
        .get_rows()
        .iter()
        .find(|r| r.id.as_str() == folder)
        .map_or_else(|| folder.to_owned(), |r| r.title.to_string());
    s.set_dialog("world".into());
    s.set_step("pick".into());
    s.set_world_folder(folder.into());
    s.set_world_mode(if mode == "move" { "move" } else { "copy" }.into());
    s.set_world_title(title.into());
    s.set_targets(model(Vec::new()));
    s.set_flags(model(Vec::new()));
    s.set_needs_risk(false);
    s.set_can_start(false);
    s.set_total("".into());
    s.set_error("".into());
    s.set_status("".into());
    s.set_undo_id("".into());
    s.set_conflict("rename".into());
    s.set_backup_first(true);
    s.set_accept_risk(false);
    let source = open_id(ui);
    let w = ui.as_weak();
    bridge.spawn("list_instances", vec![], move |result| {
        vx_ui_core::upgrade_in_event_loop(w, move |ui| {
            let s = ui.global::<TransferState>();
            if s.get_dialog().as_str() != "world" {
                return;
            }
            match result {
                Ok(list) => s.set_targets(model(target_items(&list, &source))),
                Err(e) => s.set_error(e.message.into()),
            }
        });
    });
}

fn toggle_target(ui: &AppWindow, bridge: &Bridge, id: &str) {
    let s = ui.global::<TransferState>();
    let mut items: Vec<TransferItem> = s.get_targets().iter().collect();
    let Some(pos) = items.iter().position(|t| t.id.as_str() == id) else {
        return;
    };
    if !items[pos].enabled {
        return;
    }
    let now = !items[pos].checked;
    items[pos].checked = now;
    if now && s.get_world_mode().as_str() == "move" {
        keep_only(&mut items, pos);
    }
    s.set_targets(model(items));
    request_plan(ui, bridge);
}

fn set_world_mode(ui: &AppWindow, bridge: &Bridge, mode: &str) {
    let s = ui.global::<TransferState>();
    let mode = if mode == "move" { "move" } else { "copy" };
    s.set_world_mode(mode.into());
    if mode == "move" {
        let mut items: Vec<TransferItem> = s.get_targets().iter().collect();
        if let Some(first) = items.iter().position(|t| t.checked) {
            keep_only(&mut items, first);
            s.set_targets(model(items));
        }
    }
    request_plan(ui, bridge);
}

/// Leaves only the target at `keep` checked (a move goes to one instance at a time).
fn keep_only(items: &mut [TransferItem], keep: usize) {
    for (i, t) in items.iter_mut().enumerate() {
        t.checked = i == keep;
    }
}

/// Asks the backend for the plan of the checked targets. With none checked the dialog shows no plan.
fn request_plan(ui: &AppWindow, bridge: &Bridge) {
    let s = ui.global::<TransferState>();
    let checked: Vec<String> = s
        .get_targets()
        .iter()
        .filter(|t| t.checked)
        .map(|t| t.id.to_string())
        .collect();
    if checked.is_empty() {
        clear_plan(ui);
        return;
    }
    let seq = next_plan();
    let source = open_id(ui);
    let folder = s.get_world_folder().to_string();
    let mode = s.get_world_mode().to_string();
    s.set_can_start(false);
    let args = vec![
        json!(source),
        json!([folder]),
        json!(checked),
        json!(mode.clone()),
    ];
    let (src, fold) = (source.clone(), folder.clone());
    let w = ui.as_weak();
    bridge.spawn("plan_world_transfer", args, move |result| {
        vx_ui_core::upgrade_in_event_loop(w, move |ui| {
            if !is_latest(seq) {
                return;
            }
            match result {
                Ok(plan) => apply_plan(&ui, &src, &fold, &plan),
                Err(e) => {
                    let s = ui.global::<TransferState>();
                    s.set_error(e.message.into());
                    s.set_can_start(false);
                }
            }
        });
    });
}

/// Drops the last plan's badges, flags and totals (nothing is checked, or the choice changed).
fn clear_plan(ui: &AppWindow) {
    next_plan();
    let s = ui.global::<TransferState>();
    let items: Vec<TransferItem> = s
        .get_targets()
        .iter()
        .map(|mut t| {
            t.badge = "".into();
            t.tone = "".into();
            t
        })
        .collect();
    s.set_targets(model(items));
    s.set_flags(model(Vec::new()));
    s.set_needs_risk(false);
    s.set_total("".into());
    s.set_can_start(false);
    s.set_error("".into());
}

/// Fills the checked targets' badges, the flags, the total and the start button from a plan answer.
fn apply_plan(ui: &AppWindow, source: &str, folder: &str, plan: &Value) {
    let s = ui.global::<TransferState>();
    let moving = s.get_world_mode().as_str() == "move";
    let plan_targets = plan["targets"].as_array().cloned().unwrap_or_default();
    let mut items: Vec<TransferItem> = s.get_targets().iter().collect();
    let mut flags = Vec::new();
    let mut needs_risk = false;
    for item in &mut items {
        item.badge = "".into();
        item.tone = "".into();
        if !item.checked {
            continue;
        }
        let Some(target) = plan_targets
            .iter()
            .find(|t| t["id"].as_str() == Some(item.id.as_str()))
        else {
            continue;
        };
        let (badge, tone) = target_state(target, folder);
        item.badge = badge.into();
        item.tone = tone.into();
        flags.extend(flag_items(target, folder));
        needs_risk |= target["worlds"][folder]["worst"] == "red";
    }
    let any_checked = items.iter().any(|t| t.checked);
    let any_blocked = plan["blocked"].as_array().is_some_and(|b| !b.is_empty());
    let error = source_error(plan, source);
    s.set_targets(model(items));
    s.set_flags(model(flags));
    s.set_needs_risk(needs_risk);
    s.set_total(total_text(plan["total"].as_i64().unwrap_or(0), moving).into());
    s.set_can_start(error.is_none() && !any_blocked && any_checked);
    s.set_error(error.unwrap_or_default().into());
}

fn start(ui: &AppWindow, bridge: &Bridge) {
    let s = ui.global::<TransferState>();
    if s.get_busy() || !s.get_can_start() {
        return;
    }
    let targets: Vec<String> = s
        .get_targets()
        .iter()
        .filter(|t| t.checked)
        .map(|t| t.id.to_string())
        .collect();
    let moving = s.get_world_mode().as_str() == "move";
    let mode = if moving { "move" } else { "copy" };
    let options = json!({
        "conflict": s.get_conflict().to_string(),
        "backup_first": s.get_backup_first(),
        "accept_risk": s.get_accept_risk(),
    });
    let args = vec![
        json!(open_id(ui)),
        json!([s.get_world_folder().to_string()]),
        json!(targets),
        json!(mode),
        options,
    ];
    s.set_busy(true);
    s.set_error("".into());
    let (w, b) = (ui.as_weak(), bridge.clone());
    bridge.spawn("start_world_transfer", args, move |result| {
        vx_ui_core::upgrade_in_event_loop(w, move |ui| {
            let s = ui.global::<TransferState>();
            s.set_busy(false);
            match result {
                Ok(task) => {
                    let label = if moving { "Moving…" } else { "Copying…" };
                    s.set_step("running".into());
                    s.set_status(label.into());
                    tasks::follow(&ui, &b, &task, move |ui, event, ended| {
                        transfer_update(ui, event, ended, moving);
                    });
                }
                Err(e) => s.set_error(e.message.into()),
            }
        });
    });
}

fn transfer_update(ui: &AppWindow, event: &Value, ended: bool, moving: bool) {
    let s = ui.global::<TransferState>();
    if !ended {
        if let Some(m) = event["message"].as_str().filter(|m| !m.is_empty()) {
            s.set_status(m.into());
        }
        return;
    }
    s.set_step("done".into());
    match event["state"].as_str() {
        Some("done") => {
            s.set_status(summary(&event["public"], moving).into());
            s.set_undo_id(event["public"]["undo_id"].as_str().unwrap_or("").into());
            if moving {
                reload_worlds(ui);
            }
        }
        Some("cancelled") => s.set_status("Cancelled.".into()),
        _ => s.set_status(failed_text(event).into()),
    }
}

fn undo(ui: &AppWindow, bridge: &Bridge) {
    let s = ui.global::<TransferState>();
    let id = s.get_undo_id().to_string();
    if id.is_empty() || s.get_busy() {
        return;
    }
    s.set_busy(true);
    s.set_error("".into());
    let (w, b) = (ui.as_weak(), bridge.clone());
    bridge.spawn("undo_world_transfer", vec![json!(id)], move |result| {
        vx_ui_core::upgrade_in_event_loop(w, move |ui| {
            let s = ui.global::<TransferState>();
            s.set_busy(false);
            match result {
                Ok(task) => {
                    s.set_undo_id("".into());
                    s.set_step("running".into());
                    s.set_status("Undoing…".into());
                    tasks::follow(&ui, &b, &task, |ui, event, ended| {
                        undo_update(ui, event, ended)
                    });
                }
                Err(e) => s.set_error(e.message.into()),
            }
        });
    });
}

fn undo_update(ui: &AppWindow, event: &Value, ended: bool) {
    let s = ui.global::<TransferState>();
    if !ended {
        if let Some(m) = event["message"].as_str().filter(|m| !m.is_empty()) {
            s.set_status(m.into());
        }
        return;
    }
    s.set_step("done".into());
    match event["state"].as_str() {
        Some("done") => {
            s.set_status("Undone.".into());
            reload_worlds(ui);
        }
        Some("cancelled") => s.set_status("Cancelled.".into()),
        _ => s.set_status(failed_text(event).into()),
    }
}

/// Reloads the open instance's Worlds list (only when it is the shown section).
fn reload_worlds(ui: &AppWindow) {
    let s = ui.global::<InstanceMoreState>();
    if s.get_section().as_str() == "Worlds" {
        s.invoke_section_changed("Worlds".into());
    }
}

// --- pure helpers (unit-tested below) ---

/// The target list rows for the instances in a `list_instances` answer, without the source.
pub(crate) fn target_items(list: &Value, source: &str) -> Vec<TransferItem> {
    list["instances"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|i| {
            i["id"]
                .as_str()
                .is_some_and(|id| !id.is_empty() && id != source)
        })
        .map(|i| TransferItem {
            id: text(i, "id").into(),
            title: text(i, "name").into(),
            detail: target_detail(text(i, "mc_version"), text(i, "loader")).into(),
            badge: "".into(),
            tone: "".into(),
            checked: false,
            enabled: true,
        })
        .collect()
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or("")
}

fn target_detail(mc: &str, loader: &str) -> String {
    format!(
        "{} · {}",
        if mc.is_empty() { "Unknown version" } else { mc },
        if loader.is_empty() { "Vanilla" } else { loader }
    )
}

/// The badge text for one block code of a target.
pub(crate) fn target_badge(code: &str) -> String {
    match code {
        "target_running" => "Running: stop it first".into(),
        "no_space" => "Not enough space".into(),
        "horizon_newer" => "Horizon server is older".into(),
        other => other.into(),
    }
}

/// The badge and tone of one checked target: its first block, else a name conflict, else nothing.
pub(crate) fn target_state(target: &Value, folder: &str) -> (String, &'static str) {
    if let Some(code) = target["blocked"]
        .as_array()
        .and_then(|b| b.first())
        .and_then(Value::as_str)
    {
        return (target_badge(code), "red");
    }
    let world = &target["worlds"][folder];
    if world["conflict"] == true {
        let name = world["name"].as_str().unwrap_or(folder);
        return (format!("Has this world: saved as {name}"), "warn");
    }
    (String::new(), "")
}

/// The text for one world flag code (vx-content world_facts, or the Horizon variants).
pub(crate) fn flag_text(code: &str) -> &'static str {
    match code {
        "newer" => "Made for a newer Minecraft version",
        "older" => "Made for an older Minecraft version",
        "unknown" => "Minecraft version is unknown",
        "modded" => "Has mods that may not match this loader",
        "modded_same" => "Has mods for this loader",
        "horizon_newer" => "Newer than the Horizon server's Minecraft",
        "horizon_mods" => "Java mods will not come along to Horizon",
        _ => "Check this world before copying",
    }
}

/// red -> "red", amber -> "warn", anything else plain.
pub(crate) fn tone_for(level: &str) -> &'static str {
    match level {
        "red" => "red",
        "amber" => "warn",
        _ => "",
    }
}

/// The warnings for the world in one target, titled with the target's name.
pub(crate) fn flag_items(target: &Value, folder: &str) -> Vec<TransferItem> {
    let name = text(target, "name");
    target["worlds"][folder]["flags"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|f| TransferItem {
            id: "".into(),
            title: format!("{name}: {}", flag_text(text(f, "code"))).into(),
            detail: "".into(),
            badge: "".into(),
            tone: tone_for(text(f, "level")).into(),
            checked: false,
            enabled: false,
        })
        .collect()
}

/// The first blocking problem that belongs to the source (or to no instance): it stops every target.
pub(crate) fn source_error(plan: &Value, source: &str) -> Option<String> {
    plan["blocked"]
        .as_array()?
        .iter()
        .find(|b| b["instance_id"].as_str().is_none_or(|id| id == source))
        .map(blocked_text)
}

fn blocked_text(b: &Value) -> String {
    match text(b, "code") {
        "source_running" => "Stop the game in the source instance first.".into(),
        "world_open" => format!(
            "{} is open in the game.",
            b["world"].as_str().unwrap_or("This world")
        ),
        "links" | "unreadable" => b["message"]
            .as_str()
            .filter(|m| !m.is_empty())
            .map_or_else(|| "This world cannot be copied.".into(), str::to_owned),
        _ => "This world cannot be transferred right now.".into(),
    }
}

/// "1.4 GB to copy" (a move copies nothing extra, so its size is the world's size once).
/// Nothing to copy yet (no size known) gives "", so the line stays hidden; under 1 KB reads "Under 1 KB".
pub(crate) fn total_text(bytes: i64, moving: bool) -> String {
    let verb = if moving { "move" } else { "copy" };
    if bytes <= 0 {
        String::new()
    } else if bytes < 1024 {
        format!("Under 1 KB to {verb}")
    } else {
        format!("{} to {verb}", format_bytes(bytes as u64))
    }
}

/// The result line after a finished transfer, from the task's public result.
pub(crate) fn summary(public: &Value, moving: bool) -> String {
    let rows = |key: &str| public[key].as_array().cloned().unwrap_or_default();
    let (done, skipped, failed) = (rows("done"), rows("skipped"), rows("failed"));
    let mut names: Vec<&str> = done
        .iter()
        .filter_map(|r| r["target_name"].as_str())
        .collect();
    names.sort_unstable();
    names.dedup();
    let mut parts = Vec::new();
    if !done.is_empty() {
        parts.push(match (moving, names.len()) {
            (true, _) => format!("Moved to {}.", names.join(", ")),
            (false, 1) => format!("Copied to {}.", names[0]),
            (false, n) => format!("Copied to {n} instances."),
        });
    }
    if !skipped.is_empty() {
        parts.push(format!("Skipped {} that already exist.", skipped.len()));
    }
    if let Some(first) = failed.first() {
        parts.push(format!("{} failed: {}", failed.len(), error_text(first)));
    }
    if parts.is_empty() {
        return if moving {
            "Nothing was moved.".into()
        } else {
            "Nothing was copied.".into()
        };
    }
    parts.join(" ")
}

fn failed_text(event: &Value) -> String {
    format!("Failed: {}", error_text(event))
}

/// The error message of a task or a failed row, with a fallback when it has none.
fn error_text(v: &Value) -> &str {
    let e = text(v, "error");
    if e.is_empty() {
        "unknown error"
    } else {
        e
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn badges_name_each_block() {
        assert_eq!(target_badge("target_running"), "Running: stop it first");
        assert_eq!(target_badge("no_space"), "Not enough space");
        assert_eq!(target_badge("horizon_newer"), "Horizon server is older");
        assert_eq!(target_badge("odd"), "odd");
    }

    #[test]
    fn a_blocked_target_shows_its_block_before_a_conflict() {
        let t = json!({"blocked": ["target_running"], "worlds": {"W": {"conflict": true, "name": "W (2)"}}});
        assert_eq!(
            target_state(&t, "W"),
            ("Running: stop it first".into(), "red")
        );
        let t = json!({"blocked": [], "worlds": {"W": {"conflict": true, "name": "W (2)"}}});
        assert_eq!(
            target_state(&t, "W"),
            ("Has this world: saved as W (2)".into(), "warn")
        );
        let t = json!({"blocked": [], "worlds": {"W": {"conflict": false}}});
        assert_eq!(target_state(&t, "W"), (String::new(), ""));
    }

    #[test]
    fn flags_carry_the_target_name_and_tone() {
        let t = json!({"name": "Survival", "worlds": {"W": {"flags": [
            {"level": "red", "code": "newer"}, {"level": "blue", "code": "modded"}]}}});
        let items = flag_items(&t, "W");
        assert_eq!(items.len(), 2);
        assert_eq!(
            items[0].title.as_str(),
            "Survival: Made for a newer Minecraft version"
        );
        assert_eq!(items[0].tone.as_str(), "red");
        assert_eq!(items[1].tone.as_str(), "");
        assert!(!items[0].enabled);
    }

    #[test]
    fn source_problems_stop_but_target_problems_do_not() {
        let plan = json!({"blocked": [
            {"code": "target_running", "instance_id": "other"},
            {"code": "source_running", "instance_id": "src"}]});
        assert_eq!(
            source_error(&plan, "src").as_deref(),
            Some("Stop the game in the source instance first.")
        );
        let plan = json!({"blocked": [{"code": "target_running", "instance_id": "other"}]});
        assert_eq!(source_error(&plan, "src"), None);
        let plan = json!({"blocked": [{"code": "links", "world": "W", "message": "Has links"}]});
        assert_eq!(source_error(&plan, "src").as_deref(), Some("Has links"));
    }

    #[test]
    fn total_names_the_size_and_the_mode() {
        assert_eq!(total_text(0, false), "");
        assert_eq!(total_text(-5, true), "");
        assert_eq!(total_text(1, false), "Under 1 KB to copy");
        assert_eq!(total_text(1023, true), "Under 1 KB to move");
        assert_eq!(
            total_text(1024, false),
            format!("{} to copy", format_bytes(1024))
        );
        assert!(total_text(1024 * 1024, true).ends_with("to move"));
    }

    #[test]
    fn summary_reads_copies_moves_skips_and_failures() {
        let two = json!({"done": [{"target_name": "B"}, {"target_name": "A"}], "skipped": [], "failed": []});
        assert_eq!(summary(&two, false), "Copied to 2 instances.");
        let one = json!({"done": [{"target_name": "A"}], "skipped": [], "failed": []});
        assert_eq!(summary(&one, false), "Copied to A.");
        assert_eq!(summary(&one, true), "Moved to A.");
        let mixed = json!({"done": [], "skipped": [{"reason": "exists"}],
            "failed": [{"error": "disk full"}, {"error": "x"}]});
        assert_eq!(
            summary(&mixed, false),
            "Skipped 1 that already exist. 2 failed: disk full"
        );
        assert_eq!(summary(&json!({}), true), "Nothing was moved.");
    }

    #[test]
    fn failure_text_has_a_fallback() {
        assert_eq!(
            failed_text(&json!({"error": "Stop the game first"})),
            "Failed: Stop the game first"
        );
        assert_eq!(
            failed_text(&json!({"error": null})),
            "Failed: unknown error"
        );
    }

    #[test]
    fn target_list_skips_the_source_and_describes_each_instance() {
        let list = json!({"instances": [
            {"id": "src", "name": "Source", "mc_version": "1.20.1", "loader": "fabric"},
            {"id": "a", "name": "Alpha", "mc_version": "1.21", "loader": ""},
            {"id": "b", "name": "Beta", "mc_version": "", "loader": "forge"}]});
        let items = target_items(&list, "src");
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].id.as_str(), "a");
        assert_eq!(items[0].detail.as_str(), "1.21 · Vanilla");
        assert_eq!(items[1].detail.as_str(), "Unknown version · forge");
        assert!(items.iter().all(|t| !t.checked && t.enabled));
    }
}
