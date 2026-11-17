//! Prism's main window around the tile view (prismlayout/main.js drawBar, index.js status line): the instance bar's rows,
//! the status texts, and what a row does. Drawn only while the layout is Prism (`Skin.prism`).

use super::{model, ss, Ctl};
use crate::i18n::{t, t_with};
use crate::shell::ui::{PAct, PrismData};
use serde_json::Value;
use slint::ComponentHandle;

fn act(id: &str, label: &str, icon: &str, arrow: bool, enabled: bool) -> PAct {
    PAct {
        id: ss(id),
        label: ss(label),
        icon: ss(icon),
        arrow,
        enabled,
        gap: false,
    }
}

fn gap() -> PAct {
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
            act("edit", &t("prismlayout.edit"), "settings", false, true),
            act(
                "group",
                &t("prismlayout.change_group"),
                "layers",
                false,
                true,
            ),
            act("folder", &t("prismlayout.folder"), "folder", false, true),
            act("export", &t("prismlayout.export"), "upload", true, false),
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

    /// A row of the instance bar.
    pub(crate) fn on_prism_act(&mut self, what: &str) {
        if what.starts_with("win-") {
            return self.on_prism_window(what);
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
        [
            named("console", t("prismlayout.minecraft_log")),
            named("mods", t("common.mods")),
            named("worlds", t("instance.worlds")),
            named("screenshots", t("instance_screenshots.screenshots")),
            named("settings", t("common.settings")),
            Some(head),
            by("overview"),
            by("health"),
            by("appearance"),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    /// The Edit Instance window's own buttons.
    pub(crate) fn on_prism_window(&mut self, what: &str) {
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
