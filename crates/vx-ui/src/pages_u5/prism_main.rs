//! Prism's main window around the tile view (prismlayout/main.js drawBar, index.js status line): the instance bar's rows,
//! the status texts, and what a row does. Drawn only while the layout is Prism (`Skin.prism`).

use super::{model, ss, Ctl};
use crate::i18n::{t, t_with};
use crate::shell::ui::{PAct, PrismData};
use serde_json::Value;
use slint::ComponentHandle;

pub(super) fn act(id: &str, label: &str, icon: &str, arrow: bool, enabled: bool) -> PAct {
    PAct {
        id: ss(id),
        label: ss(label),
        icon: ss(icon),
        arrow,
        enabled,
        gap: false,
    }
}

pub(super) fn gap() -> PAct {
    PAct {
        id: ss(""),
        label: ss(""),
        icon: ss(""),
        arrow: false,
        enabled: false,
        gap: true,
    }
}

/// main.js `playtime`: "177h 0min", "5min 3s", "42s".
pub(crate) fn playtime(seconds: f64) -> String {
    let s = seconds.max(0.0) as u64;
    let (h, m) = (s / 3600, s % 3600 / 60);
    if h > 0 {
        t_with(
            "prismlayout.playtime_h_min",
            &[("hours", &h.to_string()), ("minutes", &m.to_string())],
        )
    } else if m > 0 {
        t_with(
            "prismlayout.playtime_min_s",
            &[
                ("minutes", &m.to_string()),
                ("seconds", &(s % 60).to_string()),
            ],
        )
    } else {
        t_with("prismlayout.playtime_s", &[("seconds", &s.to_string())])
    }
}

impl Ctl {
    /// The bar's rows and the status line for the selected tile.
    pub(crate) fn paint_prism_main(&self) {
        let Some(w) = self.ui() else { return };
        let d = w.global::<PrismData>();
        let sel = self.tiles.as_ref().and_then(|v| v.sel.clone());
        let inst: Option<&Value> = sel.as_ref().and_then(|id| {
            self.list
                .as_ref()
                .and_then(|l| l.list.iter().find(|i| i["id"] == id.as_str()))
        });
        let total: f64 = self.list.as_ref().map_or(0.0, |l| {
            l.list
                .iter()
                .map(|i| i["playtime_s"].as_f64().unwrap_or(0.0))
                .sum()
        });
        d.set_status_right(ss(&t_with(
            "prismlayout.total_playtime",
            &[("time", &playtime(total))],
        )));
        let Some(i) = inst else {
            d.set_has_sel(false);
            d.set_status_left(ss(&t("prismlayout.no_instance_selected")));
            return;
        };
        let id = i["id"].as_str().unwrap_or("");
        let run = self.running(id);
        d.set_has_sel(true);
        d.set_name(ss(i["name"].as_str().unwrap_or("")));
        let sky = crate::chrome_parts::skyline_shape(id);
        d.set_sky_far(ss(&sky.far));
        d.set_sky_near(ss(&sky.near));
        d.set_sky_lx(sky.light.0);
        d.set_sky_ly(sky.light.1);
        d.set_status_left(ss(&crate::kit::play::instance_label(
            &crate::kit::play::Inst::from_value(i),
        )));
        d.set_acts(model(vec![
            act("launch", &t("prismlayout.launch"), "play", true, !run),
            act("kill", &t("prismlayout.kill"), "square", false, run),
            gap(),
            act("edit", &t("prismlayout.edit_dots"), "settings", false, true),
            act(
                "group",
                &t("prismlayout.change_group"),
                "layers",
                false,
                true,
            ),
            act("folder", &t("prismlayout.folder"), "folder", false, true),
            act("export", &t("prismlayout.export"), "upload", true, true),
            act("copy", &t("prismlayout.copy"), "copy", false, false),
            act("delete", &t("common.delete"), "trash-2", false, true),
            act(
                "shortcut",
                &t("prismlayout.create_shortcut"),
                "external-link",
                false,
                false,
            ),
        ]));
    }

