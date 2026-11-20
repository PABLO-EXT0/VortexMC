//! Prism's own Edit Instance pages (prismlayout/instance.js paneDefs, misc.js, resources.js): Version, Resource packs,
//! Shader packs (a table and the toolbar at its right) and Notes. Servers, Modpack and Performance host the cards the other
//! layouts already draw (see `InstancePage` in instances.slint). The calls are the ones the Prism layout's JS makes.

use super::prism_main::{act, gap};
use super::{model, ss, Ctl};
use crate::i18n::{t, t_with};
use crate::layout_calls::Kind;
use crate::shell::ui::{PAct, PTCol, PTRow, PrismData};
use serde_json::{json, Value};
use slint::ComponentHandle;

/// What the table pages hold while open.
#[derive(Default)]
pub(crate) struct PrismTab {
    /// `packs_view` of the instance (the packs pages)
    pub view: Option<Value>,
    /// the cursor: a row of the table as it is drawn (search applied)
    pub sel: Option<usize>,
    pub query: String,
    pub busy: bool,
}

fn kind_of(tab: &str) -> Option<Kind> {
    match tab {
        "resourcepacks" => Some(Kind::Resource),
        "shaderpacks" => Some(Kind::Shader),
        _ => None,
    }
}

fn size(bytes: f64) -> String {
    match bytes {
        b if b <= 0.0 => String::new(),
        b if b < 1024.0 => format!("{b:.0} B"),
        b if b < 1048576.0 => format!("{:.0} KB", b / 1024.0),
        b => format!("{:.1} MB", b / 1048576.0),
    }
}

fn col(label: &str, w: f32) -> PTCol {
    PTCol {
        label: ss(label),
        w,
    }
}

fn trow(cells: &[String], check: i32) -> PTRow {
    PTRow {
        cells: model(cells.iter().map(|c| ss(c)).collect()),
        check,
    }
}

impl Ctl {
    /// The pack list of Resource packs / Shader packs; Version has nothing to load.
    pub(super) fn load_prism_tab(&mut self, tab: &str) {
        if let Some(k) = kind_of(tab) {
            let id = self.page_id();
            self.run(k.list(&id), |c, r| {
                match r {
                    Ok(v) => {
                        if let Some(p) = c.page.as_mut() {
                            p.prism.view = Some(v);
                            p.prism.busy = false;
                        }
                    }
                    Err(e) => c.toast_error(&e.message),
                }
                c.render_prism_tab();
            });
        }
        self.render_prism_tab();
    }

    /// The pack rows the table shows: `resource` or `shader` of the view, narrowed by the search box.
    fn pack_rows(&self, k: Kind) -> Vec<Value> {
        let Some(p) = self.page.as_ref() else {
            return vec![];
        };
        let key = if k == Kind::Shader {
            "shader"
        } else {
            "resource"
        };
        let all = p
            .prism
            .view
            .as_ref()
            .and_then(|v| v[key].as_array().cloned())
            .unwrap_or_default();
        let q = p.prism.query.to_lowercase();
        all.into_iter()
            .filter(|r| {
                q.is_empty()
                    || format!(
                        "{} {}",
                        r["title"].as_str().unwrap_or(""),
                        r["file"].as_str().unwrap_or("")
                    )
                    .to_lowercase()
                    .contains(&q)
            })
            .collect()
    }

