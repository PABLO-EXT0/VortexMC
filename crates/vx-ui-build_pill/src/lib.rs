//! The build pill: a line at the top of every page for a Horizon mod build, and for Horizon's own prepare, install
//! and update tasks, so the player sees the progress after leaving the instance page. [`Tracker`] turns task events
//! into what the pill shows and is pure; [`attach`] wires it to the bridge and to the `BuildPill` global.

use serde_json::Value;
use slint::ComponentHandle;
use std::cell::RefCell;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use vx_ui_bridge::Bridge;
use vx_ui_core::upgrade_in_event_loop;
use vx_ui_slint::{AppWindow, BuildPill, HomeState, Nav};

/// Plays a finished build: the play flow of the host, given the notice line it shows. Passed in by the host.
pub type Play = fn(&AppWindow, &Bridge, &str, fn(&AppWindow, String));

/// The native mod build: its task carries the instance it builds.
const MOD_TASK: &str = "Preparing the modded game";
/// The task that moves an instance to another build. It names its instance and the build, but the pill cannot
/// play anything for it.
const SWITCH_TASK: &str = "Switching Horizon build";
/// Horizon's own tasks: they have no instance, so the pill cannot play anything.
const HORIZON_TASKS: [&str; 4] = [
    "Preparing Horizon",
    "Installing Horizon",
    "Updating Horizon",
    SWITCH_TASK,
];
/// A finished Horizon task leaves the pill on its own after this long.
const HORIZON_DONE_SECS: u64 = 8;
/// The elapsed time joins the detail once a build has run this long.
const ELAPSED_FROM_SECS: f64 = 60.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Mod,
    Horizon,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Running,
    Done,
    Error,
}

/// What the pill shows. `progress` is -1 when the task does not report how far it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub task: String,
    pub phase: Phase,
    pub instance_id: String,
    pub title: String,
    pub detail: String,
    pub progress: f32,
    pub playable: bool,
    /// A finished Horizon task, which hides itself after [`HORIZON_DONE_SECS`].
    pub expires: bool,
}

impl Shown {
    pub fn state(&self) -> &'static str {
        match self.phase {
            Phase::Running => "running",
            Phase::Done => "done",
            Phase::Error => "error",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    Keep,
    Hide,
    Show(Shown),
}

/// The task the pill follows.
#[derive(Clone, Debug)]
struct Entry {
    id: String,
    name: String,
    kind: Kind,
    instance_id: String,
    instance_name: String,
    /// The title of the build a switch moves to (its id when it has no title).
    build: String,
    started: f64,
    phase: Phase,
    /// The highest progress seen since the last report without one.
    progress: Option<f64>,
    message: String,
    error: String,
}

impl Entry {
    fn new(kind: Kind, ev: &Value, now: f64) -> Self {
        Self {
            id: text(&ev["id"]),
            name: text(&ev["name"]),
            kind,
            instance_id: String::new(),
            instance_name: String::new(),
            build: String::new(),
            started: ev["started"].as_f64().unwrap_or(now),
            phase: Phase::Running,
            progress: None,
            message: String::new(),
            error: String::new(),
        }
    }

