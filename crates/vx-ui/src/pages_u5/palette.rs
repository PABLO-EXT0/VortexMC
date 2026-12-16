//! The command palette and the global key table hosted in the window (components/palette.js, shortcuts.js): the items come
//! from `kit::palette`, the keys from `kit::shortcuts::resolve` (and Prism's own chords, `layout_pages::keys`). The palette
//! exists only while open (`Bodies.palette-open`); its data is a `Palette` created on open and dropped on close.

use super::{model, ss, Ctl};
use crate::kit::palette::{self, Line, Out, Palette, Run};
use crate::kit::play::Inst;
use crate::kit::shortcuts::{self, Action, Key};
use crate::shell::ui::{Bodies, IData, PaletteLine, Skin};
use serde_json::{json, Value};
use slint::ComponentHandle;

fn tre(k: &str) -> String {
    crate::i18n::t(k)
}

impl Ctl {
    /// A key anywhere in the window (before the focused control). True: handled, the control never sees it.
    pub(crate) fn on_global_key(&mut self, key: &str, ctrl: bool, shift: bool, alt: bool) -> bool {
        if self.palette.is_some() {
            // the palette owns Up/Down/Enter/Escape while it is open; text keys go to its field
            return match key {
                "Escape" => {
                    self.close_palette();
                    true
                }
                "ArrowDown" | "ArrowUp" | "Enter" => {
                    self.palette_key(key);
                    true
                }
                _ => false,
            };
        }
        let Some(w) = self.ui() else { return false };
        let prism = w.global::<Skin>().get_prism();
        let dialog_open = w.global::<IData>().get_dialog_open();
        if key == "F5"
            && !ctrl
            && !shift
            && !alt
            && !dialog_open
            && !w.global::<Skin>().get_modal()
            && !w.global::<crate::shell::ui::U6Data>().get_dlg_open()
        {
            self.refresh_page();
            return true;
        }
        // Prism: Ctrl+Shift+P opens the palette, Ctrl+K is its own (Kill) and is left to the view
        if ctrl && shift && !alt && key.eq_ignore_ascii_case("p") && prism {
            self.open_palette();
            return true;
        }
        if prism && ctrl && !shift && key.eq_ignore_ascii_case("k") {
            return false;
        }
        // F3 / Shift+F3 step through the console's hits (Prism's log page)
        if prism && key == "F3" && self.page.as_ref().is_some_and(|p| p.tab == "console") {
            self.console_find(if shift { -1 } else { 1 });
            return true;
        }
        let can_undo = self.toast_undo.is_some();
        let k = Key {
            key,
            code: &if alt && key.len() == 1 && key.as_bytes()[0].is_ascii_digit() {
                format!("Digit{key}")
            } else {
                String::new()
            },
            ctrl,
            meta: false,
            alt,
            shift,
        };
        // a text field has focus: Ctrl+Z and "?" stay with it (`TextFocus` is set by the kit's text field)
        let typing = w.global::<crate::shell::ui::TextFocus>().get_on();
        let Some(a) = shortcuts::resolve(k, typing, dialog_open, can_undo) else {
            return false;
        };
        match a {
            Action::Palette => self.open_palette(),
            Action::Settings => crate::shell::go("#/settings"),
            Action::Undo => {
                if let Some(u) = self.toast_undo.take() {
                    u(self);
                }
            }
            Action::Help => self.shortcuts_dialog(),
            Action::Preset(n) => self.preset_at(n as usize),
            Action::PresetStep(d) => self.preset_step(i64::from(d)),
        }
        true
    }

    fn preset_at(&mut self, n: usize) {
        let ui = self.ui_config();
        let all = crate::presets::all_presets(&ui, &tre);
        if let Some(p) = all.get(n) {
            self.apply_preset_id(&p.id.clone());
        }
    }

    fn preset_step(&mut self, delta: i64) {
        let ui = self.ui_config();
        if let Some(id) = crate::presets::step_preset(&ui, delta, &tre) {
            self.apply_preset_id(&id);
        }
    }