    pub(crate) fn render_prism_tab(&mut self) {
        let Some(w) = self.ui() else { return };
        let Some(p) = self.page.as_ref() else { return };
        let (tab, id) = (p.tab, p.id.clone());
        let running = self.running(&id);
        let d = w.global::<PrismData>();
        let on = |r: &Value, k: Kind| {
            if k == Kind::Shader {
                r["active"] == true
            } else {
                r["enabled"] == true
            }
        };
        let (mut cols, mut rows, mut acts): (Vec<PTCol>, Vec<PTRow>, Vec<PAct>) =
            (vec![], vec![], vec![]);
        let (mut status, mut info, mut search, mut empty) =
            (String::new(), String::new(), String::new(), String::new());
        let title;
        let mut sel = p.prism.sel;
        match tab {
            "version" => {
                title = t("prismlayout.version");
                let inst = &p.instance;
                let loader = inst["loader"].as_str().unwrap_or("");
                cols = vec![
                    col(&t("common.name"), 0.5),
                    col(&t("prismlayout.version"), 0.5),
                ];
                rows.push(trow(
                    &[
                        t("prismlayout.minecraft"),
                        inst["mc_version"].as_str().unwrap_or("").into(),
                    ],
                    -1,
                ));
                if !loader.is_empty() {
                    rows.push(trow(
                        &[
                            crate::kit::play::loader_name(loader),
                            inst["loader_version"].as_str().unwrap_or("").into(),
                        ],
                        -1,
                    ));
                }
                info = if loader.is_empty() {
                    t("prismlayout.version_info_vanilla")
                } else {
                    t_with(
                        "prismlayout.version_info_loader",
                        &[("loader", &crate::kit::play::loader_name(loader))],
                    )
                };
                let on_loader = !loader.is_empty() && sel == Some(1) && !running;
                let na = |id: &str, label: &str, icon: &str| act(id, &t(label), icon, false, false);
                acts = vec![
                    act(
                        "t:change",
                        &t("prismlayout.change_version"),
                        "layers",
                        false,
                        on_loader,
                    ),
                    na("t:up", "prismlayout.move_up", "chevron-up"),
                    na("t:down", "prismlayout.move_down", "chevron-down"),
                    act(
                        "t:remove",
                        &t("prismlayout.remove"),
                        "trash-2",
                        false,
                        on_loader,
                    ),
                    gap(),
                    na("t:customize", "prismlayout.customize", "pencil"),
                    na("t:edit", "prismlayout.edit", "pencil"),
                    na("t:revert", "prismlayout.revert", "rotate-ccw"),
                    gap(),
                    act(
                        "t:install",
                        &t("prismlayout.install_loader"),
                        "download",
                        false,
                        !running,
                    ),
                    na("t:jar", "prismlayout.add_to_jar", "plus"),
                    na("t:replace", "prismlayout.replace_jar", "plus"),
                    na("t:agents", "prismlayout.add_agents", "plus"),
                    na("t:empty", "prismlayout.add_empty", "plus"),
                    na("t:import", "prismlayout.import_components", "upload"),
                    gap(),
                    act(
                        "t:folder",
                        &t("prismlayout.open_minecraft"),
                        "folder",
                        false,
                        true,
                    ),
                    na("t:libs", "prismlayout.open_libraries", "folder"),
                    act(
                        "t:reload",
                        &t("prismlayout.reload"),
                        "refresh-cw",
                        false,
                        true,
                    ),
                    na("t:all", "prismlayout.download_all", "download"),
                ];
            }
            "resourcepacks" | "shaderpacks" => {
                let k = kind_of(tab).unwrap_or(Kind::Resource);
                let shader = k == Kind::Shader;
                title = t(if shader {
                    "packs.shader_packs"
                } else {
                    "packs.resource_packs"
                });
                cols = vec![
                    col(
                        &t(if shader {
                            "prismlayout.col_active"
                        } else {
                            "prismlayout.col_enable"
                        }),
                        0.12,
                    ),
                    col(&t("common.name"), 0.38),
                    col(&t("prismlayout.version"), 0.18),
                    col(&t("prismlayout.col_provider"), 0.2),
                    col(&t("prismlayout.col_size"), 0.12),
                ];
                let list = self.pack_rows(k);
                for r in &list {
                    let name = r["title"].as_str().or(r["file"].as_str()).unwrap_or("");
                    let prov = r["prov"]["source_name"]
                        .as_str()
                        .map(String::from)
                        .unwrap_or_else(|| match r["source"].as_str() {
                            None | Some("") | Some("manual") => t("prismlayout.provider_none"),
                            Some(s) => s.to_string(),
                        });
                    rows.push(trow(
                        &[
                            String::new(),
                            name.into(),
                            r["version"].as_str().unwrap_or("").into(),
                            prov,
                            size(r["size"].as_f64().unwrap_or(0.0)),
                        ],
                        i32::from(on(r, k)),
                    ));
                }
                let all = p
                    .prism
                    .view
                    .as_ref()
                    .and_then(|v| {
                        v[if shader { "shader" } else { "resource" }]
                            .as_array()
                            .cloned()
                    })
                    .unwrap_or_default();
                status = t_with(
                    "prismlayout.installed_enabled",
                    &[
                        ("installed", &all.len().to_string()),
                        (
                            "enabled",
                            &all.iter().filter(|r| on(r, k)).count().to_string(),
                        ),
                    ],
                );
                if p.prism.busy {
                    status = t("prismlayout.working");
                }
                search = t("prismlayout.search");
                empty = t(if shader {
                    "prismlayout.no_shaders"
                } else {
                    "prismlayout.no_resourcepacks"
                });
                let busy = running || p.prism.busy;
                let cur = sel.and_then(|i| list.get(i));
                let some = cur.is_some() && !busy;
                let (en, dis) = match cur {
                    Some(r) if shader => (some && !on(r, k), !busy && all.iter().any(|x| on(x, k))),
                    Some(r) => (some && !on(r, k), some && on(r, k)),
                    None => (false, shader && !busy && all.iter().any(|x| on(x, k))),
                };
                let na = |id: &str, label: &str, icon: &str| act(id, &t(label), icon, false, false);
                acts = vec![
                    act(
                        "t:download",
                        &t(if shader {
                            "prismlayout.download_shaders"
                        } else {
                            "prismlayout.download_resourcepacks"
                        }),
                        "download",
                        false,
                        !busy,
                    ),
                    na("t:update", "prismlayout.check_updates", "refresh-cw"),
                    na("t:change", "prismlayout.change_version", "layers"),
                    na("t:add", "prismlayout.add_file", "plus"),
                    act("t:remove", &t("prismlayout.remove"), "trash-2", false, some),
                    act(
                        "t:enable",
                        &t(if shader {
                            "prismlayout.use_shader"
                        } else {
                            "prismlayout.enable"
                        }),
                        "check",
                        false,
                        en,
                    ),
                    act(
                        "t:disable",
                        &t(if shader {
                            "prismlayout.no_shader"
                        } else {
                            "prismlayout.disable"
                        }),
                        "square",
                        false,
                        dis,
                    ),
                    gap(),
                    na("t:home", "prismlayout.view_homepage", "external-link"),
                    act(
                        "t:folder",
                        &t("prismlayout.view_folder"),
                        "folder",
                        false,
                        true,
                    ),
                ];
            }
            "notes" => {
                title = t("prismlayout.notes");
                let ui = self.ui_config();
                let text = crate::layout_pages::prism::state(&ui)["notes"][&id]
                    .as_str()
                    .unwrap_or("")
                    .to_string();
                d.set_notes(ss(&text));
            }
            _ => return,
        }
        if sel.is_some_and(|i| i >= rows.len()) {
            sel = None;
        }
        d.set_page_title(ss(&title));
        d.set_t_label(ss(&title));
        d.set_t_cols(model(cols));
        d.set_t_rows(model(rows));
        d.set_t_sel(sel.map_or(-1, |i| i as i32));
        d.set_t_acts(model(acts));
        d.set_t_status(ss(&status));
        d.set_t_info(ss(&info));
        d.set_t_search(ss(&search));
        d.set_t_empty(ss(&empty));
        if let Some(p) = self.page.as_mut() {
            p.prism.sel = sel;
        }
    }

