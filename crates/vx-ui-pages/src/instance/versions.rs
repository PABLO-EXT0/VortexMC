//! Change version for an installed mod: the picker of its builds, and the confirmation a switch with warnings asks for.
//! The picker's state lives on the UI thread; bridge calls run on workers and report back through the event loop.
use super::{open_instance_id, show_live};
use crate::model;
use serde_json::Value;
use slint::ComponentHandle;
use std::cell::RefCell;
use std::time::Duration;
use vx_ui_bridge::{ApiError, Bridge};
use vx_ui_core::upgrade_in_event_loop;
use vx_ui_instance::{
    can_change_version, confirm_problems, fit_note, list_versions_call, switch_version_call,
    version_rows, ContentItem, InstanceViewModel,
};
use vx_ui_slint::{AppWindow, InstanceState};

/// The confirmation lists this many problems; the rest are counted.
const PROBLEMS_SHOWN: usize = 5;

/// The open instance's mods and its Minecraft version and loader, as the page last showed them.
#[derive(Default)]
struct Shown {
    mods: Vec<ContentItem>,
    mc: String,
    loader: String,
}

/// The picker of one mod. `list` is None while the builds load.
struct Picker {
    instance_id: String,
    path: String,
    title: String,
    installed_version: String,
    installed_id: String,
    mc: String,
    loader: String,
    list: Option<Value>,
    error: String,
    show_incompatible: bool,
    /// A switch that needs confirmation: the build's id and name.
    pending: Option<(String, String)>,
}

thread_local! {
    static SHOWN: RefCell<Shown> = RefCell::new(Shown::default());
    static PICKER: RefCell<Option<Picker>> = const { RefCell::new(None) };
}

/// Called whenever the instance page shows a model, so a row's Change version finds its mod.
pub(super) fn remember(m: &InstanceViewModel) {
    SHOWN.with(|s| {
        *s.borrow_mut() = Shown {
            mods: m.mods.clone(),
            mc: m.minecraft_version.clone(),
            loader: m.loader_id.clone(),
        }
    });
}

/// Opens the picker for the mod at `path` and loads its builds.
fn open(ui: &AppWindow, bridge: &Bridge, path: &str) {
    let found = SHOWN.with(|s| {
        let s = s.borrow();
        s.mods
            .iter()
            .find(|m| m.file == path && can_change_version(m))
            .map(|m| (m.clone(), s.mc.clone(), s.loader.clone()))
    });
    let Some((item, mc, loader)) = found else {
        return;
    };
    let (source, project) = (item.source.clone(), item.project_id.clone());
    let picker = Picker {
        instance_id: open_instance_id(ui),
        path: path.to_owned(),
        title: item.name,
        installed_version: item.version,
        installed_id: item.version_id,
        mc: mc.clone(),
        loader: loader.clone(),
        list: None,
        error: String::new(),
        show_incompatible: false,
        pending: None,
    };
    PICKER.with(|p| *p.borrow_mut() = Some(picker));
    render(ui);
    let (method, args) = list_versions_call(&source, &project, &mc, &loader);
    let (w, path) = (ui.as_weak(), path.to_owned());
    bridge.spawn(method, args, move |result| {
        upgrade_in_event_loop(w, move |ui| list_done(&ui, &path, result));
    });
}

fn list_done(ui: &AppWindow, path: &str, result: Result<Value, ApiError>) {
    PICKER.with(|p| {
        if let Some(p) = p.borrow_mut().as_mut().filter(|p| p.path == path) {
            match result {
                Ok(list) => p.list = Some(list),
                Err(e) => p.error = e.message,
            }
        }
    });
    render(ui);
}