    /// The top bar's look switcher (presetchip.js items): every preset as a radio with Alt+1..9, then Manage presets.
    pub(crate) fn preset_menu(&mut self, at: (f32, f32, f32, f32)) {
        use crate::kit::menu::{Entry, Item};
        let ui = self.ui_config();
        let cur = ui["preset_id"].as_str().unwrap_or("").to_string();
        let mut items: Vec<(Entry, Option<String>)> = crate::presets::all_presets(&ui, &tre)
            .into_iter()
            .enumerate()
            .map(|(i, p)| {
                let mut it = Item::new("m", &p.name);
                it.radio = true;
                it.checked = Some(p.id == cur);
                let values = Value::Object(crate::presets::preset_values(&p));
                let (bg, surface, accent) = crate::audit::look_swatch(&values);
                it.swatch = Some(Box::new([bg, surface, accent]));
                if i < 9 {
                    it.hint = format!("Alt+{}", i + 1);
                }
                (Entry::Item(it), Some(p.id))
            })
            .collect();
        items.push((Entry::Separator, None));
        let mut m = Item::new("m", &tre("appearance.manage_presets"));
        m.icon = "sliders-horizontal".into();
        items.push((Entry::Item(m), Some(String::new())));
        self.popup_menu(&tre("appearance.presets"), at, items, |c, id| {
            if id.is_empty() {
                crate::shell::go(crate::chrome_parts::MANAGE_PRESETS);
            } else {
                c.apply_preset_id(&id);
            }
        });
    }

    fn apply_preset_id(&mut self, id: &str) {
        let before = self.ui_config();
        let mut after = before.clone();
        if !crate::presets::apply_preset(&mut after, id, &tre) {
            return;
        }
        let mut patch = serde_json::Map::new();
        if let Some(o) = after.as_object() {
            for (k, v) in o {
                if before.get(k) != Some(v) {
                    patch.insert(k.clone(), v.clone());
                }
            }
        }
        if !patch.is_empty() {
            self.commit_ui(Value::Object(patch));
        }
    }

