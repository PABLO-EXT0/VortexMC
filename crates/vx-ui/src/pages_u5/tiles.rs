//! Prism's instance view on the Instances page (prismlayout/main.js): grouped tiles, the arrow keys, type-ahead and the
//! window-wide chords, through `crate::tile_view` and the key tables of `layout_pages::keys`. Only drawn while the
//! layout is Prism (`Skin.prism`); every other layout keeps the cards.

use super::{model, ss, Ctl};
use crate::layout_pages::{keys::Mods, keys::TypeAhead, prism};
use crate::models::{equal, sync};
use crate::shell::ui::{Bodies, IData, PRow, PTile, Skin};
use crate::tile_view::{self, Act, Keys, Metrics};
use slint::ComponentHandle;

/// The view's own state: what is selected, what was typed.
#[derive(Default)]
pub(crate) struct View {
    pub sel: Option<String>,
    pub typed: TypeAhead,
    pub layout: tile_view::Layout,
    pub names: Vec<(String, String)>,
}

fn now_ms() -> u64 {
    (super::now_s() * 1000.0) as u64
}

impl Ctl {
    /// Prism's grouped tiles for the instances the page shows (`ids` in the order the sort gave).
    pub(crate) fn render_tiles(&mut self, cards: &[crate::shell::ui::ICard]) {
        let Some(w) = self.ui() else { return };
        let sk = w.global::<Skin>();
        let ui = self.ui_config();
        let st = prism::state(&ui);
        let ids: Vec<String> = cards.iter().map(|c| c.key.to_string()).collect();
        let groups = prism::groups_of(&st, &ids);
        let collapsed: Vec<String> = st["collapsed"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();
        let m = Metrics {
            // the tile view sits 4 px inside the window, and the instance bar (130 px) at its right
            width: (self.width - sk.get_page_pad() * 2.0 - 8.0 - 130.0).max(0.0),
            pad: 0.0,
            tile_w: sk.get_tile_w(),
            tile_h: sk.get_tile_h(),
            gap: sk.get_tile_gap(),
            group_h: sk.get_group_h(),
        };
        let lay = tile_view::lay_out(
            &groups,
            &collapsed,
            &crate::i18n::t("prismlayout.ungrouped"),
            m,
        );
        let by = |id: &str| cards.iter().find(|c| c.key == id);
        let rows: Vec<PRow> = lay
            .rows
            .iter()
            .map(|r| PRow {
                header: ss(r.header.as_deref().unwrap_or("")),
                has_header: r.header.is_some(),
                group: ss(&r.group),
                collapsed: r.collapsed,
                y: r.y,
                tiles: model(
                    r.ids
                        .iter()
                        .filter_map(|id| by(id))
                        .map(|c| PTile {
                            key: c.key.clone(),
                            name: c.name.clone(),
                            glyph: c.glyph.clone(),
                            sky_far: c.sky_far.clone(),
                            sky_near: c.sky_near.clone(),
                            sky_lx: c.sky_lx,
                            sky_ly: c.sky_ly,
                            mark: ss(match c.status_kind.as_str() {
                                "danger" => "crashed",
                                "warning" => "attention",
                                _ => "",
                            }),
                        })
                        .collect(),
                ),
            })
            .collect();
        let v = self.tiles.get_or_insert_with(View::default);
        // a selection that is gone (filtered out, removed, collapsed) is dropped
        if v.sel
            .as_ref()
            .is_some_and(|s| !lay.tiles.iter().any(|t| &t.id == s))
        {
            v.sel = None;
        }
        // Prism opens with the most recent instance picked (main.js)
        if v.sel.is_none() {
            v.sel = cards.first().map(|c| c.key.to_string());
        }
        v.names = cards
            .iter()
            .map(|c| (c.key.to_string(), c.name.to_string()))
            .collect();
        v.layout = lay.clone();
        let b = w.global::<Bodies>();
        b.set_rows(sync(
            b.get_rows(),
            rows,
            |o, n| {
                equal(&o.tiles, &n.tiles, |a, b| a == b)
                    && PRow {
                        tiles: o.tiles.clone(),
                        ..n.clone()
                    } == *o
            },
            |_, _| true,
        ));
        b.set_total(lay.total);
        b.set_empty_text(ss(&crate::i18n::t("prismlayout.no_instances")));
        self.paint_selection();
    }

    fn paint_selection(&self) {
        let (Some(w), Some(v)) = (self.ui(), self.tiles.as_ref()) else {
            return;
        };
        let b = w.global::<Bodies>();
        b.set_focus(ss(v.sel.as_deref().unwrap_or("")));
        let top = v
            .sel
            .as_ref()
            .and_then(|s| v.layout.tiles.iter().find(|t| &t.id == s))
            .map_or(0.0, |t| t.top);
        b.set_focus_y(top);
        self.paint_prism_main();
    }

    fn select_tile(&mut self, id: Option<String>) {
        if let Some(v) = self.tiles.as_mut() {
            v.sel = id;
        }
        self.paint_selection();
    }

    /// A pointer action on the tile view: select, open (double click), the menu, a group header's chevron.
    pub(crate) fn on_tile_act(&mut self, action: &str, key: &str) {
        match action {
            "select" => self.select_tile(Some(key.to_string())),
            "open" => {
                self.select_tile(Some(key.to_string()));
                self.navigate(&crate::u5::card::instance_hash(key, Some("console")));
            }
            "menu" => self.open_card_menu_pub(key),
            "toggle" => {
                let ui = self.ui_config();
                let st = prism::state(&ui);
                let mut c: Vec<String> = st["collapsed"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|v| v.as_str().map(String::from))
                            .collect()
                    })
                    .unwrap_or_default();
                if let Some(at) = c.iter().position(|n| n == key) {
                    c.remove(at);
                } else {
                    c.push(key.to_string());
                }
                self.commit_ui(serde_json::json!({ "prismlayout": prism::saved(&ui, serde_json::json!({ "collapsed": c })) }));
                self.render_instances();
            }
            _ => {}
        }
    }

    /// A key on the tile view or the instance window's side list.
    pub(crate) fn on_body_key(
        &mut self,
        scope: &str,
        key: &str,
        ctrl: bool,
        shift: bool,
        alt: bool,
    ) {
        let m = Mods { ctrl, shift, alt };
        match scope {
            "tiles" => self.tile_key(key, m),
            "tabs" => self.tab_key(key),
            "shots" => self.shot_key(key, m),
            rows if rows.starts_with("rows:") => self.row_key(&rows[5..], key, m),
            list if list.starts_with("list:") => self.table_key(&list[5..], key, m),
            _ => {}
        }
    }

    fn tile_key(&mut self, key: &str, m: Mods) {
        let Some(v) = self.tiles.as_mut() else { return };
        let names = v.names.clone();
        let name_of = move |id: &str| {
            names
                .iter()
                .find(|(k, _)| k == id)
                .map(|(_, n)| n.clone())
                .unwrap_or_default()
        };
        let layout = v.layout.clone();
        let selected = v.sel.clone();
        let dialog_open = self
            .ui()
            .is_some_and(|w| w.global::<IData>().get_dialog_open());
        let Some(v) = self.tiles.as_mut() else { return };
        let act = tile_view::on_key(
            &Keys {
                tiles: &layout.tiles,
                names: &name_of,
                selected: selected.as_deref(),
                dialog_open,
                now_ms: now_ms(),
            },
            key,
            m,
            &mut v.typed,
        );
        let Some(act) = act else { return };
        let id = selected.unwrap_or_default();
        match act {
            Act::Select(to) => self.select_tile(Some(to)),
            Act::Refresh => self.mount_instances(),
            Act::Activate | Act::Edit => {
                self.navigate(&crate::u5::card::instance_hash(&id, Some("console")))
            }
            Act::Rename => {
                let cur = name_of(&id);
                self.rename_dialog(&id, &cur);
            }
            Act::Remove => {
                let cur = name_of(&id);
                self.delete_instance_flow(&id, &cur);
            }
            Act::Menu => self.open_card_menu_pub(&id),
            Act::Kill => {
                if self.running(&id) {
                    self.fire(crate::kit::calls::stop_instance(&id));
                }
            }
            Act::Group => self.group_dialog(&id),
            Act::Account(n) => self.pick_account(n),
            // the command palette is not hosted in the window yet (U9 notes): nothing to open
            Act::Palette => {}
        }
    }

    /// Ctrl+1..9: the n-th account becomes the active one.
    fn pick_account(&mut self, n: usize) {
        let accounts = self.core.store.get().accounts.clone();
        let Some(id) = accounts["accounts"]
            .as_array()
            .and_then(|a| a.get(n))
            .and_then(|a| a["id"].as_str())
            .map(String::from)
        else {
            return;
        };
        self.run(
            crate::layout_calls::set_active_account(&id),
            |c, r| match r {
                Ok(a) => c.core.store.set(|s| crate::store::AppState {
                    accounts: a.clone(),
                    ..s.clone()
                }),
                Err(e) => c.toast_error(&e.message),
            },
        );
    }

    /// The side list of Prism's instance window: Up/Down/Home/End move, none wraps (`keys::tab_list`).
    fn tab_key(&mut self, key: &str) {
        let horizon = self.page.as_ref().is_some_and(|p| p.horizon);
        let tabs: Vec<&str> = crate::u5::views::PRISM_TABS
            .into_iter()
            .filter(|t| !(horizon && matches!(*t, "servers" | "modpack" | "performance")))
            .collect();
        let cur = self.page.as_ref().map(|p| p.tab).unwrap_or("overview");
        let at = tabs.iter().position(|t| *t == cur).unwrap_or(0);
        if let Some(to) = crate::layout_pages::keys::tab_list(key, at, tabs.len()) {
            self.on_tab(tabs[to]);
        }
    }
}

