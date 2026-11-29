//! pages/discover/install.js and discover/versions.js: the install flow (plan, confirm only when there is something to
//! decide, background install, result) and the versions drawer (every build of one project).

use super::content::parse_iso;
use super::discover::{verdict, Verdict};
use super::port::*;
use crate::i18n::{t, t_count, t_with};
use crate::kit::format::{civil_from_unix, format_date_in};
use crate::kit::play::{instance_label, Inst};
use crate::kit::ui::BannerKind;
use serde_json::{json, Value};

fn problem_blocks(problems: &[Value]) -> Vec<Block> {
    problems
        .iter()
        .map(|p| Block::Banner {
            kind: if s(p, "level") == "blocking" {
                BannerKind::Danger
            } else {
                BannerKind::Warning
            },
            title: None,
            body: s(p, "message").into(),
        })
        .collect()
}

fn item_list(items: &[Value]) -> Block {
    Block::List {
        label: t("discover_install.what_will_be_added"),
        items: items
            .iter()
            .filter(|i| s(i, "action") != "skip")
            .map(|i| {
                let mut notes = vec![];
                if s(i, "role") == "dependency" {
                    notes.push(t("discover_install.required_by_it"));
                }
                if s(i, "action") == "replace" {
                    notes.push(t("discover_install.replaces_the_installed_version"));
                }
                Item {
                    title: s(i, "title").into(),
                    sub: s(i, "version").into(),
                    notes,
                    source: s(i, "source").into(),
                    project_id: s(i, "project_id").into(),
                }
            })
            .collect(),
    }
}

/// A question: Cancel and the confirm button (danger when it destroys). `confirm: None` shows a single Close.
fn ask(
    ui: &dyn Ui,
    title: String,
    blocks: Vec<Block>,
    confirm: Option<(String, bool)>,
    extra: Vec<Button>,
) -> Reply {
    let has_confirm = confirm.is_some();
    let mut buttons = extra;
    if let Some((label, danger)) = confirm {
        buttons.push(Button::new(
            "confirm",
            label,
            if danger {
                ButtonKind::Danger
            } else {
                ButtonKind::Primary
            },
        ));
    }
    ui.ask(Ask {
        title,
        blocks,
        buttons,
        has_confirm,
    })
}

/// Which world a data pack goes into (None: nowhere, the person backed out or there are no worlds).
pub fn pick_world(
    api: &dyn Api,
    ui: &dyn Ui,
    instance_id: &str,
) -> Result<Option<String>, crate::bridge::ApiError> {
    let worlds = api.call("list_instance_worlds", vec![json!(instance_id)])?;
    let names: Vec<String> = worlds
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|w| w.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();
    if names.is_empty() {
        ask(
            ui,
            t("discover_install.no_worlds_yet"),
            vec![Block::Text {
                text: t("discover_install.data_packs_belong_to_a_world"),
                dim: true,
                warn: false,
            }],
            None,
            vec![],
        );
        return Ok(None);
    }
    let r = ask(
        ui,
        t("discover_install.which_world"),
        vec![
            Block::Text {
                text: t("discover_install.the_data_pack_is_added_to"),
                dim: true,
                warn: false,
            },
            Block::Select {
                label: t("common.world"),
                options: names.clone(),
            },
        ],
        Some((t("common.continue"), false)),
        vec![],
    );
    Ok(r.pressed("confirm")
        .then(|| names[r.selected.min(names.len() - 1)].clone()))
}