    pub(crate) fn open_palette(&mut self) {
        let ui = self.ui_config();
        let recent = palette::recent_from_config(&ui);
        let dark = ui["theme"].as_str() != Some("light");
        let compact = ui["nav_compact"].as_bool().unwrap_or(false);
        let mut items = palette::page_items(crate::routes::ROUTES, &[]);
        items.extend(palette::action_items(dark, compact));
        // the VortexMC layout has no rail to collapse
        if crate::layouts::layout_of(&ui) == "vortex" {
            items.retain(|i| i.id != "rail");
        }
        let current = ui["preset"].as_str().unwrap_or("").to_string();
        let presets: Vec<(String, String)> = crate::presets::all_presets(&ui, &tre)
            .into_iter()
            .map(|r| (r.id, r.name))
            .collect();
        items.extend(palette::preset_items(&presets, &current));
        self.palette = Some(Palette::new(items, recent));
        self.palette_paint();
        // the instances load after the window shows; the skeleton says so until they arrive
        self.run(crate::kit::calls::list_instances(), |c, r| {
            let Some(p) = c.palette.as_mut() else { return };
            if let Ok(v) = r {
                let list: Vec<(Inst, String)> = v["instances"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .map(|i| (Inst::from_value(i), String::new()))
                            .collect()
                    })
                    .unwrap_or_default();
                let games = c.core.store.get().games.clone();
                let list: Vec<(Inst, String)> = list
                    .into_iter()
                    .map(|(i, _)| {
                        let st = games
                            .get(&i.id)
                            .and_then(|g| g["state"].as_str())
                            .unwrap_or("idle")
                            .to_string();
                        (i, st)
                    })
                    .collect();
                let mut items = p.items.clone();
                items.retain(|i| !i.id.starts_with("play:") && !i.id.starts_with("inst:"));
                items.extend(palette::instance_items(&list));
                p.set_items(items);
            }
            p.loading = false;
            c.palette_paint();
        });
    }

    fn palette_paint(&self) {
        let (Some(w), Some(p)) = (self.ui(), self.palette.as_ref()) else {
            return;
        };
        let b = w.global::<Bodies>();
        let shown = p.shown();
        let lines: Vec<PaletteLine> = p
            .lines()
            .into_iter()
            .map(|l| match l {
                Line::Group(g) => PaletteLine {
                    kind: ss("group"),
                    label: ss(&g),
                    hint: ss(""),
                    icon: ss(""),
                    current: false,
                },
                Line::Item(n) => PaletteLine {
                    kind: ss("item"),
                    label: ss(&shown[n].label),
                    hint: ss(&shown[n].hint),
                    icon: ss(&shown[n].icon),
                    current: n == p.at,
                },
            })
            .collect();
        b.set_palette_lines(model(lines));
        b.set_palette_status(ss(&p.status()));
        b.set_palette_empty(ss(&p.empty_text().unwrap_or_default()));
        b.set_palette_placeholder(ss(&crate::i18n::t("palette.command_palette")));
        b.set_palette_open(true);
    }

    pub(crate) fn close_palette(&mut self) {
        self.palette = None;
        if let Some(w) = self.ui() {
            let b = w.global::<Bodies>();
            b.set_palette_open(false);
            b.set_palette_query(ss(""));
        }
    }

    pub(crate) fn on_palette(&mut self, ev: &str, arg: &str, n: i32) {
        match ev {
            "typed" => {
                if let Some(p) = self.palette.as_mut() {
                    p.set_query(arg);
                }
                self.palette_paint();
            }
            "key" => self.palette_key(arg),
            "hover" | "chosen" => {
                let item = self.palette.as_ref().and_then(|p| {
                    p.lines()
                        .into_iter()
                        .enumerate()
                        .find(|(li, l)| *li == n as usize && matches!(l, Line::Item(_)))
                        .and_then(|(_, l)| if let Line::Item(i) = l { Some(i) } else { None })
                });
                let Some(i) = item else { return };
                if ev == "hover" {
                    if let Some(p) = self.palette.as_mut() {
                        p.hover(i);
                    }
                    self.palette_paint();
                } else {
                    let out = self.palette.as_mut().map(|p| p.run(i));
                    self.palette_out(out);
                }
            }
            _ => {}
        }
    }

    fn palette_key(&mut self, key: &str) {
        if key == "Escape" {
            self.close_palette();
            return;
        }
        let out = self.palette.as_mut().map(|p| p.key(key));
        self.palette_out(out);
        self.palette_paint();
    }

    fn palette_out(&mut self, out: Option<Out>) {
        let Some(Out::Run(item, recent)) = out else {
            return;
        };
        self.close_palette();
        if let Some(r) = recent {
            self.commit_ui(json!({ "palette_recent": r }));
        }
        self.run_palette_item(item.run);
    }

    fn run_palette_item(&mut self, run: Run) {
        match run {
            Run::Goto(h) => crate::shell::go(&h),
            Run::Launch(id) => self.launch(&id, false),
            Run::Stop(id) => self.fire(crate::kit::calls::stop_instance(&id)),
            Run::OpenInstance(id) => self.navigate(&crate::u5::card::instance_hash(&id, None)),
            Run::ApplyPreset(id) => self.apply_preset_id(&id),
            Run::ImportWizard => crate::u6host::open_import(None),
            Run::NewInstance => self.open_new_instance(),
            Run::ToggleTheme { to } => self.commit_ui(json!({ "theme": to })),
            Run::CheckUpdates => self.fire(crate::kit::calls::check_for_updates()),
            Run::OpenFolder(which) => self.fire(crate::u5::call("open_folder", vec![json!(which)])),
            Run::ToggleRail { compact } => self.commit_ui(json!({ "nav_compact": compact })),
            Run::ShowShortcuts => self.shortcuts_dialog(),
            Run::Quit => {
                let _ = slint::quit_event_loop();
            }
        }
    }

    /// "?" and the palette's Keyboard shortcuts: the key table as a dialog.
    pub(crate) fn shortcuts_dialog(&mut self) {
        let body = shortcuts::help_rows()
            .into_iter()
            .map(|(keys, what)| format!("{}    {}", keys.join(" + "), what))
            .collect::<Vec<_>>()
            .join("\n");
        self.open_dialog(
            &crate::i18n::t("shortcuts.keyboard_shortcuts"),
            "modal",
            &body,
            vec![],
            vec![super::dialogs::plain(
                "close",
                &crate::i18n::t("common.close"),
            )],
            |c, _| c.dialog_close(),
            None,
        );
    }
}