impl Ctl {
    /// Change Group (state.js): a plain name, empty takes the instance out of every group. Enter in the field saves.
    pub(crate) fn group_dialog(&mut self, id: &str) {
        use super::dialogs::{plain, primary};
        use super::{field, FieldEv};
        use crate::i18n::t;
        let ui = self.ui_config();
        let st = prism::state(&ui);
        let name = self
            .list
            .as_ref()
            .and_then(|l| l.list.iter().find(|i| i["id"] == id))
            .and_then(|i| i["name"].as_str())
            .unwrap_or("")
            .to_string();
        let mut f = field("text", "group", &t("prismlayout.group"));
        f.text = ss(&prism::group_of(&st, id).unwrap_or_default());
        let idc = id.to_string();
        self.open_dialog(
            &crate::i18n::t_with("prismlayout.change_group_title", &[("name", &name)]),
            "modal",
            "",
            vec![f],
            vec![plain("cancel", &t("common.cancel")), primary("save", &t("prismlayout.ok"), true)],
            move |c, b| {
                if b != "save" {
                    c.dialog_close();
                    return;
                }
                let typed = c
                    .dlg
                    .as_ref()
                    .and_then(|d| d.fields.first().map(|f| f.text.to_string()))
                    .unwrap_or_default();
                if !prism::group_name_ok(&typed) {
                    return; // the field keeps what was typed; a bad name is not saved
                }
                c.dialog_close();
                let ui = c.ui_config();
                let st = prism::state(&ui);
                let groups = prism::move_to(&st, &idc, typed.trim());
                c.commit_ui(serde_json::json!({ "prismlayout": prism::saved(&ui, serde_json::json!({ "groups": groups })) }));
                c.render_instances();
            },
            Some(Box::new(|c, key, ev| {
                if let (FieldEv::Edit(v), Some(d)) = (ev, c.dlg.as_mut()) {
                    if let Some(f) = d.fields.iter_mut().find(|f| f.key == key) {
                        f.text = ss(&v);
                    }
                }
            })),
        );
    }
}