    pub(crate) fn prism_pick(&mut self, i: i32) {
        if let Some(p) = self.page.as_mut() {
            p.prism.sel = usize::try_from(i).ok();
        }
        self.render_prism_tab();
    }

    pub(crate) fn prism_search(&mut self, q: &str) {
        if let Some(p) = self.page.as_mut() {
            p.prism.query = q.trim().to_string();
            p.prism.sel = None;
        }
        self.render_prism_tab();
    }

    /// The Enable / Active box of a row.
    pub(crate) fn prism_check(&mut self, i: i32, on: bool) {
        self.prism_pick(i);
        self.prism_set_on(on);
    }

    fn prism_selected(&self) -> Option<(Kind, Value)> {
        let tab = self.page.as_ref()?.tab;
        let k = kind_of(tab)?;
        let i = self.page.as_ref()?.prism.sel?;
        self.pack_rows(k).get(i).cloned().map(|r| (k, r))
    }

    /// `setOn` of resources.js: the call, then the list again.
    fn prism_set_on(&mut self, on: bool) {
        let id = self.page_id();
        let Some((k, r)) = self.prism_selected() else {
            // a shader pack: "No shader" with nothing picked
            if on {
                return;
            }
            if self.page.as_ref().is_some_and(|p| p.tab == "shaderpacks") {
                self.prism_run(Kind::Shader.set_enabled(&id, "", false), None);
            }
            return;
        };
        let row = r["id"].as_str().unwrap_or("").to_string();
        self.prism_run(k.set_enabled(&id, &row, on), None);
    }

