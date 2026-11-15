//! pages/instances/importwizard.js and import_loader.js: bring an instance over from another launcher. Sources, what to
//! take, review, progress, done. The review is the same one modpacks and zips use (`review`); the wizard only holds source
//! ids. It blocks on the backend, so drive it from a worker thread; the view redraws from `screen` after each step.

use super::content::{load_builds, Builds};
use super::port::*;
use super::review::ReviewForm;
use crate::i18n::{t, t_count, t_with};
use crate::kit::format::{format_bytes, format_memory};
use crate::kit::play::loader_name;
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub fn category_name(id: &str) -> String {
    let key = format!("import.cat_{id}");
    if crate::i18n::has_key(&key) {
        t(&key)
    } else {
        id.into()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SourceRow {
    pub id: String,
    pub name: String,
    /// The problem, else "version · loader".
    pub line: String,
    pub path: String,
    pub disabled: bool,
    pub partly: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub launcher: String,
    pub rows: Vec<SourceRow>,
}

pub fn source_row(s_: &Value) -> SourceRow {
    let loader = if s(s_, "loader").is_empty() {
        None
    } else {
        Some(format!(
            "{} {}",
            s(s_, "loader_label"),
            s(s_, "loader_version")
        ))
    };
    let ver = if s(s_, "mc_version").is_empty() {
        t("import.version_not_stated")
    } else {
        s(s_, "mc_version").into()
    };
    let line = [Some(ver), loader]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ");
    SourceRow {
        id: s(s_, "id").into(),
        name: s(s_, "name").into(),
        line: if s(s_, "problem").is_empty() {
            line
        } else {
            s(s_, "problem").into()
        },
        path: s(s_, "path").into(),
        disabled: !s(s_, "problem").is_empty(),
        partly: !arr(s_, "unsupported").is_empty(),
    }
}

/// Grouped by launcher in first-seen order.
pub fn groups(sources: &[Value]) -> Vec<Group> {
    let mut out: Vec<Group> = vec![];
    for src in sources {
        let l = s(src, "launcher");
        match out.iter_mut().find(|g| g.launcher == l) {
            Some(g) => g.rows.push(source_row(src)),
            None => out.push(Group {
                launcher: l.into(),
                rows: vec![source_row(src)],
            }),
        }
    }
    out
}

pub fn steps() -> [String; 4] {
    [
        t("import.track_source"),
        t("import.track_choose"),
        t("import.track_review"),
        t("import.track_copy"),
    ]
}

// ---- the "what to bring" step ----

#[derive(Debug, Clone, PartialEq)]
pub struct CatRow {
    pub id: String,
    pub label: String,
    pub on: bool,
    pub facts: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PreviewView {
    pub name: String,
    pub blocked: Option<String>,
    pub rows: Vec<CatRow>,
    pub will_copy: String,
    /// (title, body) of the disk warning.
    pub disk: Option<(String, String)>,
    pub left_out: Option<(String, String, String)>,
    /// The Continue button is enabled.
    pub ready: bool,
}

pub fn preview_view(r: &Value, chosen: &BTreeSet<String>) -> PreviewView {
    let cats = arr(r, "categories");
    let size: f64 = cats
        .iter()
        .filter(|c| chosen.contains(s(c, "id")))
        .map(|c| c["bytes"].as_f64().unwrap_or(0.0))
        .sum();
    let free = r["disk"]["free"].as_f64().unwrap_or(-1.0);
    let margin = r["disk"]["margin"].as_f64().unwrap_or(0.0);
    let fits = free < 0.0 || free >= size + margin;
    let left: Vec<&str> = arr(r, "left_out")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let blocked = Some(s(r, "blocked").to_string()).filter(|b| !b.is_empty());
    PreviewView {
        name: s(r, "name").into(),
        rows: cats
            .iter()
            .map(|c| CatRow {
                id: s(c, "id").into(),
                label: category_name(s(c, "id")),
                on: chosen.contains(s(c, "id")),
                facts: format!(
                    "{} · {}",
                    t_count("common.files", c["files"].as_i64().unwrap_or(0), &[]),
                    format_bytes(c["bytes"].as_f64().unwrap_or(0.0), true)
                ),
            })
            .collect(),
        will_copy: t_with("import.will_copy", &[("size", &format_bytes(size, true))]),
        disk: (!fits).then(|| {
            (
                t("import.not_enough_space"),
                t_with(
                    "import.space_needed",
                    &[
                        ("needed", &format_bytes(size + margin, true)),
                        ("free", &format_bytes(free, true)),
                    ],
                ),
            )
        }),
        left_out: (!left.is_empty()).then(|| {
            (
                t("import.stays_behind"),
                t("import.stays_behind_note"),
                left.join(", "),
            )
        }),
        ready: chosen.iter().any(|c| cats.iter().any(|x| s(x, "id") == c))
            && fits
            && blocked.is_none(),
        blocked,
    }
}

// ---- the loader section of the review ----

/// What the wizard sends: Minecraft, loader, loader build. It starts as what the review found.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Choice {
    pub mc: String,
    pub loader: String,
    pub build: String,
}

pub enum LoaderState {
    /// No loader: plain Minecraft.
    Vanilla,
    NeedsMinecraft(String),
    Builds(Builds),
}

pub struct LoaderSection {
    pub choice: Choice,
    pub notes: Vec<String>,
}

impl LoaderSection {
    pub fn new(r: &Value) -> Self {
        let from = match s(r, "loader_from") {
            "stated" => Some("import.loader_from_stated"),
            "mods" => Some("import.loader_from_mods"),
            "folder" => Some("import.loader_from_folder"),
            _ => None,
        };
        let counts = &r["detected"]["counts"];
        let mut notes = vec![];
        if !s(r, "loader").is_empty() {
            if let Some(k) = from {
                notes.push(t_count(
                    k,
                    counts
                        .get(s(r, "loader"))
                        .and_then(Value::as_i64)
                        .unwrap_or(0),
                    &[
                        ("loader", &loader_name(s(r, "loader"))),
                        (
                            "total",
                            &r["detected"]["mods_read"].as_i64().unwrap_or(0).to_string(),
                        ),
                    ],
                ));
            }
        } else {
            notes.push(t("import.loader_not_found"));
        }
        if s(r, "mc_from") == "mods" {
            notes.push(t_with("import.mc_from_mods", &[("mc", s(r, "mc_version"))]));
        }
        Self {
            choice: Choice {
                mc: s(r, "mc_version").into(),
                loader: s(r, "loader").into(),
                build: s(r, "loader_version").into(),
            },
            notes,
        }
    }
    pub fn set_mc(&mut self, mc: &str) {
        self.choice.mc = mc.trim().into();
        self.choice.build.clear();
    }
    pub fn set_loader(&mut self, loader: &str) {
        self.choice.loader = loader.into();
        self.choice.build.clear();
    }
    /// The builds for the current pair (the view calls this after every change and drops stale answers by `turn`).
    pub fn redraw(&mut self, api: &dyn Api) -> LoaderState {
        if self.choice.loader.is_empty() {
            self.choice.build.clear();
            return LoaderState::Vanilla;
        }
        if self.choice.mc.is_empty() {
            return LoaderState::NeedsMinecraft(t("import.loader_needs_minecraft"));
        }
        self.choice.build.clear();
        let b = load_builds(api, &self.choice.loader, &self.choice.mc, "");
        if let Builds::Ready { chosen, .. } = &b {
            self.choice.build = chosen.clone();
        }
        LoaderState::Builds(b)
    }
    pub fn pick_build(&mut self, v: &str) {
        self.choice.build = v.into();
    }
}

// ---- what only a folder has ----

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Extra {
    pub use_java: bool,
    pub identify: bool,
    pub move_: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExtrasView {
    pub memory: String,
    pub window: String,
    /// (title, java path, body) and whether the checkbox is offered.
    pub java: Option<(String, String, String, bool)>,
    pub identify: Option<(String, String, String)>,
}

pub fn extras_view(r: &Value) -> ExtrasView {
    let (w, h) = (
        r["width"].as_i64().unwrap_or(0),
        r["height"].as_i64().unwrap_or(0),
    );
    let mem = format_memory(r["memory_mb"].as_f64().unwrap_or(0.0));
    let java = &r["java"];
    ExtrasView {
        memory: if r["memory_stated"] == json!(true) {
            mem
        } else {
            t_with("import.memory_default", &[("size", &mem)])
        },
        window: if w > 0 && h > 0 {
            format!("{w} × {h}")
        } else {
            t("import.window_default")
        },
        java: (!s(java, "path").is_empty()).then(|| {
            let ok = java["ok"] == json!(true);
            (
                t("import.own_java"),
                s(java, "path").into(),
                if ok {
                    t("import.java_runs_with_your_rights")
                } else {
                    t_with("import.java_refused", &[("reason", s(java, "reason"))])
                },
                ok,
            )
        }),
        identify: (r["identify"]["mods"].as_i64().unwrap_or(0) > 0).then(|| {
            let n = r["identify"]["mods"].as_i64().unwrap_or(0);
            (
                t("import.update_tracking"),
                t_count("import.identify_mods", n, &[]),
                t_with(
                    "import.identify_note",
                    &[("host", s(&r["identify"], "host"))],
                ),
            )
        }),
    }
}

// ---- the wizard ----

#[derive(Debug, Clone, PartialEq)]
pub enum Screen {
    Loading,
    Sources(Vec<Group>),
    /// Nothing found.
    NoSources {
        title: String,
        body: String,
    },
    Banner {
        danger: bool,
        title: String,
        body: String,
        back: Back,
    },
    Preview(PreviewView),
    Review,
    Progress {
        name: String,
        task: String,
    },
    Done {
        name: String,
        lines: Vec<String>,
        note: Option<String>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Back {
    Sources,
    Review,
    TryAgain,
}

impl Screen {
    /// The step marker (1..=4) or None for screens without one.
    pub fn step(&self) -> Option<usize> {
        match self {
            Screen::Sources(_) => Some(1),
            Screen::Preview(_) => Some(2),
            Screen::Review => Some(3),
            Screen::Progress { .. } => Some(4),
            _ => None,
        }
    }
}

pub struct Wizard {
    pub screen: Screen,
    pub sources: Vec<Value>,
    /// The source id whose review the backend still holds.
    pub reviewing: Option<String>,
    review: Option<Value>,
    chosen: BTreeSet<String>,
    pub form: Option<ReviewForm>,
    pub loader: Option<LoaderSection>,
    pub extra: Extra,
    /// The new instance once the import finished.
    pub result: Option<Value>,
}

fn danger(title: String, body: String, back: Back) -> Screen {
    Screen::Banner {
        danger: true,
        title,
        body,
        back,
    }
}

impl Wizard {
    pub fn new(source: Option<Value>) -> Self {
        Self {
            screen: Screen::Loading,
            sources: source.into_iter().collect(),
            reviewing: None,
            review: None,
            chosen: BTreeSet::new(),
            form: None,
            loader: None,
            extra: Extra::default(),
            result: None,
        }
    }

    pub fn load(&mut self, api: &dyn Api) {
        self.screen = Screen::Loading;
        match api.call("list_import_sources", vec![]) {
            Ok(v) => {
                self.sources = arr(&v, "sources").to_vec();
                self.draw_sources();
            }
            Err(e) => self.screen = danger(t("import.could_not_look"), e.message, Back::TryAgain),
        }
    }

    pub fn draw_sources(&mut self) {
        self.screen = if self.sources.is_empty() {
            Screen::NoSources {
                title: t("import.nothing_found"),
                body: t("import.nothing_found_body"),
            }
        } else {
            Screen::Sources(groups(&self.sources))
        };
    }

    /// "Choose a folder": a single usable result goes straight to its review.
    pub fn pick_folder(&mut self, api: &dyn Api) {
        match api.call("pick_import_folder", vec![]) {
            Ok(v) if v.is_null() => {}
            Ok(v) => {
                let fresh = arr(&v, "sources").to_vec();
                if fresh.len() == 1 && s(&fresh[0], "problem").is_empty() {
                    let id = s(&fresh[0], "id").to_string();
                    self.preview(api, &id, s(&fresh[0], "name"));
                    return;
                }
                let seen: Vec<&str> = fresh.iter().map(|f| s(f, "id")).collect();
                let rest: Vec<Value> = self
                    .sources
                    .iter()
                    .filter(|o| !seen.contains(&s(o, "id")))
                    .cloned()
                    .collect();
                self.sources = fresh.iter().cloned().chain(rest).collect();
                self.draw_sources();
            }
            Err(e) => self.screen = danger(t("import.folder_not_usable"), e.message, Back::Sources),
        }
    }

    pub fn preview(&mut self, api: &dyn Api, id: &str, name: &str) {
        let _ = name;
        self.screen = Screen::Loading;
        let r = match api.call("review_source_import", vec![json!(id)]) {
            Ok(r) => r,
            Err(e) => {
                self.screen = danger(t("import.cannot_import"), e.message, Back::Sources);
                return;
            }
        };
        self.reviewing = Some(id.into());
        self.chosen = arr(&r, "categories")
            .iter()
            .filter(|c| c["on"] == json!(true))
            .map(|c| s(c, "id").to_string())
            .collect();
        self.screen = Screen::Preview(preview_view(&r, &self.chosen));
        self.review = Some(r);
    }

    pub fn toggle_category(&mut self, id: &str, on: bool) {
        if on {
            self.chosen.insert(id.into());
        } else {
            self.chosen.remove(id);
        }
        if let Some(r) = &self.review {
            self.screen = Screen::Preview(preview_view(r, &self.chosen));
        }
    }

    /// Continue: the review of what was found, with what only a folder has.
    pub fn to_review(&mut self) {
        let Some(r) = &self.review else { return };
        self.form = Some(ReviewForm::new(r));
        self.loader = Some(LoaderSection::new(r));
        self.extra = Extra::default();
        self.screen = Screen::Review;
    }

    /// Back from the review to the category step (the source is reviewed again, as in the JS).
    pub fn back_to_preview(&mut self, api: &dyn Api) {
        let id = self.reviewing.clone().unwrap_or_default();
        self.preview(api, &id, "");
    }

    /// The install options the Import button sends, only when the shared gate is open.
    pub fn options(&self) -> Option<Value> {
        let a = self.form.as_ref()?.confirm()?;
        let c = &self.loader.as_ref()?.choice;
        let mc = if s(&a, "mc_version").is_empty() {
            c.mc.clone()
        } else {
            s(&a, "mc_version").into()
        };
        Some(
            json!({"name": a["name"], "mc_version": mc, "categories": self.chosen.iter().collect::<Vec<_>>(), "confirmed": true,
            "accept_programs": a["accept_programs"], "use_args": a["use_args"], "use_java": self.extra.use_java,
            "identify": self.extra.identify, "move": self.extra.move_, "prepare": true, "loader": c.loader, "loader_version": c.build}),
        )
    }

    /// Start the copy. Returns the task id to wait on, or None (the screen says why).
    pub fn install(&mut self, api: &dyn Api) -> Option<String> {
        let (Some(r), Some(options)) = (&self.review, self.options()) else {
            return None;
        };
        let handle = s(r, "handle").to_string();
        match api.call("install_source_import", vec![json!(handle), options]) {
            Err(e) => {
                self.screen = danger(t("import.cannot_import"), e.message, Back::Review);
                None
            }
            Ok(made) => {
                self.reviewing = None;
                let task = s(&made["task"], "id").to_string();
                self.result = Some(made["instance"].clone());
                self.screen = Screen::Progress {
                    name: s(&made["instance"], "name").into(),
                    task: task.clone(),
                };
                Some(task)
            }
        }
    }

    /// The task ended.
    pub fn finished(&mut self, state: &str, error: Option<&str>, info: Option<&Value>) {
        let inst = self.result.clone().unwrap_or(Value::Null);
        if state == "done" {
            let i = info.cloned().unwrap_or(Value::Null);
            let n = |k: &str| i.get(k).and_then(Value::as_i64).unwrap_or(0);
            let mut lines = vec![t_count(
                "import.copied",
                n("files"),
                &[(
                    "size",
                    &format_bytes(i.get("bytes").and_then(Value::as_f64).unwrap_or(0.0), true),
                )],
            )];
            lines.push(if i["prepared"] == json!(true) {
                t("import.game_ready")
            } else {
                let why = Some(s(&i, "prepare_error"))
                    .filter(|x| !x.is_empty())
                    .map_or_else(|| t("import.game_not_ready_unknown"), String::from);
                t_with("import.game_not_ready", &[("reason", &why)])
            });
            if n("checked") > 0 {
                lines.push(t_with(
                    "import.identified",
                    &[
                        ("matched", &n("identified").to_string()),
                        ("checked", &n("checked").to_string()),
                    ],
                ));
            }
            if i["lookup_failed"] == json!(true) {
                lines.push(t("import.lookup_failed"));
            }
            for (k, key) in [
                ("moved", "import.moved"),
                ("kept", "import.kept"),
                ("missing", "import.missing"),
            ] {
                if n(k) > 0 {
                    lines.push(t_count(key, n(k), &[]));
                }
            }
            self.screen = Screen::Done {
                name: t_with("import.name_is_ready", &[("name", s(&inst, "name"))]),
                note: (i["prepared"] != json!(true)).then(|| t("import.first_start_note")),
                lines,
            };
        } else {
            self.result = None;
            let failed = state == "error";
            self.screen = Screen::Banner {
                danger: failed,
                title: if failed {
                    t("import.import_failed")
                } else {
                    t("import.import_cancelled")
                },
                body: if failed {
                    error.unwrap_or("").into()
                } else {
                    t("import.nothing_changed")
                },
                back: Back::TryAgain,
            };
        }
    }

    /// The dialog closed: a held review is dropped, and the instance (if any) is the dialog's result.
    pub fn close(&mut self, api: &dyn Api) -> Option<Value> {
        if let Some(id) = self.reviewing.take() {
            let _ = api.call("discard_source_import", vec![json!(id)]); // already gone
        }
        self.result.take()
    }
}

/// `cancel_task` for the progress screen (it just finished is not an error).
pub fn cancel(api: &dyn Api, task: &str) {
    let _ = api.call("cancel_task", vec![json!(task)]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::port::testkit::*;
    const GB: f64 = 1_073_741_824.0;

    fn src(id: &str, launcher: &str, problem: &str) -> Value {
        json!({"id":id,"kind":"prism","launcher":launcher,"name":format!("n{id}"),"path":"/p","mc_version":"1.21.1","loader":"neoforge","loader_label":"NeoForge","loader_version":"21.1","unsupported":[],"problem":problem})
    }
    fn review(extra: Value) -> Value {
        let mut r = crate::pages::review::sample(
            json!({"kind":"instance","format":"launcher","handle":"a1","name":"Forge survival","source":"launcher","source_name":"Minecraft Launcher",
            "program_count":1,"programs":["config/tools/setup.bat"],"jvm_args":"-javaagent:agent.jar","args":[{"arg":"-javaagent:agent.jar","level":"red","reason":"agent"}],
            "categories":[{"id":"mods","files":42,"bytes":0.4*GB,"on":true},{"id":"saves","files":1400,"bytes":2.8*GB,"on":true},{"id":"screenshots","files":82,"bytes":0.09*GB,"on":false}],
            "left_out":["journeymap"],"java":{"path":"/usr/bin/java","ok":true,"reason":""},"memory_mb":6144,"memory_stated":true,"width":1280,"height":720,
            "disk":{"free":80.0*GB,"margin":256.0*1024.0*1024.0,"ok":true},"identify":{"host":"api.modrinth.com","mods":42},"blocked":""}),
        );
        for (k, v) in extra.as_object().unwrap() {
            r[k] = v.clone();
        }
        r
    }

    #[test]
    fn sources_are_grouped_and_problems_disabled() {
        crate::i18n::set_locale("en");
        let g = groups(&[
            src("1", "Prism", ""),
            src("2", "Official", "never started"),
            src("3", "Prism", ""),
        ]);
        assert_eq!(g.len(), 2);
        assert_eq!(g[0].launcher, "Prism");
        assert_eq!(g[0].rows.len(), 2);
        assert!(g[1].rows[0].disabled && g[1].rows[0].line == "never started");
        assert!(g[0].rows[0].line.contains("NeoForge 21.1"));
    }

    #[test]
    fn load_errors_and_empty() {
        let api = FakeApi::new();
        api.on(
            "list_import_sources",
            Err(err("filesystem", "The folder list could not be read.")),
        );
        let mut w = Wizard::new(None);
        w.load(&api);
        assert!(
            matches!(&w.screen, Screen::Banner { back: Back::TryAgain, body, .. } if body.contains("could not be read"))
        );
        let api = FakeApi::new();
        api.ok("list_import_sources", json!({"sources":[]}));
        w.load(&api);
        assert!(matches!(w.screen, Screen::NoSources { .. }));
    }

    #[test]
    fn category_step_keeps_the_disk_check_live() {
        crate::i18n::set_locale("en");
        let r = review(json!({"disk":{"free":3.0*GB,"margin":256.0*1024.0*1024.0,"ok":true}}));
        let mut chosen: BTreeSet<String> = ["mods".to_string(), "saves".to_string()].into();
        let v = preview_view(&r, &chosen);
        assert!(
            v.disk.is_some() && !v.ready,
            "3.2 GB + margin does not fit in 3 GB"
        );
        chosen.remove("saves");
        let v = preview_view(&r, &chosen);
        assert!(v.disk.is_none() && v.ready);
        chosen.clear();
        assert!(!preview_view(&r, &chosen).ready, "nothing chosen");
        let blocked = review(json!({"blocked":"Minecraft 0.0.1 is not in Mojang's version list"}));
        let c2: BTreeSet<String> = ["mods".to_string()].into();
        let v = preview_view(&blocked, &c2);
        assert!(v.blocked.is_some() && !v.ready);
        // unknown free space (-1) never blocks
        let unk = review(json!({"disk":{"free":-1,"margin":1,"ok":true}}));
        assert!(preview_view(&unk, &c2).disk.is_none());
    }

    #[test]
    fn full_import_flow_sends_the_exact_options() {
        crate::i18n::set_locale("en");
        let api = FakeApi::new();
        api.ok(
            "list_import_sources",
            json!({"sources":[src("a1","Prism","")]}),
        );
        api.ok("review_source_import", review(json!({"detected":{"mods_read":42,"counts":{"neoforge":40}},"loader_from":"mods","mc_from":"mods"})));
        api.ok(
            "install_source_import",
            json!({"instance":{"id":"i1","name":"Forge survival"},"task":{"id":"t1"}}),
        );
        api.ok("discard_source_import", json!(true));
        let mut w = Wizard::new(None);
        w.load(&api);
        w.preview(&api, "a1", "na1");
        assert_eq!(api.calls("review_source_import")[0], vec![json!("a1")]);
        w.toggle_category("screenshots", true);
        w.to_review();
        assert_eq!(w.screen.step(), Some(3));
        assert!(
            w.options().is_none(),
            "the program confirmation gates the import"
        );
        w.form.as_mut().unwrap().set_ok_programs(true);
        w.form.as_mut().unwrap().set_use_args(true);
        w.extra = Extra {
            use_java: true,
            identify: true,
            move_: false,
        };
        assert!(w.loader.as_ref().unwrap().notes.len() == 2);
        let o = w.options().unwrap();
        assert_eq!(o["categories"], json!(["mods", "saves", "screenshots"]));
        assert_eq!(
            (
                o["confirmed"].clone(),
                o["prepare"].clone(),
                o["accept_programs"].clone(),
                o["use_args"].clone()
            ),
            (json!(true), json!(true), json!(true), json!(true))
        );
        assert_eq!(
            (
                o["loader"].clone(),
                o["loader_version"].clone(),
                o["mc_version"].clone()
            ),
            (json!("fabric"), json!("0.16.9"), json!("1.21.1"))
        );
        assert_eq!(w.install(&api).as_deref(), Some("t1"));
        assert_eq!(w.reviewing, None, "the backend no longer holds the review");
        assert_eq!(api.calls("install_source_import")[0][0], json!("a1"));
        w.finished("done", None, Some(&json!({"files":1758,"bytes":3.3*GB,"missing":2,"identified":31,"checked":42,"lookup_failed":true,"moved":5,"kept":1,"prepared":false,"prepare_error":""})));
        let Screen::Done { lines, note, name } = &w.screen else {
            panic!()
        };
        assert_eq!(name, "Forge survival is ready");
        assert_eq!(lines.len(), 7, "{lines:?}");
        assert!(lines[1].contains("unknown error") && note.is_some());
        assert_eq!(w.close(&api).unwrap()["id"], "i1");
        assert!(api.calls("discard_source_import").is_empty());
    }

    #[test]
    fn closing_mid_review_discards_and_failures_go_back() {
        let api = FakeApi::new();
        api.ok("review_source_import", review(json!({})));
        api.ok("discard_source_import", json!(true));
        api.on(
            "install_source_import",
            Err(err("confirm_required", "Confirm the import first.")),
        );
        let mut w = Wizard::new(Some(src("a1", "Prism", "")));
        w.preview(&api, "a1", "");
        w.to_review();
        w.form.as_mut().unwrap().set_ok_programs(true);
        assert!(w.install(&api).is_none());
        assert!(matches!(
            &w.screen,
            Screen::Banner {
                back: Back::Review,
                danger: true,
                ..
            }
        ));
        assert!(w.close(&api).is_none());
        assert_eq!(api.calls("discard_source_import")[0], vec![json!("a1")]);
    }

    #[test]
    fn install_without_the_gate_sends_nothing() {
        let api = FakeApi::new();
        api.ok("review_source_import", review(json!({})));
        let mut w = Wizard::new(None);
        w.preview(&api, "a1", "");
        w.to_review();
        assert!(w.install(&api).is_none());
        assert!(api.calls("install_source_import").is_empty());
    }

    #[test]
    fn folder_picking() {
        let api = FakeApi::new();
        api.ok(
            "pick_import_folder",
            json!({"sources":[src("f1","Folder","")]}),
        );
        api.ok("review_source_import", review(json!({})));
        let mut w = Wizard::new(None);
        w.sources = vec![src("old", "Prism", "")];
        w.pick_folder(&api);
        assert!(
            matches!(w.screen, Screen::Preview(_)),
            "a single usable folder goes straight to its review"
        );
        let api = FakeApi::new();
        api.ok(
            "pick_import_folder",
            json!({"sources":[src("f1","Folder","bad"),src("old","Folder","")]}),
        );
        w.pick_folder(&api);
        let Screen::Sources(g) = &w.screen else {
            panic!()
        };
        assert_eq!(
            g[0].rows.len() + g.get(1).map_or(0, |x| x.rows.len()),
            2,
            "fresh first, no duplicates"
        );
        let api = FakeApi::new();
        api.ok("pick_import_folder", json!(null));
        w.pick_folder(&api);
        let api = FakeApi::new();
        api.on(
            "pick_import_folder",
            Err(err("validation", "No game files here.")),
        );
        w.pick_folder(&api);
        assert!(matches!(
            &w.screen,
            Screen::Banner {
                back: Back::Sources,
                ..
            }
        ));
    }

    #[test]
    fn loader_section_follows_the_choice() {
        crate::i18n::set_locale("en");
        let api = FakeApi::new();
        api.ok(
            "list_loader_versions",
            json!({"versions":[{"version":"21.1","recommended":true,"stable":true}]}),
        );
        let mut s_ = LoaderSection::new(&review(json!({"loader":"","mc_version":""})));
        assert!(s_.notes[0].contains("No loader"));
        assert!(matches!(s_.redraw(&api), LoaderState::Vanilla));
        s_.set_loader("neoforge");
        assert!(matches!(s_.redraw(&api), LoaderState::NeedsMinecraft(_)));
        s_.set_mc(" 1.21.1 ");
        assert!(matches!(
            s_.redraw(&api),
            LoaderState::Builds(Builds::Ready { .. })
        ));
        assert_eq!(
            s_.choice,
            Choice {
                mc: "1.21.1".into(),
                loader: "neoforge".into(),
                build: "21.1".into()
            }
        );
        s_.set_loader("");
        assert_eq!(s_.choice.build, "");
    }

    #[test]
    fn cancelled_and_failed_copies() {
        crate::i18n::set_locale("en");
        let mut w = Wizard::new(None);
        w.finished("cancelled", None, None);
        assert!(
            matches!(&w.screen, Screen::Banner { danger: false, body, .. } if body.contains("source was not changed"))
        );
        w.finished("error", Some("disk full"), None);
        assert!(
            matches!(&w.screen, Screen::Banner { danger: true, body, .. } if body == "disk full")
        );
        let e = extras_view(&review(
            json!({"java":{"path":"/j","ok":false,"reason":"not allowed"},"memory_stated":false,"width":0,"height":0}),
        ));
        assert!(e.java.unwrap().3 == false && e.window == t("import.window_default"));
    }
}