impl Ctl {
    /// The screenshots grid (misc.js): Delete removes the picked, Ctrl+A picks all, Enter views one. Ctrl+C (copy the
    /// image) needs the clipboard's image format, which the window has no API for: it stays with the Export button.
    fn shot_key(&mut self, key: &str, m: Mods) {
        use crate::layout_pages::keys::{shot_key, ShotKey};
        let Some(p) = self.page.as_ref() else { return };
        let picked: Vec<String> = p.shots.picked.iter().cloned().collect();
        match shot_key(key, m, picked.len()) {
            Some(ShotKey::Remove) => self.on_tab_act("shots-bar", "", "delete"),
            Some(ShotKey::View) => self.on_tab_act("shots", &picked[0], "open"),
            Some(ShotKey::SelectAll) => {
                let all: Vec<String> = p
                    .shots
                    .shots
                    .iter()
                    .flatten()
                    .filter_map(|s| s["id"].as_str().map(String::from))
                    .collect();
                if let Some(p) = self.page.as_mut() {
                    for id in all {
                        p.shots.pick(&id, true);
                    }
                }
                self.render_instance();
            }
            Some(ShotKey::Copy) | None => {}
        }
    }
}

impl Ctl {
    /// A key in a dialog's table field (`scope:key`): `keys::list_key` says where the cursor goes (addinstance.js: Up/Down;
    /// Home/End/PageUp/PageDown too, as Prism's list box does); Enter presses the dialog's primary button.
    fn table_key(&mut self, target: &str, key: &str, m: Mods) {
        use crate::layout_pages::keys::{list_key, ListKey};
        use crate::pages_u5::FieldEv;
        let Some((scope, fkey)) = target.split_once(':') else {
            return;
        };
        let Some(d) = self.dlg.as_ref() else { return };
        let Some(f) = d.fields.iter().find(|f| f.key == fkey) else {
            return;
        };
        let len = slint::Model::row_count(&f.options);
        let at = (f.current >= 0).then_some(f.current as usize);
        let primary = d.primary.clone();
        match list_key(key, m, at, len, false, false) {
            Some(ListKey::Move { to, .. }) => {
                self.on_field(scope, fkey, FieldEv::Choose(to as i32))
            }
            Some(ListKey::Activate(_)) => {
                if let Some(b) = primary {
                    self.dialog_act(&b);
                }
            }
            _ => {}
        }
    }
}