    /// The instance rides on the event's `public` data; it may only arrive with the last event.
    fn adopt_instance(&mut self, ev: &Value) {
        let id = text(&ev["public"]["instance_id"]);
        if !id.is_empty() {
            self.instance_id = id;
        }
        let name = text(&ev["public"]["instance_name"]);
        if !name.is_empty() {
            self.instance_name = name;
        }
        let build = text(&ev["public"]["build_title"]);
        if !build.is_empty() {
            self.build = build;
        }
    }
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or("").trim().to_owned()
}

/// A task error is a plain string, or an object with a message.
fn error_text(v: &Value) -> String {
    v.as_str()
        .or_else(|| v["message"].as_str())
        .unwrap_or("")
        .trim()
        .to_owned()
}

fn kind_of(name: &str) -> Option<Kind> {
    if name == MOD_TASK {
        Some(Kind::Mod)
    } else if HORIZON_TASKS.contains(&name) {
        Some(Kind::Horizon)
    } else {
        None
    }
}

/// The detail while running: the task's message, then the minutes once it has run a while.
fn running_detail(e: &Entry, now: f64) -> String {
    let mut parts = Vec::new();
    if !e.message.is_empty() {
        parts.push(e.message.clone());
    }
    let elapsed = now - e.started;
    if elapsed > ELAPSED_FROM_SECS {
        parts.push(format!("{} min", (elapsed / 60.0) as u64));
    }
    parts.join(", ")
}

fn view(e: &Entry, now: f64) -> Shown {
    let mod_build = e.kind == Kind::Mod;
    let switch = e.name == SWITCH_TASK;
    let named = (!e.instance_name.is_empty()).then_some(e.instance_name.as_str());
    let (title, detail) = match (e.phase, mod_build, switch) {
        (Phase::Running, true, _) => (
            named.map_or("Building your game".to_owned(), |n| format!("Building {n}")),
            running_detail(e, now),
        ),
        (Phase::Running, false, true) => (
            named.map_or("Switching to another build".to_owned(), |n| {
                format!("Switching {n} to another build")
            }),
            running_detail(e, now),
        ),
        (Phase::Running, false, false) => (e.name.clone(), running_detail(e, now)),
        (Phase::Done, true, _) => (
            named.map_or("Your game is ready".to_owned(), |n| format!("{n} is ready")),
            "The build is finished. You can play now.".to_owned(),
        ),
        (Phase::Done, false, true) => (
            named.map_or("Build switched".to_owned(), |n| {
                format!("{n} switched builds")
            }),
            if e.build.is_empty() {
                String::new()
            } else {
                format!("It now uses {}.", e.build)
            },
        ),
        (Phase::Done, false, false) => ("Horizon is ready".to_owned(), String::new()),
        (Phase::Error, true, _) => (
            named.map_or("Your game did not build".to_owned(), |n| {
                format!("{n} did not build")
            }),
            e.error.clone(),
        ),
        (Phase::Error, false, true) => (
            named.map_or("The build was not switched".to_owned(), |n| {
                format!("{n} did not switch builds")
            }),
            e.error.clone(),
        ),
        (Phase::Error, false, false) => ("Horizon was not prepared".to_owned(), e.error.clone()),
    };
    Shown {
        task: e.id.clone(),
        phase: e.phase,
        instance_id: e.instance_id.clone(),
        title,
        detail,
        progress: match (e.phase, e.progress) {
            (Phase::Running, Some(p)) => p as f32,
            _ => -1.0,
        },
        playable: e.phase == Phase::Done && mod_build && !e.instance_id.is_empty(),
        expires: e.phase == Phase::Done && !mod_build,
    }
}

/// Follows one build task at a time: the one on screen.
#[derive(Default)]
pub struct Tracker {
    current: Option<Entry>,
}

impl Tracker {
    /// One `task` event at `now` (epoch seconds). Sub-steps carry the task's id, so they update the same build.
    pub fn task(&mut self, ev: &Value, now: f64) -> Change {
        let Some(kind) = kind_of(ev["name"].as_str().unwrap_or("")) else {
            return Change::Keep;
        };
        let id = text(&ev["id"]);
        match ev["state"].as_str().unwrap_or("") {
            "running" => self.running(kind, &id, ev, now),
            "done" => self.ended(&id, Phase::Done, ev, now),
            "error" => self.ended(&id, Phase::Error, ev, now),
            "cancelled" if self.is_current(&id) => self.clear_shown(),
            _ => Change::Keep,
        }
    }

    /// The tasks `list_tasks` answers with, oldest first; the last one that matters is shown.
    pub fn seed(&mut self, list: &Value, now: f64) -> Change {
        let mut last = Change::Keep;
        for t in list.as_array().into_iter().flatten() {
            match self.task(t, now) {
                Change::Keep => {}
                change => last = change,
            }
        }
        last
    }

    /// A game started for an instance: its finished build is no longer news.
    pub fn game(&mut self, ev: &Value) -> Change {
        let started = matches!(ev["state"].as_str(), Some("preparing" | "running"));
        let instance = text(&ev["instance_id"]);
        let hit = started
            && !instance.is_empty()
            && self.current.as_ref().is_some_and(|e| {
                e.phase == Phase::Done && e.kind == Kind::Mod && e.instance_id == instance
            });
        if hit {
            self.clear_shown()
        } else {
            Change::Keep
        }
    }

    /// The pill's close button or a timeout: only the finished Horizon task `task` goes.
    pub fn dismiss(&mut self, task: &str) -> Change {
        let hit = self
            .current
            .as_ref()
            .is_some_and(|e| e.id == task && e.phase != Phase::Running);
        if hit {
            self.clear_shown()
        } else {
            Change::Keep
        }
    }

    /// Forgets the shown task (the pill was dismissed, or Play took over).
    pub fn clear(&mut self) {
        self.current = None;
    }

    fn clear_shown(&mut self) -> Change {
        self.current = None;
        Change::Hide
    }

    fn is_current(&self, id: &str) -> bool {
        self.current.as_ref().is_some_and(|e| e.id == id)
    }

