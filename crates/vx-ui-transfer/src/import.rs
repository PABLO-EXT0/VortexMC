//! Import flow (TransferState step "sources", "review", "running", "done"): lists the launcher sources, adds a
//! folder, reviews a launcher source, a zip or a modpack file, installs it as a NEW instance and follows the install task.
//! The backend holds a reviewed source until it is installed or discarded; `forget_review` discards it.
use crate::tasks;
use serde_json::{json, Value};
use slint::{ComponentHandle, SharedString};
use std::cell::RefCell;
use vx_ui_bridge::Bridge;
use vx_ui_core::model;
use vx_ui_slint::{AppWindow, TransferItem, TransferState};

/// What the review screen is about: a launcher source id, or the handle of an uploaded zip or modpack file.
#[derive(Clone)]
enum Pending {
    Source(String),
    Zip(String),
    Modpack(String),
}

/// The reviewed item and the review answer the backend gave for it (install needs its categories).
#[derive(Clone)]
struct Review {
    pending: Pending,
    json: Value,
}

thread_local! {
    static REVIEW: RefCell<Option<Review>> = const { RefCell::new(None) };
    /// Used to discard a reviewed source from the close hook, where no bridge is passed in.
    static BRIDGE: RefCell<Option<Bridge>> = const { RefCell::new(None) };
}

