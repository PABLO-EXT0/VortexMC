//! pages/home.js and pages/home/*.js, hero/{prefs,look,scene,accent,activity}.js: what Home shows and what its buttons call.
//! Pure: the window (`ui/pages_u4.slint`, `ui_u4`) draws these models. The hero figure is `crate::skin_viewer`.

use super::login::account_type_name;
use crate::bridge::ApiError;
use crate::i18n::{t, t_with};
use crate::kit::format::format_when;
use crate::kit::play::{self, Inst};
use crate::kit::tasks::Task;
use serde_json::{json, Value};

// ---- hero/prefs.js ------------------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct HeroPrefs {
    pub lite: bool,
    pub reduced: bool,
    pub hero: bool,
    /// "model" (3D) when motion is allowed, "flat" otherwise, "off" when switched off.
    pub skin: &'static str,
    pub sound: bool,
    pub volume: f64,
    pub splash: bool,
}

/// What the Home hero may do, from the saved settings (`config.ui`); Lite and reduced motion are applied in one place.
pub fn hero_prefs(ui: &Value, os_reduced: bool) -> HeroPrefs {
    let b = |k: &str| ui[k].as_bool().unwrap_or(false);
    let lite = b("lite");
    let reduced = b("reduced_motion") || os_reduced;
    let on = |k: &str| !lite && b(k);
    let hero = on("hero");
    HeroPrefs {
        lite,
        reduced,
        hero,
        skin: if hero && on("hero_skin") {
            if reduced {
                "flat"
            } else {
                "model"
            }
        } else {
            "off"
        },
        sound: !lite && b("sound"),
        volume: (ui["sound_volume"].as_f64().unwrap_or(40.0) / 100.0).clamp(0.0, 1.0),
        splash: on("splash"),
    }
}

/// The settings keys that change the figure (the page redraws it in place when one changes).
pub const SKIN_KEYS: [&str; 6] = [
    "skin_source",
    "skin_file",
    "skin_variant",
    "cape_file",
    "flat_file",
    "track_outside",
];
pub fn skin_key(ui: &Value) -> String {
    SKIN_KEYS
        .iter()
        .map(|k| match &ui[k] {
            Value::Null => String::new(),
            Value::String(s) => s.clone(),
            v => v.to_string(),
        })
        .collect::<Vec<_>>()
        .join("|")
}

// ---- hero/look.js: the scene's look -------------------------------------------------------------------------------

/// look.js `tintFor`: dawn 5-8, day 8-17, dusk 17-20, night.
pub fn tint_for(hour: u32) -> &'static str {
    match hour {
        5..=7 => "dawn",
        8..=16 => "day",
        17..=19 => "dusk",
        _ => "night",
    }
}
/// look.js `particleKind`.
pub fn particle_kind(instance: &Value) -> &'static str {
    if instance["type"] == "horizon" {
        return "embers";
    }
    match instance["loader"].as_str().unwrap_or("") {
        "forge" | "neoforge" => "embers",
        "fabric" | "quilt" => "dust",
        _ => "snow",
    }
}
/// The loader key of the scene (an unknown loader is vanilla).
pub fn scene_key(instance: &Value) -> &'static str {
    if instance["type"] == "horizon" {
        return "horizon";
    }
    ["fabric", "quilt", "forge", "neoforge"]
        .into_iter()
        .find(|k| instance["loader"] == *k)
        .unwrap_or("vanilla")
}

// ---- helpers of the pages -----------------------------------------------------------------------------------------

/// quickplay.js: which Minecraft versions can start straight into a world or server (1.20 / 23w14a and later).
pub fn quick_play_ok(mc_version: &str, kind: &str) -> bool {
    if kind == "horizon" {
        return false;
    }
    let v = mc_version;
    let digits = |s: &str| {
        s.chars()
            .take_while(|c| c.is_ascii_digit())
            .collect::<String>()
    };
    if let Some(rest) = v.strip_prefix("1.") {
        let d = digits(rest);
        if !d.is_empty() {
            return d.parse::<u32>().unwrap_or(0) >= 20;
        }
    }
    // snapshots: YYwWW
    let b = v.as_bytes();
    if b.len() >= 5
        && b[..2].iter().all(u8::is_ascii_digit)
        && b[2] == b'w'
        && b[3..5].iter().all(u8::is_ascii_digit)
    {
        let (y, w) = (
            v[..2].parse::<u32>().unwrap_or(0),
            v[3..5].parse::<u32>().unwrap_or(0),
        );
        return y > 23 || (y == 23 && w >= 14);
    }
    // year-based releases (26.x) and unknown: offer it, the backend decides
    (b.len() >= 3 && b[..2].iter().all(u8::is_ascii_digit) && b[2] == b'.') || v.is_empty()
}

pub fn hours_played(seconds: f64) -> u64 {
    (seconds.max(0.0) / 3600.0).floor() as u64
}

/// instances/card.js `formatPlaytime`.
pub fn format_playtime(seconds: f64) -> String {
    let m = (seconds.max(0.0) / 60.0).floor() as i64;
    if m < 1 {
        t("instances.not_played_yet")
    } else if m < 60 {
        t_with(
            "instances.minutes_played",
            &[(
                "minutes",
                &crate::i18n::format_number(m, &crate::i18n::locale()),
            )],
        )
    } else {
        t_with(
            "instances.hours_played",
            &[(
                "hours",
                &crate::kit::format::number_in(&crate::i18n::locale(), m as f64 / 60.0, 1),
            )],
        )
    }
}

/// scene.js `playedLine`: "played yesterday · 2 h"; a session under a minute never reads "not played yet" next to it.
pub fn played_line(i: &Value, now: i64, offset: i64) -> String {
    let last = i["last_played"]
        .as_i64()
        .or_else(|| i["last_played"].as_f64().map(|f| f as i64))
        .unwrap_or(0);
    if last == 0 {
        return t("home_scene.not_played_yet");
    }
    let when = format_when(last, now, offset, true);
    let played = i["playtime_s"].as_f64().unwrap_or(0.0);
    if played >= 60.0 {
        t_with(
            "home.played_recently",
            &[("when", &when), ("played", &format_playtime(played))],
        )
    } else {
        t_with("home_scene.played_when", &[("when", &when)])
    }
}

fn last_played(i: &Value) -> f64 {
    i["last_played"].as_f64().unwrap_or(0.0)
}

/// The instance Home starts on: the saved pick, else the last played, else the first.
pub fn start_instance<'a>(instances: &'a [Value], saved: Option<&str>) -> Option<&'a Value> {
    saved
        .and_then(|id| instances.iter().find(|i| i["id"].as_str() == Some(id)))
        .or_else(|| instances.iter().find(|i| last_played(i) > 0.0))
        .or_else(|| instances.first())
}
/// plain.js / home.js `last`: the last played, else the first.
pub fn last_instance(instances: &[Value]) -> Option<&Value> {
    instances
        .iter()
        .find(|i| last_played(i) > 0.0)
        .or_else(|| instances.first())
}

pub const QUICK_COUNT: usize = 3;
/// quick.js `recentInstances`: most recently played first.
pub fn recent_instances(instances: &[Value], count: usize) -> Vec<Value> {
    let mut v: Vec<Value> = instances.to_vec();
    v.sort_by(|a, b| last_played(b).total_cmp(&last_played(a)));
    v.truncate(count);
    v
}

/// The quick-launch row: the few instances played most recently except the current one, then "Add an instance".
pub fn quick_row(instances: &[Value], current: Option<&str>) -> Vec<Value> {
    let rest: Vec<Value> = instances
        .iter()
        .filter(|i| i["id"].as_str() != current)
        .cloned()
        .collect();
    recent_instances(&rest, QUICK_COUNT)
}

/// The first letter on a quick tile and row mark.
pub fn mark_letter(name: &str) -> String {
    super::skin::tile_letter(name)
}

/// `#/instance?id=...` (+ `&focus=console`).
pub fn instance_href(id: &str, focus: Option<&str>) -> String {
    format!(
        "#/instance?id={}{}",
        super::accounts::encode_component(id),
        focus.map(|f| format!("&focus={f}")).unwrap_or_default()
    )
}

// ---- actions.js ---------------------------------------------------------------------------------------------------

/// The three quick-action tiles: (icon, title, text, target). A target starting with `#` is a route; `call:open_folder:data`.
pub fn quick_actions() -> Vec<(&'static str, String, String, &'static str)> {
    vec![
        (
            "plus",
            t("common.new_instance"),
            t("home_actions.pick_a_version_and_a_loader"),
            "dialog:new_instance",
        ),
        (
            "compass",
            t("common.discover"),
            t("home_actions.mods_modpacks_shaders_and_more"),
            "#/discover",
        ),
        (
            "folder",
            t("common.data_folder"),
            t("home_actions.instances_worlds_and_backups"),
            "call:open_folder:data",
        ),
    ]
}

// ---- plain.js -----------------------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub enum Plain {
    /// No instance: first steps.
    First { title: String, body: String },
    Continue {
        eyebrow: String,
        name: String,
        line: String,
        href: String,
    },
}

