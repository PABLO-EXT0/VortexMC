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
        // a text field has focus: Ctrl+Z and "?" stay with it (typing is not known here: letters without Ctrl are left alone)
        let typing = !ctrl && !alt;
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
                    .map(|a| a.iter().map(|i| (Inst::from_value(i), String::new())).collect())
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
        let Some(Out::Run(item, recent)) = out else { return };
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
            vec![super::dialogs::plain("close", &crate::i18n::t("common.close"))],
            |c, _| c.dialog_close(),
            None,
        );
    }
}