pub(crate) fn attach(ui: &AppWindow, bridge: &Bridge) {
    BRIDGE.with(|b| *b.borrow_mut() = Some(bridge.clone()));
    let s = ui.global::<TransferState>();
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_open_import(move || {
        if let Some(ui) = w.upgrade() {
            open(&ui, &b);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_add_folder(move || {
        if let Some(ui) = w.upgrade() {
            add_folder(&ui, &b);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_pick_zip(move || {
        if let Some(ui) = w.upgrade() {
            pick_zip(&ui, &b);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_pick_modpack(move || {
        if let Some(ui) = w.upgrade() {
            pick_modpack(&ui, &b);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_review_source(move |id: SharedString| {
        if let Some(ui) = w.upgrade() {
            review_source(&ui, &b, id.to_string());
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_install(move || {
        if let Some(ui) = w.upgrade() {
            install(&ui, &b);
        }
    });
    let w = ui.as_weak();
    s.on_back(move || {
        if let Some(ui) = w.upgrade() {
            forget_review();
            let s = ui.global::<TransferState>();
            s.set_step("sources".into());
            s.set_error("".into());
            s.set_status("".into());
            s.set_busy(false);
        }
    });
}

/// Discards a reviewed launcher source on the backend and forgets the review. Called by `back`, by a new
/// import and by `close` (lib.rs).
pub(crate) fn forget_review() {
    let Some(review) = REVIEW.with(|r| r.borrow_mut().take()) else {
        return;
    };
    match review.pending {
        Pending::Source(id) => BRIDGE.with(|b| {
            if let Some(bridge) = b.borrow().as_ref() {
                bridge.spawn("discard_source_import", vec![json!(id)], |_| {});
            }
        }),
        Pending::Modpack(handle) => BRIDGE.with(|b| {
            if let Some(bridge) = b.borrow().as_ref() {
                bridge.spawn("discard_modpack", vec![json!(handle)], |_| {});
            }
        }),
        Pending::Zip(_) => {}
    }
}

/// Runs a bridge call. Busy while it runs; `ok` gets the answer on the UI thread. A failure shows its message.
fn call(
    ui: &AppWindow,
    bridge: &Bridge,
    name: &str,
    args: Vec<Value>,
    ok: impl FnOnce(&AppWindow, Value) + Send + 'static,
) {
    ui.global::<TransferState>().set_busy(true);
    let w = ui.as_weak();
    bridge.spawn(name, args, move |result| {
        vx_ui_core::upgrade_in_event_loop(w, move |ui| {
            let s = ui.global::<TransferState>();
            s.set_busy(false);
            match result {
                Ok(answer) => ok(&ui, answer),
                Err(e) => {
                    s.set_sources_loading(false);
                    s.set_error(e.message.into());
                }
            }
        });
    });
}

fn open(ui: &AppWindow, bridge: &Bridge) {
    forget_review();
    let s = ui.global::<TransferState>();
    s.set_dialog("import".into());
    s.set_step("sources".into());
    s.set_error("".into());
    s.set_status("".into());
    s.set_progress(-1.0);
    s.set_sources(model(vec![]));
    s.set_sources_loading(true);
    call(ui, bridge, "list_import_sources", vec![], |ui, answer| {
        show_sources(ui, &answer);
    });
}

fn add_folder(ui: &AppWindow, bridge: &Bridge) {
    call(ui, bridge, "pick_import_folder", vec![], |ui, answer| {
        // null: the person cancelled the folder dialog
        if !answer.is_null() {
            show_sources(ui, &answer);
        }
    });
}

fn pick_zip(ui: &AppWindow, bridge: &Bridge) {
    let b = bridge.clone();
    call(
        ui,
        bridge,
        "pick_instance_zip",
        vec![],
        move |ui, answer| {
            let Some(handle) = answer["handle"].as_str().map(str::to_string) else {
                return; // cancelled
            };
            call(
                ui,
                &b,
                "review_instance_import",
                vec![json!(handle)],
                move |ui, review| {
                    let title = format!("Import a zip: {}", text(&review, "source_name"));
                    show_review(ui, Pending::Zip(handle), title, review);
                },
            );
        },
    );
}

/// Reviews a local modpack file (`pick_modpack_file`, then `review_modpack`), like `pick_zip`.
fn pick_modpack(ui: &AppWindow, bridge: &Bridge) {
    let b = bridge.clone();
    call(
        ui,
        bridge,
        "pick_modpack_file",
        vec![],
        move |ui, answer| {
            let Some(handle) = answer["handle"].as_str().map(str::to_string) else {
                return; // cancelled
            };
            call(
                ui,
                &b,
                "review_modpack",
                vec![json!(handle)],
                move |ui, review| {
                    let title = format!("Import a modpack: {}", text(&review, "source_name"));
                    show_review(ui, Pending::Modpack(handle), title, review);
                },
            );
        },
    );
}

fn review_source(ui: &AppWindow, bridge: &Bridge, id: String) {
    let key = id.clone();
    call(
        ui,
        bridge,
        "review_source_import",
        vec![json!(id)],
        move |ui, review| {
            let title = format!("Import from {}", text(&review, "launcher"));
            show_review(ui, Pending::Source(key), title, review);
        },
    );
}

/// Installs the reviewed item as a NEW instance, then follows its task. The review stays if the call fails.
fn install(ui: &AppWindow, bridge: &Bridge) {
    let s = ui.global::<TransferState>();
    let Some(review) = REVIEW.with(|r| r.borrow().clone()) else {
        return;
    };
    let name = s.get_name().trim().to_string();
    let mc = s.get_mc_version().to_string();
    let (accept, use_args) = (s.get_accept_programs(), s.get_use_args());
    let (method, args) = match &review.pending {
        Pending::Source(id) => {
            let categories: Vec<Value> = review.json["categories"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|c| c["on"] == true)
                .filter_map(|c| c["id"].as_str())
                .map(|c| json!(c))
                .collect();
            let options = json!({
                "name": name, "mc_version": mc, "categories": categories, "confirmed": s.get_confirmed(),
                "accept_programs": accept, "use_args": use_args, "prepare": true,
                "use_java": false, "identify": false, "move": false,
            });
            ("install_source_import", vec![json!(id), options])
        }
        Pending::Zip(handle) => {
            let options = json!({"name": name, "mc_version": mc, "accept_programs": accept, "use_args": use_args});
            ("install_instance_import", vec![json!(handle), options])
        }
        Pending::Modpack(handle) => {
            let options = json!({
                "name": name, "accept_skipped": s.get_confirmed(), "accept_programs": accept,
            });
            ("install_modpack", vec![json!(handle), options])
        }
    };
    s.set_error("".into());
    let b = bridge.clone();
    call(ui, bridge, method, args, move |ui, answer| {
        installing(ui, &b, &answer, &name);
    });
}

/// The install started: show the running step and follow its task.
fn installing(ui: &AppWindow, bridge: &Bridge, answer: &Value, fallback: &str) {
    REVIEW.with(|r| r.borrow_mut().take());
    let name = answer["instance"]["name"]
        .as_str()
        .filter(|n| !n.is_empty())
        .unwrap_or(fallback)
        .to_string();
    let s = ui.global::<TransferState>();
    s.set_step("running".into());
    s.set_status(format!("Importing {name}…").into());
    s.set_progress(-1.0);
    tasks::follow(ui, bridge, &answer["task"], move |ui, event, ended| {
        task_update(ui, event, ended, &name);
    });
}

fn task_update(ui: &AppWindow, event: &Value, ended: bool, name: &str) {
    let s = ui.global::<TransferState>();
    if !ended {
        s.set_status(progress_line(event, name).into());
        return;
    }
    s.set_progress(-1.0);
    s.set_step("done".into());
    s.set_status(finished_line(event, name).into());
}

/// Fills the sources list from a `list_import_sources` or `pick_import_folder` answer.
fn show_sources(ui: &AppWindow, answer: &Value) {
    let s = ui.global::<TransferState>();
    let rows: Vec<TransferItem> = answer["sources"]
        .as_array()
        .into_iter()
        .flatten()
        .map(source_item)
        .collect();
    s.set_sources(model(rows));
    s.set_sources_loading(false);
}

fn show_review(ui: &AppWindow, pending: Pending, title: String, review: Value) {
    let s = ui.global::<TransferState>();
    let kind = match pending {
        Pending::Source(_) => "source",
        Pending::Zip(_) => "zip",
        Pending::Modpack(_) => "modpack",
    };
    let skipped = if matches!(pending, Pending::Modpack(_)) {
        skipped_count(&review)
    } else {
        0
    };
    s.set_review_kind(kind.into());
    s.set_skipped_count(skipped);
    s.set_review_title(title.into());
    s.set_review_summary(review_summary(&review).into());
    s.set_name(text(&review, "name").into());
    s.set_mc_version(text(&review, "mc_version").into());
    s.set_needs_version(review["needs_version"] == true);
    s.set_problems(model(problem_items(&review)));
    let programs: Vec<SharedString> = review["programs"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| p.as_str())
        .map(SharedString::from)
        .collect();
    s.set_programs(model(programs));
    s.set_program_count(review["program_count"].as_i64().unwrap_or(0) as i32);
    s.set_risky_args(model(risky_args(&review)));
    s.set_accept_programs(false);
    s.set_use_args(false);
    s.set_confirmed(false);
    s.set_blocked(text(&review, "blocked").into());
    s.set_error("".into());
    s.set_step("review".into());
    REVIEW.with(|r| {
        *r.borrow_mut() = Some(Review {
            pending,
            json: review,
        })
    });
}

/// One row of the sources list. A problem makes the row unusable and shows as its badge.
pub(crate) fn source_item(s: &Value) -> TransferItem {
    let problem = text(s, "problem");
    TransferItem {
        id: text(s, "id").into(),
        title: text(s, "name").into(),
        detail: source_detail(s).into(),
        badge: problem.clone().into(),
        tone: if problem.is_empty() { "" } else { "red" }.into(),
        checked: false,
        enabled: problem.is_empty(),
    }
}

/// "<launcher> · <mc_version> · <loader_label> <loader_version>", empty parts skipped.
pub(crate) fn source_detail(s: &Value) -> String {
    let loader = [text(s, "loader_label"), text(s, "loader_version")]
        .into_iter()
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    join_parts([text(s, "launcher"), text(s, "mc_version"), loader])
}

/// "<mc> · <loader_label> <loader_version> · N files · <size>".
pub(crate) fn review_summary(r: &Value) -> String {
    let loader = [text(r, "loader_label"), text(r, "loader_version")]
        .into_iter()
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let files = r["total_files"].as_u64().unwrap_or(0);
    let files = format!("{files} {}", if files == 1 { "file" } else { "files" });
    join_parts([
        text(r, "mc_version"),
        loader,
        files,
        human_size(r["total_bytes"].as_u64().unwrap_or(0)),
    ])
}

/// Files of a modpack that can't be downloaded (`skipped` in the review answer); 0 when missing.
pub(crate) fn skipped_count(r: &Value) -> i32 {
    r["skipped"].as_array().map_or(0, |a| a.len() as i32)
}

/// Review warnings: the backend level maps to a tone ("warning" amber, "error"/"danger" red, else plain).
pub(crate) fn problem_items(r: &Value) -> Vec<TransferItem> {
    r["problems"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| TransferItem {
            id: "".into(),
            title: text(p, "message").into(),
            detail: "".into(),
            badge: "".into(),
            tone: tone(&text(p, "level")).into(),
            checked: false,
            enabled: true,
        })
        .collect()
}

/// Risky JVM arguments as "argument: reason".
pub(crate) fn risky_args(r: &Value) -> Vec<SharedString> {
    r["args"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|a| SharedString::from(format!("{}: {}", text(a, "arg"), text(a, "reason"))))
        .collect()
}

/// Maps a backend warning level to a TransferItem tone.
pub(crate) fn tone(level: &str) -> &'static str {
    match level {
        "warning" => "warn",
        "error" | "danger" => "red",
        _ => "",
    }
}

/// "1.2 GB" style sizes, one decimal above bytes.
pub(crate) fn human_size(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut n = bytes as f64 / 1024.0;
    let mut unit = "KB";
    for next in ["MB", "GB", "TB"] {
        if n < 1024.0 {
            break;
        }
        n /= 1024.0;
        unit = next;
    }
    format!("{n:.1} {unit}")
}

fn progress_line(event: &Value, name: &str) -> String {
    let message = event["message"].as_str().unwrap_or("").trim();
    let message = if message.is_empty() {
        format!("Importing {name}…")
    } else {
        message.to_string()
    };
    match event["progress"].as_f64() {
        Some(p) => format!("{message} ({}%)", (p * 100.0).round() as i64),
        None => message,
    }
}

fn finished_line(event: &Value, name: &str) -> String {
    match event["state"].as_str() {
        Some("done") => format!("Imported {name}. It is in your instances now."),
        Some("cancelled") => "Import cancelled.".to_string(),
        _ => {
            let error = event["error"]
                .as_str()
                .or_else(|| event["error"]["message"].as_str())
                .unwrap_or("unknown error");
            format!("Import failed: {error}")
        }
    }
}

fn join_parts<const N: usize>(parts: [String; N]) -> String {
    parts
        .into_iter()
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

fn text(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap_or("").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn source(problem: &str) -> Value {
        json!({"id": "prism-1", "kind": "prism", "launcher": "Prism Launcher", "name": "Survival",
            "path": "/x", "mc_version": "1.20.1", "loader": "fabric", "loader_label": "Fabric",
            "loader_version": "0.15.11", "unsupported": [], "problem": problem})
    }

    #[test]
    fn source_row_shows_details_and_enables_when_no_problem() {
        let row = source_item(&source(""));
        assert_eq!(row.id.as_str(), "prism-1");
        assert_eq!(row.title.as_str(), "Survival");
        assert_eq!(
            row.detail.as_str(),
            "Prism Launcher · 1.20.1 · Fabric 0.15.11"
        );
        assert_eq!(row.badge.as_str(), "");
        assert_eq!(row.tone.as_str(), "");
        assert!(row.enabled);
        assert!(!row.checked);
    }

    #[test]
    fn source_row_with_problem_is_red_and_disabled() {
        let row = source_item(&source("Its folder has no game files."));
        assert_eq!(row.badge.as_str(), "Its folder has no game files.");
        assert_eq!(row.tone.as_str(), "red");
        assert!(!row.enabled);
    }

    #[test]
    fn detail_skips_empty_parts() {
        let s = json!({"launcher": "Lunar", "mc_version": "", "loader_label": "Vanilla", "loader_version": ""});
        assert_eq!(source_detail(&s), "Lunar · Vanilla");
        let s = json!({"launcher": "", "mc_version": "latest 1.21", "loader_label": "", "loader_version": ""});
        assert_eq!(source_detail(&s), "latest 1.21");
    }

    #[test]
    fn review_summary_matches_the_spec_shape() {
        let r = json!({"mc_version": "1.20.1", "loader_label": "Fabric", "loader_version": "0.15.11",
            "total_files": 312, "total_bytes": 1_288_490_188u64});
        assert_eq!(
            review_summary(&r),
            "1.20.1 · Fabric 0.15.11 · 312 files · 1.2 GB"
        );
        let r = json!({"mc_version": "", "loader_label": "Vanilla", "loader_version": "",
            "total_files": 1, "total_bytes": 0});
        assert_eq!(review_summary(&r), "Vanilla · 1 file · 0 B");
    }

    #[test]
    fn skipped_count_is_the_length_of_the_skipped_list() {
        assert_eq!(
            skipped_count(&json!({"skipped": [{"name": "a.jar"}, {"name": "b.jar"}]})),
            2
        );
        assert_eq!(skipped_count(&json!({"skipped": []})), 0);
        assert_eq!(skipped_count(&json!({})), 0);
    }

    #[test]
    fn human_size_units() {
        assert_eq!(human_size(1023), "1023 B");
        assert_eq!(human_size(1024), "1.0 KB");
        assert_eq!(human_size(5 * 1024 * 1024), "5.0 MB");
        assert_eq!(human_size(3 * 1024u64.pow(4)), "3.0 TB");
    }

    #[test]
    fn problem_levels_map_to_tones() {
        let r = json!({"problems": [
            {"level": "warning", "code": "note", "message": "w"},
            {"level": "error", "code": "note", "message": "e"},
            {"level": "info", "code": "note", "message": "i"},
        ]});
        let tones: Vec<String> = problem_items(&r)
            .iter()
            .map(|t| t.tone.to_string())
            .collect();
        assert_eq!(tones, ["warn", "red", ""]);
        assert_eq!(problem_items(&r)[0].title.as_str(), "w");
    }

    #[test]
    fn risky_args_read_as_argument_and_reason() {
        let r = json!({"args": [{"arg": "-javaagent:a.jar", "reason": "Runs code before the game", "level": "danger"}]});
        assert_eq!(
            risky_args(&r)[0].as_str(),
            "-javaagent:a.jar: Runs code before the game"
        );
    }

    #[test]
    fn finished_line_by_state() {
        assert_eq!(
            finished_line(&json!({"state": "done"}), "Survival"),
            "Imported Survival. It is in your instances now."
        );
        assert_eq!(
            finished_line(&json!({"state": "error", "error": "Disk full"}), "Survival"),
            "Import failed: Disk full"
        );
        assert_eq!(
            finished_line(
                &json!({"state": "error", "error": {"message": "Bad zip"}}),
                "Survival"
            ),
            "Import failed: Bad zip"
        );
        assert_eq!(
            finished_line(&json!({"state": "cancelled"}), "S"),
            "Import cancelled."
        );
    }

    #[test]
    fn progress_line_adds_percentage() {
        assert_eq!(
            progress_line(&json!({"message": "Copying mods", "progress": 0.426}), "S"),
            "Copying mods (43%)"
        );
        assert_eq!(progress_line(&json!({"message": " "}), "S"), "Importing S…");
    }
}