pub fn plain_hero(instances: &[Value], now: i64, offset: i64) -> Plain {
    let Some(last) = last_instance(instances) else {
        return Plain::First {
            title: t("home_plain.make_your_first_instance"),
            body: t("home_plain.pick_a_minecraft_version_press_play"),
        };
    };
    let played = last_played(last) > 0.0;
    Plain::Continue {
        eyebrow: if played {
            t("home_plain.continue_playing")
        } else {
            t("common.ready_to_play")
        },
        name: last["name"].as_str().unwrap_or("").into(),
        line: format!(
            "{} · {}",
            play::instance_label(&Inst::from_value(last)),
            played_line(last, now, offset)
        ),
        href: instance_href(last["id"].as_str().unwrap_or(""), None),
    }
}

// ---- launch.js ----------------------------------------------------------------------------------------------------

pub const QUICK_MAX: usize = 6;

#[derive(Debug, Clone, PartialEq)]
pub enum LaunchAction {
    Pick(String),
    Start(Option<Value>),
    Safe,
    World(String),
    Server(i64),
}

#[derive(Debug, Clone, PartialEq)]
pub struct LaunchRow {
    pub group: Option<String>,
    pub label: String,
    pub meta: String,
    pub icon: Option<&'static str>,
    pub radio: bool,
    pub checked: bool,
    pub disabled: bool,
    pub horizon_badge: bool,
    /// The instance's Minecraft version (Leather's launch menu shows it at the right).
    pub ver: String,
    pub action: Option<LaunchAction>,
}

fn row(label: &str) -> LaunchRow {
    LaunchRow {
        group: None,
        label: label.into(),
        meta: String::new(),
        icon: None,
        radio: false,
        checked: false,
        disabled: false,
        horizon_badge: false,
        ver: String::new(),
        action: None,
    }
}
fn group(label: String) -> LaunchRow {
    LaunchRow {
        group: Some(label),
        ..row("")
    }
}

/// The worlds and servers the launch menu offers: undamaged worlds, at most six of each.
pub fn quick_lists(worlds: &[Value], servers: &[Value]) -> (Vec<Value>, Vec<Value>) {
    (
        worlds
            .iter()
            .filter(|w| w["damaged"].as_bool() != Some(true))
            .take(QUICK_MAX)
            .cloned()
            .collect(),
        servers.iter().take(QUICK_MAX).cloned().collect(),
    )
}

