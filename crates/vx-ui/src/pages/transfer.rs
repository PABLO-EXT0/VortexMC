//! components/transfer_sheet.js and transfer_view.js: copy or move worlds to other instances. The backend plans (sizes,
//! version marks, name clashes, free space, what blocks it) after every change; this holds only ids. The risky transfer
//! (a world from a newer version) needs the "Transfer anyway" box, and `ready()` is the gate the Start button and `run`
//! both obey.

use super::port::*;
use crate::i18n::{t, t_count, t_with};
use crate::kit::format::format_bytes;
use crate::kit::tasks::split_message;
use crate::kit::ui::BannerKind;
use crate::kit::world_row::flag_badge;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::sync::Arc;

pub const PLAN_DELAY_MS: u64 = 150;
pub const MAX_TARGETS_COPY: usize = 10;

pub fn loader_name(id: &str) -> &'static str {
    match id {
        "fabric" => "Fabric",
        "quilt" => "Quilt",
        "forge" => "Forge",
        "neoforge" => "NeoForge",
        _ => "",
    }
}

pub fn block_text(code: &str, world: &str, name: &str) -> String {
    let key = match code {
        "source_running" => "transfer.block_source_running",
        "target_running" => "transfer.block_target_running",
        "world_open" => "transfer.block_world_open",
        "links" => "transfer.block_links",
        "unreadable" => "transfer.block_unreadable",
        "no_space" => "transfer.block_no_space",
        "horizon_newer" => "transfer.block_horizon_newer",
        _ => "transfer.block_other",
    };
    t_with(key, &[("world", world), ("name", name)])
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Copy,
    Move,
}
impl Mode {
    pub fn id(self) -> &'static str {
        match self {
            Mode::Copy => "copy",
            Mode::Move => "move",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Conflict {
    Rename,
    Replace,
    Skip,
}
impl Conflict {
    pub fn id(self) -> &'static str {
        match self {
            Conflict::Rename => "rename",
            Conflict::Replace => "replace",
            Conflict::Skip => "skip",
        }
    }
}

pub struct Transfer {
    pub instance: Value,
    pub worlds: Vec<Value>,
    pub targets: Vec<Value>,
    pub names: Vec<(String, String)>,
    pub sel: BTreeSet<String>,
    pub tgt: Vec<String>,
    pub mode: Mode,
    pub conflict: Conflict,
    pub backup_first: bool,
    pub risk: bool,
    pub plan: Option<Value>,
    pub running: bool,
    seq: u64,
}

impl Transfer {
    /// `list_instances` for the targets (a failure is a toast and no sheet).
    pub fn open(
        api: &dyn Api,
        ui: &dyn Ui,
        instance: &Value,
        worlds: &[Value],
        selected: &[String],
        start_targets: &[String],
        mode: Mode,
    ) -> Option<Self> {
        let all = match api.call("list_instances", vec![]) {
            Ok(v) => arr(&v, "instances").to_vec(),
            Err(e) => {
                ui.toast(ToastKind::Error, &e.message);
                return None;
            }
        };
        let targets: Vec<Value> = all
            .iter()
            .filter(|i| s(i, "id") != s(instance, "id"))
            .cloned()
            .collect();
        let usable: Vec<Value> = worlds
            .iter()
            .filter(|w| w["damaged"] != json!(true) || selected.iter().any(|f| f == s(w, "folder")))
            .cloned()
            .collect();
        let sel: BTreeSet<String> = selected
            .iter()
            .filter(|f| usable.iter().any(|w| s(w, "folder") == f.as_str()))
            .cloned()
            .collect();
        let cap = if mode == Mode::Move {
            1
        } else {
            MAX_TARGETS_COPY
        };
        let tgt: Vec<String> = start_targets
            .iter()
            .filter(|id| targets.iter().any(|x| s(x, "id") == id.as_str()))
            .take(cap)
            .cloned()
            .collect();
        Some(Self {
            instance: instance.clone(),
            names: all
                .iter()
                .map(|i| (s(i, "id").to_string(), s(i, "name").to_string()))
                .collect(),
            worlds: usable,
            targets,
            sel,
            tgt,
            mode,
            conflict: Conflict::Rename,
            backup_first: true,
            risk: false,
            plan: None,
            running: false,
            seq: 0,
        })
    }