/// Install with no instance chosen: which one? Instances that can never take it are listed asleep, with the reason.
pub fn choose_instance(ui: &dyn Ui, hit: &Value, instances: &[Value]) -> Option<Value> {
    let mut blocks: Vec<Block> = instances
        .iter()
        .map(|i| {
            let label = instance_label(&Inst::from_value(i));
            let (hint, enabled) = match verdict(i, &without_browse_facts(hit)) {
                Verdict::Fits => (label, true),
                Verdict::Mismatch(_) => (
                    format!("{label} · {}", t("contentcard.not_for_this_version")),
                    true,
                ),
                Verdict::Refused(why) => (format!("{label} · {why}"), false),
            };
            Block::Choice {
                id: s(i, "id").into(),
                label: s(i, "name").into(),
                hint,
                enabled,
            }
        })
        .collect();
    let note = |text: String| Block::Text {
        text,
        dim: true,
        warn: false,
    };
    if blocks.is_empty() {
        blocks.push(note(t("discover.create_an_instance_to_install_content")));
    }
    // the name is in the body: in the title a long one would cut off the question
    blocks.insert(0, note(s(hit, "title").into()));
    let r = ask(ui, t("discover_install.add_to_which"), blocks, None, vec![]);
    let id = r.button?;
    instances.iter().find(|i| s(i, "id") == id).cloned()
}

/// A Horizon result's "cannot" was answered for one instance; the backend checks again for the chosen one.
fn without_browse_facts(hit: &Value) -> Value {
    let mut h = hit.clone();
    if let Some(o) = h.as_object_mut() {
        o.remove("cannot");
    }
    h
}

/// The refusal gate in front of every install of the unified page. None: do not install. Some(true): the person chose
/// "Add anyway" for another Minecraft version. Another loader never gets that button.
pub fn guard(ui: &dyn Ui, instance: &Value, hit: &Value) -> Option<bool> {
    let (why, anyway) = match verdict(instance, hit) {
        Verdict::Fits => return Some(false),
        Verdict::Mismatch(why) => (why, true),
        Verdict::Refused(why) => (why, false),
    };
    let mut blocks = vec![Block::Banner {
        kind: if anyway {
            BannerKind::Warning
        } else {
            BannerKind::Danger
        },
        title: None,
        body: why,
    }];
    if !anyway {
        blocks.push(Block::Text {
            text: t("discover_install.pick_another"),
            dim: true,
            warn: false,
        });
    }
    refuse(ui, s(hit, "title"), &blocks, anyway).then_some(true)
}

/// "Cannot add X", or "Add X anyway?" when "Add anyway" is offered; true when it was pressed.
fn refuse(ui: &dyn Ui, title: &str, blocks: &[Block], anyway: bool) -> bool {
    let reply = ask(
        ui,
        t_with(
            if anyway {
                "discover_install.add_anyway_title"
            } else {
                "discover_install.cannot_add_title"
            },
            &[("title", title)],
        ),
        blocks.to_vec(),
        anyway.then(|| (t("discover_install.add_anyway"), true)),
        vec![],
    );
    anyway && reply.pressed("confirm")
}

/// Returns true when something was installed. `on_task` hears the task id as soon as it exists (the card shows progress).
pub fn install_flow(
    api: &dyn Api,
    ui: &dyn Ui,
    tasks: &dyn Tasks,
    instance: &Value,
    hit: &Value,
    version_id: &str,
    on_task: &dyn Fn(&str),
) -> bool {
    install_flow_with(api, ui, tasks, instance, hit, version_id, None, on_task)
}