/// Shows the picker's current state. Hides it when nothing is open.
fn render(ui: &AppWindow) {
    let s = ui.global::<InstanceState>();
    PICKER.with(|p| {
        let p = p.borrow();
        let Some(p) = p.as_ref() else {
            s.set_versions_open(false);
            return;
        };
        let rows = p
            .list
            .as_ref()
            .map(|l| version_rows(l, &p.installed_id, &p.mc, &p.loader, p.show_incompatible))
            .unwrap_or_default();
        s.set_versions_open(true);
        s.set_versions_title(p.title.as_str().into());
        s.set_versions_subtitle(
            if p.installed_version.is_empty() {
                String::new()
            } else {
                format!("Installed   /   v{}", p.installed_version)
            }
            .into(),
        );
        s.set_versions_note(
            p.list
                .as_ref()
                .map(|l| fit_note(l, &p.loader, &p.mc))
                .unwrap_or_default()
                .into(),
        );
        s.set_versions_error(p.error.as_str().into());
        s.set_versions_loading(p.list.is_none() && p.error.is_empty());
        s.set_versions_show_incompatible(p.show_incompatible);
        s.set_versions_ids(model(rows.iter().map(|r| r.id.as_str().into()).collect()));
        s.set_versions_names(model(rows.iter().map(|r| r.name.as_str().into()).collect()));
        s.set_versions_dates(model(rows.iter().map(|r| r.date.as_str().into()).collect()));
        s.set_versions_channels(model(
            rows.iter().map(|r| r.channel.as_str().into()).collect(),
        ));
        s.set_versions_reasons(model(
            rows.iter().map(|r| r.reason.as_str().into()).collect(),
        ));
        s.set_versions_installed(model(rows.iter().map(|r| r.installed).collect()));
    });
}

/// Picking a build: ask the switch without force. Its warnings come back as the confirmation request.
fn pick(ui: &AppWindow, bridge: &Bridge, version_id: &str) {
    let name = PICKER.with(|p| {
        let p = p.borrow();
        let p = p.as_ref()?;
        let list = p.list.as_ref()?;
        list.as_array()?
            .iter()
            .find(|b| b["id"].as_str() == Some(version_id))
            .map(|b| {
                [b["name"].as_str(), b["number"].as_str()]
                    .into_iter()
                    .flatten()
                    .find(|n| !n.is_empty())
                    .unwrap_or(version_id)
                    .to_owned()
            })
    });
    let Some(name) = name else { return };
    start_switch(ui, bridge, version_id, &name, false);
}

fn start_switch(ui: &AppWindow, bridge: &Bridge, version_id: &str, name: &str, force: bool) {
    let target = PICKER.with(|p| {
        p.borrow()
            .as_ref()
            .map(|p| (p.instance_id.clone(), p.path.clone()))
    });
    let Some((instance_id, path)) = target else {
        return;
    };
    let (method, args) = switch_version_call(&instance_id, &path, version_id, force);
    let (w, b) = (ui.as_weak(), bridge.clone());
    let (vid, name) = (version_id.to_owned(), name.to_owned());
    bridge.spawn(method, args, move |result| {
        upgrade_in_event_loop(w, move |ui| switch_done(&ui, &b, &vid, &name, result));
    });
}

fn switch_done(
    ui: &AppWindow,
    bridge: &Bridge,
    version_id: &str,
    name: &str,
    result: Result<Value, ApiError>,
) {
    match result {
        Ok(task) => {
            // The switch runs as a task on the instance: the picker closes and the task's end refreshes the list.
            PICKER.with(|p| *p.borrow_mut() = None);
            ui.global::<InstanceState>()
                .set_operation_state("switching".into());
            render(ui);
            watch(
                ui.as_weak(),
                bridge,
                task["id"].as_str().unwrap_or("").to_owned(),
            );
        }
        Err(e) => match confirm_problems(&e) {
            Some(problems) => ask_confirm(ui, version_id, name, &problems),
            None => {
                PICKER.with(|p| {
                    if let Some(p) = p.borrow_mut().as_mut() {
                        p.error = e.message;
                    }
                });
                render(ui);
            }
        },
    }
}

