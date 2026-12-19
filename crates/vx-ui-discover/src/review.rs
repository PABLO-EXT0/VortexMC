//! Modpack review dialog. A pack that ships files VortexMC cannot download, or programs and scripts, is not installed
//! until the person confirms each thing it needs (the opt-ins). This module holds the dialog's data and its rules;
//! `controller.rs` shows it and runs the install.
use crate::bridge::spawn_install_handle;
use crate::controller;
use crate::spawn_instances;
use serde_json::{json, Value};
use slint::ComponentHandle;
use std::sync::Mutex;
use vx_ui_bridge::{ApiError, Bridge};
use vx_ui_slint::{AppWindow, DiscoverState};

/// How many file or program names the dialog lists before "and N more".
pub const MAX_LISTED: usize = 8;
/// The screenshot tour state that opens the dialog with dummy data.
pub const TOUR_STATE: &str = "55-discover-modpack-review";

/// What the dialog shows for one pending pack. `skipped_total` and `programs_total` are the full counts; the lists
/// hold at most `MAX_LISTED` names.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct ReviewDialog {
    pub handle: String,
    pub pack_name: String,
    pub skipped: Vec<String>,
    pub skipped_total: usize,
    pub programs: Vec<String>,
    pub programs_total: usize,
}

/// The person's ticked opt-in boxes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ticks {
    pub skipped: bool,
    pub programs: bool,
}

impl ReviewDialog {
    /// Reads a `review_modpack` result (see `vx-content` `review`): its name, `skipped` file entries and the
    /// `programs` list with its full `program_count`.
    pub fn from_review(handle: &str, review: &Value) -> Self {
        let skipped: Vec<String> = review["skipped"]
            .as_array()
            .into_iter()
            .flatten()
            .map(skipped_name)
            .collect();
        let programs: Vec<String> = review["programs"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|p| p.as_str().unwrap_or("(unnamed program)").to_string())
            .collect();
        let programs_total = review["program_count"]
            .as_u64()
            .map_or(programs.len(), |n| n as usize)
            .max(programs.len());
        let pack_name = [&review["name"], &review["source_name"]]
            .into_iter()
            .find_map(|v| v.as_str().filter(|s| !s.is_empty()))
            .unwrap_or("This modpack")
            .to_string();
        Self {
            handle: handle.to_string(),
            pack_name,
            skipped_total: skipped.len(),
            skipped,
            programs,
            programs_total,
        }
    }

    pub fn needs_skipped(&self) -> bool {
        self.skipped_total > 0
    }

    pub fn needs_programs(&self) -> bool {
        self.programs_total > 0
    }

    /// The skipped names as shown: at most `MAX_LISTED`.
    pub fn skipped_lines(&self) -> Vec<String> {
        listed(&self.skipped)
    }

    /// The program names as shown: at most `MAX_LISTED`.
    pub fn program_lines(&self) -> Vec<String> {
        listed(&self.programs)
    }
}