    /// Runs a pack call with the table marked busy, then loads the list again.
    fn prism_run(&mut self, call: crate::u5::Call, toast: Option<String>) {
        if let Some(p) = self.page.as_mut() {
            p.prism.busy = true;
        }
        self.render_prism_tab();
        self.run(call, move |c, r| {
            match r {
                Ok(_) => {
                    if let Some(m) = &toast {
                        c.toast_ok(m);
                    }
                }
                Err(e) => c.toast_error(&e.message),
            }
            let tab = c.page.as_ref().map_or("", |p| p.tab);
            c.load_prism_tab(tab);
        });
    }

    /// A toolbar button of one of these pages (`t:` ids of `render_prism_tab`).
    pub(crate) fn prism_tab_act(&mut self, what: &str) {
        let id = self.page_id();
        let tab = self.page.as_ref().map_or("", |p| p.tab);
        match what {
            "folder" => self.fire(crate::u5::card::open_instance_folder(&id)),
            "reload" => {
                self.run(crate::u5::loader::get_instance(&id), |c, r| {
                    if let (Ok(v), Some(p)) = (r, c.page.as_mut()) {
                        p.instance = v;
                    }
                    c.render_prism_tab();
                });
            }
            "change" if tab == "version" => self.pick_loader_dialog(),
            "install" => self.pick_loader_dialog(),
            "remove" if tab == "version" => {
                let name = crate::kit::play::loader_name(
                    self.page
                        .as_ref()
                        .map_or("", |p| p.instance["loader"].as_str().unwrap_or("")),
                );
                let (title, body) = (
                    t_with("prismlayout.remove_loader_title", &[("loader", &name)]),
                    t("prismlayout.remove_loader_body"),
                );
                self.confirm(&title, &body, &t("prismlayout.remove"), true, move |c| {
                    let id = c.page_id();
                    c.run(
                        crate::u5::loader::set_instance_loader(&id, "", ""),
                        |c, r| match r {
                            Ok(_) => {
                                let id = c.page_id();
                                c.run(crate::u5::loader::get_instance(&id), |c, r| {
                                    if let (Ok(v), Some(p)) = (r, c.page.as_mut()) {
                                        p.instance = v;
                                        p.prism.sel = None;
                                    }
                                    c.render_instance();
                                });
                            }
                            Err(e) => c.toast_error(&e.message),
                        },
                    );
                });
            }
            "download" => self.navigate(&crate::u5::content::packs_hash(&id)),
            "enable" => self.prism_set_on(true),
            "disable" => self.prism_set_on(false),
            "remove" => {
                if let Some((k, r)) = self.prism_selected() {
                    let row = r["id"].as_str().unwrap_or("").to_string();
                    let msg = t_with(
                        "instance_mods.removed_title",
                        &[("title", r["title"].as_str().unwrap_or(&row))],
                    );
                    self.prism_run(k.remove(&id, &row), Some(msg));
                }
            }
            _ => {}
        }
    }

    /// Notes are saved when the box loses focus, as Prism saves on leaving the page.
    pub(crate) fn prism_notes(&mut self, text: &str) {
        let id = self.page_id();
        let ui = self.ui_config();
        let st = crate::layout_pages::prism::state(&ui);
        let mut notes = st["notes"].as_object().cloned().unwrap_or_default();
        if text.is_empty() {
            notes.remove(&id);
        } else {
            notes.insert(id, json!(text));
        }
        if st["notes"] == json!(notes) {
            return;
        }
        let saved = crate::layout_pages::prism::saved(&ui, json!({ "notes": notes }));
        self.commit_ui(json!({ "prismlayout": saved }));
    }
}