/// The confirmation for a switch with warnings: the problems, and "Switch anyway" to force it.
fn ask_confirm(ui: &AppWindow, version_id: &str, name: &str, problems: &[String]) {
    PICKER.with(|p| {
        if let Some(p) = p.borrow_mut().as_mut() {
            p.pending = Some((version_id.to_owned(), name.to_owned()));
        }
    });
    let s = ui.global::<InstanceState>();
    s.set_confirm_title(format!("Switch to {name}?").into());
    let mut lines: Vec<String> = problems.iter().take(PROBLEMS_SHOWN).cloned().collect();
    if problems.len() > PROBLEMS_SHOWN {
        lines.push(format!("and {} more", problems.len() - PROBLEMS_SHOWN));
    }
    s.set_confirm_problems(model(lines.iter().map(|l| l.as_str().into()).collect()));
    s.set_confirm_open(true);
    render(ui);
}

/// Follows the switch task until it ends. A finished switch reloads the mod list; a failed one shows its message.
fn watch(w: slint::Weak<AppWindow>, bridge: &Bridge, task_id: String) {
    let b = bridge.clone();
    std::thread::Builder::new()
        .name("vx-version-switch".into())
        .spawn(move || loop {
            std::thread::sleep(Duration::from_millis(400));
            let Ok(tasks) = b.call("list_tasks", vec![]) else {
                break;
            };
            let Some(task) = tasks
                .as_array()
                .into_iter()
                .flatten()
                .find(|t| t["id"].as_str() == Some(task_id.as_str()))
                .cloned()
            else {
                break;
            };
            // `finished` is a timestamp once the task has stopped, and null while it runs.
            if task["finished"].is_number() {
                let state = task["state"].as_str().unwrap_or("").to_owned();
                let error = task["error"].as_str().unwrap_or("").to_owned();
                upgrade_in_event_loop(w, move |ui| switch_finished(&ui, &b, &state, &error));
                break;
            }
        })
        .ok();
}

fn switch_finished(ui: &AppWindow, bridge: &Bridge, state: &str, error: &str) {
    let s = ui.global::<InstanceState>();
    s.set_operation_state("".into());
    match state {
        "done" => show_live(ui, bridge),
        "error" => s.set_save_error(error.into()),
        _ => {}
    }
}

fn close(ui: &AppWindow) {
    PICKER.with(|p| *p.borrow_mut() = None);
    render(ui);
}

pub fn attach(ui: &AppWindow, bridge: &Bridge) {
    let s = ui.global::<InstanceState>();
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_open_versions(move |path| {
        if let Some(ui) = w.upgrade() {
            open(&ui, &b, &path);
        }
    });
    let w = ui.as_weak();
    s.on_close_versions(move || {
        if let Some(ui) = w.upgrade() {
            close(&ui);
        }
    });
    let w = ui.as_weak();
    s.on_toggle_incompatible(move || {
        if let Some(ui) = w.upgrade() {
            PICKER.with(|p| {
                if let Some(p) = p.borrow_mut().as_mut() {
                    p.show_incompatible = !p.show_incompatible;
                }
            });
            render(&ui);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_pick_version(move |id| {
        if let Some(ui) = w.upgrade() {
            pick(&ui, &b, &id);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_confirm_switch(move || {
        if let Some(ui) = w.upgrade() {
            let pending = PICKER.with(|p| p.borrow_mut().as_mut().and_then(|p| p.pending.take()));
            ui.global::<InstanceState>().set_confirm_open(false);
            if let Some((id, name)) = pending {
                start_switch(&ui, &b, &id, &name, true);
            }
        }
    });
    let w = ui.as_weak();
    s.on_cancel_switch(move || {
        if let Some(ui) = w.upgrade() {
            PICKER.with(|p| {
                if let Some(p) = p.borrow_mut().as_mut() {
                    p.pending = None;
                }
            });
            ui.global::<InstanceState>().set_confirm_open(false);
            render(&ui);
        }
    });
}
