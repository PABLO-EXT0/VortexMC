//! Crit's "change version" view of the View addons dialog (ViewAddonChangeVersion.png, addons_modal.js `versionsView`): the builds
//! of one mod's project, the one installed marked, a Switch button on each. The state lives here, not on `Page`; the dialog
//! reads it through `IData.versions-*`.

use super::{act, model, ss, Ctl};
use crate::i18n::{t, t_count, t_with};
use crate::layout_calls::Kind;
use crate::shell::ui::{IBadge, IData, IRow};
use serde_json::Value;
use slint::ComponentHandle;
use std::cell::RefCell;

/// Crit lists the newest 150 builds of a project.
const CAP: usize = 150;

struct Ver {
    path: String,
    title: String,
    version: String,
    version_id: String,
    mc: String,
    loader: String,
    all: Option<Vec<Value>>,
    only: bool,
    error: String,
}

thread_local! {
    static VER: RefCell<Option<Ver>> = const { RefCell::new(None) };
}

fn badge(kind: &str, text: &str) -> IBadge {
    IBadge {
        kind: ss(kind),
        text: ss(text),
    }
}

/// Why a build does not fit, in Crit's words, or "" when it does (`why` of addons_modal.js).
pub fn why(v: &Value, mc: &str, loader: &str) -> String {
    if v["compatible"].as_bool().unwrap_or(false) {
        return String::new();
    }
    let mcs = v["mc_versions"].as_array().cloned().unwrap_or_default();
    if !mcs.is_empty() && !mcs.iter().any(|m| m.as_str() == Some(mc)) {
        t_with("critlayout.not_for_minecraft", &[("mc", mc)])
    } else {
        t_with(
            "critlayout.not_for_loader",
            &[
                ("loader", crate::kit::play::loader_name(loader).as_str()),
                ("mc", mc),
            ],
        )
    }
}

/// The line under a build's name: file, Minecraft versions, date.
pub fn meta(v: &Value) -> String {
    let file = v["file"]["name"]
        .as_str()
        .or_else(|| v["file"]["filename"].as_str())
        .unwrap_or("");
    let mcs: Vec<&str> = v["mc_versions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let mcs = if mcs.is_empty() {
        String::new()
    } else {
        format!("MC {}", mcs.join(", "))
    };
    let date = v["date"]
        .as_str()
        .and_then(|d| d.get(..10))
        .map(crate::layout_crit::nice_date)
        .unwrap_or_default();
    [file.to_string(), mcs, date]
        .into_iter()
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" \u{b7} ")
}

impl Ctl {
    /// A mod's "change version" button: open the view and ask for the builds.
    pub(super) fn versions_open(&mut self, m: &Value) {
        let Some(p) = self.page.as_ref() else { return };
        let (mc, loader) = (
            p.instance["mc_version"].as_str().unwrap_or("").to_string(),
            p.instance["loader"].as_str().unwrap_or("").to_string(),
        );
        let (source, project) = (
            m["source"].as_str().unwrap_or("").to_string(),
            m["project_id"].as_str().unwrap_or("").to_string(),
        );
        VER.with(|v| {
            *v.borrow_mut() = Some(Ver {
                path: m["path"].as_str().unwrap_or("").to_string(),
                title: m["title"].as_str().unwrap_or("").to_string(),
                version: m["version"].as_str().unwrap_or("").to_string(),
                version_id: m["version_id"].as_str().unwrap_or("").to_string(),
                mc: mc.clone(),
                loader: loader.clone(),
                all: None,
                only: false,
                error: String::new(),
            })
        });
        self.versions_render();
        // dev hook (headless render tests): the builds come from a JSON file, so the view can be shot offline
        if let Some(list) = std::env::var("VORTEXMC_UI_FIXTURE_VERSIONS")
            .ok()
            .and_then(|f| std::fs::read_to_string(f).ok())
            .and_then(|j| serde_json::from_str::<Value>(&j).ok())
        {
            VER.with(|v| {
                if let Some(v) = v.borrow_mut().as_mut() {
                    v.all = Some(list.as_array().cloned().unwrap_or_default());
                }
            });
            self.versions_render();
            return;
        }
        let call = crate::layout_calls::list_content_versions(
            &source,
            &project,
            Kind::Mods,
            &mc,
            &loader,
            true,
        );
        self.run(call, |c, r| {
            VER.with(|v| {
                if let Some(v) = v.borrow_mut().as_mut() {
                    match r {
                        Ok(list) => v.all = Some(list.as_array().cloned().unwrap_or_default()),
                        Err(e) => v.error = e.message,
                    }
                }
            });
            c.versions_render();
        });
    }

    /// The view closes (back, or the dialog is left): nothing of it stays.
    pub fn versions_close(&mut self) {
        VER.with(|v| *v.borrow_mut() = None);
        self.versions_render();
    }

    pub(super) fn versions_act(&mut self, key: &str, action: &str) {
        match action {
            "back" => self.versions_close(),
            "toggle" => {
                VER.with(|v| {
                    if let Some(v) = v.borrow_mut().as_mut() {
                        v.only = !v.only;
                    }
                });
                self.versions_render();
            }
            "switch" => {
                let id = self.page_id();
                let Some((path, title, force)) = VER.with(|v| {
                    let v = v.borrow();
                    let v = v.as_ref()?;
                    let b = v
                        .all
                        .as_ref()?
                        .iter()
                        .find(|b| b["id"].as_str() == Some(key))?;
                    Some((
                        v.path.clone(),
                        v.title.clone(),
                        !b["compatible"].as_bool().unwrap_or(false),
                    ))
                }) else {
                    return;
                };
                let call = Kind::Mods.switch_version(&id, &path, key, force);
                self.run(call, move |c, r| match r {
                    Ok(task) => {
                        let tid = task["id"].as_str().unwrap_or("").to_string();
                        c.mods_task(&tid, move |c| {
                            c.versions_close();
                            c.toast_ok(&t_with(
                                "critlayout.version_switched",
                                &[("title", title.as_str())],
                            ));
                        });
                    }
                    Err(e) => c.toast_error(&e.message),
                });
            }
            _ => {}
        }
    }