/// The calls that fill the menu's start-straight-into section (`list_worlds`, `list_servers` of the instance).
pub fn quick_calls(instance_id: &str) -> [(&'static str, Vec<Value>); 2] {
    [
        ("list_worlds", vec![json!(instance_id)]),
        ("list_servers", vec![json!(instance_id)]),
    ]
}

/// The launch split's menu: switch instance, pick the launch profile, start straight into a world or server.
/// `quick`: None until fetched.
pub fn launch_menu(
    instances: &[Value],
    current: &Value,
    quick: Option<&(Vec<Value>, Vec<Value>)>,
) -> Vec<LaunchRow> {
    let cur_id = current["id"].as_str().unwrap_or("");
    let kind = current["type"].as_str().unwrap_or("");
    let mut rows = vec![group(t("common.instance"))];
    for i in instances {
        let inst = Inst::from_value(i);
        rows.push(LaunchRow {
            label: inst.name.clone(),
            meta: play::instance_label(&inst),
            radio: true,
            checked: i["id"].as_str() == Some(cur_id),
            horizon_badge: i["type"] == "horizon",
            ver: inst.mc_version.clone(),
            action: Some(LaunchAction::Pick(inst.id.clone())),
            ..row("")
        });
    }
    rows.push(group(t("home_launch.launch_profile")));
    rows.push(LaunchRow {
        radio: true,
        checked: true,
        action: Some(LaunchAction::Start(None)),
        ..row(&t("home_launch.normal_start"))
    });
    if kind != "horizon" {
        rows.push(LaunchRow {
            meta: t("home_launch.safe_mode_hint"),
            icon: Some("shield-check"),
            action: Some(LaunchAction::Safe),
            ..row(&t("home_launch.safe_mode"))
        });
    }
    if quick_play_ok(current["mc_version"].as_str().unwrap_or(""), kind) {
        rows.push(group(t("home_launch.start_straight_into")));
        match quick {
            None => rows.push(LaunchRow {
                disabled: true,
                ..row(&t("home_launch.looking_for_worlds_and_servers"))
            }),
            Some((w, s)) if w.is_empty() && s.is_empty() => rows.push(LaunchRow {
                disabled: true,
                ..row(&t("home_launch.no_worlds_or_saved_servers_in"))
            }),
            Some((w, s)) => {
                for x in w {
                    let folder = x["folder"].as_str().unwrap_or("").to_string();
                    rows.push(LaunchRow {
                        icon: Some("globe"),
                        action: Some(LaunchAction::World(folder)),
                        ..row(x["title"].as_str().unwrap_or(""))
                    });
                }
                for x in s {
                    let label = x["name"]
                        .as_str()
                        .filter(|n| !n.is_empty())
                        .or_else(|| x["address"].as_str())
                        .unwrap_or("");
                    rows.push(LaunchRow {
                        icon: Some("server"),
                        action: Some(LaunchAction::Server(x["index"].as_i64().unwrap_or(0))),
                        ..row(label)
                    });
                }
            }
        }
    }
    rows
}

/// The `launch(id, false, quick)` argument of a menu action: `{kind: 'world', folder}` / `{kind: 'server', index}`.
pub fn quick_arg(a: &LaunchAction) -> Option<Value> {
    match a {
        LaunchAction::World(f) => Some(json!({"kind": "world", "folder": f})),
        LaunchAction::Server(i) => Some(json!({"kind": "server", "index": i})),
        _ => None,
    }
}

/// The meter under the label while a launch runs: 2% at least so it always shows.
pub fn launch_fill(p: f64) -> f64 {
    p.clamp(0.02, 1.0)
}

// ---- status_panel.js ----------------------------------------------------------------------------------------------

pub fn steps(kind: &str) -> Vec<(&'static str, String)> {
    if kind == "horizon" {
        vec![
            ("files", t("home_status_panel.check_resources")),
            ("start", t("home_status_panel.start")),
        ]
    } else {
        vec![
            ("files", t("home_status_panel.verify_files")),
            ("java", t("home_status_panel.prepare_java")),
            ("command", t("home_status_panel.build_command_line")),
            ("start", t("home_status_panel.start")),
        ]
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PanelView {
    Idle,
    /// (label, state: done|active|todo)
    Preparing(Vec<(String, &'static str)>),
    Running,
    Failed(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct PanelOut {
    pub view: PanelView,
    pub phase: &'static str,
    pub progress: f64,
    pub text: String,
    /// "ready" when the game starts running, "error" on failure (the sounds of the hero).
    pub sound: Option<&'static str>,
}

/// A task as the status panel reads it: the backend's `task` payload including the launch `step`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LaunchTask {
    pub id: String,
    pub name: String,
    pub state: String,
    pub progress: Option<f64>,
    pub message: String,
    pub step: String,
    pub error: String,
    pub started: f64,
}
impl LaunchTask {
    pub fn from_value(v: &Value) -> Option<Self> {
        let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
        Some(Self {
            id: v["id"].as_str()?.into(),
            name: s("name"),
            state: s("state"),
            progress: v["progress"].as_f64(),
            message: s("message"),
            step: s("step"),
            error: s("error"),
            started: v["started"].as_f64().unwrap_or(0.0),
        })
    }
}

/// The launch task of an instance: the newest one named `Launching <name>`.
pub fn launch_task<'a>(tasks: &'a [LaunchTask], name: &str) -> Option<&'a LaunchTask> {
    let n = format!("Launching {name}");
    tasks
        .iter()
        .filter(|t| t.name == n)
        .max_by(|a, b| a.started.total_cmp(&b.started))
}

pub struct StatusPanel {
    kind: String,
    name: String,
    key: String,
    furthest: usize,
    dismissed: String,
    last_phase: &'static str,
}

impl StatusPanel {
    pub fn new(instance: &Value) -> Self {
        Self {
            kind: instance["type"].as_str().unwrap_or("").into(),
            name: instance["name"].as_str().unwrap_or("").into(),
            key: String::new(),
            furthest: 0,
            dismissed: String::new(),
            last_phase: "idle",
        }
    }

    fn hide_key(game: Option<&Value>, task: Option<&LaunchTask>) -> String {
        format!(
            "{}|{}",
            game.map(|g| match &g["started"] {
                Value::Null => String::new(),
                v => v.to_string().trim_matches('"').to_string(),
            })
            .unwrap_or_default(),
            task.map(|t| t.id.as_str()).unwrap_or("")
        )
    }

    /// The Dismiss button of a failure: it stays hidden for this launch.
    pub fn dismiss(&mut self, game: Option<&Value>, tasks: &[LaunchTask]) {
        self.dismissed = Self::hide_key(game, launch_task(tasks, &self.name));
        self.key.clear();
    }

    /// Redraws only when the state or the step changes: None means nothing changed.
    pub fn update(&mut self, game: Option<&Value>, tasks: &[LaunchTask]) -> Option<PanelOut> {
        let task = launch_task(tasks, &self.name);
        let state = game.and_then(|g| g["state"].as_str()).unwrap_or("idle");
        let mut next = "idle".to_string();
        let mut reason = String::new();
        if state == "preparing" {
            next = format!(
                "prep:{}:{}",
                task.map(|t| t.step.clone()).unwrap_or_default(),
                task.map(|t| t.message.as_str()).unwrap_or("")
            );
        } else if state == "running" {
            next = "run".into();
        } else if state == "crashed"
            || (task.is_some_and(|t| t.state == "error") && state != "preparing")
        {
            reason = if state == "crashed" {
                match game.and_then(|g| g["exit_code"].as_i64()) {
                    Some(c) => t_with("home.crashed_code", &[("code", &c.to_string())]),
                    None => t("home.crashed"),
                }
            } else {
                task.map(|t| t.error.clone())
                    .filter(|e| !e.is_empty())
                    .unwrap_or_else(|| t("home_status_panel.the_game_could_not_start"))
            };
            next = if self.dismissed == Self::hide_key(game, task) {
                "idle".into()
            } else {
                format!("fail:{reason}")
            };
        }
        if next == self.key {
            return None;
        }
        self.key = next.clone();
        let phase = if state == "preparing" {
            "preparing"
        } else if state == "running" {
            "running"
        } else if next.starts_with("fail") {
            "failed"
        } else {
            "idle"
        };
        if phase != "preparing" {
            self.furthest = 0;
        }
        let steps = steps(&self.kind);
        let view = match phase {
            "preparing" => {
                let at = task
                    .and_then(|t| steps.iter().position(|(id, _)| *id == t.step))
                    .unwrap_or(0);
                self.furthest = self.furthest.max(at);
                PanelView::Preparing(
                    steps
                        .iter()
                        .enumerate()
                        .map(|(i, (_, l))| {
                            (
                                l.clone(),
                                if i < self.furthest {
                                    "done"
                                } else if i == self.furthest {
                                    "active"
                                } else {
                                    "todo"
                                },
                            )
                        })
                        .collect(),
                )
            }
            "running" => PanelView::Running,
            "failed" => PanelView::Failed(reason),
            _ => PanelView::Idle,
        };
        let sound = if phase != self.last_phase {
            match phase {
                "running" => Some("ready"),
                "failed" => Some("error"),
                _ => None,
            }
        } else {
            None
        };
        self.last_phase = phase;
        Some(PanelOut {
            view,
            phase,
            progress: task.and_then(|t| t.progress).unwrap_or(0.0),
            text: task
                .map(|t| t.message.clone())
                .filter(|m| !m.is_empty())
                .unwrap_or_else(|| t("home_status_panel.getting_ready")),
            sound,
        })
    }
}

// ---- status.js: "Right now" ----------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub enum NowRow {
    Game {
        instance_id: String,
        name: String,
        state: String,
        button: String,
    },
    Download {
        id: String,
        name: String,
        text: String,
        progress: Option<f64>,
    },
}

fn is_download(t: &Task) -> bool {
    t.state == "running" && !t.name.starts_with("Launching ")
}

pub fn now_rows(
    games: &serde_json::Map<String, Value>,
    tasks: &[Task],
    names: &[(String, String)],
) -> Vec<NowRow> {
    let mut out = Vec::new();
    for g in games
        .values()
        .filter(|g| play::is_active(g["state"].as_str().unwrap_or("")))
    {
        let id = g["instance_id"].as_str().unwrap_or("").to_string();
        let name = names
            .iter()
            .find(|(i, _)| *i == id)
            .map(|(_, n)| n.clone())
            .unwrap_or_else(|| t("common.instance"));
        let state = g["state"].as_str().unwrap_or("").to_string();
        let button = if state == "preparing" {
            t("common.cancel")
        } else {
            t("common.stop")
        };
        out.push(NowRow::Game {
            instance_id: id,
            name,
            state: play::state_label(&state),
            button,
        });
    }
    for x in tasks.iter().filter(|x| is_download(x)) {
        let text = if !x.message.is_empty() {
            x.message.clone()
        } else {
            match x.progress {
                None => t("home_status.working"),
                Some(p) => crate::kit::format::format_percent(p),
            }
        };
        out.push(NowRow::Download {
            id: x.id.clone(),
            name: x.name.clone(),
            text,
            progress: x.progress,
        });
    }
    out
}

// ---- side.js ------------------------------------------------------------------------------------------------------

pub const SHOWN: usize = 6;

/// One row of the Instances section: (status id, badge kind, label, dot, live).
pub fn instance_chip(
    i: &Value,
    games_state: Option<&str>,
    tasks: &[Task],
    worst: &str,
) -> (&'static str, &'static str, String) {
    let inst = Inst::from_value(i);
    let state = play::game_state(games_state, &inst);
    let updating = play::background_work(tasks, &inst.name).is_some();
    play::chip_state(&state, updating, worst)
}

/// More menu of an instance row: (label, icon, target).
pub fn row_menu(i: &Value) -> Vec<(String, &'static str, String)> {
    let id = i["id"].as_str().unwrap_or("");
    vec![
        (t("home_side.open_instance"), "box", instance_href(id, None)),
        (
            t("home_status_panel.show_console"),
            "terminal",
            instance_href(id, Some("console")),
        ),
        (t("common.repair"), "wrench", "call:repair_instance".into()),
    ]
}

pub fn repair_started_toast() -> String {
    t("home_status_panel.repair_started_progress_is_in_the")
}

pub struct InstancesSection {
    pub shown: Vec<Value>,
    pub count: usize,
    pub empty_note: Option<String>,
    pub all_link: Option<String>,
}
pub fn instances_section(instances: &[Value]) -> InstancesSection {
    InstancesSection {
        shown: instances.iter().take(SHOWN).cloned().collect(),
        count: instances.len(),
        empty_note: instances.is_empty().then(|| t("home_side.none_yet")),
        all_link: (instances.len() > SHOWN).then(|| t("home.all_instances")),
    }
}

/// The account card: the active account (name, type) with the others to switch to, or "Add a profile".
#[derive(Debug, Clone, PartialEq)]
pub enum AccountCard {
    Add {
        title: String,
        text: String,
    },
    Active {
        name: String,
        kind: String,
        others: Vec<(String, String, String)>,
        manage: String,
    },
}
pub fn account_card(view: &Value) -> AccountCard {
    match super::accounts::active_account(view) {
        None => AccountCard::Add {
            title: t("home_side.add_a_profile"),
            text: t("home_side.you_need_one_to_play"),
        },
        Some(a) => AccountCard::Active {
            name: a["name"].as_str().unwrap_or("").into(),
            kind: account_type_name(a),
            others: view["accounts"]
                .as_array()
                .map(|l| {
                    l.iter()
                        .filter(|x| x["id"] != view["active"])
                        .map(|x| {
                            (
                                x["id"].as_str().unwrap_or("").into(),
                                x["name"].as_str().unwrap_or("").into(),
                                account_type_name(x),
                            )
                        })
                        .collect()
                })
                .unwrap_or_default(),
            manage: t("home_side.add_or_manage_accounts"),
        },
    }
}

/// The player's own link, hidden until they add one in Settings: (title, host to show, url).
pub fn community_card(ui: &Value) -> Option<(String, String, String)> {
    let url = ui["community_url"].as_str().filter(|u| !u.is_empty())?;
    let host = url
        .split("://")
        .nth(1)
        .map(|r| r.split(['/', '?', '#']).next().unwrap_or(r))
        .map(|h| h.rsplit('@').next().unwrap_or(h))
        .map(|h| h.split(':').next().unwrap_or(h))
        .filter(|h| !h.is_empty())
        .unwrap_or(url);
    Some((t("home_side.community"), host.into(), url.into()))
}

// ---- servers.js ---------------------------------------------------------------------------------------------------

pub const REPING_MS: u64 = 120_000;

#[derive(Debug, Clone, PartialEq)]
pub struct ServerCard {
    pub id: String,
    pub name: String,
    pub state: &'static str,
    pub count: String,
    pub motd: String,
    pub latency_ms: Option<u64>,
    pub letter: String,
    /// A PNG data URL the backend already checked; anything else is not shown.
    pub favicon: Option<String>,
    pub can_join: bool,
    pub join_label: String,
    pub join_title: Option<String>,
}

/// Names and MOTDs are text, never markup; the favicon must be a base64 PNG data URL.
pub fn favicon_ok(f: &str) -> bool {
    f.starts_with("data:image/png;base64,")
}

pub fn server_card(
    s: &Value,
    result: Option<&Value>,
    busy: bool,
    instance: Option<&Value>,
) -> ServerCard {
    let name = s["name"].as_str().unwrap_or("").to_string();
    let can_join = instance.is_some_and(|i| {
        quick_play_ok(
            i["mc_version"].as_str().unwrap_or(""),
            i["type"].as_str().unwrap_or(""),
        )
    });
    let ok = result.is_some_and(|r| r["ok"].as_bool() == Some(true));
    let state = if busy && result.is_none() {
        "checking"
    } else if ok {
        "online"
    } else if result.is_some() {
        "offline"
    } else {
        "unknown"
    };
    let r = result.cloned().unwrap_or(Value::Null);
    let count = match state {
        "online" => match (r["online"].as_i64(), r["max"].as_i64()) {
            (Some(o), Some(m)) => format!("{o}/{m}"),
            _ => t("home_servers.online"),
        },
        "checking" => t("home_servers.checking"),
        "offline" => t("common.offline"),
        _ => String::new(),
    };
    let motd = if state == "offline" {
        r["error"]
            .as_str()
            .filter(|e| !e.is_empty())
            .map(String::from)
            .unwrap_or_else(|| t("home_servers.no_answer"))
    } else {
        r["motd"]
            .as_str()
            .filter(|m| !m.is_empty())
            .map(String::from)
            .unwrap_or_else(|| s["address"].as_str().unwrap_or("").into())
    };
    ServerCard {
        id: s["id"].as_str().unwrap_or("").into(),
        letter: super::skin::tile_letter(&name),
        favicon: r["favicon"]
            .as_str()
            .filter(|f| favicon_ok(f))
            .map(String::from),
        latency_ms: (state == "online")
            .then(|| r["latency_ms"].as_u64())
            .flatten()
            .filter(|n| *n > 0),
        join_label: match instance {
            Some(i) => t_with(
                "home.join_with",
                &[
                    ("name", &name),
                    ("instance", i["name"].as_str().unwrap_or("")),
                ],
            ),
            None => t_with("home_servers.join_name", &[("name", &name)]),
        },
        join_title: (!can_join).then(|| t("home_servers.quick_join_needs_a_java_instance")),
        name,
        state,
        count,
        motd,
        can_join,
    }
}

/// `launch(inst.id, false, {kind: 'home_server', id})`.
pub fn join_arg(server_id: &str) -> Value {
    json!({"kind": "home_server", "id": server_id})
}

/// Add-server dialog: the call, and the error shown under the fields (the backend's words).
pub fn add_server_call(name: &str, address: &str) -> (&'static str, Vec<Value>) {
    ("add_home_server", vec![json!(name), json!(address)])
}
pub fn remove_server_dialog(name: &str) -> (String, String, String) {
    (
        t_with("common.remove_name", &[("name", name)]),
        t("home_servers.it_is_taken_off_home_you"),
        t("common.remove"),
    )
}

/// Whether Home should ping on open: servers exist and the last ping is older than `REPING_MS`.
pub fn should_ping(rows: &[Value], last_ping_ms: Option<u64>, now_ms: u64) -> bool {
    !rows.is_empty() && last_ping_ms.is_none_or(|l| now_ms.saturating_sub(l) > REPING_MS)
}

// ---- horizon.js ---------------------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct HorizonCard {
    pub body: String,
    pub badge: Option<(String, &'static str)>,
    pub update_badge: Option<String>,
    pub build_line: Option<String>,
    pub newest: Option<String>,
    pub update_line: Option<String>,
    pub primary_link: Option<String>,
    pub check_button: Option<String>,
}

pub fn horizon_card(status: &Value, newer: Option<&Value>) -> HorizonCard {
    let mut c = HorizonCard {
        body: String::new(),
        badge: None,
        update_badge: None,
        build_line: None,
        newest: None,
        update_line: None,
        primary_link: None,
        check_button: None,
    };
    if status["supported"].as_bool() != Some(true) {
        c.body = t("home_horizon.horizon_does_not_publish_a_build");
        return c;
    }
    if status["step"] == "install" {
        c.body = t("home_horizon.not_set_up_yet_installing_downloads");
        c.primary_link = Some(t("home_horizon.set_up_horizon"));
        return c;
    }
    let ready = status["step"] == "ready";
    let title = status["builds"][0]["title"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(String::from)
        .unwrap_or_else(|| t("common.horizon"));
    let update = newer.is_some_and(|n| n["installed"].as_bool() != Some(true));
    c.badge = Some((
        if ready {
            t("common.installed")
        } else {
            t("home_horizon.needs_preparing")
        },
        if ready { "ok" } else { "warn" },
    ));
    c.update_badge = update.then(|| t("home_horizon.update_available"));
    c.build_line = Some(t_with(
        "home_horizon.title_minecraft_minecraft",
        &[
            ("title", &title),
            ("minecraft", status["minecraft"].as_str().unwrap_or("")),
        ],
    ));
    c.newest = newer
        .filter(|n| n["installed"].as_bool() == Some(true))
        .map(|_| t("home_horizon.this_is_the_newest_build"));
    c.update_line = newer.filter(|_| update).map(|n| {
        t_with(
            "home_horizon.title_is_available",
            &[("title", n["title"].as_str().unwrap_or(""))],
        )
    });
    c.primary_link = Some(if update {
        t("home_horizon.update_on_the_horizon_page")
    } else {
        t("home_horizon.open_horizon")
    });
    c.check_button = newer.is_none().then(|| t("home_horizon.check_for_update"));
    c.body = String::new();
    c
}

// ---- info.js ------------------------------------------------------------------------------------------------------

pub const NOTES_SHOWN: usize = 4;
pub const NOTE_LONG: usize = 200;

/// The release notes: sections of plain text. Collapsed, the first few notes show (cut to three lines in the window);
/// "Show all" opens the rest. (heading, [(text, extra)]), and whether the toggle exists.
pub struct Notes {
    pub sections: Vec<(String, Vec<(String, bool)>)>,
    pub collapsible: bool,
}
pub fn notes_block(sections: &[(String, Vec<String>)]) -> Notes {
    let flat: Vec<&String> = sections
        .iter()
        .flat_map(|(_, items)| items.iter())
        .collect();
    let collapsible =
        flat.len() > NOTES_SHOWN || flat.iter().any(|t| t.chars().count() > NOTE_LONG);
    let mut n = 0;
    let sections = sections
        .iter()
        .map(|(title, items)| {
            (
                title.clone(),
                items
                    .iter()
                    .map(|text| {
                        let extra = n >= NOTES_SHOWN;
                        n += 1;
                        (text.clone(), extra)
                    })
                    .collect(),
            )
        })
        .collect();
    Notes {
        sections,
        collapsible,
    }
}
pub fn show_toggle_label(open: bool) -> String {
    t(if open {
        "home_info.show_less"
    } else {
        "home_info.show_all"
    })
}

/// `ui/changelog.json` (generated from CHANGELOG.md by CI, plain English): the compiled table in whatsnew.rs stops at 1.0.7.
const CHANGELOG_JSON: &str = include_str!("../../assets/web/changelog.json");

/// The generated entry for this version, else the newest one not newer than it (None: older than all of them, whatsnew.rs has those).
fn json_changelog(version: &str) -> Option<NotesData> {
    let list: Vec<Value> = serde_json::from_str(CHANGELOG_JSON).ok()?;
    let ver = |e: &Value| crate::whatsnew::parts(e["version"].as_str().unwrap_or(""));
    let want = crate::whatsnew::parts(version);
    let e = list
        .iter()
        .find(|e| ver(e) == want)
        .or_else(|| list.iter().find(|e| ver(e) < want))?;
    let items: Vec<String> = e["items"]
        .as_array()?
        .iter()
        .filter_map(|i| i.as_str().map(String::from))
        .collect();
    Some((
        e["version"].as_str()?.into(),
        e["date"].as_str().unwrap_or("").into(),
        vec![(String::new(), items)],
    ))
}

/// The release notes the card shows at once: the bundled entry for this version.
pub fn bundled_changelog(version: &str) -> NotesData {
    // the window carries "v1.2.0"; with the "v" no entry matches and the Prism News popup showed 1.0.x notes
    let version = version.trim_start_matches('v');
    if let Some(n) = json_changelog(version) {
        return n;
    }
    let e = crate::whatsnew::changelog_for(version);
    (
        e.version.into(),
        e.date.into(),
        vec![(String::new(), e.items.iter().map(|k| t(k)).collect())],
    )
}

/// `api.get_release_notes(version)` answer -> sections (the notes of this release replace the bundled text when they hold any).
/// (version, date, sections of (title, items)).
pub type NotesData = (String, String, Vec<(String, Vec<String>)>);

pub fn release_notes(v: &Value) -> Option<NotesData> {
    let secs = v["sections"].as_array().filter(|s| !s.is_empty())?;
    Some((
        v["version"].as_str().unwrap_or("").into(),
        v["date"].as_str().unwrap_or("").into(),
        secs.iter()
            .map(|s| {
                (
                    s["title"].as_str().unwrap_or("").to_string(),
                    s["items"]
                        .as_array()
                        .map(|a| {
                            a.iter()
                                .filter_map(|x| x.as_str().map(String::from))
                                .collect()
                        })
                        .unwrap_or_default(),
                )
            })
            .collect(),
    ))
}

#[derive(Debug, Clone, PartialEq)]
pub struct StatTile {
    pub label: String,
    pub value: u64,
    pub icon: &'static str,
    pub loading: bool,
}
pub fn stat_tiles(stats: Option<&Value>) -> Vec<StatTile> {
    let n = |k: &str| stats.and_then(|s| s[k].as_u64()).unwrap_or(0);
    let loading = stats.is_none();
    vec![
        StatTile {
            label: t("home_info.hours_played"),
            value: stats
                .map(|s| hours_played(s["playtime_s"].as_f64().unwrap_or(0.0)))
                .unwrap_or(0),
            icon: "clock",
            loading,
        },
        StatTile {
            label: t("home_info.instances"),
            value: n("instances"),
            icon: "box",
            loading,
        },
        StatTile {
            label: t("home_info.launches"),
            value: n("launches"),
            icon: "play",
            loading,
        },
        StatTile {
            label: t("home_info.mods_installed"),
            value: n("mods"),
            icon: "package",
            loading,
        },
    ]
}

/// update.js: a banner when the last stored check found a newer launcher (no network call).
pub fn update_banner(integrations: &Result<Value, ApiError>) -> Option<(String, String, String)> {
    let u = &integrations.as_ref().ok()?["update"];
    (u["state"] == "available").then(|| {
        (
            t_with(
                "common.vortexmc_latest_is_available",
                &[("latest", u["latest"].as_str().unwrap_or(""))],
            ),
            t("home_update.install_it_from_settings_it_is"),
            t("common.view"),
        )
    })
}

pub const INSTANCE_NOTICE_SNOOZE_SECONDS: i64 = 24 * 60 * 60;

/// Stable, order-independent key for this data folder and exactly this set of unreadable entries.
pub fn instance_notice_key(data_dir: &str, broken: &[String]) -> Option<i64> {
    if broken.is_empty() {
        return None;
    }
    let mut broken = broken.iter().map(String::as_str).collect::<Vec<_>>();
    broken.sort_unstable();
    broken.dedup();
    let mut hash = 0xcbf29ce484222325_u64;
    for part in std::iter::once(data_dir).chain(broken) {
        for byte in (part.len() as u64)
            .to_le_bytes()
            .iter()
            .chain(part.as_bytes())
        {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x100000001b3);
        }
    }
    Some((hash & ((1 << 53) - 1)) as i64)
}

pub fn instance_notice_snoozed(ui: &Value, key: i64, now: i64) -> bool {
    ui["instance_notice_key"].as_i64() == Some(key)
        && ui["instance_notice_until"].as_i64().is_some_and(|until| {
            until > now && until <= now.saturating_add(INSTANCE_NOTICE_SNOOZE_SECONDS)
        })
}

#[cfg(test)]
#[test]
fn instance_notice_key_tracks_folder_set_and_snooze_expiry() {
    let a = "a".to_string();
    let b = "b".to_string();
    let key = instance_notice_key("data", &[a.clone(), b.clone()]).unwrap();
    assert_eq!(
        instance_notice_key("data", &[b.clone(), a.clone(), b]),
        Some(key)
    );
    assert_ne!(
        instance_notice_key("data", std::slice::from_ref(&a)),
        Some(key)
    );
    assert_ne!(
        instance_notice_key("another directory", &[a, "b".into()]),
        Some(key)
    );
    assert_eq!(instance_notice_key("data", &[]), None);
    let prefs = json!({"instance_notice_key": key, "instance_notice_until": 1080});
    assert!(instance_notice_snoozed(&prefs, key, 1000));
    assert!(!instance_notice_snoozed(&prefs, key, 1080));
    assert!(!instance_notice_snoozed(&prefs, key + 1, 1000));
}

/// home.js: the notice for instance folders that could not be read.
pub fn broken_notice(broken: &[String]) -> Option<(String, String)> {
    (!broken.is_empty()).then(|| {
        (
            t("home.some_instance_folders_could_not_be"),
            broken.join(", "),
        )
    })
}

// ---- compose.js: where the pieces go per layout ----------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    Piece(String),
    Region {
        region: String,
        tag: String,
        class: String,
        label: Option<String>,
        heading: Option<(String, String)>,
        kids: Vec<Node>,
    },
}

/// One function renders every layout: the registry's `home` list with `$css` filled in, empty `skipEmpty` regions and
/// missing pieces dropped. `have` says which pieces exist (the community card is hidden until set, `broken` until needed).
pub fn compose(layout: &str, have: &dyn Fn(&str) -> bool) -> Vec<Node> {
    let entry = crate::layouts::entry(layout);
    fn build(n: &Value, css: &str, have: &dyn Fn(&str) -> bool) -> Option<Node> {
        if let Some(p) = n.as_str() {
            return have(p).then(|| Node::Piece(p.into()));
        }
        let kids: Vec<Node> = n["kids"]
            .as_array()
            .map(|a| a.iter().filter_map(|k| build(k, css, have)).collect())
            .unwrap_or_default();
        if n["skipEmpty"].as_bool() == Some(true) && kids.is_empty() {
            return None;
        }
        Some(Node::Region {
            region: n["region"].as_str().unwrap_or("").into(),
            tag: n["tag"].as_str().unwrap_or("div").into(),
            class: n["class"]
                .as_str()
                .unwrap_or("")
                .replace("$css", css)
                .trim()
                .into(),
            label: n["label"].as_str().map(t),
            heading: n["heading"].as_object().map(|h| {
                (
                    h.get("tag").and_then(Value::as_str).unwrap_or("h2").into(),
                    t(h.get("text").and_then(Value::as_str).unwrap_or("")),
                )
            }),
            kids,
        })
    }
    entry
        .home
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|n| build(n, &entry.css, have))
                .collect()
        })
        .unwrap_or_default()
}

