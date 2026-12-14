//! pages/horizon_project.js and the install/prepare-note half of pages/discover/horizon.js: one project from Horizon's
//! registry (all of it remote text, shown as text only), installing it, and the "mods are waiting for one prepare run" note.

use super::{al, bo, fail, md_plain, st, tc, tr, tw};
use crate::pages::port::{Api, Ask, Block, Button, ButtonKind, Tasks, ToastKind, Ui};
use crate::pages::snap::{ActSpec, NoticeSpec, RowSpec, Snap};
use serde_json::{json, Value};
use std::sync::Mutex;

/// One install at a time: they share the instance's mod list (`let queue = Promise.resolve()`).
static QUEUE: Mutex<()> = Mutex::new(());

const BUILD_STATES: [&str; 2] = ["not_built", "needs_rebuild"];

/// Installs are shared with the project page. A modpack goes through its own review (`pack::install_listed_pack`);
/// anything else is `horizon_registry_install(instance, [id])` and a task. Returns when it finished.
pub fn install_project(
    api: &dyn Api,
    ui: &dyn Ui,
    tasks: &dyn Tasks,
    instance: &Value,
    hit: &Value,
) -> bool {
    let _one_at_a_time = QUEUE.lock().unwrap_or_else(|p| p.into_inner());
    let id = st(hit, "id").to_string();
    let run = || -> Result<bool, crate::bridge::ApiError> {
        if st(hit, "kind") == "modpack" {
            return Ok(super::pack::install_listed_pack(
                api, ui, tasks, instance, &id,
            ));
        }
        let task = api.call(
            "horizon_registry_install",
            vec![json!(st(instance, "id")), json!([id])],
        )?;
        let end = tasks.wait(st(&task, "id"));
        match end.state.as_str() {
            "done" => {
                ui.toast(
                    ToastKind::Success,
                    &tw("horizon_native.added", &[("id", st(hit, "title"))]),
                );
                return Ok(true);
            }
            "error" => ui.toast(ToastKind::Error, end.error.as_deref().unwrap_or("")),
            _ => {}
        }
        Ok(false)
    };
    run().unwrap_or_else(|e| {
        ui.toast(ToastKind::Error, &e.message);
        false
    })
}

/// After a Horizon mod (or pack of mods) is added: where to rebuild. Nothing is ever built from here.
pub fn rebuild_alert(ui: &dyn Ui, instance: &Value, hit: &Value) {
    if !["native-mod", "mod", "modpack"].contains(&st(hit, "kind")) {
        return;
    }
    let reply = ui.ask(Ask {
        title: tw("hmods.rebuild_title", &[("title", st(hit, "title"))]),
        blocks: vec![Block::Text {
            text: tw("hmods.rebuild_body", &[("name", st(instance, "name"))]),
            dim: false,
            warn: false,
        }],
        buttons: vec![Button::new(
            "open_instance",
            tr("hmods.open_instance"),
            ButtonKind::Primary,
        )],
        has_confirm: false,
    });
    if reply.pressed("open_instance") {
        ui.navigate(&prepare_hash(st(instance, "id")));
    }
}

/// `prepareNote(instance).refresh()`: a banner when native mods wait for a build; None otherwise (or on any error).
pub fn prepare_note(api: &dyn Api, instance: &Value) -> Option<NoticeSpec> {
    let view = api
        .call("horizon_native_view", vec![json!(st(instance, "id"))])
        .ok()?;
    if !BUILD_STATES.contains(&st(&view["status"], "state")) {
        return None;
    }
    let waiting = al(&view, "mods")
        .iter()
        .filter(|m| st(m, "kind") == "native" && bo(m, "enabled"))
        .count() as i64;
    Some(NoticeSpec {
        kind: "info".into(),
        title: tc("hmods.waiting_prepare", waiting, &[]),
        body: tr("hmods.waiting_prepare_body"),
        act_id: "prepare".into(),
        act_label: tr("horizon_native.prepare"),
    })
}

/// Where the note's button goes.
pub fn prepare_hash(instance_id: &str) -> String {
    format!(
        "#/instance?id={}&tab=mods",
        crate::pages::discover::enc(instance_id)
    )
}

/// A project's page: the instance it was opened from and the registry's answer.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Project {
    pub instance: Option<Value>,
    pub project: Option<Value>,
    pub error: Option<String>,
    pub query_id: String,
}