impl Ctl {
    /// XMCL's Help menu (xmcllayout/index.js `helpItems`).
    fn xmcl_help(&mut self) {
        use crate::prism_bars::Do;
        let t = crate::i18n::t;
        let rows = [
            (
                t("shortcuts.keyboard_shortcuts"),
                "circle-help",
                Do::Shortcuts,
            ),
            (
                t("xmcllayout.view_logs"),
                "scroll-text",
                Do::Go("#/settings?section=about".into()),
            ),
            (
                t("xmcllayout.whats_new"),
                "bell",
                Do::Go("#/?focus=updates".into()),
            ),
            (t("xmcllayout.about_layout"), "info", Do::About),
        ];
        let items = rows
            .into_iter()
            .map(|(label, icon, what)| {
                let mut it = crate::kit::menu::Item::new("m", &label);
                it.icon = icon.to_string();
                (crate::kit::menu::Entry::Item(it), Some(what))
            })
            .collect();
        self.menu_dialog(&t("xmcllayout.help"), items, |c, d| c.run_bar(d));
    }

    /// A click on Prism's toolbar, menu bar or news bar (prism_bars).
    pub(crate) fn on_bar(&mut self, id: &str) {
        use crate::prism_bars as pb;
        match id {
            "news" => return self.news_dialog(),
            "search" => return self.open_palette(),
            "notify" => return self.notify_dialog(),
            "tasks" => return self.tasks_dialog(),
            "refresh" => return self.refresh_page(),
            "account" => return crate::shell::go("#/accounts"),
            "new-instance" => return self.open_new_instance(),
            // screenshot tour: the change-version view of the first mod that came from a site
            "versions" => {
                let m = self
                    .page
                    .as_ref()
                    .and_then(|p| p.mods.mods().iter().find(|m| m["tracked"] == true).cloned());
                if let Some(m) = m {
                    self.versions_open(&m);
                }
                return;
            }
            "help" => return self.xmcl_help(),
            // Feedback: the About page holds the logs and the diagnostics to send
            "feedback" => return crate::shell::go("#/settings?section=about"),
            "rail" => {
                let mut ui = self.ui_config();
                let compact = ui["nav_compact"].as_bool().unwrap_or(false);
                ui["nav_compact"] = json!(!compact);
                self.commit_ui(json!({ "nav_compact": !compact }));
                // the saved value alone does not move the rail: apply it to the tokens and paint the chrome now
                return self.repaint(&ui);
            }
            _ => {}
        }
        if let Some(d) = pb::act(id) {
            self.run_bar(d);
            return;
        }
        let accounts: Vec<(String, String, bool)> = {
            let a = self.core.store.get().accounts.clone();
            let active = a["active"].as_str().unwrap_or("").to_string();
            a["accounts"]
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
                .unwrap_or_default()
        };
        let items: Vec<(crate::kit::menu::Entry, Option<pb::Do>)> = pb::menu(id, &accounts)
            .into_iter()
            .map(|e| {
                let mut it = crate::kit::menu::Item::new(
                    "m",
                    &if e.hint.is_empty() {
                        e.label.clone()
                    } else {
                        format!("{}  ({})", e.label, e.hint)
                    },
                );
                it.icon = e.icon.to_string();
                (crate::kit::menu::Entry::Item(it), Some(e.what))
            })
            .collect();
        let title = pb::toolbar()
            .into_iter()
            .chain(pb::menubar())
            .find(|b| b.id == id)
            .map(|b| b.label)
            .unwrap_or_default();
        self.menu_dialog(&title, items, |c, d| c.run_bar(d));
    }