/// `anyway`: None is the classic flow; Some(false) offers "Add anyway" when no build fits; Some(true) was chosen.
#[allow(clippy::too_many_arguments)]
pub fn install_flow_with(
    api: &dyn Api,
    ui: &dyn Ui,
    tasks: &dyn Tasks,
    instance: &Value,
    hit: &Value,
    version_id: &str,
    anyway: Option<bool>,
    on_task: &dyn Fn(&str),
) -> bool {
    match run_install(api, ui, tasks, instance, hit, version_id, anyway, on_task) {
        Ok(done) => done,
        Err(e) => {
            ui.toast(ToastKind::Error, &e.message);
            false
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn run_install(
    api: &dyn Api,
    ui: &dyn Ui,
    tasks: &dyn Tasks,
    instance: &Value,
    hit: &Value,
    version_id: &str,
    anyway: Option<bool>,
    on_task: &dyn Fn(&str),
) -> Result<bool, crate::bridge::ApiError> {
    let title = s(hit, "title");
    let mut world = String::new();
    if s(hit, "kind") == "datapack" {
        match pick_world(api, ui, s(instance, "id"))? {
            Some(w) => world = w,
            None => return Ok(false),
        }
    }
    let base = vec![
        json!(s(instance, "id")),
        json!(s(hit, "source")),
        json!(s(hit, "id")),
        json!(s(hit, "kind")),
    ];
    let with =
        |extra: Vec<Value>| [base.clone(), vec![json!(version_id), json!(world)], extra].concat();
    let mut anyway = anyway;
    let mut plan = api.call(
        "plan_content_install",
        with(match anyway {
            Some(true) => vec![json!(true)],
            _ => vec![],
        }),
    )?;
    // the search said it fits, the builds say otherwise: refused too, unless "Add anyway"
    if anyway == Some(false)
        && version_id.is_empty()
        && plan["ok"] != json!(true)
        && arr(&plan, "problems")
            .iter()
            .any(|p| s(p, "code") == "no_version" && s(p, "level") == "blocking")
    {
        if !refuse(ui, title, &problem_blocks(arr(&plan, "problems")), true) {
            return Ok(false);
        }
        anyway = Some(true);
        plan = api.call("plan_content_install", with(vec![json!(true)]))?;
    }
    let problems = arr(&plan, "problems");
    let items = arr(&plan, "items");
    let page = s(hit, "page");
    if plan["ok"].as_bool() != Some(true) {
        let manual = problems.iter().any(|p| s(p, "code") == "manual_download");
        let extra = if manual && !page.is_empty() {
            vec![Button::new(
                "open_page",
                t("discover_install.open_the_page"),
                ButtonKind::Plain,
            )]
        } else {
            vec![]
        };
        let r = ask(
            ui,
            t_with("discover_install.cannot_add_title", &[("title", title)]),
            problem_blocks(problems),
            None,
            extra,
        );
        if r.pressed("open_page") {
            ui.open_page(page);
        }
        return Ok(false);
    }
    let todo = items.iter().filter(|i| s(i, "action") != "skip").count();
    if todo == 0 {
        ui.toast(
            ToastKind::Info,
            &t_with(
                "discover_install.title_is_already_installed",
                &[("title", title)],
            ),
        );
        return Ok(true);
    }
    let warned = !problems.is_empty();
    // "Add anyway" already answered for the version; anything else is still asked
    let answered = anyway == Some(true)
        && problems
            .iter()
            .all(|p| s(p, "code") == "incompatible_version");
    if warned && !answered {
        let mut blocks = problem_blocks(problems);
        blocks.push(item_list(items));
        let r = ask(
            ui,
            t_with("discover_install.install_title", &[("title", title)]),
            blocks,
            Some((t("discover_install.install_anyway"), true)),
            vec![],
        );
        if !r.pressed("confirm") {
            return Ok(false);
        }
    }
    let mut tail = vec![json!(warned)];
    if anyway == Some(true) {
        tail.push(json!(true));
    }
    let task = api.call("install_content", with(tail))?;
    let id = s(&task, "id");
    on_task(id);
    if todo > 1 {
        ui.toast(
            ToastKind::Info,
            &t_count(
                "discover.adding_with_deps",
                (todo - 1) as i64,
                &[("title", title)],
            ),
        );
    }
    let w = tasks.wait(id);
    match w.state.as_str() {
        "done" => {
            ui.toast(
                ToastKind::Success,
                &t_with("discover_install.title_installed", &[("title", title)]),
            );
            Ok(true)
        }
        "error" => {
            ui.toast(
                ToastKind::Error,
                &w.error
                    .filter(|e| !e.is_empty())
                    .unwrap_or_else(|| t("discover_install.the_install_failed")),
            );
            Ok(false)
        }
        _ => Ok(false),
    }
}

// ---- versions drawer ----

/// Why a build cannot be installed from here, or "" when it can.
pub fn blocked_reason(v: &Value, can_install: bool, target: &str) -> String {
    if !can_install {
        return if target.is_empty() {
            t("discover_versions.pick_an_instance_first")
        } else {
            t("discover_versions.this_instance_cannot_take_this_kind")
        };
    }
    if v["compatible"].as_bool() != Some(true) {
        let tg = if target.is_empty() {
            t("discover_versions.this_instance")
        } else {
            target.to_string()
        };
        return t_with(
            "discover_versions.not_listed_for_target",
            &[("target", &tg)],
        );
    }
    String::new()
}

#[derive(Debug, Clone, PartialEq)]
pub enum Hash {
    Checked { label: String, tip: String },
    Missing { label: String, tip: String },
}

#[derive(Debug, Clone, PartialEq)]
pub struct VersionRow {
    pub id: String,
    pub title: String,
    pub sub: String,
    /// Shown under the row when the build is downloadable but cannot be installed here.
    pub note: String,
    pub hash: Option<Hash>,
    /// "", "beta" or "alpha" label.
    pub channel: String,
    pub downloadable: bool,
    pub action: String,
    /// The button is disabled with this reason (also its tooltip).
    pub disabled: String,
    pub aria: String,
}

pub struct RowCtx<'a> {
    pub can_install: bool,
    pub target: &'a str,
    pub action: &'a str,
    pub current: &'a str,
    pub offset: i64,
}

pub fn version_row(v: &Value, c: &RowCtx) -> VersionRow {
    let is_current = !c.current.is_empty() && s(v, "id") == c.current;
    let mcs: Vec<&str> = arr(v, "mc_versions")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let mc = if mcs.len() > 3 {
        format!("{} +{}", mcs[..3].join(", "), mcs.len() - 3)
    } else {
        mcs.join(", ")
    };
    let date = parse_iso(s(v, "date")).map_or(String::new(), |d| {
        format_date_in(&crate::i18n::locale(), civil_from_unix(d, c.offset))
    });
    let loaders: Vec<&str> = arr(v, "loaders").iter().filter_map(Value::as_str).collect();
    let sub = [
        if mc.is_empty() {
            String::new()
        } else {
            t_with("discover_versions.minecraft_mc", &[("mc", &mc)])
        },
        loaders.join(", "),
        date,
    ]
    .into_iter()
    .filter(|p| !p.is_empty())
    .collect::<Vec<_>>()
    .join(" · ");
    let reason = if is_current {
        t("discover_versions.this_is_the_installed_version")
    } else {
        blocked_reason(v, c.can_install, c.target)
    };
    let name = if s(v, "name").is_empty() {
        s(v, "number")
    } else {
        s(v, "name")
    };
    let downloadable = v["downloadable"].as_bool() == Some(true);
    let has_hash = v["file"]["sha1"].as_str().is_some_and(|h| !h.is_empty());
    let hash = downloadable.then(|| {
        if has_hash {
            Hash::Checked {
                label: t("discover_versions.hash_checked_on_install"),
                tip: t("discover_versions.the_download_is_compared_with_the"),
            }
        } else {
            Hash::Missing {
                label: t("discover_versions.no_hash_published"),
                tip: t("discover_versions.the_site_published_no_hash_so"),
            }
        }
    });
    VersionRow {
        id: s(v, "id").into(),
        title: name.into(),
        sub,
        note: if !reason.is_empty() && downloadable && !is_current {
            reason.clone()
        } else {
            String::new()
        },
        hash,
        channel: match s(v, "channel") {
            "beta" => t("discover_versions.beta"),
            "alpha" => t("discover_versions.alpha"),
            _ => String::new(),
        },
        downloadable,
        action: c.action.into(),
        aria: if reason.is_empty() {
            String::new()
        } else {
            t_with(
                "discover_versions.action_name_unavailable_reason",
                &[("action", c.action), ("name", name), ("reason", &reason)],
            )
        },
        disabled: reason,
    }
}

pub const VERSION_ROW_PX: f32 = 88.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VFilter {
    All,
    Release,
    Beta,
    Fits,
}

impl VFilter {
    pub const ALL: [VFilter; 4] = [Self::All, Self::Release, Self::Beta, Self::Fits];
    pub fn matches(self, v: &Value) -> bool {
        match self {
            Self::All => true,
            Self::Release => s(v, "channel") == "release",
            Self::Beta => s(v, "channel") != "release",
            Self::Fits => v["compatible"].as_bool() == Some(true),
        }
    }
    pub fn label(self) -> String {
        t(match self {
            Self::All => "discover_versions.filter_all",
            Self::Release => "discover_versions.filter_release",
            Self::Beta => "discover_versions.filter_beta",
            Self::Fits => "discover_versions.filter_fits",
        })
    }
}

/// The drawer's list: the filters offered are "all" plus those that match at least one build.
pub fn version_filters(versions: &[Value]) -> Vec<VFilter> {
    VFilter::ALL
        .into_iter()
        .filter(|f| *f == VFilter::All || versions.iter().any(|v| f.matches(v)))
        .collect()
}

pub enum Versions {
    /// "No versions are listed for this ..." (flat empty state).
    Empty {
        title: String,
        body: String,
    },
    Failed(crate::bridge::ApiError),
    Ready(Vec<Value>),
}

/// `list_content_versions(source, id, kind, mc, loader, true)`.
pub fn load_versions(api: &dyn Api, hit: &Value, mc: &str, loader: &str) -> Versions {
    match api.call(
        "list_content_versions",
        vec![
            json!(s(hit, "source")),
            json!(s(hit, "id")),
            json!(s(hit, "kind")),
            json!(mc),
            json!(loader),
            json!(true),
        ],
    ) {
        Err(e) => Versions::Failed(e),
        Ok(v) => match v.as_array() {
            Some(a) if !a.is_empty() => Versions::Ready(a.clone()),
            _ => Versions::Empty {
                title: t("discover_versions.no_versions_title"),
                body: t("discover_versions.no_versions_are_listed_for_this"),
            },
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::port::testkit::*;

    fn inst() -> Value {
        json!({"id":"a1","name":"Alpha"})
    }
    fn hit(kind: &str) -> Value {
        json!({"source":"modrinth","id":"p1","title":"Sodium","kind":kind,"page":"https://modrinth.com/mod/sodium"})
    }
    fn plan(ok: bool, items: Value, problems: Value) -> Value {
        json!({"ok":ok,"items":items,"problems":problems})
    }
    fn flow(api: &FakeApi, ui: &FakeUi, tasks: &FakeTasks, h: &Value, ver: &str) -> bool {
        install_flow(api, ui, tasks, &inst(), h, ver, &|_| {})
    }
    fn item(action: &str, role: &str) -> Value {
        json!({"title":"Lib","version":"1.0","action":action,"role":role,"source":"modrinth","project_id":"lib"})
    }

    #[test]
    fn one_click_stays_one_click() {
        let (api, ui, tasks) = (FakeApi::new(), FakeUi::default(), FakeTasks::done());
        api.ok(
            "plan_content_install",
            plan(
                true,
                json!([item("add", "main"), item("add", "dependency")]),
                json!([]),
            ),
        );
        api.ok("install_content", json!({"id":"t1"}));
        assert!(flow(&api, &ui, &tasks, &hit("mod"), "v9"));
        assert!(
            ui.asked.lock().unwrap().is_empty(),
            "no dialog when nothing needs deciding"
        );
        // exact argument order: instance, source, project, kind, version, world[, warned]
        assert_eq!(
            api.calls("plan_content_install")[0],
            vec![
                json!("a1"),
                json!("modrinth"),
                json!("p1"),
                json!("mod"),
                json!("v9"),
                json!("")
            ]
        );
        assert_eq!(api.calls("install_content")[0][6], json!(false));
        let toasts = ui.toast_texts();
        assert!(
            toasts[0].contains("Sodium") && toasts.len() == 2,
            "{toasts:?}"
        );
    }

    #[test]
    fn a_plan_that_cannot_proceed_shows_the_problems_and_the_page_button_for_manual_downloads() {
        let (api, ui, tasks) = (FakeApi::new(), FakeUi::default(), FakeTasks::done());
        api.ok("plan_content_install", plan(false, json!([]), json!([{"level":"blocking","code":"manual_download","message":"Download it yourself."}])));
        ui.press("open_page");
        assert!(!flow(&api, &ui, &tasks, &hit("mod"), ""));
        let asked = ui.asked.lock().unwrap();
        assert!(!asked[0].has_confirm);
        assert_eq!(asked[0].buttons.len(), 1);
        assert!(matches!(
            &asked[0].blocks[0],
            Block::Banner {
                kind: BannerKind::Danger,
                ..
            }
        ));
        assert_eq!(
            *ui.pages.lock().unwrap(),
            ["https://modrinth.com/mod/sodium"]
        );
        assert!(api.calls("install_content").is_empty());
    }

    #[test]
    fn warnings_need_install_anyway_and_pass_warned_true() {
        let (api, ui, tasks) = (FakeApi::new(), FakeUi::default(), FakeTasks::done());
        api.ok(
            "plan_content_install",
            plan(
                true,
                json!([item("add", "main")]),
                json!([{"level":"warning","code":"x","message":"Old version."}]),
            ),
        );
        api.ok("install_content", json!({"id":"t1"}));
        assert!(!flow(&api, &ui, &tasks, &hit("mod"), ""), "cancelled");
        assert!(api.calls("install_content").is_empty());
        ui.press("confirm");
        assert!(flow(&api, &ui, &tasks, &hit("mod"), ""));
        let asked = ui.asked.lock().unwrap();
        assert!(asked[1].buttons.last().unwrap().kind == ButtonKind::Danger);
        assert_eq!(api.calls("install_content")[0][6], json!(true));
    }

    #[test]
    fn nothing_to_add_is_a_toast_and_failures_are_toasts() {
        let (api, ui, tasks) = (FakeApi::new(), FakeUi::default(), FakeTasks::done());
        api.ok(
            "plan_content_install",
            plan(true, json!([item("skip", "main")]), json!([])),
        );
        assert!(flow(&api, &ui, &tasks, &hit("mod"), ""));
        assert!(ui.toast_texts()[0].contains("Sodium"));
        let (api, ui) = (FakeApi::new(), FakeUi::default());
        api.on("plan_content_install", Err(err("network", "boom")));
        assert!(!flow(&api, &ui, &tasks, &hit("mod"), ""));
        assert_eq!(ui.toast_texts(), ["boom"]);
        let api = FakeApi::new();
        api.ok(
            "plan_content_install",
            plan(true, json!([item("add", "main")]), json!([])),
        );
        api.ok("install_content", json!({"id":"t2"}));
        tasks.set("t2", "error", Some(""), None);
        let ui = FakeUi::default();
        assert!(!flow(&api, &ui, &tasks, &hit("mod"), ""));
        assert_eq!(
            ui.toast_texts().last().unwrap(),
            &t("discover_install.the_install_failed")
        );
    }

    fn java(id: &str, loader: &str, mc: &str) -> Value {
        json!({"id":id,"name":id,"type":"java","mc_version":mc,"loader":loader})
    }
    fn modhit(loader: &str, mc: &str) -> Value {
        json!({"source":"modrinth","id":"p1","title":"Sodium","kind":"mod","loaders":[loader],"mc_versions":[mc]})
    }

    #[test]
    fn with_no_instance_the_dialog_lists_them_and_only_the_possible_ones_can_be_picked() {
        let all = [
            java("fab", "fabric", "1.21.1"),
            java("old", "fabric", "1.20.1"),
            java("frg", "forge", "1.21.1"),
            json!({"id":"hz","name":"hz","type":"horizon","horizon_channel":"native"}),
        ];
        let ui = FakeUi::default();
        ui.press("old");
        let got = choose_instance(&ui, &modhit("fabric", "1.21.1"), &all).unwrap();
        assert_eq!(got["id"], "old");
        let asked = ui.asked.lock().unwrap();
        let enabled: Vec<bool> = asked[0].blocks[1..]
            .iter()
            .map(|b| matches!(b, Block::Choice { enabled: true, .. }))
            .collect();
        assert_eq!(enabled, [true, true, false, false]);
        assert!(!asked[0].has_confirm);
        drop(asked);
        // closed: nothing chosen
        assert!(choose_instance(&ui, &modhit("fabric", "1.21.1"), &all).is_none());
    }

    #[test]
    fn add_anyway_is_offered_for_a_version_and_never_for_a_loader() {
        let fab = java("fab", "fabric", "1.21.1");
        let ui = FakeUi::default();
        assert_eq!(guard(&ui, &fab, &modhit("fabric", "1.21.1")), Some(false));
        assert!(ui.asked.lock().unwrap().is_empty());
        assert_eq!(
            guard(&ui, &fab, &modhit("fabric", "1.19")),
            None,
            "cancelled"
        );
        ui.press("confirm");
        assert_eq!(guard(&ui, &fab, &modhit("fabric", "1.19")), Some(true));
        // even a forged "confirm" does not get a Forge mod into Fabric
        ui.press("confirm");
        assert_eq!(guard(&ui, &fab, &modhit("forge", "1.21.1")), None);
        let horizon = json!({"source":"horizon","id":"h","kind":"native-mod","title":"H"});
        ui.press("confirm");
        assert_eq!(guard(&ui, &fab, &horizon), None);
        let asked = ui.asked.lock().unwrap();
        assert!(asked[0].has_confirm && asked[1].has_confirm);
        assert!(!asked[2].has_confirm && asked[2].buttons.is_empty());
        assert!(!asked[3].has_confirm && asked[3].buttons.is_empty());
    }

    #[test]
    fn add_anyway_reaches_the_backend_and_is_not_asked_twice() {
        let (api, ui, tasks) = (FakeApi::new(), FakeUi::default(), FakeTasks::done());
        api.ok(
            "plan_content_install",
            plan(
                true,
                json!([item("add", "main")]),
                json!([{"level":"warning","code":"incompatible_version","message":"Old."}]),
            ),
        );
        api.ok("install_content", json!({"id":"t1"}));
        let h = hit("mod");
        assert!(install_flow_with(
            &api,
            &ui,
            &tasks,
            &inst(),
            &h,
            "",
            Some(true),
            &|_| {}
        ));
        assert!(ui.asked.lock().unwrap().is_empty());
        assert_eq!(api.calls("plan_content_install")[0][6], json!(true));
        assert_eq!(
            api.calls("install_content")[0][6..],
            [json!(true), json!(true)]
        );
    }

    #[test]
    fn a_search_that_was_wrong_about_the_version_is_refused_until_add_anyway() {
        let (api, ui, tasks) = (FakeApi::new(), FakeUi::default(), FakeTasks::done());
        api.ok(
            "plan_content_install",
            plan(
                false,
                json!([]),
                json!([{"level":"blocking","code":"no_version","message":"No build."}]),
            ),
        );
        let h = hit("mod");
        assert!(!install_flow_with(
            &api,
            &ui,
            &tasks,
            &inst(),
            &h,
            "",
            Some(false),
            &|_| {}
        ));
        assert!(api.calls("install_content").is_empty());
        assert_eq!(api.calls("plan_content_install").len(), 1);
        // pressed: planned again with "anyway"; still nothing (another loader only), so it stays refused
        ui.press("confirm");
        assert!(!install_flow_with(
            &api,
            &ui,
            &tasks,
            &inst(),
            &h,
            "",
            Some(false),
            &|_| {}
        ));
        let calls = api.calls("plan_content_install");
        assert_eq!(calls[2][6], json!(true));
        assert!(api.calls("install_content").is_empty());
        assert!(!ui.asked.lock().unwrap().last().unwrap().has_confirm);
    }

    #[test]
    fn datapacks_ask_for_a_world_first() {
        let (api, ui, tasks) = (FakeApi::new(), FakeUi::default(), FakeTasks::done());
        api.ok("list_instance_worlds", json!([]));
        assert!(!flow(&api, &ui, &tasks, &hit("datapack"), ""));
        assert!(api.calls("plan_content_install").is_empty());
        let api = FakeApi::new();
        api.ok("list_instance_worlds", json!(["New World", "Hardcore"]));
        api.ok(
            "plan_content_install",
            plan(true, json!([item("add", "main")]), json!([])),
        );
        api.ok("install_content", json!({"id":"t1"}));
        ui.pick("confirm", 1);
        assert!(flow(&api, &ui, &tasks, &hit("datapack"), ""));
        assert_eq!(api.calls("plan_content_install")[0][5], json!("Hardcore"));
        assert_eq!(api.calls("install_content")[0][5], json!("Hardcore"));
        assert_eq!(api.calls("list_instance_worlds")[0], vec![json!("a1")]);
    }

    #[test]
    fn version_rows_and_filters() {
        crate::i18n::set_locale("en");
        let v = json!({"id":"v1","name":"","number":"1.2.3","channel":"beta","compatible":false,"downloadable":true,
            "mc_versions":["1.21","1.20.6","1.20.4","1.20.1"],"loaders":["fabric","quilt"],"date":"2026-03-04T10:00:00Z","file":{"sha1":""}});
        let c = RowCtx {
            can_install: true,
            target: "Alpha",
            action: "Install",
            current: "",
            offset: 0,
        };
        let r = version_row(&v, &c);
        assert_eq!(r.title, "1.2.3");
        assert!(r.sub.contains("1.21, 1.20.6, 1.20.4 +1") && r.sub.contains("fabric, quilt"));
        assert!(!r.disabled.is_empty() && r.note == r.disabled && !r.aria.is_empty());
        assert!(matches!(r.hash, Some(Hash::Missing { .. })) && !r.channel.is_empty());
        let cur = version_row(
            &v,
            &RowCtx {
                current: "v1",
                action: "Installed",
                ..c
            },
        );
        assert_eq!(
            cur.disabled,
            t("discover_versions.this_is_the_installed_version")
        );
        assert_eq!(cur.note, "");
        let manual = json!({"id":"v2","channel":"release","compatible":true,"downloadable":false,"mc_versions":[],"loaders":[]});
        let m = version_row(&manual, &c);
        assert!(!m.downloadable && m.hash.is_none() && m.disabled.is_empty());
        assert_eq!(
            version_filters(std::slice::from_ref(&manual)),
            [VFilter::All, VFilter::Release, VFilter::Fits]
        );
        assert_eq!(
            version_filters(std::slice::from_ref(&v)),
            [VFilter::All, VFilter::Beta]
        );
        assert_eq!(
            blocked_reason(&manual, false, ""),
            t("discover_versions.pick_an_instance_first")
        );
        assert_eq!(
            blocked_reason(&manual, false, "A"),
            t("discover_versions.this_instance_cannot_take_this_kind")
        );
    }

    #[test]
    fn versions_load_with_exact_arguments() {
        let api = FakeApi::new();
        api.ok("list_content_versions", json!([]));
        assert!(matches!(
            load_versions(&api, &hit("mod"), "1.21", "fabric"),
            Versions::Empty { .. }
        ));
        assert_eq!(
            api.calls("list_content_versions")[0],
            vec![
                json!("modrinth"),
                json!("p1"),
                json!("mod"),
                json!("1.21"),
                json!("fabric"),
                json!(true)
            ]
        );
        let api = FakeApi::new();
        api.on("list_content_versions", Err(err("network", "x")));
        assert!(matches!(
            load_versions(&api, &hit("mod"), "", ""),
            Versions::Failed(_)
        ));
    }
}