impl Project {
    /// `mount`: `list_instances`, the Horizon instance named by `?instance=`, then `horizon_registry_project`.
    pub fn load(api: &dyn Api, instance_id: &str, id: &str) -> Self {
        let mut p = Project {
            query_id: id.into(),
            ..Self::default()
        };
        let list = match api.call("list_instances", vec![]) {
            Ok(v) => v,
            Err(e) => {
                p.error = Some(e.message);
                return p;
            }
        };
        p.instance = al(&list, "instances")
            .iter()
            .find(|i| st(i, "id") == instance_id && st(i, "type") == "horizon")
            .cloned();
        let Some(inst) = &p.instance else {
            p.error = Some(tr("hmods.pick_instance"));
            return p;
        };
        match api.call(
            "horizon_registry_project",
            vec![json!(st(inst, "id")), json!(id)],
        ) {
            Ok(v) => p.project = Some(v),
            Err(e) => p.error = Some(e.message),
        }
        p
    }

    /// Where Back goes.
    pub fn back_hash(&self) -> String {
        match &self.instance {
            Some(i) => format!(
                "#/discover?instance={}",
                crate::pages::discover::enc(st(i, "id"))
            ),
            None => "#/discover".into(),
        }
    }

    /// Install is possible on a native instance, for a project that is neither refused, installed nor revoked.
    pub fn can_install(&self) -> bool {
        let (Some(i), Some(p)) = (&self.instance, &self.project) else {
            return false;
        };
        st(i, "horizon_channel") == "native"
            && p["cannot"].as_str().is_none_or(str::is_empty)
            && !bo(p, "installed")
            && p["revoked"].as_str().is_none_or(str::is_empty)
    }