/// Flatten a composed Home to the order its pieces appear in (what a screen reader and the tab order follow).
pub fn piece_order(nodes: &[Node]) -> Vec<String> {
    let mut out = vec![];
    for n in nodes {
        match n {
            Node::Piece(p) => out.push(p.clone()),
            Node::Region { kids, .. } => out.extend(piece_order(kids)),
        }
    }
    out
}

// ---- hero activity (activity.js) -------------------------------------------------------------------------------------

/// "Is anyone looking?" The model runs only while the window is visible and focused and the hero is in view; the figure
/// itself (`seen`) only needs the first two without focus.
#[derive(Default, Debug, Clone, Copy)]
pub struct Activity {
    pub visible: bool,
    pub focused: bool,
    pub in_view: bool,
}
impl Activity {
    pub fn new() -> Self {
        Self {
            visible: true,
            focused: true,
            in_view: true,
        }
    }
    pub fn active(&self) -> bool {
        self.visible && self.focused && self.in_view
    }
    pub fn seen(&self) -> bool {
        self.visible && self.in_view
    }
}

/// The saved instance pick of the hero (localStorage `vx.hero.instance` in the webview; the same key in config here).
pub const PICK_KEY: &str = "vx.hero.instance";

// ---- the mosaic: this week's play time, the mods tile ------------------------------------------------------------