/// A file or program name in a skipped entry (an object with a `title`, or a plain string).
fn skipped_name(item: &Value) -> String {
    item.as_str()
        .or_else(|| item["title"].as_str())
        .or_else(|| item["path"].as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("(unnamed file)")
        .to_string()
}

fn listed(names: &[String]) -> Vec<String> {
    names.iter().take(MAX_LISTED).cloned().collect()
}

/// "and N more" for the names a list leaves out, or "" when the list shows all of them.
pub fn more_text(shown: usize, total: usize) -> String {
    if total > shown {
        format!("and {} more", total - shown)
    } else {
        String::new()
    }
}

/// True when Install may run: every opt-in the pack needs is ticked. A box that is not shown does not block.
pub fn can_install(d: &ReviewDialog, t: Ticks) -> bool {
    (!d.needs_skipped() || t.skipped) && (!d.needs_programs() || t.programs)
}

/// The `(accept_skipped, accept_programs)` flags for `install_modpack`. Each is true only when its box is shown
/// and ticked.
pub fn accept_flags(d: &ReviewDialog, t: Ticks) -> (bool, bool) {
    (
        d.needs_skipped() && t.skipped,
        d.needs_programs() && t.programs,
    )
}

/// The pack waiting on the person's answer: the Discover card it belongs to, and its dialog data.
struct Pending {
    card: String,
    dialog: ReviewDialog,
}

static PENDING: Mutex<Option<Pending>> = Mutex::new(None);

/// Opens the dialog for a card whose install returned `needs_review`. `details` is `{"handle", "review"}`.
pub fn open(ui: &AppWindow, card: &str, details: &Value) {
    let dialog =
        ReviewDialog::from_review(details["handle"].as_str().unwrap_or(""), &details["review"]);
    show(ui, &dialog);
    if let Ok(mut pending) = PENDING.lock() {
        *pending = Some(Pending {
            card: card.to_string(),
            dialog,
        });
    }
}

/// Fills the dialog's properties and shows it. Used by `open` and by the screenshot tour.
pub fn show(ui: &AppWindow, d: &ReviewDialog) {
    let s = ui.global::<DiscoverState>();
    s.set_review_pack_name(d.pack_name.as_str().into());
    s.set_review_needs_skipped(d.needs_skipped());
    s.set_review_skipped(strings(d.skipped_lines()));
    s.set_review_skipped_more(more_text(d.skipped_lines().len(), d.skipped_total).into());
    s.set_review_needs_programs(d.needs_programs());
    s.set_review_programs(strings(d.program_lines()));
    s.set_review_programs_more(more_text(d.program_lines().len(), d.programs_total).into());
    s.set_review_open(true);
}

/// Wires the dialog's Install and Cancel callbacks. Install runs the install from the handle with the ticked flags;
/// Cancel, the × and Escape discard the download.
pub fn attach(ui: &AppWindow, bridge: &Bridge) {
    let (b, w) = (bridge.clone(), ui.as_weak());
    ui.global::<DiscoverState>()
        .on_review_install(move |skipped, programs| {
            let Some(ui) = w.upgrade() else { return };
            confirm(&ui, &b, Ticks { skipped, programs });
        });

    let (b, w) = (bridge.clone(), ui.as_weak());
    ui.global::<DiscoverState>().on_review_cancelled(move || {
        let Some(ui) = w.upgrade() else { return };
        cancel(&ui, &b);
    });
}

fn confirm(ui: &AppWindow, bridge: &Bridge, ticks: Ticks) {
    let Ok(mut pending) = PENDING.lock() else {
        return;
    };
    let Some(p) = pending.as_ref() else {
        ui.global::<DiscoverState>().set_review_open(false);
        return;
    };
    if !can_install(&p.dialog, ticks) {
        return;
    }
    let Some(p) = pending.take() else { return };
    drop(pending);
    let accept = accept_flags(&p.dialog, ticks);
    ui.global::<DiscoverState>().set_review_open(false);
    begin_review_install(ui, &p.card);
    let refresh = bridge.clone();
    let card = p.card.clone();
    spawn_install_handle(
        bridge,
        ui.as_weak(),
        p.dialog.handle.clone(),
        accept,
        move |ui, result| finish_install(&ui, &refresh, &card, true, result),
    );
}

fn cancel(ui: &AppWindow, bridge: &Bridge) {
    let taken = PENDING.lock().ok().and_then(|mut p| p.take());
    ui.global::<DiscoverState>().set_review_open(false);
    if let Some(p) = taken {
        // The download is discarded; a failure here only leaves a file the backend clears later.
        bridge.spawn("discard_modpack", vec![json!(p.dialog.handle)], |_| {});
    }
}

/// Marks a card as installing while its reviewed install runs (see `review.rs`).
pub(crate) fn begin_review_install(ui: &AppWindow, id: &str) {
    controller::with(|c| c.vm.begin_install(id));
    controller::push(ui);
}

/// The end of an install for card `owned`: the card's state and error, the installed list, and the instance picker
/// when a modpack made a new instance. Shared by a direct install and a reviewed one.
pub(crate) fn finish_install(
    ui: &AppWindow,
    refresh: &Bridge,
    owned: &str,
    modpack: bool,
    result: Result<serde_json::Value, ApiError>,
) {
    let created = result.is_ok() && modpack;
    let installed_ok = result.is_ok();
    let instance_name = controller::with(|c| c.vm.instance_name.clone());
    let message = result.as_ref().err().map(|e| {
        if e.code == "already_installed" {
            format!("Already installed in {instance_name}")
        } else {
            e.to_string()
        }
    });
    controller::with(|c| {
        if !installed_ok {
            c.failed_id = owned.to_string();
        }
        c.vm.finish_install(owned, installed_ok, message);
    });
    controller::push(ui);
    if installed_ok && !created {
        controller::refresh_installed(ui, refresh);
    }
    if created {
        // A modpack made a new instance: the pickers must list it.
        spawn_instances(refresh, ui.as_weak(), |ui, result| {
            if let Ok(list) = result {
                controller::apply_instances(&ui, list);
            }
        });
    }
}

fn strings(items: Vec<String>) -> slint::ModelRc<slint::SharedString> {
    slint::ModelRc::new(slint::VecModel::from(
        items
            .into_iter()
            .map(slint::SharedString::from)
            .collect::<Vec<_>>(),
    ))
}

/// Dummy data for the screenshot tour: three skipped files and two programs.
pub fn sample_dialog() -> ReviewDialog {
    ReviewDialog {
        handle: "tour".into(),
        pack_name: "Better Adventures".into(),
        skipped: vec![
            "jei-runtime-15.3.0.27.jar".into(),
            "journeymap-1.21-5.9.7.jar".into(),
            "worldedit-mod-7.3.0.jar".into(),
        ],
        skipped_total: 3,
        programs: vec!["tools/setup.exe".into(), "scripts/launch.bat".into()],
        programs_total: 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dialog(skipped: usize, programs: usize) -> ReviewDialog {
        ReviewDialog {
            skipped: (0..skipped).map(|i| format!("f{i}.jar")).collect(),
            skipped_total: skipped,
            programs: (0..programs).map(|i| format!("p{i}.exe")).collect(),
            programs_total: programs,
            ..ReviewDialog::default()
        }
    }

    #[test]
    fn flags_are_true_only_when_the_box_is_shown_and_ticked() {
        let both = dialog(2, 1);
        assert_eq!(
            accept_flags(
                &both,
                Ticks {
                    skipped: true,
                    programs: false
                }
            ),
            (true, false)
        );
        assert_eq!(
            accept_flags(
                &both,
                Ticks {
                    skipped: false,
                    programs: true
                }
            ),
            (false, true)
        );
        assert_eq!(
            accept_flags(
                &both,
                Ticks {
                    skipped: true,
                    programs: true
                }
            ),
            (true, true)
        );
        // Nothing shown: a tick cannot turn a flag on.
        let none = dialog(0, 0);
        assert_eq!(
            accept_flags(
                &none,
                Ticks {
                    skipped: true,
                    programs: true
                }
            ),
            (false, false)
        );
        let only_programs = dialog(0, 2);
        assert_eq!(
            accept_flags(
                &only_programs,
                Ticks {
                    skipped: true,
                    programs: false
                }
            ),
            (false, false)
        );
    }

    #[test]
    fn install_waits_for_every_shown_box() {
        let both = dialog(2, 1);
        assert!(!can_install(&both, Ticks::default()));
        assert!(!can_install(
            &both,
            Ticks {
                skipped: true,
                programs: false
            }
        ));
        assert!(!can_install(
            &both,
            Ticks {
                skipped: false,
                programs: true
            }
        ));
        assert!(can_install(
            &both,
            Ticks {
                skipped: true,
                programs: true
            }
        ));
        // A pack with only skipped files needs just that box.
        assert!(can_install(
            &dialog(3, 0),
            Ticks {
                skipped: true,
                programs: false
            }
        ));
        assert!(!can_install(&dialog(3, 0), Ticks::default()));
        // A clean pack never needs a box.
        assert!(can_install(&dialog(0, 0), Ticks::default()));
    }

    #[test]
    fn long_lists_show_eight_names_then_the_rest_as_a_count() {
        let d = dialog(11, 9);
        assert_eq!(d.skipped_lines().len(), MAX_LISTED);
        assert_eq!(d.program_lines().len(), MAX_LISTED);
        assert_eq!(more_text(MAX_LISTED, d.skipped_total), "and 3 more");
        assert_eq!(more_text(MAX_LISTED, d.programs_total), "and 1 more");
        assert_eq!(more_text(3, 3), "");
        assert_eq!(more_text(8, 8), "");
        assert_eq!(more_text(0, 0), "");
    }

    #[test]
    fn a_review_result_becomes_the_dialog_data() {
        let review = json!({
            "name": "Pack", "source_name": "x",
            "skipped": [{"title": "mod.jar"}, {"title": "other.jar"}],
            "programs": ["run.bat"], "program_count": 1,
        });
        let d = ReviewDialog::from_review("h1", &review);
        assert_eq!(d.handle, "h1");
        assert_eq!(d.pack_name, "Pack");
        assert_eq!(d.skipped, vec!["mod.jar", "other.jar"]);
        assert_eq!(d.skipped_total, 2);
        assert_eq!(d.programs, vec!["run.bat"]);
        assert!(!ReviewDialog::from_review("h", &json!({})).needs_skipped());
        assert_eq!(
            ReviewDialog::from_review("h", &json!({})).pack_name,
            "This modpack"
        );
    }
}