    pub fn snap(&self) -> Snap {
        let mut sn = Snap {
            page: "horizon-project".into(),
            heading: tr("hmods.project"),
            back_label: tr("hmods.back_to_browse"),
            state: "ready".into(),
            ..Snap::default()
        };
        sn.back_sub = self
            .instance
            .as_ref()
            .map(|i| crate::kit::play::instance_label(&crate::kit::play::Inst::from_value(i)))
            .unwrap_or_default();
        let (Some(inst), Some(p)) = (&self.instance, &self.project) else {
            sn.state = if self.error.is_some() {
                "error".into()
            } else {
                "loading".into()
            };
            sn.state_title = self.error.clone().unwrap_or_default();
            sn.state_retry = tr("common.try_again");
            return sn;
        };
        sn.heading = st(p, "title").to_string();
        sn.subheading = st(p, "summary").to_string();
        let installed = bo(p, "installed");
        sn.toolbar = vec![
            {
                let mut a = ActSpec::new(
                    "install",
                    &tr(if installed {
                        "hmods.installed"
                    } else {
                        "common.install"
                    }),
                    "primary",
                )
                .icon("download");
                a.enabled = self.can_install();
                a
            },
            ActSpec::new("online", &tr("discover.view_online"), "secondary"),
        ];
        let game = if st(p, "game").is_empty() {
            st(inst, "mc_version")
        } else {
            st(p, "game")
        };
        let mut head = RowSpec::row("head", st(p, "title"));
        head.sub = st(p, "summary").to_string();
        if bo(p, "official") {
            head.badges
                .push(("ok".into(), tr("horizon_native.official")));
        }
        head.badges.push(if bo(p, "signed") {
            ("ok".into(), tr("horizon_native.signed"))
        } else {
            ("warn".into(), tr("horizon_native.not_signed"))
        });
        head.badges.push(if bo(p, "game_ok") {
            ("ok".into(), tw("hmods.fits_game", &[("game", game)]))
        } else {
            (
                "warn".into(),
                tw("hmods.other_game", &[("game", st(p, "game"))]),
            )
        });
        sn.rows.push(head);
        if let Some(r) = p["revoked"].as_str().filter(|r| !r.is_empty()) {
            sn.notices.push(NoticeSpec {
                kind: "danger".into(),
                title: tr("horizon_native.revoked"),
                body: r.into(),
                ..NoticeSpec::default()
            });
        }
        if let Some(c) = p["cannot"].as_str().filter(|r| !r.is_empty()) {
            sn.notices.push(NoticeSpec {
                kind: "warning".into(),
                body: c.into(),
                ..NoticeSpec::default()
            });
        }
        sn.notices.push(NoticeSpec {
            kind: if st(p, "kind") == "native-mod" {
                "warning"
            } else {
                "info"
            }
            .into(),
            title: tr("hmods.what_it_can_do"),
            body: st(p, "permission").into(),
            ..NoticeSpec::default()
        });
        let caps: Vec<&str> = al(p, "capabilities")
            .iter()
            .filter_map(Value::as_str)
            .collect();
        if !caps.is_empty() {
            sn.rows.push(RowSpec::note(&tw(
                "hmods.declares",
                &[("list", &caps.join(", "))],
            )));
        }
        sn.rows.push(RowSpec::note(&tr("hmods.review_status")));
        sn.rows.push(RowSpec::header(&tr("hmods.about")));
        let about = if st(p, "description").is_empty() {
            st(p, "summary").to_string()
        } else {
            md_plain(st(p, "description"))
        };
        let mut r = RowSpec::row("about", "");
        r.desc = about;
        sn.rows.push(r);
        sn.rows.push(RowSpec::header(&tr("hmods.facts")));
        let join = |k: &str| {
            al(p, k)
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(", ")
        };
        let compact = p["downloads"]
            .as_f64()
            .map(crate::kit::format::format_compact)
            .unwrap_or_default();
        for (k, v) in [
            (tr("hmods.author"), st(p, "author").to_string()),
            (tr("hmods.license"), st(p, "license").to_string()),
            (tr("hmods.downloads"), compact),
            (tr("hmods.version"), st(p, "version").to_string()),
            (
                tr("hmods.installed_version"),
                st(p, "installed_version").to_string(),
            ),
            (tr("hmods.side"), st(p, "side").to_string()),
            (tr("hmods.tags"), join("tags")),
            (tr("hmods.categories"), join("categories")),
        ] {
            if !v.is_empty() {
                let mut r = RowSpec::row(&format!("fact-{k}"), &k);
                r.sub = v;
                sn.rows.push(r);
            }
        }
        let requires = al(p, "requires");
        if requires.is_empty() {
            sn.rows.push(RowSpec::note(&tr("hmods.no_dependencies")));
        } else {
            sn.rows.push(RowSpec::header(&tr("hmods.lists_mods")));
            for r in requires {
                sn.rows.push(RowSpec::row(
                    &format!("req-{}", st(r, "id")),
                    &format!("{} {}", st(r, "id"), st(r, "version")),
                ));
            }
        }
        sn.rows.push(RowSpec::header(&tr("hmods.versions")));
        for v in al(p, "versions") {
            let mut r = RowSpec::row(&format!("ver-{}", st(v, "version")), st(v, "version"));
            r.sub = [
                st(v, "published").to_string(),
                v["size"]
                    .as_f64()
                    .filter(|s| *s > 0.0)
                    .map(super::fmt_bytes)
                    .unwrap_or_default(),
            ]
            .into_iter()
            .filter(|x| !x.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
            if !bo(v, "fits") {
                r.badges.push((
                    "warn".into(),
                    tw("hmods.other_game", &[("game", st(v, "game"))]),
                ));
            }
            if bo(v, "revoked") {
                r.badges.push(("bad".into(), tr("horizon_native.revoked")));
            }
            r.desc = if st(v, "changelog").is_empty() {
                tr("hmods.no_changelog")
            } else {
                md_plain(st(v, "changelog"))
            };
            sn.rows.push(r);
        }
        sn
    }

    /// The Install button: place the files, refresh the note, load the page again.
    /// What was added to which instance (for the rebuild alert).
    pub fn install(
        &mut self,
        api: &dyn Api,
        ui: &dyn Ui,
        tasks: &dyn Tasks,
    ) -> Option<(Value, Value)> {
        let (Some(inst), Some(p)) = (self.instance.clone(), self.project.clone()) else {
            return None;
        };
        let added = install_project(api, ui, tasks, &inst, &p);
        *self = Project::load(api, st(&inst, "id"), &self.query_id.clone());
        added.then_some((inst, p))
    }

    /// View online: the registry page, through the confirm-then-open flow.
    pub fn view_online(&self, ui: &dyn Ui) {
        if let Some(p) = &self.project {
            ui.open_page(st(p, "source_url"));
        }
    }
}

pub fn fail_page(ui: &dyn Ui, e: &crate::bridge::ApiError) {
    fail(ui, e);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::port::testkit::*;

    fn instance(channel: &str) -> Value {
        json!({"id": "i1", "name": "Mods", "type": "horizon", "horizon_channel": channel, "mc_version": "26.3"})
    }
    fn project() -> Value {
        json!({"id": "lumen_hud", "title": "Lumen HUD", "summary": "A clean status overlay.", "kind": "native-mod", "official": true, "signed": true, "game_ok": true, "game": "26.3",
            "permission": "Compiled into the game.", "capabilities": ["hud", "input"], "description": "**Bold** text\n- one", "screenshots": [],
            "author": "Horizon", "license": "MIT", "downloads": 8123, "version": "2.0.0", "installed_version": "", "side": "client", "tags": ["ui"], "categories": ["utility"],
            "requires": [{"id": "core", "version": "1.0"}], "installed": false, "revoked": null, "cannot": null, "source_url": "https://github.com/horizon-rust/horizon-mods",
            "versions": [{"version": "2.0.0", "published": "2026-11-01", "size": 2048, "fits": true, "revoked": false, "changelog": "**New** HUD"},
                         {"version": "1.0.0", "published": "2026-09-01", "size": 0, "fits": false, "game": "26.1", "revoked": true, "changelog": ""}]})
    }

    #[test]
    fn the_page_loads_the_instance_then_the_project() {
        crate::i18n::set_locale("en");
        let api = FakeApi::new();
        api.ok(
            "list_instances",
            json!({"instances": [instance("native"), {"id": "j", "type": "java"}]}),
        );
        api.ok("horizon_registry_project", project());
        let p = Project::load(&api, "i1", "lumen_hud");
        assert_eq!(
            api.calls("horizon_registry_project"),
            vec![vec![json!("i1"), json!("lumen_hud")]]
        );
        assert!(p.can_install());
        assert_eq!(p.back_hash(), "#/discover?instance=i1");
        let sn = p.snap();
        assert_eq!(sn.heading, "Lumen HUD");
        assert_eq!(sn.toolbar[0].label, "Install");
        assert!(sn.toolbar[0].enabled);
        assert_eq!(
            sn.rows[0]
                .badges
                .iter()
                .map(|b| b.1.as_str())
                .collect::<Vec<_>>(),
            ["Official", "Signed", "Fits 26.3"]
        );
        assert_eq!(
            sn.notices[0].kind, "warning",
            "a native mod's permission is a warning, others info"
        );
        assert_eq!(sn.notices[0].title, "What this can do");
        assert!(sn
            .rows
            .iter()
            .any(|r| r.title == "Author" && r.sub == "Horizon"));
        assert!(sn
            .rows
            .iter()
            .any(|r| r.title == "Downloads" && r.sub == "8.1K"));
        let versions: Vec<_> = sn
            .rows
            .iter()
            .filter(|r| r.id.starts_with("ver-"))
            .collect();
        assert_eq!(versions[0].desc, "New HUD");
        assert_eq!(
            versions[1].badges,
            vec![
                ("warn".to_string(), "For 26.1".to_string()),
                ("bad".to_string(), "Taken down".to_string())
            ]
        );
        assert_eq!(
            versions[1].desc,
            "No changelog was written for this version."
        );
        assert!(sn.rows.iter().any(|r| r.title == "core 1.0"));
    }

    #[test]
    fn install_is_off_for_nightly_revoked_refused_and_installed_projects() {
        crate::i18n::set_locale("en");
        let mk = |channel: &str, over: Value| {
            let mut pr = project();
            for (k, v) in over.as_object().unwrap() {
                pr[k] = v.clone();
            }
            Project {
                instance: Some(instance(channel)),
                project: Some(pr),
                ..Project::default()
            }
        };
        assert!(mk("native", json!({})).can_install());
        assert!(!mk("nightly", json!({})).can_install());
        assert!(!mk("native", json!({"revoked": "Found malicious"})).can_install());
        assert!(!mk("native", json!({"cannot": "Needs Horizon 0.3"})).can_install());
        assert!(!mk("native", json!({"installed": true})).can_install());
        let sn = mk(
            "native",
            json!({"installed": true, "revoked": "Found malicious", "cannot": "no"}),
        )
        .snap();
        assert_eq!(sn.toolbar[0].label, "Installed");
        assert_eq!(sn.notices[0].title, "Taken down");
        assert_eq!(sn.notices[1].body, "no");
    }

    #[test]
    fn a_page_without_a_horizon_instance_says_to_open_it_from_discover() {
        crate::i18n::set_locale("en");
        let api = FakeApi::new();
        api.ok("list_instances", json!({"instances": []}));
        let p = Project::load(&api, "nope", "x");
        assert!(api.calls("horizon_registry_project").is_empty());
        let sn = p.snap();
        assert_eq!(
            (sn.state.as_str(), sn.state_title.as_str()),
            (
                "error",
                "Open this from a Horizon instance's Discover page."
            )
        );
        assert_eq!(p.back_hash(), "#/discover");
        let api = FakeApi::new();
        api.ok("list_instances", json!({"instances": [instance("native")]}));
        api.set("horizon_registry_project", Err(err("x", "registry down")));
        assert_eq!(
            Project::load(&api, "i1", "x").error.as_deref(),
            Some("registry down")
        );
    }

    #[test]
    fn the_rebuild_alert_names_the_instance_builds_nothing_and_skips_non_mods() {
        crate::i18n::set_locale("en");
        let ui = FakeUi::default();
        let inst = instance("native");
        rebuild_alert(&ui, &inst, &json!({"kind":"shader","title":"S"}));
        assert!(ui.asked.lock().unwrap().is_empty());
        rebuild_alert(&ui, &inst, &json!({"kind":"native-mod","title":"Lamp"}));
        assert!(ui.hashes.lock().unwrap().is_empty());
        ui.press("open_instance");
        rebuild_alert(&ui, &inst, &json!({"kind":"mod","title":"Lamp"}));
        let asked = ui.asked.lock().unwrap();
        let Block::Text { text, .. } = &asked[0].blocks[0] else {
            panic!()
        };
        assert!(text.contains("Instances") && text.contains("Content") && text.contains("Rebuild"));
        assert!(text.contains(st(&inst, "name")));
        assert_eq!(ui.hashes.lock().unwrap().len(), 1);
    }

    #[test]
    fn installing_places_files_and_says_so_and_failures_are_toasts() {
        crate::i18n::set_locale("en");
        let api = FakeApi::new();
        api.ok("horizon_registry_install", json!({"id": "t1"}));
        let ui = FakeUi::default();
        let tasks = FakeTasks::done();
        tasks.set("t1", "done", None, None);
        install_project(
            &api,
            &ui,
            &tasks,
            &instance("native"),
            &json!({"id": "lumen_hud", "title": "Lumen HUD", "kind": "native-mod"}),
        );
        assert_eq!(
            api.calls("horizon_registry_install"),
            vec![vec![json!("i1"), json!(["lumen_hud"])]]
        );
        assert_eq!(ui.toast_texts(), ["Added Lumen HUD"]);
        tasks.set("t1", "error", Some("Download failed"), None);
        install_project(
            &api,
            &ui,
            &tasks,
            &instance("native"),
            &json!({"id": "x", "title": "X", "kind": "mod"}),
        );
        assert_eq!(ui.toast_texts().last().unwrap(), "Download failed");
        api.set("horizon_registry_install", Err(err("x", "no network")));
        install_project(
            &api,
            &ui,
            &tasks,
            &instance("native"),
            &json!({"id": "x", "title": "X", "kind": "mod"}),
        );
        assert_eq!(ui.toast_texts().last().unwrap(), "no network");
    }

    #[test]
    fn the_prepare_note_counts_waiting_native_mods_only_while_a_build_is_due() {
        crate::i18n::set_locale("en");
        let api = FakeApi::new();
        api.ok(
            "horizon_native_view",
            super::super::fx::native_view(json!({"state": "not_built"})),
        );
        let n = prepare_note(&api, &instance("native")).unwrap();
        assert_eq!(n.title, "2 native mods are on");
        assert_eq!(n.act_label, "Prepare modded game");
        assert_eq!(prepare_hash("i 1"), "#/instance?id=i%201&tab=mods");
        api.set(
            "horizon_native_view",
            Ok(super::super::fx::native_view(
                json!({"state": "up_to_date"}),
            )),
        );
        assert!(prepare_note(&api, &instance("native")).is_none());
        api.set("horizon_native_view", Err(err("x", "gone")));
        assert!(prepare_note(&api, &instance("native")).is_none());
    }
}