/// Seconds played on each of the last 7 local days (today last), from `[ended, seconds]` sessions. A session over
/// midnight counts on both days. `offset` is the local zone's offset from UTC at a moment.
pub fn week_play(log: &[(i64, i64)], now: i64, offset: &dyn Fn(i64) -> i64) -> [i64; 7] {
    let today = (now + offset(now)).div_euclid(86400);
    let mut days = [0; 7];
    for &(ended, secs) in log {
        let end = ended + offset(ended);
        let start = end - secs.max(0);
        for (i, day) in days.iter_mut().enumerate() {
            let from = (today - 6 + i as i64) * 86400;
            *day += (end.min(from + 86400) - start.max(from)).max(0);
        }
    }
    days
}

/// The `recent_play` of a `get_home_stats` answer.
pub fn recent_play(stats: Option<&Value>) -> Vec<(i64, i64)> {
    stats
        .and_then(|s| serde_json::from_value(s["recent_play"].clone()).ok())
        .unwrap_or_default()
}

/// "12 min", "2.5 h", "11 h".
pub fn week_total(seconds: i64) -> String {
    let locale = crate::i18n::locale();
    if seconds < 3600 {
        return t_with(
            "home.minutes_short",
            &[("minutes", &(seconds.max(0) / 60).to_string())],
        );
    }
    let hours = seconds as f64 / 3600.0;
    let text = crate::kit::format::number_in(&locale, hours, usize::from(hours < 10.0));
    t_with("home.hours_short", &[("hours", &text)])
}

/// Each day as a share of the busiest one.
pub fn week_bars(days: &[i64; 7]) -> Vec<f32> {
    let max = days.iter().copied().max().unwrap_or(0).max(1);
    days.iter().map(|d| *d as f32 / max as f32).collect()
}

/// What is known about the shown instance's mods.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mods {
    pub count: Option<usize>,
    /// None while checking.
    pub updates: Option<Result<usize, ()>>,
    /// The running "update all" task.
    pub task: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ModsAction {
    None,
    Open,
    UpdateAll,
}

pub struct ModsTile {
    pub count: String,
    pub line: String,
    pub ok: bool,
    pub button: String,
    pub action: ModsAction,
}

