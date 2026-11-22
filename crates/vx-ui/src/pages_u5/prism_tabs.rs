//! Prism's own Edit Instance pages (prismlayout/instance.js paneDefs, misc.js, resources.js): Version, Resource packs,
//! Shader packs (a table and the toolbar at its right) and Notes. Servers, Modpack and Performance host the cards the other
//! layouts already draw (see `InstancePage` in instances.slint). The calls are the ones the Prism layout's JS makes.

use super::prism_main::{act, gap};
use super::{model, ss, Ctl};
use crate::i18n::{t, t_count, t_with};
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
    /// Crit's View addons dialog: 0 Mods, 1 Resource packs, 2 Shaders
    pub addons_tab: u8,
    /// the dialog asked once for the pack lists (its tab counts)
    pub packs_tried: bool,
    /// Crit/Leather View addons of a Horizon instance: `horizon_native_view` (its mods)
    pub hz: Option<Value>,
    pub hz_tried: bool,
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

    /// The mod rows the table shows, narrowed by the search box (resources.js `draw`).
    fn mod_rows(&self) -> Vec<Value> {
        let Some(p) = self.page.as_ref() else {
            return vec![];
        };
        let q = p.prism.query.to_lowercase();
        p.mods
            .mods()
            .iter()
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
            .cloned()
            .collect()
    }

    fn prism_mod(&self) -> Option<Value> {
        let i = self.page.as_ref()?.prism.sel?;
        self.mod_rows().get(i).cloned()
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
            "mods" => {
                title = t("common.mods");
                cols = vec![
                    col(&t("prismlayout.col_enable"), 0.12),
                    col(&t("common.name"), 0.38),
                    col(&t("prismlayout.version"), 0.18),
                    col(&t("prismlayout.col_provider"), 0.2),
                    col(&t("prismlayout.col_size"), 0.12),
                ];
                let list = self.mod_rows();
                for r in &list {
                    let name = r["title"].as_str().or(r["file"].as_str()).unwrap_or("");
                    let prov = r["prov"]["source_name"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .map(String::from)
                        .unwrap_or_else(|| match r["source"].as_str() {
                            None | Some("") | Some("manual") => t("prismlayout.provider_none"),
                            Some(s) => s.to_string(),
                        });
                    let mut ver: String = r["version"].as_str().unwrap_or("").into();
                    if let Some(u) = p.mods.updates.get(r["path"].as_str().unwrap_or("")) {
                        ver += &format!(
                            " {}",
                            t_with(
                                "prismlayout.update_to",
                                &[("version", u["version"].as_str().unwrap_or(""))]
                            )
                        );
                    }
                    rows.push(trow(
                        &[
                            String::new(),
                            name.into(),
                            ver,
                            prov,
                            size(r["size"].as_f64().unwrap_or(0.0)),
                        ],
                        i32::from(r["enabled"] == true),
                    ));
                }
                let all = p.mods.mods();
                status = t_with(
                    "prismlayout.installed_enabled",
                    &[
                        ("installed", &all.len().to_string()),
                        (
                            "enabled",
                            &all.iter()
                                .filter(|r| r["enabled"] == true)
                                .count()
                                .to_string(),
                        ),
                    ],
                );
                let busy = running || p.mods.busy;
                if busy {
                    status = t("prismlayout.working");
                }
                search = t("prismlayout.search");
                empty = t("prismlayout.no_mods");
                let cur = sel.and_then(|i| list.get(i));
                let some = cur.is_some() && !busy;
                let enabled = cur.is_some_and(|r| r["enabled"] == true);
                let na = |id: &str, label: &str, icon: &str| act(id, &t(label), icon, false, false);
                acts = vec![
                    act(
                        "t:download",
                        &t("prismlayout.download_mods"),
                        "download",
                        false,
                        !busy && !p.instance["loader"].as_str().unwrap_or("").is_empty(),
                    ),
                    act(
                        "t:update",
                        &t("prismlayout.check_updates"),
                        "refresh-cw",
                        false,
                        !busy,
                    ),
                    na("t:change", "prismlayout.change_version", "layers"),
                    na("t:lock", "prismlayout.lock_updates", "lock"),
                    na("t:unlock", "prismlayout.unlock_updates", "lock"),
                    na("t:add", "prismlayout.add_file", "plus"),
                    gap(),
                    act("t:remove", &t("prismlayout.remove"), "trash-2", false, some),
                    act(
                        "t:enable",
                        &t("prismlayout.enable"),
                        "check",
                        false,
                        some && !enabled,
                    ),
                    act(
                        "t:disable",
                        &t("prismlayout.disable"),
                        "square",
                        false,
                        some && enabled,
                    ),
                    gap(),
                    na("t:home", "prismlayout.view_homepage", "external-link"),
                    na("t:export", "prismlayout.export_list", "upload"),
                    act(
                        "t:folder",
                        &t("prismlayout.view_folder"),
                        "folder",
                        false,
                        true,
                    ),
                    na("t:configs", "prismlayout.view_configs", "folder"),
                    gap(),
                    act(
                        "t:undo",
                        &t("prismlayout.undo_last"),
                        "rotate-ccw",
                        false,
                        !busy && crate::u5::mods::undo_offer(&p.mods).is_some(),
                    ),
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
                        .filter(|s| !s.is_empty())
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
            "worlds" => {
                title = t("instance.worlds");
                cols = vec![
                    col(&t("common.name"), 0.3),
                    col(&t("prismlayout.col_game_mode"), 0.2),
                    col(&t("prismlayout.col_last_played"), 0.2),
                    col(&t("prismlayout.col_size"), 0.15),
                    col(&t("prismlayout.col_info"), 0.15),
                ];
                let (now, off) = (super::now_s() as i64, super::offset());
                let list = p.worlds.worlds.clone().unwrap_or_default();
                for w in &list {
                    let mode = [
                        w["mode"].as_str().unwrap_or("").to_string(),
                        if w["hardcore"] == true {
                            t("prismlayout.hardcore")
                        } else {
                            String::new()
                        },
                    ];
                    let played = w["last_played"].as_i64().map_or(String::new(), |lp| {
                        crate::kit::format::format_when(lp, now, off, false)
                    });
                    let size = w["size"].as_f64().map_or(String::new(), |b| {
                        crate::kit::format::format_bytes(b, w["size_exact"] != false)
                    });
                    rows.push(trow(
                        &[
                            crate::kit::world_row::world_title(w),
                            mode.iter()
                                .filter(|x| !x.is_empty())
                                .cloned()
                                .collect::<Vec<_>>()
                                .join(", "),
                            played,
                            size,
                            w["version"].as_str().unwrap_or("").into(),
                        ],
                        -1,
                    ));
                }
                status = t_count("prismlayout.world_count", list.len() as i64, &[]);
                empty = t("prismlayout.no_worlds");
                let one = sel.is_some_and(|i| i < list.len());
                let free = !running && !p.working;
                let na = |id: &str, label: &str, icon: &str| act(id, &t(label), icon, false, false);
                acts = vec![
                    na("t:w-add", "prismlayout.add", "plus"),
                    na("t:w-join", "prismlayout.join", "play"),
                    na("t:w-rename", "prismlayout.rename", "pencil"),
                    na("t:w-copy", "prismlayout.copy", "copy"),
                    act(
                        "t:w-delete",
                        &t("common.delete"),
                        "trash-2",
                        false,
                        one && free,
                    ),
                    na("t:w-seed", "prismlayout.copy_seed", "copy"),
                    act(
                        "t:w-refresh",
                        &t("prismlayout.refresh"),
                        "refresh-cw",
                        false,
                        true,
                    ),
                    act(
                        "t:w-folder",
                        &t("prismlayout.view_folder"),
                        "folder",
                        false,
                        one,
                    ),
                    na("t:w-icon", "prismlayout.reset_icon", "image"),
                    na("t:w-tools", "prismlayout.tools", "wrench"),
                    na("t:w-data", "prismlayout.data_packs", "package"),
                    gap(),
                    act(
                        "t:w-back",
                        &t("prismlayout.back_up_world"),
                        "hard-drive",
                        false,
                        one && free,
                    ),
                    act(
                        "t:w-backinst",
                        &t("instance_worlds.back_up_instance"),
                        "hard-drive",
                        false,
                        free && !p.horizon,
                    ),
                    act(
                        "t:w-backups",
                        &t("instance_worlds.open_backups_folder"),
                        "folder",
                        false,
                        true,
                    ),
                ];
            }
            "servers" => {
                title = t("prismlayout.servers");
                cols = vec![
                    col(&t("common.name"), 0.25),
                    col(&t("prismlayout.col_address"), 0.25),
                    col(&t("prismlayout.col_version"), 0.2),
                    col(&t("prismlayout.col_players"), 0.15),
                    col(&t("prismlayout.col_ping"), 0.15),
                ];
                let list = p.servers.clone().unwrap_or_default();
                for sv in &list {
                    let r = sv["index"].as_i64().and_then(|i| p.server_results.get(&i));
                    let (ver, players, ping) = match r {
                        Some(r) if r["ok"] == true => (
                            r["version"].as_str().unwrap_or("").to_string(),
                            if r["online"].is_null() {
                                String::new()
                            } else {
                                format!("{} / {}", r["online"], r["max"])
                            },
                            t_with(
                                "prismlayout.ping_ms",
                                &[("ms", &r["latency_ms"].to_string())],
                            ),
                        ),
                        Some(_) => (String::new(), String::new(), t("prismlayout.ping_failed")),
                        None if p.checking_servers => {
                            (String::new(), String::new(), t("prismlayout.pinging"))
                        }
                        None => Default::default(),
                    };
                    rows.push(trow(
                        &[
                            crate::u5::servers::display_name(sv),
                            sv["address"].as_str().unwrap_or("").into(),
                            ver,
                            players,
                            ping,
                        ],
                        -1,
                    ));
                }
                empty = t("prismlayout.no_servers");
                let one = sel.is_some_and(|i| i < list.len());
                let na = |id: &str, label: &str, icon: &str| act(id, &t(label), icon, false, false);
                acts = vec![
                    act("t:s-add", &t("prismlayout.add"), "plus", false, !running),
                    act(
                        "t:s-edit",
                        &t("prismlayout.edit"),
                        "pencil",
                        false,
                        one && !running,
                    ),
                    act(
                        "t:s-remove",
                        &t("prismlayout.remove"),
                        "trash-2",
                        false,
                        one && !running,
                    ),
                    na("t:s-join", "prismlayout.join", "play"),
                    gap(),
                    act(
                        "t:s-ping",
                        &t("prismlayout.refresh"),
                        "refresh-cw",
                        false,
                        !p.checking_servers && !list.is_empty(),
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

    /// The words and title of the pages Prism draws from `IData` (Minecraft Log, Screenshots, Settings), and the
    /// Screenshots toolbar.
    pub(crate) fn render_prism_extras(&mut self) {
        if !crate::skin::prism_on() {
            return;
        }
        let Some(w) = self.ui() else { return };
        let Some(p) = self.page.as_ref() else { return };
        let d = w.global::<PrismData>();
        let word = |k: &str| ss(&t(&format!("prismlayout.{k}")));
        d.set_words(model(
            [
                "keep_updating",
                "wrap_lines",
                "color_lines",
                "copy",
                "upload",
                "clear",
                "export_log",
                "find",
                "bottom",
                "open_global_settings",
                "tab_general",
                "tab_java",
                "tab_tweaks",
                "tab_commands",
                "tab_env",
                "vortex_group",
            ]
            .iter()
            .map(|k| {
                if *k == "export_log" {
                    ss(&t("common.export"))
                } else {
                    word(k)
                }
            })
            .collect(),
        ));
        let title = match p.tab {
            "console" => t("prismlayout.minecraft_log"),
            "screenshots" => t("instance_screenshots.screenshots"),
            "overview" => t("instance.overview"),
            _ => return,
        };
        d.set_page_title(ss(&title));
        if p.tab == "screenshots" {
            let n = p.shots.picked.len();
            let na = |id: &str, label: &str, icon: &str| act(id, &t(label), icon, false, false);
            d.set_t_acts(model(vec![
                na("t:sh-upload", "prismlayout.upload", "upload"),
                act("t:sh-del", &t("common.delete"), "trash-2", false, n > 0),
                na("t:sh-rename", "prismlayout.rename", "pencil"),
                act(
                    "t:sh-folder",
                    &t("prismlayout.view_folder"),
                    "folder",
                    false,
                    true,
                ),
                na("t:sh-copyimg", "prismlayout.copy_image", "copy"),
                na("t:sh-copyfiles", "prismlayout.copy_files", "copy"),
                gap(),
                act(
                    "t:sh-view",
                    &t("prismlayout.view_shot"),
                    "image",
                    false,
                    n == 1,
                ),
                act("t:sh-export", &t("common.export"), "upload", false, n > 0),
                act(
                    "t:sh-wall",
                    &t("prismlayout.use_as_background"),
                    "image",
                    false,
                    n == 1,
                ),
            ]));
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
        if self.page.as_ref().is_some_and(|p| p.tab == "mods") {
            if let Some(m) = self.prism_mod() {
                self.on_tab_toggled("mods", m["path"].as_str().unwrap_or(""), on);
            }
            return;
        }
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

    /// The folder of the world the cursor is on.
    fn prism_world(&self) -> Option<String> {
        let p = self.page.as_ref()?;
        let w = p.worlds.worlds.as_ref()?.get(p.prism.sel?)?;
        w["folder"].as_str().map(String::from)
    }

    fn prism_server(&self) -> Option<Value> {
        let p = self.page.as_ref()?;
        p.servers.as_ref()?.get(p.prism.sel?).cloned()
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
            "sh-folder" => self.fire(crate::u5::screenshots::open_screenshots_folder(&id)),
            "sh-del" | "sh-export" | "sh-view" | "sh-wall" => {
                let picked: Vec<String> = self
                    .page
                    .as_ref()
                    .map(|p| p.shots.picked.iter().cloned().collect())
                    .unwrap_or_default();
                match (what, picked.first()) {
                    ("sh-del", _) => self.on_tab_act("shots-bar", "", "delete"),
                    ("sh-export", _) => self.on_tab_act("shots-bar", "", "export"),
                    ("sh-view", Some(k)) => self.on_tab_act("shots", k, "open"),
                    ("sh-wall", Some(k)) => self.shot_wallpaper(k),
                    _ => {}
                }
            }
            "w-refresh" => self.load_worlds_only(),
            "w-folder" => {
                if let Some(f) = self.prism_world() {
                    self.fire(crate::u5::worlds::open_world_folder(&id, &f));
                }
            }
            "w-delete" => {
                if let Some(f) = self.prism_world() {
                    self.trash_worlds(vec![f]);
                }
            }
            "w-back" => {
                if let Some(f) = self.prism_world() {
                    self.world_pick(&f, "backup");
                }
            }
            "w-backinst" => self.world_run(
                crate::u5::worlds::backup_instance(&id),
                crate::u5::worlds::instance_backed_up_toast(),
            ),
            "w-backups" => self.fire(crate::u5::worlds::open_backups_folder(&id)),
            "s-add" => self.server_dialog(None),
            "s-edit" => {
                let sv = self.prism_server();
                self.server_dialog(sv);
            }
            "s-remove" => {
                if let Some(i) = self.prism_server().and_then(|sv| sv["index"].as_i64()) {
                    self.on_tab_act("servers", &i.to_string(), "remove");
                }
            }
            "s-ping" => self.ping(None),
            "download" if tab == "mods" => self.on_tab_act("mods", "", "add"),
            "update" if tab == "mods" => self.on_tab_act("mods", "", "check"),
            "undo" => self.on_tab_act("mods", "", "undo"),
            "remove" if tab == "mods" => {
                if let Some(m) = self.prism_mod() {
                    self.on_tab_act("mods", m["path"].as_str().unwrap_or(""), "remove");
                }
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