    pub(crate) fn run_bar(&mut self, d: crate::prism_bars::Do) {
        use crate::prism_bars::Do;
        match d {
            Do::Go(h) => crate::shell::go(&h),
            Do::Open(which) => self.fire(crate::u5::call("open_folder", vec![json!(which)])),
            Do::AddInstance => self.open_new_instance(),
            Do::Shortcuts => self.shortcuts_dialog(),
            Do::News => self.news_dialog(),
            Do::About => {
                let layout = crate::layouts::layout_of(self.core.theme.lock().unwrap().ui());
                let layout = if layout == "xmcllayout" {
                    layout
                } else {
                    "prismlayout"
                };
                self.open_dialog(
                    &crate::i18n::t(&format!("{layout}.about_layout")),
                    "modal",
                    &crate::layout_dialogs::about_layout(layout).join("\n\n"),
                    vec![],
                    vec![super::dialogs::plain(
                        "close",
                        &crate::i18n::t("common.close"),
                    )],
                    |c, _| c.dialog_close(),
                    None,
                )
            }
            Do::Undo => match self.toast_undo.take() {
                Some(u) => u(self),
                None => self.toast_info(&crate::i18n::t("prismlayout.nothing_to_undo")),
            },
            Do::ToggleStatus | Do::ToggleMenubar => {
                let ui = self.ui_config();
                let st = crate::layout_pages::prism::state(&ui);
                let key = if d == Do::ToggleStatus {
                    "statusbar_hidden"
                } else {
                    "menubar"
                };
                let now = st[key].as_bool().unwrap_or(false);
                self.commit_ui(json!({ "prismlayout": crate::layout_pages::prism::saved(&ui, json!({ key: !now })) }));
            }
            Do::Account(id) => self.run(
                crate::layout_calls::set_active_account(&id),
                |c, r| match r {
                    Ok(a) => c.core.store.set(|s| crate::store::AppState {
                        accounts: a.clone(),
                        ..s.clone()
                    }),
                    Err(e) => c.toast_error(&e.message),
                },
            ),
            Do::CloseWindow => crate::shell::go(&crate::shell_layout::behind()),
        }
    }