impl Ctl {
    /// Prism's list widget on the Mods list (`keys::list_key`): the cursor moves over the rows drawn, Shift extends the
    /// ticked range, Ctrl+A ticks all, Enter runs the row's first action, the menu key lists its actions.
    fn row_key(&mut self, scope: &str, key: &str, m: Mods) {
        use crate::layout_pages::keys::{list_key, ListKey};
        use slint::Model;
        let Some(w) = self.ui() else { return };
        let d = w.global::<IData>();
        let rows: Vec<crate::shell::ui::IRow> = match scope {
            "mods" => d.get_mod_rows().iter().collect(),
            _ => return,
        };
        let b = w.global::<Bodies>();
        let cur = b.get_row_cursor();
        let at = rows.iter().position(|r| r.key == cur);
        let multi = rows.iter().any(|r| r.pick >= 0);
        let Some(act) = list_key(key, m, at, rows.len(), multi, true) else {
            return;
        };
        let set_cursor = |k: &str| {
            b.set_row_scope(ss(scope));
            b.set_row_cursor(ss(k));
        };
        match act {
            ListKey::Move { to, range } => {
                set_cursor(&rows[to].key);
                if range && multi {
                    let from = at.unwrap_or(to);
                    let (a, z) = (from.min(to), from.max(to));
                    for r in &rows[a..=z] {
                        self.on_toggled(&format!("{scope}.pick"), &r.key, true);
                    }
                }
                // keep the cursor row in view
                let (y, h) = (rows[to].y, rows[to].h);
                let _ = (y, h);
            }
            ListKey::SelectAll => {
                for r in &rows {
                    self.on_toggled(&format!("{scope}.pick"), &r.key, true);
                }
            }
            ListKey::Activate(i) => {
                if let Some(a) = rows[i].acts.iter().find(|a| a.enabled) {
                    self.on_act(scope, &rows[i].key, &a.id);
                }
            }
            ListKey::Menu => {
                let Some(i) = at else { return };
                let (rkey, title) = (rows[i].key.to_string(), rows[i].title.to_string());
                let items: Vec<(crate::kit::menu::Entry, Option<String>)> = rows[i]
                    .acts
                    .iter()
                    .filter(|a| a.enabled)
                    .map(|a| {
                        let mut it = crate::kit::menu::Item::new(
                            &a.id,
                            if a.label.is_empty() { &a.id } else { &a.label },
                        );
                        it.icon = a.icon.to_string();
                        it.danger = a.danger;
                        (crate::kit::menu::Entry::Item(it), Some(a.id.to_string()))
                    })
                    .collect();
                let sc = scope.to_string();
                self.menu_dialog(&title, items, move |c, id| {
                    c.on_act(&sc, &rkey, &id);
                });
            }
        }
    }
}