    pub fn name_of(&self, id: &str) -> String {
        self.names
            .iter()
            .find(|n| n.0 == id)
            .map_or(String::new(), |n| n.1.clone())
    }

    // ---- changes: each drops the plan and asks for a new one ----

    pub fn toggle_world(&mut self, folder: &str, on: bool) {
        if on {
            self.sel.insert(folder.into());
        } else {
            self.sel.remove(folder);
        }
        self.changed();
    }
    pub fn set_mode(&mut self, m: Mode) {
        self.mode = m;
        if m == Mode::Move && self.tgt.len() > 1 {
            self.tgt.truncate(1);
        }
        self.changed();
    }
    pub fn pick_target(&mut self, id: &str, on: bool) {
        if self.mode == Mode::Move {
            self.tgt.clear();
        }
        if on {
            if !self.tgt.iter().any(|t| t == id) {
                self.tgt.push(id.into());
            }
        } else {
            self.tgt.retain(|t| t != id);
        }
        self.changed();
    }
    /// A world dragged onto an instance.
    pub fn drop_world(&mut self, folder: &str, target: &str) {
        if !folder.is_empty() && self.worlds.iter().any(|w| s(w, "folder") == folder) {
            self.sel.insert(folder.into());
        }
        if self.mode == Mode::Move {
            self.tgt.clear();
        }
        if !self.tgt.iter().any(|t| t == target) {
            self.tgt.push(target.into());
        }
        self.changed();
    }
    pub fn set_conflict(&mut self, c: Conflict) {
        self.conflict = c;
    }
    pub fn set_backup(&mut self, on: bool) {
        self.backup_first = on;
    }
    pub fn set_risk(&mut self, on: bool) {
        self.risk = on;
    }

    fn changed(&mut self) {
        self.plan = None;
        self.seq += 1;
    }

    /// After `PLAN_DELAY_MS` without another change: (token, args of `plan_world_transfer`). None: nothing chosen.
    pub fn plan_request(&self) -> Option<(u64, Vec<Value>)> {
        if self.sel.is_empty() || self.tgt.is_empty() {
            return None;
        }
        Some((
            self.seq,
            vec![
                json!(s(&self.instance, "id")),
                json!(self.sel.iter().collect::<Vec<_>>()),
                json!(self.tgt),
                json!(self.mode.id()),
            ],
        ))
    }
    /// The plan arrived; an answer to an older choice is dropped. Err is the message to show in the status line.
    pub fn apply_plan(
        &mut self,
        token: u64,
        res: Result<Value, crate::bridge::ApiError>,
    ) -> Option<String> {
        if token != self.seq {
            return None;
        }
        match res {
            Ok(p) => {
                self.plan = Some(p);
                None
            }
            Err(e) => Some(e.message),
        }
    }

    // ---- the gate ----

    fn red(&self) -> bool {
        self.plan.as_ref().is_some_and(|p| {
            arr(p, "targets").iter().any(|tg| {
                tg["worlds"]
                    .as_object()
                    .is_some_and(|w| w.values().any(|r| s(r, "worst") == "red"))
            })
        })
    }
    /// The Start button may be pressed: planned, nothing blocks it, and a risky one is confirmed.
    pub fn ready(&self) -> bool {
        !self.running
            && self
                .plan
                .as_ref()
                .is_some_and(|p| arr(p, "blocked").is_empty())
            && (!self.red() || self.risk)
    }
    pub fn start_label(&self) -> String {
        t_count(
            if self.mode == Mode::Copy {
                "transfer.start_copy_n"
            } else {
                "transfer.start_move_n"
            },
            self.sel.len() as i64,
            &[],
        )
    }

    // ---- sections ----