    /// The menus of the Launch and Export rows (main.js): Prism's entries, VortexMC's safe mode after a separator; what VortexMC
    /// cannot do is drawn disabled.
    pub(crate) fn prism_menu(&mut self, what: &str, at: (f32, f32, f32, f32)) {
        use crate::kit::menu::{Entry, Item};
        if what == "account" {
            return self.prism_account_menu(at);
        }
        let Some(id) = self.tiles.as_ref().and_then(|v| v.sel.clone()) else {
            return;
        };
        #[derive(Clone)]
        enum M {
            Launch,
            As(String),
            Safe,
            Export,
            Bar(&'static str),
            Rename,
            Icon,
        }
        let item = |label: &str, icon: &str, off: bool| {
            let mut it = Item::new("m", label);
            it.icon = icon.into();
            it.disabled = off;
            Entry::Item(it)
        };
        let items: Vec<(Entry, Option<M>)> = match what {
            "launch" => {
                let mut v = vec![
                    (
                        item(&t("prismlayout.launch"), "play", self.running(&id)),
                        Some(M::Launch),
                    ),
                    (item(&t("prismlayout.launch_offline"), "play", true), None),
                    (item(&t("prismlayout.launch_demo"), "play", true), None),
                ];
                let a = self.core.store.get().accounts.clone();
                let list = a["accounts"].as_array().cloned().unwrap_or_default();
                if !list.is_empty() {
                    v.push((
                        Entry::Group {
                            label: t("prismlayout.launch_as"),
                            badge: String::new(),
                        },
                        None,
                    ));
                    for x in &list {
                        let name = x["name"].as_str().unwrap_or("");
                        let aid = x["id"].as_str().unwrap_or("").to_string();
                        v.push((item(name, "user", false), Some(M::As(aid))));
                    }
                }
                v.push((Entry::Separator, None));
                v.push((
                    item(&t("common.start_in_safe_mode"), "shield-check", false),
                    Some(M::Safe),
                ));
                v
            }
            "export" => vec![
                (
                    item(&t("prismlayout.export_mrpack"), "upload", false),
                    Some(M::Export),
                ),
                (item(&t("prismlayout.export_prism"), "upload", true), None),
                (
                    item(&t("prismlayout.export_curseforge"), "upload", true),
                    None,
                ),
            ],
            // the right-click menu of an instance (Right_click_instance.png): the instance bar's rows, with their shortcuts
            "ctx" => {
                let name = self
                    .list
                    .as_ref()
                    .and_then(|l| l.list.iter().find(|i| i["id"] == id.as_str()))
                    .and_then(|i| i["name"].as_str())
                    .unwrap_or("")
                    .to_string();
                let running = self.running(&id);
                let with_hint = |label: &str, icon: &str, off: bool, hint: &str| {
                    let mut it = Item::new("m", label);
                    it.icon = icon.into();
                    it.disabled = off;
                    it.hint = hint.into();
                    Entry::Item(it)
                };
                vec![
                    (with_hint(&name, "", true, ""), None),
                    (
                        with_hint(&t("prismlayout.rename"), "pencil", false, ""),
                        Some(M::Rename),
                    ),
                    (
                        with_hint(&t("prismlayout.change_icon"), "image", false, ""),
                        Some(M::Icon),
                    ),
                    (Entry::Separator, None),
                    (
                        with_hint(&t("prismlayout.launch"), "play", running, ""),
                        Some(M::Launch),
                    ),
                    (
                        with_hint(&t("prismlayout.kill"), "square", !running, "Ctrl+K"),
                        Some(M::Bar("kill")),
                    ),
                    (
                        with_hint(&t("prismlayout.edit"), "settings", false, "Ctrl+I"),
                        Some(M::Bar("edit")),
                    ),
                    (
                        with_hint(
                            &t("prismlayout.change_group_dots"),
                            "layers",
                            false,
                            "Ctrl+G",
                        ),
                        Some(M::Bar("group")),
                    ),
                    (
                        with_hint(&t("prismlayout.folder"), "folder", false, ""),
                        Some(M::Bar("folder")),
                    ),
                    (
                        with_hint(&t("prismlayout.export_dots"), "upload", false, ""),
                        Some(M::Export),
                    ),
                    (
                        with_hint(&t("prismlayout.copy_dots"), "copy", true, "Ctrl+D"),
                        None,
                    ),
                    (
                        with_hint(
                            &t("common.delete"),
                            "trash-2",
                            false,
                            &t("prismlayout.key_backspace"),
                        ),
                        Some(M::Bar("delete")),
                    ),
                    (
                        with_hint(&t("prismlayout.create_shortcut"), "external-link", true, ""),
                        None,
                    ),
                ]
            }
            _ => return,
        };
        let inst = self
            .list
            .as_ref()
            .and_then(|l| l.list.iter().find(|i| i["id"] == id.as_str()))
            .cloned()
            .unwrap_or_default();
        self.popup_menu(&t("prismlayout.launch"), at, items, move |c, m| match m {
            M::Bar(w) => c.on_prism_act(w),
            M::Rename => c.rename_dialog(&id, inst["name"].as_str().unwrap_or("")),
            M::Icon => c.icon_dialog(&id, inst["icon"].as_str().unwrap_or("")),
            M::Launch => c.fire(crate::kit::calls::launch_instance(&id, false, None)),
            M::Safe => c.fire(crate::u5::health::launch_safe_mode(&id)),
            // the export dialog lives on the instance's own page (its Export button)
            M::Export => c.navigate(&crate::u5::card::instance_hash(&id, Some("overview"))),
            M::As(aid) => {
                let id = id.clone();
                c.run(
                    crate::layout_calls::set_active_account(&aid),
                    move |c, r| match r {
                        Ok(a) => {
                            c.core.store.set(|s| crate::store::AppState {
                                accounts: a.clone(),
                                ..s.clone()
                            });
                            c.fire(crate::kit::calls::launch_instance(&id, false, None));
                        }
                        Err(e) => c.toast_error(&e.message),
                    },
                )
            }
        });
    }

    /// The account button's menu (index.js accountMenu): the accounts with Ctrl+1..9, No Default Account (VortexMC always has
    /// an active account, so it is drawn disabled), Manage Accounts, Manage Skins.
    fn prism_account_menu(&mut self, at: (f32, f32, f32, f32)) {
        use crate::kit::menu::{Entry, Item};
        use crate::prism_bars::Do;
        let a = self.core.store.get().accounts.clone();
        let active = a["active"].as_str().unwrap_or("").to_string();
        let list: Vec<(String, String, bool)> = a["accounts"]
            .as_array()
            .map(|l| {
                l.iter()
                    .map(|x| {
                        let aid = x["id"].as_str().unwrap_or("").to_string();
                        let on = aid == active;
                        (aid, x["name"].as_str().unwrap_or("").to_string(), on)
                    })
                    .collect()
            })
            .unwrap_or_default();
        let mut items: Vec<(Entry, Option<Do>)> = vec![];
        let entries = crate::prism_bars::menu("accounts", &list);
        let n = entries.len();
        for (i, e) in entries.into_iter().enumerate() {
            // No Default Account sits before Manage Accounts
            if i + 2 == n {
                let mut it = Item::new(
                    "m",
                    &format!(
                        "{} {}",
                        t("prismlayout.no_default"),
                        t("accountmenu.account").trim_end_matches(':')
                    ),
                );
                it.icon = "user".into();
                it.hint = "Ctrl+0".into();
                it.disabled = true;
                items.push((Entry::Item(it), None));
            }
            let mut it = Item::new("m", &e.label);
            it.icon = e.icon.into();
            it.hint = e.hint.into();
            it.selected = matches!(&e.what, Do::Account(id) if *id == active);
            items.push((Entry::Item(it), Some(e.what)));
        }
        self.popup_menu(&t("routes.accounts"), at, items, |c, d| c.run_bar(d));
    }

    /// A row of the instance bar.
    pub(crate) fn on_prism_act(&mut self, what: &str) {
        if what.starts_with("win-") {
            return self.on_prism_window(what);
        }
        if let Some(id) = what.strip_prefix("t:") {
            return self.prism_tab_act(id);
        }
        let Some(id) = self.tiles.as_ref().and_then(|v| v.sel.clone()) else {
            return;
        };
        let name = self
            .list
            .as_ref()
            .and_then(|l| l.list.iter().find(|i| i["id"] == id.as_str()))
            .and_then(|i| i["name"].as_str())
            .unwrap_or("")
            .to_string();
        match what {
            "launch" if !self.running(&id) => {
                self.fire(crate::kit::calls::launch_instance(&id, false, None))
            }
            "kill" if self.running(&id) => self.fire(crate::kit::calls::stop_instance(&id)),
            "edit" => self.navigate(&crate::u5::card::instance_hash(&id, Some("console"))),
            "group" => self.group_dialog(&id),
            "folder" => self.fire(crate::u5::card::open_instance_folder(&id)),
            "delete" => self.delete_instance_flow(&id, &name),
            _ => {}
        }
    }
}

impl Ctl {
    /// The Edit Instance window (instance.js): Prism's page names and order over the native tabs, a "VortexMC" heading before
    /// VortexMC's own, the title strip and the foot line. Other layouts keep `tabs` as they are.
    pub(crate) fn prism_tabs(
        &self,
        w: &crate::shell::ui::AppWindow,
        tabs: Vec<crate::shell::ui::TabInfo>,
        name: &str,
        sub: &str,
        running: bool,
    ) -> Vec<crate::shell::ui::TabInfo> {
        if w.global::<crate::shell::ui::Skin>().get_xmcl() {
            // XMCL's "Instance settings" menu: General, Modpack, Launch server, Appearance, then VortexMC's other tabs
            let horizon = self.page.as_ref().is_some_and(|p| p.horizon);
            let named = |id: &str, text: String| crate::shell::ui::TabInfo {
                id: ss(id),
                text: ss(&text),
                disabled: false,
                count: 0,
                alert: false,
            };
            let mut out = vec![named("settings", t("xmcllayout.general"))];
            if !horizon {
                out.push(named("modpack", t("prismlayout.modpack")));
                out.push(named("servers", t("xmcllayout.launch_server")));
            }
            let mut rest = tabs;
            if let Some(i) = rest.iter().position(|x| x.id == "appearance") {
                out.push(rest.remove(i));
            }
            out.extend(rest.into_iter().filter(|x| x.id != "settings"));
            return out;
        }
        if !w.global::<crate::shell::ui::Skin>().get_prism() {
            return tabs;
        }
        let d = w.global::<PrismData>();
        d.set_win_title(ss(&t_with(
            "prismlayout.edit_instance_title",
            &[("name", name)],
        )));
        d.set_win_sub(ss(sub));
        d.set_status_left(ss(sub));
        d.set_status_right(ss(""));
        d.set_win_running(running);
        d.set_win_launch(ss(&t("prismlayout.launch")));
        d.set_win_kill(ss(&t("prismlayout.kill")));
        d.set_win_close(ss(&t("common.close")));
        let by = |id: &str| tabs.iter().find(|x| x.id == id).cloned();
        let named = |id: &str, text: String| {
            by(id).map(|mut x| {
                x.text = ss(&text);
                x
            })
        };
        let head = crate::shell::ui::TabInfo {
            id: ss(""),
            text: ss(&t("prismlayout.vortex_group")),
            disabled: true,
            count: 0,
            alert: false,
        };
        // Prism's own pages have no native tab to rename: they are made here
        let own = |id: &str, text: String| crate::shell::ui::TabInfo {
            id: ss(id),
            text: ss(&text),
            disabled: false,
            count: 0,
            alert: false,
        };
        let horizon = self.page.as_ref().is_some_and(|p| p.horizon);
        [
            named("console", t("prismlayout.minecraft_log")),
            Some(own("version", t("prismlayout.version"))),
            named("mods", t("common.mods")),
            Some(own("resourcepacks", t("packs.resource_packs"))),
            Some(own("shaderpacks", t("packs.shader_packs"))),
            Some(own("notes", t("prismlayout.notes"))),
            named("worlds", t("instance.worlds")),
            (!horizon).then(|| own("servers", t("prismlayout.servers"))),
            named("screenshots", t("instance_screenshots.screenshots")),
            named("settings", t("common.settings")),
            Some(head),
            by("overview"),
            by("health"),
            (!horizon).then(|| own("modpack", t("prismlayout.modpack"))),
            (!horizon).then(|| own("performance", t("prismlayout.performance"))),
            by("appearance"),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    /// The Edit Instance window's own buttons.
    pub(crate) fn on_prism_window(&mut self, what: &str) {
        // the Settings dialog's Help button
        if what == "settings-help" {
            self.navigate("#/settings?section=about");
            return;
        }
        let Some(id) = self.page.as_ref().map(|p| p.id.clone()) else {
            return;
        };
        match what {
            "win-launch" if !self.running(&id) => {
                self.fire(crate::kit::calls::launch_instance(&id, false, None))
            }
            "win-kill" if self.running(&id) => self.fire(crate::kit::calls::stop_instance(&id)),
            "win-close" => self.navigate("#/instances"),
            _ => {}
        }
    }
}