/// The "Mods installed" tile. Horizon mods are never updated from here (that can need a rebuild): the button opens them.
pub fn mods_tile(instance: Option<&Value>, mods: &Mods) -> ModsTile {
    let tile = |count: String, line: String, ok: bool, button: String, action| ModsTile {
        count,
        line,
        ok,
        button,
        action,
    };
    let none = ModsAction::None;
    let Some(i) = instance else {
        return tile("0".into(), String::new(), false, String::new(), none);
    };
    let horizon = i["type"] == "horizon";
    if !horizon && matches!(i["loader"].as_str().unwrap_or(""), "" | "vanilla") {
        return tile(
            "0".into(),
            t("home.no_mod_loader"),
            false,
            String::new(),
            none,
        );
    }
    let count = mods.count.map_or("\u{2026}".into(), |c| c.to_string());
    if mods.task.is_some() {
        return tile(count, t("home.updating"), false, String::new(), none);
    }
    let open = || (t("home.open_mods"), ModsAction::Open);
    let (line, ok, (button, action)) = match (mods.count, &mods.updates) {
        (Some(0), _) => (String::new(), false, open()),
        (_, None) => (t("home.checking_updates"), false, open()),
        (_, Some(Err(()))) => (t("home.update_check_failed"), false, open()),
        (_, Some(Ok(0))) => (t("home.up_to_date"), false, open()),
        (_, Some(Ok(n))) => (
            crate::i18n::t_count("home.updates_ready", *n as i64, &[]),
            true,
            if horizon {
                open()
            } else {
                (t("home.update_all"), ModsAction::UpdateAll)
            },
        ),
    };
    tile(count, line, ok, button, action)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Map;

    fn inst(id: &str, name: &str, last: f64) -> Value {
        json!({"id": id, "name": name, "mc_version": "1.21.1", "loader": "fabric", "loader_version": "0.16", "last_played": last, "playtime_s": 7200})
    }
    fn task(id: &str, name: &str, state: &str, p: Option<f64>, msg: &str, started: f64) -> Task {
        Task::from_value(&json!({"id": id, "name": name, "state": state, "progress": p, "message": msg, "started": started})).unwrap()
    }
    fn ltask(
        id: &str,
        name: &str,
        state: &str,
        p: Option<f64>,
        step: &str,
        msg: &str,
        started: f64,
    ) -> LaunchTask {
        LaunchTask::from_value(&json!({"id": id, "name": name, "state": state, "progress": p, "message": msg, "step": step, "started": started})).unwrap()
    }

    #[test]
    fn hero_prefs_apply_lite_and_reduced_in_one_place() {
        let ui = json!({"hero": true, "hero_skin": true, "sound": true, "sound_volume": 70, "splash": true});
        assert_eq!(
            hero_prefs(&ui, false),
            HeroPrefs {
                lite: false,
                reduced: false,
                hero: true,
                skin: "model",
                sound: true,
                volume: 0.7,
                splash: true
            }
        );
        assert_eq!(hero_prefs(&ui, true).skin, "flat");
        let lite = json!({"hero": true, "hero_skin": true, "sound": true, "lite": true});
        let p = hero_prefs(&lite, false);
        assert_eq!(
            (p.hero, p.skin, p.sound, p.splash),
            (false, "off", false, false)
        );
        assert_eq!(
            hero_prefs(&json!({"hero": true, "hero_skin": false}), false).skin,
            "off"
        );
        assert_eq!(
            hero_prefs(
                &json!({"hero": true, "reduced_motion": true, "hero_skin": true}),
                false
            )
            .skin,
            "flat"
        );
        assert_eq!(hero_prefs(&json!({}), false).volume, 0.4);
        assert_eq!(
            skin_key(&json!({"skin_source": "file", "skin_file": "a.png"})),
            "file|a.png||||"
        );
    }

    #[test]
    fn scene_look() {
        assert_eq!(
            [4, 5, 7, 8, 16, 17, 19, 20, 23].map(tint_for),
            ["night", "dawn", "dawn", "day", "day", "dusk", "dusk", "night", "night"]
        );
        assert_eq!(particle_kind(&json!({"type": "horizon"})), "embers");
        assert_eq!(particle_kind(&json!({"loader": "neoforge"})), "embers");
        assert_eq!(particle_kind(&json!({"loader": "quilt"})), "dust");
        assert_eq!(particle_kind(&json!({"loader": ""})), "snow");
        assert_eq!(scene_key(&json!({"loader": "weird"})), "vanilla");
        assert_eq!(
            scene_key(&json!({"type": "horizon", "loader": "fabric"})),
            "horizon"
        );
    }

    #[test]
    fn quick_play_versions() {
        for (v, ok) in [
            ("1.20", true),
            ("1.20.4", true),
            ("1.19.4", false),
            ("1.8.9", false),
            ("1.21.1", true),
            ("23w14a", true),
            ("23w13a", false),
            ("24w01a", true),
            ("22w46a", false),
            ("26.1", true),
            ("", true),
            ("b1.7.3", false),
        ] {
            assert_eq!(quick_play_ok(v, ""), ok, "{v}");
        }
        assert!(!quick_play_ok("1.21", "horizon"));
    }

    #[test]
    fn playtime_and_played_lines() {
        assert_eq!(hours_played(7199.0), 1);
        assert_eq!(format_playtime(30.0), "Not played yet");
        assert_eq!(
            format_playtime(600.0),
            t_with("instances.minutes_played", &[("minutes", "10")])
        );
        assert_eq!(
            format_playtime(5400.0),
            t_with("instances.hours_played", &[("hours", "1.5")])
        );
        let now = 1_700_000_000;
        assert_eq!(
            played_line(&json!({"last_played": 0}), now, 0),
            "not played yet"
        );
        let line = played_line(&json!({"last_played": now - 100, "playtime_s": 30}), now, 0);
        assert!(line.starts_with("played ") && !line.contains('·'), "{line}");
        assert!(played_line(
            &json!({"last_played": now - 100, "playtime_s": 7200}),
            now,
            0
        )
        .contains(" · "));
    }

    #[test]
    fn instance_selection() {
        let list = vec![
            inst("a", "A", 0.0),
            inst("b", "B", 50.0),
            inst("c", "C", 90.0),
        ];
        assert_eq!(start_instance(&list, Some("a")).unwrap()["id"], "a");
        assert_eq!(
            start_instance(&list, Some("zz")).unwrap()["id"],
            "b",
            "unknown pick: the first with a last_played"
        );
        assert_eq!(start_instance(&list, None).unwrap()["id"], "b");
        assert_eq!(
            start_instance(&[inst("z", "Z", 0.0)], None).unwrap()["id"],
            "z"
        );
        assert!(start_instance(&[], None).is_none());
        let q = quick_row(&list, Some("c"));
        assert_eq!(
            q.iter()
                .map(|i| i["id"].as_str().unwrap())
                .collect::<Vec<_>>(),
            ["b", "a"]
        );
        assert_eq!(
            recent_instances(
                &[
                    inst("a", "", 1.0),
                    inst("b", "", 5.0),
                    inst("c", "", 3.0),
                    inst("d", "", 4.0)
                ],
                QUICK_COUNT
            )
            .len(),
            3
        );
        assert_eq!(
            instance_href("a b", Some("console")),
            "#/instance?id=a%20b&focus=console"
        );
    }

    #[test]
    fn plain_hero_states() {
        assert!(matches!(plain_hero(&[], 0, 0), Plain::First { .. }));
        match plain_hero(&[inst("a", "Alpha", 0.0)], 0, 0) {
            Plain::Continue { eyebrow, line, .. } => assert!(
                eyebrow == "Ready to play" && line.contains("not played yet"),
                "{eyebrow} {line}"
            ),
            p => panic!("{p:?}"),
        }
        match plain_hero(&[inst("a", "Alpha", 10.0)], 1_700_000_000, 0) {
            Plain::Continue { eyebrow, href, .. } => assert_eq!(
                (eyebrow.as_str(), href.as_str()),
                ("Continue playing", "#/instance?id=a")
            ),
            p => panic!("{p:?}"),
        }
    }

    #[test]
    fn launch_menu_matches_launch_js() {
        let list = vec![
            inst("a", "A", 1.0),
            json!({"id": "h", "name": "Hz", "type": "horizon", "mc_version": "1.21"}),
        ];
        let rows = launch_menu(&list, &list[0], None);
        let labels: Vec<&str> = rows
            .iter()
            .map(|r| r.group.as_deref().unwrap_or(r.label.as_str()))
            .collect();
        assert_eq!(
            labels,
            [
                "Instance",
                "A",
                "Hz",
                "Launch profile",
                "Normal start",
                "Safe mode",
                "Start straight into",
                "Looking for worlds and servers"
            ]
        );
        assert!(rows[1].checked && rows[1].radio && rows[2].horizon_badge && !rows[2].checked);
        assert_eq!(rows[5].action, Some(LaunchAction::Safe));
        assert!(rows.last().unwrap().disabled);
        // Horizon: no safe mode, no quick play
        let hz = launch_menu(&list, &list[1], None);
        assert!(
            hz.iter().all(|r| r.action != Some(LaunchAction::Safe))
                && hz
                    .iter()
                    .all(|r| r.group.as_deref() != Some("Start straight into"))
        );
        // old Minecraft: no quick play
        let old = json!({"id": "o", "name": "O", "mc_version": "1.16.5"});
        assert!(launch_menu(std::slice::from_ref(&old), &old, None)
            .iter()
            .all(|r| r.group.as_deref() != Some("Start straight into")));
        // worlds and servers
        let quick = quick_lists(
            &[
                json!({"title": "W1", "folder": "w1"}),
                json!({"title": "Bad", "folder": "b", "damaged": true}),
            ],
            &[json!({"name": "", "address": "play.x", "index": 2})],
        );
        let rows = launch_menu(&list, &list[0], Some(&quick));
        let tail: Vec<_> = rows
            .iter()
            .rev()
            .take(2)
            .map(|r| (r.label.clone(), r.action.clone()))
            .collect();
        assert_eq!(
            tail,
            vec![
                ("play.x".into(), Some(LaunchAction::Server(2))),
                ("W1".into(), Some(LaunchAction::World("w1".into())))
            ]
        );
        assert_eq!(
            quick_arg(&LaunchAction::World("w1".into())),
            Some(json!({"kind": "world", "folder": "w1"}))
        );
        assert_eq!(
            quick_arg(&LaunchAction::Server(2)),
            Some(json!({"kind": "server", "index": 2}))
        );
        let empty = launch_menu(&list, &list[0], Some(&(vec![], vec![])));
        assert_eq!(
            empty.last().unwrap().label,
            "No worlds or saved servers in this instance yet."
        );
        assert_eq!(
            quick_lists(
                &(0..9).map(|i| json!({"title": i})).collect::<Vec<_>>(),
                &[]
            )
            .0
            .len(),
            QUICK_MAX
        );
        assert_eq!(launch_fill(0.0), 0.02);
        assert_eq!(launch_fill(3.0), 1.0);
    }

    #[test]
    fn status_panel_walks_a_launch() {
        let i = json!({"id": "a", "name": "Alpha"});
        let mut p = StatusPanel::new(&i);
        assert_eq!(
            p.update(None, &[]).unwrap().view,
            PanelView::Idle,
            "the first draw clears the panel (and reports idle)"
        );
        assert!(p.update(None, &[]).is_none(), "idle again: nothing changed");
        let g = json!({"state": "preparing", "started": 5});
        let t1 = ltask(
            "t",
            "Launching Alpha",
            "running",
            Some(0.2),
            "java",
            "Preparing Java",
            1.0,
        );
        let o = p.update(Some(&g), std::slice::from_ref(&t1)).unwrap();
        assert_eq!(
            (o.phase, o.progress, o.text.as_str()),
            ("preparing", 0.2, "Preparing Java")
        );
        match &o.view {
            PanelView::Preparing(s) => assert_eq!(
                s.iter().map(|(_, st)| *st).collect::<Vec<_>>(),
                ["done", "active", "todo", "todo"]
            ),
            v => panic!("{v:?}"),
        }
        assert!(
            p.update(Some(&g), std::slice::from_ref(&t1)).is_none(),
            "same step: no redraw"
        );
        // the step never goes backwards
        let back = ltask(
            "t",
            "Launching Alpha",
            "running",
            Some(0.3),
            "files",
            "Verifying",
            1.0,
        );
        match p.update(Some(&g), &[back]).unwrap().view {
            PanelView::Preparing(s) => assert_eq!(s[1].1, "active"),
            v => panic!("{v:?}"),
        }
        let run = json!({"state": "running", "started": 9});
        let o = p.update(Some(&run), &[]).unwrap();
        assert_eq!((o.view, o.sound), (PanelView::Running, Some("ready")));
        let crash = json!({"state": "crashed", "exit_code": 1, "started": 9});
        let o = p.update(Some(&crash), &[]).unwrap();
        assert_eq!(o.sound, Some("error"));
        assert_eq!(o.view, PanelView::Failed("The game stopped with an error (code 1). Repair checks the game files, or open the console to read what happened.".into()));
        p.dismiss(Some(&crash), &[]);
        assert_eq!(
            p.update(Some(&crash), &[]).unwrap().view,
            PanelView::Idle,
            "dismissed for this launch"
        );
        // a failed launch task (no crash) says why, or the generic line
        let mut p = StatusPanel::new(&i);
        let mut bad = ltask("t2", "Launching Alpha", "error", None, "", "", 2.0);
        bad.error = "No Java".into();
        assert_eq!(
            p.update(None, &[bad.clone()]).unwrap().view,
            PanelView::Failed("No Java".into())
        );
        bad.error.clear();
        let mut p = StatusPanel::new(&i);
        assert_eq!(
            p.update(None, &[bad]).unwrap().view,
            PanelView::Failed("The game could not start.".into())
        );
        assert_eq!(steps("horizon").len(), 2);
    }

    #[test]
    fn right_now_rows() {
        let mut games = Map::new();
        games.insert("a".into(), json!({"instance_id": "a", "state": "running"}));
        games.insert(
            "b".into(),
            json!({"instance_id": "b", "state": "preparing"}),
        );
        games.insert("c".into(), json!({"instance_id": "c", "state": "stopped"}));
        let tasks = vec![
            task("d1", "Installing mod", "running", Some(0.5), "", 1.0),
            task("d2", "Launching A", "running", None, "", 1.0),
            task("d3", "Pack", "running", None, "", 1.0),
        ];
        let rows = now_rows(&games, &tasks, &[("a".into(), "Alpha".into())]);
        assert_eq!(rows.len(), 4);
        assert_eq!(
            rows[0],
            NowRow::Game {
                instance_id: "a".into(),
                name: "Alpha".into(),
                state: "Running".into(),
                button: "Stop".into()
            }
        );
        assert!(
            matches!(&rows[1], NowRow::Game { name, button, .. } if name == "Instance" && button == "Cancel")
        );
        assert_eq!(
            rows[2],
            NowRow::Download {
                id: "d1".into(),
                name: "Installing mod".into(),
                text: "50%".into(),
                progress: Some(0.5)
            }
        );
        assert!(matches!(&rows[3], NowRow::Download { text, .. } if text == "Working"));
    }

    #[test]
    fn side_cards() {
        assert_eq!(
            account_card(&json!({"accounts": [], "active": null})),
            AccountCard::Add {
                title: "Add a profile".into(),
                text: "You need one to play".into()
            }
        );
        match account_card(
            &json!({"accounts": [{"id": "a", "name": "A", "type": "microsoft"}, {"id": "b", "name": "B"}], "active": "a"}),
        ) {
            AccountCard::Active {
                name, kind, others, ..
            } => assert_eq!(
                (name.as_str(), kind.as_str(), others),
                (
                    "A",
                    "Microsoft",
                    vec![("b".into(), "B".into(), "Offline".into())]
                )
            ),
            c => panic!("{c:?}"),
        }
        assert_eq!(community_card(&json!({})), None);
        assert_eq!(
            community_card(&json!({"community_url": "https://discord.gg/x?y=1"}))
                .unwrap()
                .1,
            "discord.gg"
        );
        assert_eq!(
            community_card(&json!({"community_url": "https://u:p@host.example:8080/a"}))
                .unwrap()
                .1,
            "host.example"
        );
        let s = instances_section(
            &(0..8)
                .map(|i| inst(&i.to_string(), "n", 0.0))
                .collect::<Vec<_>>(),
        );
        assert_eq!(
            (s.shown.len(), s.count, s.all_link.as_deref()),
            (6, 8, Some("All instances"))
        );
        assert_eq!(
            instances_section(&[]).empty_note.as_deref(),
            Some("None yet. Add your first with the plus button.")
        );
        let (id, kind, label) = instance_chip(&inst("a", "Alpha", 0.0), Some("running"), &[], "");
        assert_eq!((id, kind, label.as_str()), ("running", "ok", "Running"));
        assert_eq!(
            instance_chip(&inst("a", "Alpha", 0.0), None, &[], "red").0,
            "repair"
        );
        assert_eq!(row_menu(&inst("a", "A", 0.0)).len(), 3);
    }

    #[test]
    fn server_cards_are_text_only_and_gate_joining() {
        let s = json!({"id": "s1", "name": "My <b>Server</b>", "address": "play.x.net"});
        let inst = json!({"name": "Alpha", "mc_version": "1.21.1"});
        let ok = json!({"ok": true, "online": 3, "max": 20, "motd": "<script>x</script>", "latency_ms": 40, "favicon": "data:image/png;base64,AAA"});
        let c = server_card(&s, Some(&ok), false, Some(&inst));
        assert_eq!(
            (c.state, c.count.as_str(), c.latency_ms, c.can_join),
            ("online", "3/20", Some(40), true)
        );
        assert_eq!(
            c.motd, "<script>x</script>",
            "kept as plain text; the window never parses markup"
        );
        assert_eq!(c.favicon.as_deref(), Some("data:image/png;base64,AAA"));
        assert_eq!(c.join_label, "Join My <b>Server</b> with Alpha");
        assert!(server_card(
            &s,
            Some(&json!({"ok": true, "favicon": "http://evil/x.png"})),
            false,
            None
        )
        .favicon
        .is_none());
        let off = server_card(
            &s,
            Some(&json!({"ok": false})),
            false,
            Some(&json!({"name": "Old", "mc_version": "1.12"})),
        );
        assert_eq!(
            (
                off.state,
                off.count.as_str(),
                off.motd.as_str(),
                off.can_join
            ),
            ("offline", "Offline", "No answer", false)
        );
        assert!(off.join_title.is_some());
        assert_eq!(server_card(&s, None, true, None).state, "checking");
        assert_eq!(server_card(&s, None, false, None).motd, "play.x.net");
        assert_eq!(
            server_card(&s, None, false, None).join_label,
            "Join My <b>Server</b>"
        );
        assert_eq!(join_arg("s1"), json!({"kind": "home_server", "id": "s1"}));
        assert_eq!(
            add_server_call("N", "a:1"),
            ("add_home_server", vec![json!("N"), json!("a:1")])
        );
        assert!(
            should_ping(&[json!(1)], None, 5)
                && !should_ping(&[json!(1)], Some(1000), 100_000)
                && should_ping(&[json!(1)], Some(1000), 200_000)
                && !should_ping(&[], None, 0)
        );
        assert_eq!(
            remove_server_dialog("S").1,
            "It is taken off Home. You can add it again."
        );
    }

    #[test]
    fn horizon_card_states() {
        assert!(horizon_card(&json!({"supported": false}), None)
            .body
            .contains("does not publish"));
        let install = horizon_card(&json!({"supported": true, "step": "install"}), None);
        assert_eq!(install.primary_link.as_deref(), Some("Set up Horizon"));
        let st = json!({"supported": true, "step": "ready", "minecraft": "1.21", "builds": [{"title": "Build 5"}]});
        let c = horizon_card(&st, None);
        assert_eq!(
            (
                c.badge.clone().unwrap().1,
                c.build_line.as_deref(),
                c.check_button.is_some()
            ),
            ("ok", Some("Build 5 · Minecraft 1.21"), true)
        );
        let up = horizon_card(&st, Some(&json!({"installed": false, "title": "Build 6"})));
        assert_eq!(
            (
                up.update_badge.is_some(),
                up.update_line.as_deref(),
                up.primary_link.as_deref(),
                up.check_button.is_none()
            ),
            (
                true,
                Some("Build 6 is available."),
                Some("Update on the Horizon page"),
                true
            )
        );
        let newest = horizon_card(
            &json!({"supported": true, "step": "prepare", "minecraft": "1.21", "builds": []}),
            Some(&json!({"installed": true})),
        );
        assert_eq!(
            (newest.newest.is_some(), newest.badge.unwrap().1),
            (true, "warn")
        );
    }

    #[test]
    fn the_generated_changelog_covers_releases_after_1_0_7() {
        assert_eq!(bundled_changelog("1.2.0").0, "1.2.0");
        assert_eq!(bundled_changelog("v1.2.0").0, "1.2.0");
        assert_eq!(bundled_changelog("1.1.5").0, "1.1.1"); // newest not newer
        assert_eq!(bundled_changelog("1.0.7").0, "1.0.7"); // older than the json: the compiled table
    }

    #[test]
    fn notes_and_stats() {
        let short = notes_block(&[(String::new(), vec!["a".into(), "b".into()])]);
        assert!(!short.collapsible);
        let long = notes_block(&[(String::new(), (0..6).map(|i| i.to_string()).collect())]);
        assert!(long.collapsible);
        assert_eq!(
            long.sections[0]
                .1
                .iter()
                .filter(|(_, extra)| *extra)
                .count(),
            2
        );
        assert!(notes_block(&[(String::new(), vec!["x".repeat(201)])]).collapsible);
        assert_eq!(show_toggle_label(true), "Show less");
        let (v, _, secs) = bundled_changelog("1.0.7");
        assert_eq!((v.as_str(), secs[0].1.len()), ("1.0.7", 2));
        assert!(release_notes(&json!({"sections": []})).is_none());
        assert_eq!(release_notes(&json!({"version": "1.1.0", "date": "2026-11-10", "sections": [{"title": "Fixed", "items": ["a"]}]})).unwrap().2, vec![("Fixed".to_string(), vec!["a".to_string()])]);
        let tiles = stat_tiles(Some(
            &json!({"playtime_s": 7300, "instances": 3, "launches": 9, "mods": 40}),
        ));
        assert_eq!(
            tiles.iter().map(|t| t.value).collect::<Vec<_>>(),
            [2, 3, 9, 40]
        );
        assert!(stat_tiles(None).iter().all(|t| t.loading && t.value == 0));
        assert!(update_banner(&Ok(
            json!({"update": {"state": "available", "latest": "1.2.0"}})
        ))
        .unwrap()
        .0
        .contains("1.2.0"));
        assert!(update_banner(&Ok(json!({"update": {"state": "none"}}))).is_none());
        assert!(
            update_banner(&Err(ApiError {
                code: "x".into(),
                message: "m".into(),
                details: json!({})
            }))
            .is_none(),
            "a failed read just means no banner"
        );
        assert_eq!(broken_notice(&["a".into(), "b".into()]).unwrap().1, "a, b");
        assert!(broken_notice(&[]).is_none());
    }

    #[test]
    fn compose_follows_the_registry_for_every_layout() {
        let all = |_: &str| true;
        let v = piece_order(&compose("vortex", &all));
        assert_eq!(
            v,
            [
                "banner",
                "hero",
                "changelog",
                "stats",
                "servers",
                "account",
                "status",
                "instances",
                "horizon",
                "community",
                "broken"
            ]
        );
        let no_community = |p: &str| p != "community" && p != "broken";
        assert!(!piece_order(&compose("vortex", &no_community)).contains(&"community".to_string()));
        // Crit: the figure first, then the card
        assert_eq!(piece_order(&compose("critlayout", &all))[0], "hero");
        // XMCL: the news heading and the Launch control in the current-instance section
        let x = compose("xmcllayout", &all);
        let flat = format!("{x:?}");
        assert!(
            flat.contains("News")
                && flat.contains("Current Instance")
                && piece_order(&x).contains(&"launch".to_string())
        );
        // Leather: its own launch, an empty home region is skipped
        let l = compose("leatherlayout", &|p| p == "banner");
        assert_eq!(piece_order(&l), ["banner"]);
        assert!(
            !format!("{l:?}").contains("lr-home"),
            "empty skipEmpty region is dropped"
        );
        // the grid class carries the layout's css
        assert!(format!("{:?}", compose("vortex", &all)).contains("home-grid"));
        assert_eq!(compose("nonsense", &all), compose("vortex", &all));
        // every layout places every piece it names exactly once
        for id in ["vortex", "prismlayout", "xmcllayout", "critlayout"] {
            let o = piece_order(&compose(id, &all));
            let mut u = o.clone();
            u.sort();
            u.dedup();
            assert_eq!(o.len(), u.len(), "{id}");
        }
    }

    #[test]
    fn activity_runs_only_when_seen() {
        let mut a = Activity::new();
        assert!(a.active() && a.seen());
        a.focused = false;
        assert!(
            !a.active() && a.seen(),
            "an unfocused window is still in view"
        );
        a.in_view = false;
        assert!(!a.seen());
        assert_eq!(quick_actions().len(), 3);
        assert_eq!(mark_letter("alpha"), "A");
    }

    #[test]
    fn the_week_splits_sessions_at_local_midnight() {
        let day = 86400;
        let now = 100 * day + 3600; // 01:00 on day 100, UTC
        let utc = |_| 0;
        // 23:00-01:00 over midnight, a session 6 days ago, one a week ago (outside)
        let log = [(now, 7200), (94 * day + 100, 100), (93 * day + 100, 100)];
        assert_eq!(week_play(&log, now, &utc), [100, 0, 0, 0, 0, 3600, 3600]);
        // two hours east the same session lies inside today
        assert_eq!(week_play(&[(now, 7200)], now, &|_| 7200)[6], 7200);
        assert_eq!(week_bars(&[0, 0, 0, 0, 0, 50, 100])[5..], [0.5, 1.0]);
        assert_eq!(week_bars(&[0; 7]), vec![0.0; 7]);
        assert_eq!(week_total(125), "2 min");
        assert_eq!(week_total(9000), "2.5 h");
        assert_eq!(week_total(39600), "11 h");
        assert_eq!(
            recent_play(Some(&json!({"recent_play": [[5, 6]]}))),
            [(5, 6)]
        );
        assert!(recent_play(Some(&json!({}))).is_empty());
    }

    #[test]
    fn the_mods_tile_offers_update_all_only_for_java_mods_with_updates() {
        let fabric = json!({"loader": "fabric"});
        let mut m = Mods::default();
        assert_eq!(mods_tile(Some(&fabric), &m).count, "\u{2026}");
        m.count = Some(214);
        m.updates = Some(Ok(3));
        let t = mods_tile(Some(&fabric), &m);
        assert_eq!(
            (t.count.as_str(), t.line.as_str(), t.action),
            ("214", "3 updates ready", ModsAction::UpdateAll)
        );
        let hz = json!({"type": "horizon"});
        assert_eq!(mods_tile(Some(&hz), &m).action, ModsAction::Open);
        m.updates = Some(Ok(0));
        assert_eq!(mods_tile(Some(&fabric), &m).action, ModsAction::Open);
        m.task = Some("t".into());
        assert_eq!(mods_tile(Some(&fabric), &m).action, ModsAction::None);
        let vanilla = json!({"loader": null});
        assert_eq!(mods_tile(Some(&vanilla), &m).action, ModsAction::None);
        assert_eq!(mods_tile(None, &m).count, "0");
    }
}