    pub fn worlds_view(&self) -> Vec<WorldRowView> {
        let empty = vec![];
        let plan_worlds = self
            .plan
            .as_ref()
            .map_or(&empty, |p| p["worlds"].as_array().unwrap_or(&empty));
        self.worlds
            .iter()
            .map(|w| {
                let folder = s(w, "folder");
                let selected = self.sel.contains(folder);
                let mut marks: Vec<(&'static str, String)> = vec![];
                let mut conflict = false;
                if let Some(p) = &self.plan {
                    let mut seen = vec![];
                    for tg in arr(p, "targets") {
                        if let Some(r) = tg["worlds"].get(folder) {
                            conflict |= r["conflict"] == json!(true);
                            for f in arr(r, "flags") {
                                if !seen.contains(&s(f, "code")) {
                                    seen.push(s(f, "code"));
                                    marks.push(flag_badge(
                                        s(f, "code"),
                                        loader_name(s(&self.instance, "loader")),
                                    ));
                                }
                            }
                        }
                    }
                }
                let problem = plan_worlds
                    .iter()
                    .find(|x| s(x, "folder") == folder)
                    .map_or("", |x| s(x, "problem"));
                WorldRowView {
                    folder: folder.into(),
                    title: s(w, "title").into(),
                    selected,
                    marks: if selected { marks } else { vec![] },
                    name_taken: conflict && selected,
                    has_links: problem == "links",
                    open_in_game: problem == "open",
                    aria: t_with("transfer.include_title", &[("title", s(w, "title"))]),
                }
            })
            .collect()
    }

    pub fn targets_view(&self) -> Vec<TargetRowView> {
        self.targets
            .iter()
            .map(|inst| {
                let id = s(inst, "id");
                let chosen = self.tgt.iter().any(|t| t == id);
                let p = self
                    .plan
                    .as_ref()
                    .and_then(|p| arr(p, "targets").iter().find(|tg| s(tg, "id") == id));
                let facts = [
                    if s(inst, "type") == "horizon" {
                        t("transfer.horizon_engine")
                    } else {
                        String::new()
                    },
                    t_with(
                        "instance_worlds.minecraft_version",
                        &[("version", s(inst, "mc_version"))],
                    ),
                    loader_name(s(inst, "loader")).to_string(),
                ]
                .into_iter()
                .filter(|x| !x.is_empty())
                .collect::<Vec<_>>()
                .join(" · ");
                TargetRowView {
                    id: id.into(),
                    name: s(inst, "name").into(),
                    facts,
                    chosen,
                    radio: self.mode == Mode::Move,
                    blocked: if chosen {
                        p.map_or(vec![], |p| {
                            arr(p, "blocked")
                                .iter()
                                .filter_map(Value::as_str)
                                .map(|c| block_text(c, "", s(inst, "name")))
                                .collect()
                        })
                    } else {
                        vec![]
                    },
                    free: if chosen {
                        p.filter(|p| {
                            p["enough"] != json!(false) && p["need"].as_f64().unwrap_or(0.0) > 0.0
                        })
                        .map(|p| {
                            t_with(
                                "transfer.free_space",
                                &[(
                                    "free",
                                    &format_bytes(p["free"].as_f64().unwrap_or(0.0), true),
                                )],
                            )
                        })
                    } else {
                        None
                    },
                    label: t_with("transfer.target_label", &[("name", s(inst, "name"))]),
                }
            })
            .collect()
    }

    /// Conflict choice, the red / amber / blue banners, and the risk box.
    pub fn options_view(&self) -> Option<OptionsView> {
        let plan = self.plan.as_ref()?;
        let all: Vec<&Value> = arr(plan, "targets")
            .iter()
            .filter_map(|tg| tg["worlds"].as_object())
            .flat_map(|m| m.values())
            .collect();
        let flags: Vec<&Value> = all.iter().flat_map(|r| arr(r, "flags")).collect();
        let has = |c: &str| flags.iter().any(|f| s(f, "code") == c);
        let mut banners = vec![];
        let conflict = all.iter().any(|r| r["conflict"] == json!(true));
        let risk = has("newer");
        if risk {
            banners.push((
                BannerKind::Danger,
                t("transfer.red_title"),
                t("transfer.red_body"),
            ));
        }
        if flags.iter().any(|f| s(f, "level") == "amber") {
            banners.push((
                BannerKind::Warning,
                t("transfer.amber_title"),
                t("transfer.amber_body"),
            ));
        }
        if has("modded") {
            banners.push((
                BannerKind::Info,
                t("transfer.blue_title"),
                t("transfer.blue_body"),
            ));
        }
        if has("horizon_mods") {
            banners.push((
                BannerKind::Info,
                t("transfer.horizon_mods_title"),
                t("transfer.horizon_mods_body"),
            ));
        }
        (conflict || !banners.is_empty()).then(|| OptionsView {
            conflict: conflict.then(|| (t("transfer.conflict_hint"), self.conflict)),
            backup: (conflict && self.conflict == Conflict::Replace).then(|| {
                (
                    t("transfer.back_up_first"),
                    t("transfer.back_up_first_hint"),
                    self.backup_first,
                )
            }),
            banners,
            risk_box: risk.then(|| (t("transfer.transfer_anyway"), self.risk)),
        })
    }

    pub fn summary(&self) -> Summary {
        let Some(p) = &self.plan else {
            return Summary::Pick(t("transfer.pick_worlds_and_targets"));
        };
        let blocked = arr(p, "blocked");
        let mut texts: Vec<String> = vec![];
        for b in blocked {
            let x = block_text(
                s(b, "code"),
                s(b, "world"),
                &self.name_of(s(b, "instance_id")),
            );
            if !texts.contains(&x) {
                texts.push(x);
            }
        }
        Summary::Planned {
            line: t_count(
                "transfer.summary",
                arr(p, "worlds").len() as i64,
                &[
                    (
                        "size",
                        &format_bytes(p["total"].as_f64().unwrap_or(0.0), true),
                    ),
                    ("targets", &arr(p, "targets").len().to_string()),
                ],
            ),
            blocked: (!blocked.is_empty()).then(|| (t("transfer.cannot_start"), texts.join(" "))),
        }
    }

    // ---- running ----

    /// The gate and the arguments of `start_world_transfer`; the sheet is `running` from here. None: the gate is shut.
    pub fn begin_run(&mut self) -> Option<Vec<Value>> {
        if !self.ready() {
            return None;
        }
        self.running = true;
        let opts = json!({"conflict": self.conflict.id(), "backup_first": self.conflict == Conflict::Replace && self.backup_first, "accept_risk": self.risk});
        Some(vec![
            json!(s(&self.instance, "id")),
            json!(self.sel.iter().collect::<Vec<_>>()),
            json!(self.tgt),
            json!(self.mode.id()),
            opts,
        ])
    }

    /// The start was refused (the game is running...): say so, and plan again.
    pub fn failed_start(&mut self, ui: &dyn Ui, e: &crate::bridge::ApiError) {
        self.running = false;
        ui.toast(ToastKind::Error, &e.message);
        self.changed();
    }

    /// The task ended: toasts, the Undo, and what the sheet shows next.
    pub fn finish_run(
        &mut self,
        w: crate::kit::tasks::Waited,
        ui: &Arc<dyn Ui>,
        api: &Arc<dyn Api>,
        tasks: &Arc<dyn Tasks>,
    ) -> Outcome {
        self.running = false;
        let result = w.result.filter(|_| w.state == "done");
        let Some(res) = result else {
            let msg = if w.state == "cancelled" {
                t("transfer.cancelled_nothing_changed")
            } else {
                w.error
                    .clone()
                    .filter(|e| !e.is_empty())
                    .unwrap_or_else(|| t("transfer.failed"))
            };
            if w.state == "error" {
                ui.toast(
                    ToastKind::Error,
                    &w.error
                        .filter(|e| !e.is_empty())
                        .unwrap_or_else(|| t("transfer.failed")),
                );
            }
            return Outcome::Failed(msg);
        };
        let n = arr(&res, "done").len() as i64;
        let msg = t_count(
            if self.mode == Mode::Copy {
                "transfer.copied_n"
            } else {
                "transfer.moved_n"
            },
            n,
            &[],
        );
        let undo = res["undo_id"]
            .as_str()
            .filter(|u| !u.is_empty())
            .map(String::from);
        match (&undo, n > 0) {
            (Some(u), true) => {
                let (a, ui2, tk, u2) = (api.clone(), ui.clone(), tasks.clone(), u.clone());
                ui.toast_action(
                    ToastKind::Success,
                    &msg,
                    &t("common.undo"),
                    Box::new(move || {
                        undo_transfer(a.as_ref(), ui2.as_ref(), tk.as_ref(), &u2, &|| {})
                    }),
                );
            }
            (_, true) => ui.toast(ToastKind::Success, &msg),
            _ => ui.toast(ToastKind::Info, &msg),
        }
        Outcome::Done(result_view(&res, &self.names), undo)
    }

    /// Start, wait, finish in one go (headless tests and callers that may block).
    pub fn run(
        &mut self,
        api: &dyn Api,
        ui: &Arc<dyn Ui>,
        tasks: &Arc<dyn Tasks>,
        on_done: &dyn Fn(),
        api_arc: &Arc<dyn Api>,
    ) -> Option<Outcome> {
        let args = self.begin_run()?;
        let task = match api.call("start_world_transfer", args) {
            Ok(t_) => t_,
            Err(e) => {
                self.failed_start(ui.as_ref(), &e);
                return None;
            }
        };
        let w = tasks.wait(s(&task, "id"));
        on_done();
        Some(self.finish_run(w, ui, api_arc, tasks))
    }
}

/// Undo a finished transfer: `undo_world_transfer(id)` is a task; wait, toast, refresh.
pub fn undo_transfer(
    api: &dyn Api,
    ui: &dyn Ui,
    tasks: &dyn Tasks,
    undo_id: &str,
    on_done: &dyn Fn(),
) {
    match api.call("undo_world_transfer", vec![json!(undo_id)]) {
        Ok(task) => {
            let w = tasks.wait(s(&task, "id"));
            if w.state == "done" {
                ui.toast(ToastKind::Info, &t("transfer.undone"));
            } else {
                ui.toast(
                    ToastKind::Error,
                    &w.error
                        .filter(|e| !e.is_empty())
                        .unwrap_or_else(|| t("transfer.undo_failed")),
                );
            }
        }
        Err(e) => ui.toast(ToastKind::Error, &e.message),
    }
    on_done();
}

/// The running line: (step, rate) of a task message.
pub fn running_line(message: &str) -> (String, String) {
    split_message(message)
}

#[derive(Debug, Clone, PartialEq)]
pub struct WorldRowView {
    pub folder: String,
    pub title: String,
    pub selected: bool,
    pub marks: Vec<(&'static str, String)>,
    pub name_taken: bool,
    pub has_links: bool,
    pub open_in_game: bool,
    pub aria: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TargetRowView {
    pub id: String,
    pub name: String,
    pub facts: String,
    pub chosen: bool,
    pub radio: bool,
    pub blocked: Vec<String>,
    pub free: Option<String>,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OptionsView {
    pub conflict: Option<(String, Conflict)>,
    pub backup: Option<(String, String, bool)>,
    pub banners: Vec<(BannerKind, String, String)>,
    pub risk_box: Option<(String, bool)>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Summary {
    Pick(String),
    Planned {
        line: String,
        blocked: Option<(String, String)>,
    },
}

#[derive(Debug, PartialEq)]
pub enum Outcome {
    Failed(String),
    /// The result lines and the undo id.
    Done(ResultView, Option<String>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResultView {
    pub summary: String,
    pub done: Vec<String>,
    pub skipped_note: Option<String>,
    pub skipped: Vec<String>,
    pub failed: Option<(String, String)>,
}

pub fn result_view(res: &Value, names: &[(String, String)]) -> ResultView {
    let target = |r: &Value| {
        if !s(r, "target_name").is_empty() {
            s(r, "target_name").to_string()
        } else {
            names
                .iter()
                .find(|n| n.0 == s(r, "target_id"))
                .map_or(String::new(), |n| n.1.clone())
        }
    };
    let line = |r: &Value| {
        t_with(
            "transfer.result_line",
            &[("title", s(r, "title")), ("target", &target(r))],
        )
    };
    let (done, skipped, failed) = (arr(res, "done"), arr(res, "skipped"), arr(res, "failed"));
    ResultView {
        summary: t_with(
            "transfer.result_summary",
            &[
                ("done", &done.len().to_string()),
                ("skipped", &skipped.len().to_string()),
                ("failed", &failed.len().to_string()),
            ],
        ),
        done: done
            .iter()
            .map(|r| {
                if s(r, "name") != s(r, "folder") {
                    t_with(
                        "transfer.result_line_renamed",
                        &[
                            ("title", s(r, "title")),
                            ("target", s(r, "target_name")),
                            ("name", s(r, "name")),
                        ],
                    )
                } else {
                    line(r)
                }
            })
            .collect(),
        skipped_note: (!skipped.is_empty()).then(|| t("transfer.skipped_because_the_name_exists")),
        skipped: skipped.iter().map(line).collect(),
        failed: (!failed.is_empty()).then(|| {
            (
                t("transfer.some_failed"),
                failed
                    .iter()
                    .map(|r| {
                        t_with(
                            "transfer.failed_line",
                            &[("title", s(r, "title")), ("error", s(r, "error"))],
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(" "),
            )
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::port::testkit::*;

    fn world(f: &str, damaged: bool) -> Value {
        json!({"folder":f,"title":f.to_uppercase(),"damaged":damaged})
    }
    fn open(mode: Mode, sel: &[&str], tg: &[&str]) -> (Arc<FakeApi>, Arc<FakeUi>, Transfer) {
        crate::i18n::set_locale("en");
        let (api, ui) = (Arc::new(FakeApi::new()), Arc::new(FakeUi::default()));
        api.ok("list_instances", json!({"instances":[{"id":"i1","name":"Alpha","mc_version":"1.21","loader":"fabric"},{"id":"i2","name":"Beta","mc_version":"1.20","loader":""},{"id":"i3","name":"Gamma","mc_version":"1.19","loader":"forge","type":"horizon"}]}));
        let t_ = Transfer::open(
            api.as_ref(),
            ui.as_ref(),
            &json!({"id":"i1","name":"Alpha","loader":"fabric"}),
            &[world("a", false), world("b", true), world("c", false)],
            &sel.iter().map(|x| x.to_string()).collect::<Vec<_>>(),
            &tg.iter().map(|x| x.to_string()).collect::<Vec<_>>(),
            mode,
        )
        .unwrap();
        (api, ui, t_)
    }
    fn plan(extra: Value) -> Value {
        let mut p = json!({"worlds":[{"folder":"a"}],"targets":[{"id":"i2","worlds":{"a":{"flags":[],"conflict":false,"worst":""}},"blocked":[],"need":10,"free":1000,"enough":true}],"blocked":[],"total":4096});
        for (k, v) in extra.as_object().unwrap() {
            p[k] = v.clone();
        }
        p
    }

    #[test]
    fn open_filters_targets_damaged_worlds_and_caps_move() {
        let (_, _, t_) = open(Mode::Move, &["a", "b", "zz"], &["i1", "i2", "i3"]);
        assert_eq!(t_.targets.len(), 2, "the source is not a target");
        assert_eq!(
            t_.worlds.len(),
            3,
            "a damaged world stays only when it was selected"
        );
        assert_eq!(t_.sel.iter().collect::<Vec<_>>(), ["a", "b"]);
        assert_eq!(t_.tgt, ["i2"], "move takes one target");
        let (_, _, t_) = open(Mode::Copy, &["a"], &["i2", "i3"]);
        assert_eq!(t_.tgt.len(), 2);
        let (_, _, t_) = open(Mode::Copy, &[], &[]);
        assert_eq!(t_.worlds.len(), 2, "unselected damaged worlds are hidden");
    }

    #[test]
    fn list_failure_is_a_toast() {
        let (api, ui) = (FakeApi::new(), FakeUi::default());
        api.on("list_instances", Err(err("io", "no")));
        assert!(
            Transfer::open(&api, &ui, &json!({"id":"i1"}), &[], &[], &[], Mode::Copy).is_none()
        );
        assert_eq!(ui.toast_texts(), ["no"]);
    }

    #[test]
    fn plan_requests_are_exact_and_stale_answers_dropped() {
        let (_, _, mut t_) = open(Mode::Copy, &[], &[]);
        assert!(t_.plan_request().is_none());
        t_.toggle_world("a", true);
        t_.pick_target("i2", true);
        let (tok, args) = t_.plan_request().unwrap();
        assert_eq!(
            args,
            vec![json!("i1"), json!(["a"]), json!(["i2"]), json!("copy")]
        );
        t_.toggle_world("c", true);
        assert!(
            t_.apply_plan(tok, Ok(plan(json!({})))).is_none() && t_.plan.is_none(),
            "an answer to an older choice is dropped"
        );
        let (tok, _) = t_.plan_request().unwrap();
        assert!(t_.apply_plan(tok, Err(err("io", "plan failed"))).unwrap() == "plan failed");
        t_.apply_plan(tok, Ok(plan(json!({}))));
        assert!(t_.plan.is_some());
        t_.set_mode(Mode::Move);
        assert!(t_.plan.is_none(), "every change drops the plan");
        assert!(matches!(t_.summary(), Summary::Pick(_)));
    }

    #[test]
    fn drag_and_drop_selects_and_targets() {
        let (_, _, mut t_) = open(Mode::Move, &[], &[]);
        t_.drop_world("a", "i2");
        t_.drop_world("a", "i3");
        assert_eq!(
            (t_.sel.len(), t_.tgt.clone()),
            (1, vec!["i3".to_string()]),
            "move keeps one target"
        );
        t_.drop_world("nope", "i3");
        assert_eq!(t_.sel.len(), 1);
        t_.set_mode(Mode::Copy);
        t_.drop_world("c", "i2");
        assert_eq!(t_.tgt.len(), 2);
    }

    #[test]
    fn the_red_gate_needs_transfer_anyway() {
        let (api, ui, mut t_) = open(Mode::Copy, &["a"], &["i2"]);
        let red = plan(
            json!({"targets":[{"id":"i2","worlds":{"a":{"flags":[{"code":"newer","level":"red"}],"conflict":false,"worst":"red"}},"blocked":[],"need":10,"free":5,"enough":true}]}),
        );
        let tok = t_.plan_request().unwrap().0;
        t_.apply_plan(tok, Ok(red));
        assert!(!t_.ready());
        let o = t_.options_view().unwrap();
        assert!(o.risk_box.is_some() && o.banners[0].0 == BannerKind::Danger);
        let tasks = Arc::new(FakeTasks::done());
        let tdyn: Arc<dyn Tasks> = tasks.clone();
        let (api_dyn, ui_dyn): (Arc<dyn Api>, Arc<dyn Ui>) = (api.clone(), ui.clone());
        assert!(
            t_.run(api.as_ref(), &ui_dyn, &tdyn, &|| {}, &api_dyn)
                .is_none(),
            "no start without the box"
        );
        assert!(api.calls("start_world_transfer").is_empty());
        t_.set_risk(true);
        assert!(t_.ready());
        let tgs = t_.targets_view();
        assert_eq!(
            tgs.iter()
                .find(|x| x.id == "i2")
                .unwrap()
                .free
                .as_deref()
                .map(|s| s.is_empty()),
            Some(false)
        );
    }

    #[test]
    fn blocked_plans_never_start() {
        let (_, _, mut t_) = open(Mode::Copy, &["a"], &["i2"]);
        let tok = t_.plan_request().unwrap().0;
        t_.apply_plan(tok, Ok(plan(json!({"blocked":[{"code":"world_open","world":"a","instance_id":"i1"},{"code":"world_open","world":"a","instance_id":"i1"}]}))));
        assert!(!t_.ready());
        let Summary::Planned { blocked, .. } = t_.summary() else {
            panic!()
        };
        let (_, text) = blocked.unwrap();
        assert_eq!(text.matches("a").count() > 0, true);
        assert_eq!(
            text,
            t_with(
                "transfer.block_world_open",
                &[("world", "a"), ("name", "Alpha")]
            ),
            "a repeated block is said once"
        );
    }

    #[test]
    fn running_a_transfer_sends_the_exact_options_and_offers_undo() {
        let (api, ui, mut t_) = open(Mode::Copy, &["a"], &["i2"]);
        let tok = t_.plan_request().unwrap().0;
        t_.apply_plan(tok, Ok(plan(json!({"targets":[{"id":"i2","worlds":{"a":{"flags":[],"conflict":true,"worst":""}},"blocked":[],"need":10,"free":5,"enough":true}]}))));
        t_.set_conflict(Conflict::Replace);
        t_.set_backup(false);
        assert!(t_.options_view().unwrap().backup.is_some());
        api.ok("start_world_transfer", json!({"id":"t1","name":"Copying"}));
        api.ok("undo_world_transfer", json!({"id":"u1"}));
        let tasks = Arc::new(FakeTasks::done());
        let tdyn: Arc<dyn Tasks> = tasks.clone();
        tasks.set("t1", "done", None, Some(json!({"done":[{"title":"A","target_id":"i2","target_name":"Beta","name":"a","folder":"a"}],"skipped":[],"failed":[],"undo_id":"U9"})));
        let (api_dyn, ui_dyn): (Arc<dyn Api>, Arc<dyn Ui>) = (api.clone(), ui.clone());
        let out = t_
            .run(api.as_ref(), &ui_dyn, &tdyn, &|| {}, &api_dyn)
            .unwrap();
        assert_eq!(
            api.calls("start_world_transfer")[0],
            vec![
                json!("i1"),
                json!(["a"]),
                json!(["i2"]),
                json!("copy"),
                json!({"conflict":"replace","backup_first":false,"accept_risk":false})
            ]
        );
        let Outcome::Done(v, Some(u)) = out else {
            panic!()
        };
        assert_eq!(u, "U9");
        assert_eq!(v.done.len(), 1);
        assert_eq!(ui.actions.lock().unwrap()[0].0, "Undo");
        let (_, run) = ui.actions.lock().unwrap().pop().unwrap();
        run();
        assert_eq!(api.calls("undo_world_transfer")[0], vec![json!("U9")]);
    }

    #[test]
    fn failed_cancelled_and_refused_starts() {
        let (api, ui, mut t_) = open(Mode::Move, &["a"], &["i2"]);
        let tok = t_.plan_request().unwrap().0;
        t_.apply_plan(tok, Ok(plan(json!({}))));
        api.ok("start_world_transfer", json!({"id":"t1"}));
        let tasks = Arc::new(FakeTasks::done());
        let tdyn: Arc<dyn Tasks> = tasks.clone();
        tasks.set("t1", "cancelled", None, None);
        let (api_dyn, ui_dyn): (Arc<dyn Api>, Arc<dyn Ui>) = (api.clone(), ui.clone());
        assert_eq!(
            t_.run(api.as_ref(), &ui_dyn, &tdyn, &|| {}, &api_dyn),
            Some(Outcome::Failed(t("transfer.cancelled_nothing_changed")))
        );
        assert!(ui.toasts.lock().unwrap().is_empty());
        t_.apply_plan(t_.plan_request().unwrap().0, Ok(plan(json!({}))));
        tasks.set("t1", "error", Some("disk"), None);
        t_.run(api.as_ref(), &ui_dyn, &tdyn, &|| {}, &api_dyn);
        assert_eq!(ui.toast_texts(), ["disk"]);
        let (api2, ui2, mut t2) = open(Mode::Copy, &["a"], &["i2"]);
        t2.apply_plan(t2.plan_request().unwrap().0, Ok(plan(json!({}))));
        api2.on(
            "start_world_transfer",
            Err(err("busy", "The game is running.")),
        );
        let (a2, u2): (Arc<dyn Api>, Arc<dyn Ui>) = (api2.clone(), ui2.clone());
        assert!(t2.run(api2.as_ref(), &u2, &tdyn, &|| {}, &a2).is_none());
        assert_eq!(ui2.toast_texts(), ["The game is running."]);
        assert!(t2.plan.is_none() && !t2.running, "a refused start re-plans");
    }

    #[test]
    fn undo_and_result_lines() {
        crate::i18n::set_locale("en");
        let (api, ui, tasks) = (FakeApi::new(), FakeUi::default(), FakeTasks::done());
        api.ok("undo_world_transfer", json!({"id":"u1"}));
        tasks.set("u1", "error", Some(""), None);
        undo_transfer(&api, &ui, &tasks, "U9", &|| {});
        assert_eq!(ui.toast_texts(), [t("transfer.undo_failed")]);
        let r = result_view(
            &json!({"done":[{"title":"A","target_id":"i2","target_name":"Beta","name":"a 2","folder":"a"}],"skipped":[{"title":"B","target_id":"i2","target_name":""}],"failed":[{"title":"C","error":"io"}]}),
            &[("i2".into(), "Beta".into())],
        );
        assert!(
            r.done[0].contains("a 2")
                && r.skipped[0].contains("Beta")
                && r.failed.is_some()
                && r.skipped_note.is_some()
        );
    }
}