    fn versions_render(&mut self) {
        let Some(w) = self.ui() else { return };
        let d = w.global::<IData>();
        let snap = VER.with(|v| {
            v.borrow().as_ref().map(|v| {
                (
                    v.title.clone(),
                    v.version.clone(),
                    v.version_id.clone(),
                    v.mc.clone(),
                    v.loader.clone(),
                    v.all.clone(),
                    v.only,
                    v.error.clone(),
                )
            })
        });
        let Some((title, version, version_id, mc, loader, all, only, error)) = snap else {
            d.set_versions_on(false);
            d.set_versions_rows(model(vec![]));
            d.set_versions_total(0.0);
            return;
        };
        d.set_versions_on(true);
        d.set_versions_back(ss(&t("common.back")));
        d.set_versions_title(ss(&title));
        d.set_versions_sub(ss(&if version.is_empty() {
            String::new()
        } else {
            t_with(
                "critlayout.installed_version",
                &[("version", version.as_str())],
            )
        }));
        let Some(all) = all else {
            d.set_versions_note(ss(&if error.is_empty() {
                t("critlayout.loading")
            } else {
                error
            }));
            d.set_versions_link(ss(""));
            d.set_versions_rows(model(vec![]));
            d.set_versions_total(0.0);
            return;
        };
        let shown = &all[..all.len().min(CAP)];
        let fits = shown
            .iter()
            .filter(|v| v["compatible"].as_bool().unwrap_or(false))
            .count();
        let lname = crate::kit::play::loader_name(&loader);
        let note = if all.len() > CAP {
            t_count(
                "critlayout.versions_compatible_capped",
                fits as i64,
                &[
                    ("loader", lname.as_str()),
                    ("mc", mc.as_str()),
                    ("shown", shown.len().to_string().as_str()),
                    ("total", all.len().to_string().as_str()),
                ],
            )
        } else {
            t_count(
                "critlayout.versions_compatible",
                fits as i64,
                &[("loader", lname.as_str()), ("mc", mc.as_str())],
            )
        };
        d.set_versions_note(ss(&note));
        d.set_versions_link(ss(&t(if only {
            "critlayout.show_all"
        } else {
            "critlayout.show_compatible_only"
        })));
        let mut rows = vec![];
        for v in shown
            .iter()
            .filter(|v| !only || v["compatible"].as_bool().unwrap_or(false))
        {
            let id = v["id"].as_str().unwrap_or("");
            let current = id == version_id;
            let fine = v["compatible"].as_bool().unwrap_or(false);
            let mut tags = vec![];
            if current {
                tags.push(badge("", &t("common.installed")));
            }
            if fine {
                tags.push(badge("", &t("critlayout.compatible")));
            } else {
                tags.push(badge("bad", &why(v, mc.as_str(), loader.as_str())));
            }
            if let Some(ch) = v["channel"]
                .as_str()
                .filter(|c| !c.is_empty() && *c != "release")
            {
                tags.push(badge("warn", ch));
            }
            let mut r = IRow {
                toggle: -1,
                pick: if current { 1 } else { -1 },
                signal: -1,
                progress: -1.0,
                ..Default::default()
            };
            r.key = ss(id);
            r.title = ss(v["name"]
                .as_str()
                .filter(|n| !n.is_empty())
                .or_else(|| v["number"].as_str())
                .unwrap_or(""));
            r.sub = ss(&meta(v));
            r.dim = !fine;
            r.badges = model(tags);
            r.acts = model(vec![act(
                "switch",
                "",
                &t(if current {
                    "common.installed"
                } else {
                    "common.switch"
                }),
                !current && v["downloadable"].as_bool().unwrap_or(true),
                false,
            )]);
            r.y = rows.len() as f32 * 70.0;
            r.h = 62.0;
            rows.push(r);
        }
        d.set_versions_total(rows.len() as f32 * 70.0);
        d.set_versions_rows(model(rows));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_build_that_does_not_fit_says_why() {
        crate::i18n::set_locale("en");
        let v = json!({"compatible": false, "mc_versions": ["1.20"]});
        assert_eq!(why(&v, "26.2", "fabric"), "Not for Minecraft 26.2");
        let v = json!({"compatible": false, "mc_versions": ["26.2"]});
        assert_eq!(why(&v, "26.2", "fabric"), "Not for Fabric 26.2");
        assert_eq!(why(&json!({"compatible": true}), "26.2", "fabric"), "");
    }

    #[test]
    fn the_meta_line_joins_file_versions_and_date() {
        let v = json!({"file": {"name": "a.jar"}, "mc_versions": ["26.1", "26.2"], "date": "2026-10-11T00:00:00Z"});
        assert_eq!(meta(&v), "a.jar \u{b7} MC 26.1, 26.2 \u{b7} Oct 11, 2026");
        assert_eq!(meta(&json!({})), "");
    }
}