    /// Prism's News dialog: VortexMC's news is its release notes (index.js `newsDialog`).
    /// The bell (components/notify.js): the backend's list as text; each row's own action is a button of the dialog.
    fn notify_dialog(&mut self) {
        use crate::kit::notify::row;
        let items = self.core.store.get().notifications["items"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let (now, off) = (super::now_s() as i64, super::offset());
        let rows: Vec<_> = items.iter().take(30).map(|n| row(n, now, off)).collect();
        let body = if rows.is_empty() {
            crate::i18n::t("notify.you_are_all_caught_up")
        } else {
            rows.iter()
                .map(|r| {
                    format!(
                        "{}{}\n{}  {}",
                        if r.unread { "\u{25CF} " } else { "" },
                        r.title,
                        r.body,
                        r.meta
                    )
                })
                .collect::<Vec<_>>()
                .join("\n\n")
        };
        self.open_dialog(
            &crate::i18n::t("notify.notifications"),
            "wide",
            &body,
            vec![],
            vec![super::dialogs::plain(
                "close",
                &crate::i18n::t("common.close"),
            )],
            |c, _| c.dialog_close(),
            None,
        );
    }

    /// The downloads pill (components/downloads.js): what is running or recently ended.
    fn tasks_dialog(&mut self) {
        use crate::kit::tasks::{parse_tasks, row_view};
        let xmcl = self
            .ui()
            .is_some_and(|w| w.global::<crate::shell::ui::Skin>().get_xmcl());
        let mut all = parse_tasks(&self.core.store.get().tasks);
        // XMCL's Task Manager (xmcllayout/tasks.js): the status line first, newest first, finished rows clearable
        let mut head = String::new();
        let mut clear = false;
        if xmcl {
            let rows: Vec<_> = all
                .iter()
                .map(|t| crate::layout_dialogs::TaskRow {
                    id: t.id.clone(),
                    running: t.running(),
                    finished: t.finished.is_some(),
                    started: t.started,
                    rate: Some(row_view(t).rate).filter(|r| !r.is_empty()),
                })
                .collect();
            let shown = crate::layout_xmcl::shown(&rows);
            head = crate::layout_dialogs::status_line(&shown);
            clear = crate::layout_dialogs::clear_visible(&shown);
            let keep: Vec<String> = shown.into_iter().map(|r| r.id).collect();
            all.retain(|t| keep.contains(&t.id));
            all.sort_by(|a, b| b.started.total_cmp(&a.started));
        }
        let cards: Vec<crate::shell::ui::ITaskCard> = if xmcl {
            all.iter()
                .map(|t| {
                    let v = row_view(t);
                    crate::shell::ui::ITaskCard {
                        kind: v.state.to_uppercase().into(),
                        name: v.name.clone().into(),
                        step: format!("{} {}", v.step, v.rate).trim().into(),
                        pct_text: if t.finished.is_some() {
                            v.step.clone().into()
                        } else {
                            format!("{:.0}%", v.pct).into()
                        },
                        value: v.bar.map_or(-1.0, |b| b as f32),
                        done: t.finished.is_some(),
                    }
                })
                .collect()
        } else {
            vec![]
        };
        let body = if xmcl {
            if all.is_empty() {
                crate::i18n::t("tasks.no_downloads")
            } else {
                String::new()
            }
        } else if all.is_empty() {
            format!("{head}{}", crate::i18n::t("tasks.no_downloads"))
        } else {
            let list = all
                .iter()
                .map(|t| {
                    let v = row_view(t);
                    let pct = if v.pct_visible {
                        format!("  {:.0}%", v.pct)
                    } else {
                        String::new()
                    };
                    format!("{}{pct}\n{}", v.name, v.step)
                })
                .collect::<Vec<_>>()
                .join("\n\n");
            format!("{head}{list}")
        };
        let subtitle = head.clone();
        let mut buttons = vec![];
        if clear {
            buttons.push(super::dialogs::plain(
                "clear",
                &crate::i18n::t("xmcllayout.clear_finished_tasks"),
            ));
        }
        buttons.push(super::dialogs::plain(
            "close",
            &crate::i18n::t("common.close"),
        ));
        self.open_dialog(
            &crate::i18n::t(if xmcl {
                "xmcllayout.task_manager"
            } else {
                "common.downloads"
            }),
            "wide",
            &body,
            vec![],
            buttons,
            |c, id| {
                if id == "clear" {
                    crate::layout_xmcl::clear_finished_now(&parse_tasks(&c.core.store.get().tasks));
                    c.tasks_dialog();
                } else {
                    c.dialog_close();
                }
            },
            None,
        );
        if let Some(w) = self.ui() {
            let d = w.global::<IData>();
            d.set_dialog_subtitle(ss(&subtitle));
            d.set_dialog_tab(ss(&crate::i18n::t("xmcllayout.tasks")));
            d.set_dialog_tasks(model(cards));
        }
    }

    fn news_dialog(&mut self) {
        let version = self
            .ui()
            .map(|w| w.get_version().to_string())
            .unwrap_or_default();
        let (_, date, secs) = crate::pages::home::bundled_changelog(&version);
        let mut body = format!("{}\n{}\n", crate::prism_bars::news_line(&version), date);
        for text in secs.iter().flat_map(|(_, items)| items) {
            body.push_str(&format!("\n- {text}"));
        }
        self.open_dialog(
            &crate::i18n::t("prismlayout.news"),
            "wide",
            &body,
            vec![],
            vec![
                super::dialogs::plain("whatsnew", &crate::i18n::t("prismlayout.open_whats_new")),
                super::dialogs::plain("close", &crate::i18n::t("common.close")),
            ],
            |c, id| {
                c.dialog_close();
                if id == "whatsnew" {
                    crate::shell::go("#/?focus=updates");
                }
            },
            None,
        );
    }
}