    /// A running task takes the pill when it is the same one, when nothing is shown, or when the shown task has
    /// ended. A mod build beats Horizon's own task; the other way round, the shown build stays.
    fn running(&mut self, kind: Kind, id: &str, ev: &Value, now: f64) -> Change {
        if !self.is_current(id) {
            let wins = match &self.current {
                None => true,
                Some(c) if c.phase != Phase::Running => true,
                Some(c) => kind == Kind::Mod && c.kind == Kind::Horizon,
            };
            if !wins {
                return Change::Keep;
            }
            self.current = Some(Entry::new(kind, ev, now));
        }
        let Some(e) = self.current.as_mut() else {
            return Change::Keep;
        };
        e.phase = Phase::Running;
        e.adopt_instance(ev);
        e.message = text(&ev["message"]);
        // Progress only moves forward; a report without progress makes it unknown again.
        e.progress = ev["progress"].as_f64().map(|p| {
            let p = p.clamp(0.0, 1.0);
            e.progress.map_or(p, |high| high.max(p))
        });
        Change::Show(view(e, now))
    }

    /// A finished task: only the one on screen changes.
    fn ended(&mut self, id: &str, phase: Phase, ev: &Value, now: f64) -> Change {
        if !self.is_current(id) {
            return Change::Keep;
        }
        let Some(e) = self.current.as_mut() else {
            return Change::Keep;
        };
        e.adopt_instance(ev);
        e.phase = phase;
        e.error = error_text(&ev["error"]);
        Change::Show(view(e, now))
    }
}

thread_local! {
    static TRACKER: RefCell<Tracker> = RefCell::new(Tracker::default());
}

fn with<R>(f: impl FnOnce(&mut Tracker) -> R) -> R {
    TRACKER.with(|t| f(&mut t.borrow_mut()))
}

fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

fn apply(ui: &AppWindow, change: Change) {
    let pill = ui.global::<BuildPill>();
    match change {
        Change::Keep => {}
        Change::Hide => pill.set_state("".into()),
        Change::Show(shown) => {
            pill.set_state(shown.state().into());
            pill.set_instance_id(shown.instance_id.as_str().into());
            pill.set_title(shown.title.as_str().into());
            pill.set_detail(shown.detail.as_str().into());
            pill.set_progress(shown.progress);
            pill.set_playable(shown.playable);
            if shown.expires {
                let (w, task) = (ui.as_weak(), shown.task);
                slint::Timer::single_shot(Duration::from_secs(HORIZON_DONE_SECS), move || {
                    let change = with(|t| t.dismiss(&task));
                    if let Some(ui) = w.upgrade() {
                        apply(&ui, change);
                    }
                });
            }
        }
    }
}

fn hide(ui: &AppWindow) {
    with(|t| t.clear());
    ui.global::<BuildPill>().set_state("".into());
}

fn pill_notice(ui: &AppWindow, message: String) {
    ui.global::<HomeState>().set_notice_text(message.into());
}

fn on_play(ui: &AppWindow, bridge: &Bridge, play: Play) {
    let id = ui.global::<BuildPill>().get_instance_id().to_string();
    hide(ui);
    if !id.is_empty() {
        play(ui, bridge, &id, pill_notice);
    }
}

/// Opens the built instance's content, or Horizon for Horizon's own tasks. A finished pill leaves once opened.
fn on_open(ui: &AppWindow) {
    let pill = ui.global::<BuildPill>();
    let id = pill.get_instance_id().to_string();
    let finished = pill.get_state().as_str() != "running";
    let nav = ui.global::<Nav>();
    if id.is_empty() {
        nav.invoke_go("horizon".into());
    } else {
        nav.invoke_open_instance(id.as_str().into(), "content".into());
    }
    if finished {
        hide(ui);
    }
}

/// Wires the pill's callbacks and the `task`, `game` and `list_tasks` feeds. Call once, before the window shows.
pub fn attach(ui: &AppWindow, bridge: &Bridge, play: Play) {
    let pill = ui.global::<BuildPill>();
    let (w, b) = (ui.as_weak(), bridge.clone());
    pill.on_play(move || {
        if let Some(ui) = w.upgrade() {
            on_play(&ui, &b, play);
        }
    });
    let w = ui.as_weak();
    pill.on_open(move || {
        if let Some(ui) = w.upgrade() {
            on_open(&ui);
        }
    });
    let w = ui.as_weak();
    pill.on_dismiss(move || {
        if let Some(ui) = w.upgrade() {
            hide(&ui);
        }
    });
    // The subscriptions live as long as the app (the host keeps the bridge).
    let w = ui.as_weak();
    let _ = bridge.on("task", move |ev| {
        let (w, ev) = (w.clone(), ev.clone());
        upgrade_in_event_loop(w, move |ui| apply(&ui, with(|t| t.task(&ev, now()))));
    });
    let w = ui.as_weak();
    let _ = bridge.on("game", move |ev| {
        let (w, ev) = (w.clone(), ev.clone());
        upgrade_in_event_loop(w, move |ui| apply(&ui, with(|t| t.game(&ev))));
    });
    let w = ui.as_weak();
    bridge.spawn("list_tasks", vec![], move |result| {
        if let Ok(list) = result {
            upgrade_in_event_loop(w, move |ui| apply(&ui, with(|t| t.seed(&list, now()))));
        }
    });
}

#[cfg(test)]
mod tests;
