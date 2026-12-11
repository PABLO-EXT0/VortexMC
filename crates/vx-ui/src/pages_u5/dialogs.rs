//! The one form dialog and the flows built on it: menus, confirms, ignore reason, risks, rename, delete (with the
//! trash/permanent choice), launch anyway, New instance.

use super::{act, field, model, ss, Ctl, FieldEv};
use crate::i18n::t;
use crate::kit::menu::{Entry, Item};
use crate::shell::ui::{IAct, IData, IField};
use crate::u5::{self, new_instance as ni, removal};
use serde_json::Value;
use slint::{ComponentHandle, Model, ModelRc};

pub(crate) type ActFn = Box<dyn FnMut(&mut Ctl, &str)>;
pub(crate) type CloseFn = Box<dyn FnOnce(&mut Ctl)>;
pub(crate) type FieldFn = Box<dyn FnMut(&mut Ctl, &str, FieldEv)>;

pub(crate) struct Dlg {
    pub fields: Vec<IField>,
    /// The button Enter in a text field presses (issues.js: Enter asks the reason's OK; servers and rename the same).
    pub primary: Option<String>,
    pub on_act: Option<ActFn>,
    pub on_field: Option<FieldFn>,
    /// Runs when the dialog goes away without an answer (the close button, Escape): U7's theme editor puts the look back.
    pub on_close: Option<CloseFn>,
}

pub(crate) fn primary(id: &str, label: &str, enabled: bool) -> IAct {
    act(id, "primary", label, enabled, false)
}
pub(crate) fn plain(id: &str, label: &str) -> IAct {
    act(id, "", label, true, false)
}
pub(crate) fn danger(id: &str, label: &str) -> IAct {
    act(id, "", label, true, true)
}

/// Redraw form rows. A text box keeps its element, so it keeps the focus while the player types (the New instance name
/// box took one letter in the real window); every other row is built again, as its controls hold their own state.
pub(crate) fn put_fields(old: ModelRc<IField>, new: Vec<IField>) -> ModelRc<IField> {
    let typed = |a: &IField, b: &IField| {
        a.key == b.key && a.kind == b.kind && matches!(a.kind.as_str(), "text" | "number")
    };
    crate::models::sync(old, new, |a, b| typed(a, b) && a == b, typed)
}

impl Ctl {
    #[allow(clippy::too_many_arguments)]
    pub fn open_dialog(
        &mut self,
        title: &str,
        shape: &str,
        body: &str,
        fields: Vec<IField>,
        buttons: Vec<IAct>,
        on_act: impl FnMut(&mut Ctl, &str) + 'static,
        on_field: Option<FieldFn>,
    ) {
        let Some(w) = self.ui() else { return };
        let d = w.global::<IData>();
        d.set_dialog_title(ss(title));
        d.set_dialog_shape(ss(shape));
        d.set_dialog_prism_new(false);
        // XMCL's header tile: a wrench for the Task Manager, a plus for Create Game, an info mark elsewhere
        let mark = if title == t("xmcllayout.task_manager") {
            "wrench"
        } else if title == t(crate::layout_pages::create_game().title_key) {
            "plus"
        } else {
            "info"
        };
        d.set_dialog_mark(ss(mark));
        d.set_dialog_subtitle(ss(""));
        d.set_dialog_head(ss(""));
        d.set_dialog_tasks(model(Vec::<crate::shell::ui::ITaskCard>::new()));
        d.set_dialog_body(ss(body));
        d.set_dialog_close_label(ss(&t("common.close")));
        d.set_dialog_fields(model(fields.clone()));
        let primary = buttons
            .iter()
            .find(|b| b.icon == "primary")
            .map(|b| b.id.to_string());
        d.set_dialog_buttons(model(buttons));
        d.set_dialog_progress(-1.0);
        d.set_dialog_status(ss(""));
        d.set_dialog_open(true);
        self.dlg = Some(Dlg {
            fields,
            primary,
            on_act: Some(Box::new(on_act)),
            on_field,
            on_close: None,
        });
    }

    pub fn dialog_fields(&mut self, fields: Vec<IField>) {
        if let (Some(w), Some(d)) = (self.ui(), self.dlg.as_mut()) {
            d.fields = fields.clone();
            let d = w.global::<IData>();
            d.set_dialog_fields(put_fields(d.get_dialog_fields(), fields));
        }
    }

    pub fn dialog_buttons(&self, buttons: Vec<IAct>) {
        if let Some(w) = self.ui() {
            w.global::<IData>().set_dialog_buttons(model(buttons));
        }
    }

    pub fn dialog_status(&self, progress: Option<f64>, text: &str) {
        if let Some(w) = self.ui() {
            let d = w.global::<IData>();
            d.set_dialog_progress(progress.map_or(-1.0, |p| p as f32));
            d.set_dialog_status(ss(text));
        }
    }

    pub fn dialog_close(&mut self) {
        let on_close = self.dlg.take().and_then(|d| d.on_close);
        if let Some(f) = on_close {
            f(self);
        }
        if let Some(w) = self.ui() {
            w.global::<IData>().set_dialog_open(false);
        }
    }

    pub fn dialog_act(&mut self, id: &str) {
        let Some(mut f) = self.dlg.as_mut().and_then(|d| d.on_act.take()) else {
            return;
        };
        f(self, id);
        if let Some(d) = self.dlg.as_mut() {
            if d.on_act.is_none() {
                d.on_act = Some(f);
            }
        }
    }

    pub fn dialog_field(&mut self, key: &str, ev: FieldEv) {
        let enter = matches!(ev, FieldEv::Commit(_));
        let Some(mut f) = self.dlg.as_mut().and_then(|d| d.on_field.take()) else {
            return;
        };
        f(self, key, ev.clone());
        if let Some(d) = self.dlg.as_mut() {
            if d.on_field.is_none() {
                d.on_field = Some(f);
            }
        }
        if enter {
            if let Some(p) = self.dlg.as_ref().and_then(|d| d.primary.clone()) {
                self.dialog_act(&p);
            }
        }
    }

    /// A message with Cancel and a confirm button (`confirmDialog`). `yes` runs after the dialog closed.
    pub fn confirm(
        &mut self,
        title: &str,
        body: &str,
        confirm: &str,
        is_danger: bool,
        yes: impl FnOnce(&mut Ctl) + 'static,
    ) {
        let mut yes = Some(yes);
        let buttons = vec![
            plain("cancel", &t("common.cancel")),
            if is_danger {
                danger("yes", confirm)
            } else {
                primary("yes", confirm, true)
            },
        ];
        self.open_dialog(
            title,
            "modal",
            body,
            vec![],
            buttons,
            move |c, id| {
                c.dialog_close();
                if id == "yes" {
                    if let Some(f) = yes.take() {
                        f(c);
                    }
                }
            },
            None,
        );
    }

    /// A menu as a list of buttons (the popover of the kit is placed by `float`; this keeps one dialog layer).
    /// menu.js popover: the entries hang next to the control that opened them; choosing one closes it and runs `pick`.
    pub fn popup_menu<T: Clone + 'static>(
        &mut self,
        label: &str,
        at: (f32, f32, f32, f32),
        items: Vec<(Entry, Option<T>)>,
        pick: impl FnMut(&mut Ctl, T) + 'static,
    ) {
        use crate::shell::ui::MenuRow;
        let Some(w) = self.ui() else { return };
        let blank = || MenuRow {
            kind: "".into(),
            label: "".into(),
            meta: "".into(),
            icon: "".into(),
            hint: "".into(),
            badge: "".into(),
            mark: false,
            checked: false,
            current: false,
            disabled: false,
            danger: false,
            more: false,
            swatch: Default::default(),
        };
        let (mut rows, mut map, mut values) = (vec![], vec![], vec![]);
        // Prism's menus are tight (Folders_Tab.png): 25 px rows, no gaps, as wide as the longest entry
        let pr = crate::skin::prism_on();
        let mut h = if pr { 4.0f32 } else { 12.0f32 };
        let mut wide = 0.0f32;
        let mut looks = false;
        for (e, v) in items {
            h += if rows.is_empty() || pr { 0.0 } else { 2.0 };
            match e {
                Entry::Separator => {
                    rows.push(MenuRow {
                        kind: "sep".into(),
                        ..blank()
                    });
                    map.push(None);
                    h += if pr { 5.0 } else { 9.0 };
                }
                Entry::Group { label, .. } => {
                    rows.push(MenuRow {
                        kind: "group".into(),
                        label: label.as_str().into(),
                        ..blank()
                    });
                    map.push(None);
                    h += if pr { 22.0 } else { 26.0 };
                }
                Entry::Item(it) => {
                    h += if it.meta.is_empty() {
                        if pr {
                            25.0
                        } else {
                            32.0
                        }
                    } else {
                        44.0
                    };
                    wide = wide.max(
                        it.label.chars().count() as f32 * 6.6
                            + it.hint.chars().count() as f32 * 6.0
                            + 52.0,
                    );
                    looks |= it.swatch.is_some();
                    rows.push(MenuRow {
                        kind: "item".into(),
                        label: it.label.as_str().into(),
                        meta: it.meta.as_str().into(),
                        icon: it.icon.as_str().into(),
                        hint: it.hint.as_str().into(),
                        checked: it.checked == Some(true) || it.selected,
                        mark: it.checked.is_some() || it.selected,
                        disabled: it.disabled,
                        danger: it.danger,
                        swatch: it.swatch.map_or_else(Default::default, |s| {
                            model(s.iter().map(|h| crate::pages_u7::hex_color(h)).collect())
                        }),
                        ..blank()
                    });
                    match v {
                        Some(v) if !it.disabled => {
                            map.push(Some(values.len()));
                            values.push(v);
                        }
                        _ => map.push(None),
                    }
                }
            }
        }
        let mut pick = pick;
        self.pmenu = Some((map, Box::new(move |c, i| pick(c, values[i].clone()))));
        let d = w.global::<IData>();
        d.set_pmenu_label(ss(label));
        d.set_pmenu_rows(model(rows));
        d.set_pmenu_ax(at.0);
        d.set_pmenu_ay(at.1);
        d.set_pmenu_aw(at.2);
        d.set_pmenu_ah(at.3);
        d.set_pmenu_h(h + 2.0);
        d.set_pmenu_w(if pr {
            at.2.max(wide.max(120.0))
        } else {
            // .preset-menu: the chips need the extra room, or the longer look names elide
            at.2.max(if looks { 264.0 } else { 220.0 })
        });
        // a menu opened by a "..." button at the right edge lines up with that edge
        d.set_pmenu_end(
            at.2 > 0.0
                && at.0 + at.2 > w.window().size().width as f32 / w.window().scale_factor() - 260.0,
        );
        d.set_pmenu_picked(-1);
        d.set_pmenu_open(true);
    }

    pub fn pmenu_close(&mut self) {
        self.pmenu = None;
        if let Some(w) = self.ui() {
            let d = w.global::<IData>();
            d.set_pmenu_open(false);
            d.set_pmenu_picked(-1);
            d.set_pmenu_rows(model(vec![]));
        }
    }

    pub fn pmenu_chosen(&mut self, i: i32) {
        let Some((map, mut run)) = self.pmenu.take() else {
            return;
        };
        let Some(Some(k)) = map.get(i.max(0) as usize).copied() else {
            self.pmenu = Some((map, run));
            return;
        };
        if !self.pmenu_pick_look(i.max(0) as usize) {
            self.pmenu_close();
        }
        run(self, k);
    }

    /// A look was chosen: the menu is closed to input at once but stays drawn for `dur-3` (U5Menu), the checkmark
    /// moved and the chip popping, while the new colours fade in. False for any other row, and under reduced motion.
    fn pmenu_pick_look(&self, i: usize) -> bool {
        let Some(w) = self.ui() else { return false };
        let d = w.global::<IData>();
        let rows = d.get_pmenu_rows();
        if w.global::<crate::shell::ui::Theme>().get_dur_3() <= 0
            || rows.row_data(i).is_none_or(|r| r.swatch.row_count() == 0)
        {
            return false;
        }
        for j in 0..rows.row_count() {
            if let Some(mut r) = rows.row_data(j).filter(|r| r.swatch.row_count() > 0) {
                r.checked = j == i;
                rows.set_row_data(j, r);
            }
        }
        // picked before open: U5Menu must never see both off, or the menu is rebuilt
        d.set_pmenu_picked(i as i32);
        d.set_pmenu_open(false);
        true
    }

    /// The options of a `select` field as the sheet shows them: (label, is the current one).
    fn select_options(&self, scope: &str, key: &str) -> Option<Vec<(String, bool)>> {
        let w = self.ui()?;
        let d = w.global::<IData>();
        if scope == "u7" {
            let d = w.global::<crate::shell::ui::SData>();
            return d.get_fields().iter().find(|f| f.key == key).map(|f| {
                f.options
                    .iter()
                    .enumerate()
                    .map(|(i, o)| (o.to_string(), i as i32 == f.current))
                    .collect()
            });
        }
        if scope == "dialog" {
            // the open dialog's own select fields (New instance: the Minecraft version)
            return self
                .dlg
                .as_ref()?
                .fields
                .iter()
                .find(|f| f.key == key)
                .map(|f| {
                    f.options
                        .iter()
                        .enumerate()
                        .map(|(i, o)| (o.to_string(), i as i32 == f.current))
                        .collect()
                });
        }
        let groups = if scope == "settings" {
            d.get_settings_groups()
        } else {
            d.get_appearance_groups()
        };
        for g in groups.iter() {
            for f in g.fields.iter() {
                if f.key == key {
                    return Some(
                        f.options
                            .iter()
                            .enumerate()
                            .map(|(i, o)| (o.to_string(), i as i32 == f.current))
                            .collect(),
                    );
                }
            }
        }
        None
    }

    /// A closed select of a page (Sort, Level): its options hang under it; choosing one acts like the old segmented choice.
    pub fn select_open(&mut self, scope: &str, at: (f32, f32, f32, f32)) {
        let Some(w) = self.ui() else { return };
        let d = w.global::<IData>();
        let (opts, cur) = match scope {
            "sort" => (d.get_sort_options(), d.get_sort_index()),
            "shots-sort" => (d.get_shots_sorts(), d.get_shots_sort()),
            "console-level" => (d.get_console_levels(), d.get_console_level()),
            _ => return,
        };
        let items: Vec<(Entry, Option<i32>)> = opts
            .iter()
            .enumerate()
            .map(|(i, label)| {
                (
                    Entry::Item(Item {
                        selected: i as i32 == cur,
                        ..Item::new(&i.to_string(), &label)
                    }),
                    Some(i as i32),
                )
            })
            .collect();
        let s = scope.to_string();
        self.popup_menu(scope, at, items, move |c, i| c.on_choose(&s, i));
    }

    /// A `select` field of a sheet: its options hang under the face.
    pub fn field_open(&mut self, scope: &str, key: &str, at: (f32, f32, f32, f32)) {
        let Some(opts) = self.select_options(scope, key) else {
            return;
        };
        let items: Vec<(Entry, Option<i32>)> = opts
            .iter()
            .enumerate()
            .map(|(i, (label, on))| {
                (
                    Entry::Item(Item {
                        selected: *on,
                        ..Item::new(&i.to_string(), label)
                    }),
                    Some(i as i32),
                )
            })
            .collect();
        let (s, k) = (scope.to_string(), key.to_string());
        self.popup_menu(key, at, items, move |c, i| {
            c.on_field(&s, &k, FieldEv::Choose(i))
        });
    }

    pub fn menu_dialog<T: Clone + 'static>(
        &mut self,
        title: &str,
        items: Vec<(Entry, Option<T>)>,
        pick: impl FnMut(&mut Ctl, T) + 'static,
    ) {
        if let Some(at) = self.anchor.take() {
            self.popup_menu(title, at, items, pick);
            return;
        }
        let mut buttons = vec![];
        let mut values: Vec<T> = vec![];
        for (e, v) in items {
            if let (Entry::Item(it), Some(v)) = (e, v) {
                buttons.push(act(
                    &values.len().to_string(),
                    &it.icon,
                    &it.label,
                    !it.disabled,
                    it.danger,
                ));
                values.push(v);
            }
        }
        let mut pick = pick;
        // menu rows as form buttons, one per line
        let fields: Vec<IField> = buttons
            .iter()
            .map(|b| {
                let mut f = field("button", &b.id, &b.label);
                f.icon = b.icon.clone();
                f.enabled = b.enabled;
                f.danger = b.danger;
                f
            })
            .collect();
        let cancel = vec![plain("cancel", &t("common.cancel"))];
        let vals = values;
        self.open_dialog(
            title,
            "modal",
            "",
            fields,
            cancel,
            |c, _| c.dialog_close(),
            Some(Box::new(move |c, key, ev| {
                if let FieldEv::Press = ev {
                    if let Some(v) = key.parse::<usize>().ok().and_then(|i| vals.get(i)).cloned() {
                        c.dialog_close();
                        pick(c, v);
                    }
                }
            })),
        );
    }

    pub fn rename_dialog(&mut self, id: &str, current: &str) {
        let (idc, cur) = (id.to_string(), current.to_string());
        let mut f = field("text", "name", &t("common.name"));
        f.text = ss(current);
        self.open_dialog(
            &crate::kit::instance_icon::rename_title(current),
            "modal",
            "",
            vec![f],
            vec![
                plain("cancel", &t("common.cancel")),
                primary("save", &t("common.save"), true),
            ],
            move |c, b| {
                if b != "save" {
                    c.dialog_close();
                    return;
                }
                let name = c
                    .dlg
                    .as_ref()
                    .and_then(|d| d.fields.first().map(|f| f.text.to_string()))
                    .unwrap_or_default();
                if let Some(n) =
                    crate::kit::instance_icon::rename_needs_save(Some(name.trim()), &cur)
                {
                    c.dialog_close();
                    c.run(
                        crate::kit::calls::rename_instance(&idc, &n),
                        |c, r| match r {
                            Ok(_) => c.reload_page_data(),
                            Err(e) => c.toast_error(&e.message),
                        },
                    );
                } else {
                    c.dialog_close();
                }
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

    /// health.js `launchAnywayDialog`: red findings, then Show the issues / Safe mode / Launch anyway.
    pub fn launch_anyway_dialog(&mut self, id: &str, details: &Value) {
        let name = self
            .list
            .as_ref()
            .and_then(|l| l.list.iter().find(|i| i["id"] == id))
            .and_then(|i| i["name"].as_str())
            .map(String::from)
            .or_else(|| self.page.as_ref().map(|p| p.name()))
            .unwrap_or_default();
        let findings = details["findings"].as_array().cloned().unwrap_or_default();
        let mut fields = vec![field(
            "note",
            "",
            &t("health.these_problems_usually_stop_the_game"),
        )];
        for f in &findings {
            let mut x = field("banner", "", f["title"].as_str().unwrap_or(""));
            x.hint = ss("danger");
            x.text = ss(f["detail"].as_str().unwrap_or(""));
            fields.push(x);
        }
        let more = details["total"].as_i64().unwrap_or(0) - findings.len() as i64;
        if more > 0 {
            fields.push(field(
                "note",
                "",
                &crate::i18n::t_with("health.and_more_more", &[("more", &more.to_string())]),
            ));
        }
        let (idc, nm, horizon) = (id.to_string(), name.clone(), details["type"] == "horizon");
        self.open_dialog(
            &crate::i18n::t_with("health.name_will_probably_not_start", &[("name", &name)]),
            "wide",
            "",
            fields,
            vec![
                primary("issues", &t("health.show_the_issues"), true),
                plain("safe", &t("common.start_in_safe_mode")),
                danger("anyway", &t("health.launch_anyway")),
            ],
            move |c, b| {
                c.dialog_close();
                match b {
                    "issues" => c.navigate(&u5::card::instance_hash(&idc, Some("health"))),
                    "safe" => c.safe_mode_dialog(&idc, &nm, horizon),
                    _ => c.launch(&idc, true),
                }
            },
            None,
        );
    }

    pub fn safe_mode_dialog(&mut self, id: &str, name: &str, horizon: bool) {
        let (title, body, ok) = u5::health::safe_mode_dialog(name, horizon);
        let idc = id.to_string();
        self.confirm(&title, &body, &ok, false, move |c| {
            c.run_global(u5::health::launch_safe_mode(&idc), |c, r| match r {
                Ok(_) => c.toast_info(&t("safemode.starting_in_safe_mode")),
                Err(e) => c.toast_error(&e.message),
            });
        });
    }

    /// settings.js `confirmRisks`: the backend raised `confirm_required` with the reasons; only a yes saves.
    pub fn risk_dialog(&mut self, risks: &[Value], yes: impl FnOnce(&mut Ctl) + 'static) {
        let d = u5::settings::risk_dialog(risks);
        let mut fields = vec![];
        for b in &d.blocks {
            let mut f = field("banner", "", &b.title);
            f.hint = ss(b.banner);
            let mut body = b.detail.clone();
            if !b.value.is_empty() {
                body.push_str(&format!("\n{}", b.value));
            }
            for (a, r) in &b.args {
                body.push_str(&format!("\n{a} {r}"));
            }
            f.text = ss(&body);
            fields.push(f);
        }
        fields.push(field("note", "", &d.footer));
        let mut yes = Some(yes);
        let buttons = vec![
            plain("cancel", &d.cancel),
            if d.danger {
                danger("yes", &d.confirm)
            } else {
                primary("yes", &d.confirm, true)
            },
        ];
        self.open_dialog(
            &d.title,
            "wide",
            "",
            fields,
            buttons,
            move |c, id| {
                c.dialog_close();
                if id == "yes" {
                    if let Some(f) = yes.take() {
                        f(c);
                    }
                }
            },
            None,
        );
    }

    /// removal.js `removeInstance`: ask the backend, maybe ask the person, then delete; Undo restores from the trash.
    pub fn delete_instance_flow(&mut self, id: &str, name: &str) {
        let (idc, nm) = (id.to_string(), name.to_string());
        self.run_global(removal::instance_delete_info(id), move |c, r| match r {
            Err(e) => c.toast_error(&e.message),
            Ok(info) => {
                if removal::needs_choice(&info) {
                    let ch = removal::choice(&nm, "instance", &info);
                    let fields = ch
                        .lines
                        .iter()
                        .map(|(l, warn)| {
                            let mut f = field(if *warn { "banner" } else { "note" }, "", l);
                            f.hint = ss("warning");
                            f
                        })
                        .collect();
                    let mut buttons = vec![
                        plain("cancel", &ch.cancel),
                        danger("permanent", &ch.permanent),
                    ];
                    if let Some(t) = &ch.trash {
                        buttons.push(primary("trash", t, true));
                    }
                    let (id2, nm2) = (idc.clone(), nm.clone());
                    c.open_dialog(
                        &ch.title,
                        "modal",
                        "",
                        fields,
                        buttons,
                        move |c, b| {
                            c.dialog_close();
                            if b != "cancel" {
                                c.do_delete_instance(&id2, &nm2, b);
                            }
                        },
                        None,
                    );
                } else {
                    c.do_delete_instance(&idc, &nm, "trash");
                }
            }
        });
    }

    fn do_delete_instance(&mut self, id: &str, name: &str, mode: &str) {
        let nm = name.to_string();
        let idc = id.to_string();
        self.run_global(removal::delete_instance(id, mode), move |c, r| match r {
            Err(e) => c.toast_error(&e.message),
            Ok(res) => {
                if let Some(tid) = res["trash_id"].as_str().map(String::from) {
                    let (i2, n2) = (idc.clone(), nm.clone());
                    c.toast(
                        "info",
                        &removal::moved_to_trash_toast(&nm),
                        Some((
                            t("common.undo"),
                            Box::new(move |c: &mut Ctl| {
                                c.run_global(removal::restore_trash(&tid), move |c, r| match r {
                                    Ok(_) => {
                                        c.toast_info(&removal::restored_toast(&n2));
                                        c.navigate(&u5::card::instance_hash(&i2, None));
                                    }
                                    Err(e) => c.toast_error(&e.message),
                                });
                            }),
                        )),
                    );
                } else {
                    c.toast_info(&removal::deleted_toast(&nm));
                }
                if c.page.is_some() {
                    c.navigate("#/instances");
                } else {
                    c.reload_page_data();
                }
            }
        });
    }

    // ---------------------------------------------------------------- New instance (pages/instances/new.js)

    pub fn new_instance_dialog(&mut self) {
        let form = std::rc::Rc::new(std::cell::RefCell::new(NewState {
            form: ni::Form::default(),
            versions: None,
            builds: vec![],
            status: String::new(),
            busy: false,
            fast: None,
        }));
        let f2 = form.clone();
        let f3 = form.clone();
        // XMCL's Create Game (xmcllayout/create.js): the same form with its title and its two import buttons
        let xm = self
            .ui()
            .is_some_and(|w| w.global::<crate::shell::ui::Skin>().get_xmcl());
        let cg = crate::layout_pages::create_game();
        let mut buttons = vec![];
        if xm {
            buttons.push(plain(cg.header_action.0, &t(cg.header_action.1)));
            buttons.push(plain(cg.footer_action.0, &t(cg.footer_action.1)));
        }
        buttons.push(plain("cancel", &t("common.cancel")));
        buttons.push(primary("create", &t("instances_new.create"), false));
        self.open_dialog(
            &if xm {
                t(cg.title_key)
            } else {
                t("common.new_instance")
            },
            "wide",
            "",
            vec![],
            buttons,
            move |c, id| {
                if id == "create" {
                    c.new_create(&f2);
                } else if id == "refresh" {
                    c.new_load(&f2);
                } else if id == "more-new" {
                    // VortexMC's own form (Fast, Horizon, memory) in the plain dialog
                    if let Some(w) = c.ui() {
                        w.global::<IData>().set_dialog_prism_new(false);
                    }
                    c.new_draw(&f2);
                } else if id == "packs" {
                    c.dialog_close();
                    c.navigate("#/discover");
                } else if id == "import-zip" {
                    c.dialog_close();
                    if let Some(open) = super::IMPORT.get() {
                        open(crate::u5::instances::ImportKind::InstanceZip);
                    }
                } else {
                    c.dialog_close();
                    if id == "import-modpack" || id == "import-launcher" {
                        if let Some(open) = super::IMPORT.get() {
                            open(if id == "import-modpack" {
                                crate::u5::instances::ImportKind::Modpack
                            } else {
                                crate::u5::instances::ImportKind::Launcher
                            });
                        }
                    }
                }
            },
            Some(Box::new(move |c, key, ev| c.new_field(&f3, key, ev))),
        );
        self.new_prism_open();
        self.new_draw(&form);
        self.new_load(&form);
    }

    /// (Re)load Mojang's version list into the form.
    fn new_load(&mut self, form: &Shared) {
        let f = form.clone();
        self.run(ni::list_versions(), move |c, r| match r {
            Ok(v) => {
                let mut s = f.borrow_mut();
                s.status = if v["stale"] == true {
                    t("instances_new.could_not_reach_mojang_showing_the")
                } else {
                    String::new()
                };
                s.versions = Some(v);
                drop(s);
                c.new_pick_version(&f);
                c.new_draw(&f);
            }
            Err(e) => {
                f.borrow_mut().status = e.message;
                c.new_draw(&f);
            }
        });
    }

    /// Prism's own Add Instance window (layout_prism_new.slint) stands in for the form dialog under the Prism layout.
    fn new_prism_open(&mut self) {
        use crate::shell::ui::{PNew, PSrc, Skin};
        let Some(w) = self.ui() else { return };
        if !w.global::<Skin>().get_prism() || w.global::<Skin>().get_xmcl() {
            return;
        }
        let sh = |v: Vec<String>| model(v.iter().map(|x| ss(x)).collect());
        let p = |k: &str| t(&format!("prismlayout.{k}"));
        let src = |id: &str, label: String, icon: &str, on: bool| PSrc {
            id: ss(id),
            label: ss(&label),
            icon: ss(icon),
            on,
        };
        let g = w.global::<PNew>();
        g.set_page(ss("custom"));
        g.set_srcs(model(vec![
            src("custom", p("custom"), "box", true),
            src("import", p("import"), "folder", true),
            src("atl", "ATLauncher".into(), "package", false),
            src("curseforge", p("curseforge"), "flame", true),
            src("ftb", "FTB".into(), "package", false),
            src("ftbl", "FTB Legacy".into(), "package", false),
            src("ftba", "FTB App Import".into(), "package", false),
            src("modrinth", p("modrinth"), "package", true),
            src("technic", "Technic".into(), "package", false),
            src("sep", p("vortex_group"), "", true),
            src("more", p("more"), "layers", true),
        ]));
        g.set_title(ss(&p("custom")));
        g.set_name_label(ss(&p("name_label")));
        g.set_group_label(ss(&p("group_label")));
        g.set_no_group(ss(&p("no_group")));
        g.set_filter(ss(&p("filter")));
        g.set_filters(sh([
            "releases",
            "snapshots",
            "betas",
            "alphas",
            "experiments",
        ]
        .iter()
        .map(|k| p(&format!("filter_{k}")))
        .collect()));
        g.set_refresh(ss(&p("refresh")));
        g.set_search(ss(&p("search")));
        g.set_loader_title(ss(&t("common.mod_loader")));
        g.set_loaders(sh(vec![
            t("loaderpicker.none"),
            t("loaderpicker.neoforge"),
            t("loaderpicker.forge"),
            t("common.fabric"),
            t("loaderpicker.quilt"),
            p("liteloader"),
        ]));
        g.set_loader_map(model(vec![0, 4, 3, 1, 2, -1]));
        g.set_ok(ss(&p("ok")));
        g.set_cancel(ss(&t("common.cancel")));
        g.set_help(ss(&p("help")));
        g.set_open(ss(&p("open")));
        g.set_packs_text(ss(&p("packs_text")));
        g.set_texts(sh(vec![
            p("import_label"),
            p("import_modpack"),
            p("import_zip"),
            p("import_types"),
            p("import_type_cf"),
            p("import_type_mr"),
            p("import_type_zip"),
            p("more_new_text"),
            p("more_new"),
            p("more_launchers_text"),
            t("instances.import_from_launcher"),
        ]));
        w.global::<IData>().set_dialog_prism_new(true);
    }
}

pub(crate) struct NewState {
    pub form: ni::Form,
    pub versions: Option<Value>,
    pub builds: Vec<Value>,
    pub status: String,
    pub busy: bool,
    pub fast: Option<Value>,
}

type Shared = std::rc::Rc<std::cell::RefCell<NewState>>;

impl Ctl {
    fn new_pick_version(&mut self, f: &Shared) {
        let (mc, loader) = {
            let mut s = f.borrow_mut();
            let rows: Vec<String> = s
                .versions
                .as_ref()
                .map(|v| {
                    s.form
                        .version_rows(v)
                        .iter()
                        .map(|r| r["id"].as_str().unwrap_or("").to_string())
                        .collect()
                })
                .unwrap_or_default();
            let keep = s.form.picked.clone().filter(|p| rows.contains(p));
            s.form.picked = keep.or_else(|| rows.first().cloned());
            (s.form.picked.clone(), s.form.loader.clone())
        };
        if let (Some(mc), false) = (mc, loader.is_empty()) {
            let f2 = f.clone();
            self.run(
                crate::kit::calls::list_loader_versions(&loader, &mc),
                move |c, r| {
                    if let Ok(v) = r {
                        let mut s = f2.borrow_mut();
                        s.builds = v.as_array().cloned().unwrap_or_else(|| {
                            v["versions"].as_array().cloned().unwrap_or_default()
                        });
                        s.form.build = crate::kit::play::pick_build(&s.builds, "")
                            .and_then(|b| b["version"].as_str())
                            .unwrap_or("")
                            .to_string();
                    }
                    c.new_draw(&f2);
                },
            );
            if f.borrow().form.ty == ni::Type::Fast {
                let mc2 = f.borrow().form.picked.clone().unwrap_or_default();
                let f = f.clone();
                self.run(ni::fast_mode_catalog(&mc2, None), move |c, r| {
                    let mut s = f.borrow_mut();
                    match r {
                        Ok(v) => {
                            s.form.fast_ok = true;
                            s.fast = Some(v);
                        }
                        Err(e) => s.status = e.message,
                    }
                    drop(s);
                    c.new_draw(&f);
                });
            }
        }
    }

    fn new_draw(&mut self, f: &Shared) {
        let s = f.borrow();
        let form = &s.form;
        let mut fields = vec![];
        if self
            .ui()
            .is_some_and(|w| w.global::<crate::shell::ui::Skin>().get_xmcl())
        {
            let cg = crate::layout_pages::create_game();
            if let Some(w) = self.ui() {
                w.global::<IData>()
                    .set_dialog_head(ss(&t(cg.header_action.1)));
            }
        }
        let mut name = field("text", "name", &t("common.name"));
        name.text = ss(&form.name);
        // Prism's Name box suggests the chosen version
        let prism_new = self
            .ui()
            .is_some_and(|w| w.global::<IData>().get_dialog_prism_new());
        name.placeholder = match (&form.picked, prism_new) {
            (Some(v), true) => ss(v),
            _ => ss(&form.name_placeholder()),
        };
        fields.push(name);
        let mut ty = field("choice", "type", &t("instances_new.type"));
        ty.options = model(vec![
            ss(&t("common.minecraft")),
            ss(&t("instances_new.fast")),
            ss(&t("common.horizon")),
        ]);
        ty.current = match form.ty {
            ni::Type::Vanilla => 0,
            ni::Type::Fast => 1,
            ni::Type::Horizon => 2,
        };
        fields.push(ty);
        if form.ty == ni::Type::Horizon {
            let mut ch = field("choice", "channel", &t("channel.choose"));
            ch.options = model(vec![ss(&t("channel.nightly")), ss(&t("channel.native"))]);
            ch.current = i32::from(form.channel == "native");
            fields.push(ch);
            fields.push(field("note", "", &t("channel.fixed")));
        } else {
            if form.ty == ni::Type::Vanilla {
                let mut l = field("choice", "loader", &t("common.mod_loader"));
                l.options = model(
                    crate::kit::play::LOADER_OPTIONS
                        .iter()
                        .map(|o| ss(&t(o.1)))
                        .collect(),
                );
                l.icons = model(
                    crate::kit::play::LOADER_OPTIONS
                        .iter()
                        .map(|o| ss(o.2))
                        .collect(),
                );
                l.current = crate::kit::play::LOADER_OPTIONS
                    .iter()
                    .position(|o| o.0 == form.loader)
                    .unwrap_or(0) as i32;
                fields.push(l);
            }
            let mut kind = field("choice", "kind", &t("instances_new.version_kind"));
            kind.options = model(ni::kind_labels().iter().map(|k| ss(&k.1)).collect());
            kind.current = ni::KINDS.iter().position(|k| *k == form.kind).unwrap_or(0) as i32;
            fields.push(kind);
            let rows = s
                .versions
                .as_ref()
                .map(|v| form.version_rows(v).len())
                .unwrap_or(0);
            let mut ver = field("text", "version", &t("common.minecraft_version"));
            ver.text = ss(form.picked.as_deref().unwrap_or(""));
            ver.placeholder = ss(&form.no_versions_text());
            let none = form.no_versions_text();
            ver.error = ss(if s.versions.is_some() && rows == 0 {
                &none
            } else {
                ""
            });
            // Prism's Add Instance window picks the version from a table: id, release date, type
            let prism = self
                .ui()
                .is_some_and(|w| w.global::<IData>().get_dialog_prism_new());
            if prism {
                if let Some(v) = &s.versions {
                    let rows = form.version_rows(v);
                    ver.kind = ss("table");
                    ver.current = rows
                        .iter()
                        .position(|r| r["id"].as_str() == form.picked.as_deref())
                        .map_or(-1, |i| i as i32);
                    let date = |r: &Value| {
                        // "2026-09-15T..." -> "9/15/26"
                        let d = r["released"].as_str().unwrap_or("");
                        let n =
                            |a: usize, b: usize| d.get(a..b).and_then(|x| x.parse::<u32>().ok());
                        match (n(5, 7), n(8, 10), n(2, 4)) {
                            (Some(m), Some(dd), Some(y)) => format!("{m}/{dd}/{y:02}"),
                            _ => String::new(),
                        }
                    };
                    ver.options = model(
                        rows.iter()
                            .flat_map(|r| {
                                [
                                    r["id"].as_str().unwrap_or("").to_string(),
                                    date(r),
                                    r["type"].as_str().unwrap_or("").to_string(),
                                ]
                            })
                            .map(|x| ss(&x))
                            .collect(),
                    );
                    ver.variants = model(vec![
                        ss(&t("prismlayout.version")),
                        ss(&t("prismlayout.col_released")),
                        ss(&t("prismlayout.col_type")),
                    ]);
                    ver.icons = model(vec![ss("0"), ss("72"), ss("62")]);
                }
            }
            if !prism {
                // a list under the field (Crit's chevron, the other looks' select): the versions the kind and loader allow
                if let Some(v) = &s.versions {
                    let rows = form.version_rows(v);
                    ver.kind = ss("select");
                    ver.current = rows
                        .iter()
                        .position(|r| r["id"].as_str() == form.picked.as_deref())
                        .map_or(-1, |i| i as i32);
                    ver.options = model(
                        rows.iter()
                            .take(300)
                            .map(|r| ss(r["id"].as_str().unwrap_or("")))
                            .collect::<Vec<_>>(),
                    );
                }
            }
            fields.push(ver);
            if prism {
                let mut q = field("text", "vsearch", &t("prismlayout.search"));
                q.text = ss(&form.search);
                fields.push(q);
            }
            if !form.loader.is_empty() && prism {
                let mut b = field("table", "builds", &t("prismlayout.loader_version"));
                b.options = model(
                    s.builds
                        .iter()
                        .flat_map(|x| {
                            [
                                x["version"].as_str().unwrap_or("").to_string(),
                                crate::kit::play::build_label(
                                    "",
                                    x["recommended"] == true,
                                    x["stable"] != false,
                                ),
                            ]
                        })
                        .map(|x| ss(&x))
                        .collect(),
                );
                b.current = s
                    .builds
                    .iter()
                    .position(|x| x["version"].as_str() == Some(form.build.as_str()))
                    .map_or(-1, |i| i as i32);
                b.variants = model(vec![
                    ss(&t("prismlayout.version")),
                    ss(&t("prismlayout.col_note")),
                ]);
                b.icons = model(vec![ss("0"), ss("110")]);
                fields.push(b);
            } else if !form.loader.is_empty() {
                // the loader's builds (the latest recommended one is preselected): a list under the field
                let mut b = field("select", "build", &t("prismlayout.loader_version"));
                b.text = ss(&form.build);
                b.options = model(
                    s.builds
                        .iter()
                        .take(200)
                        .map(|x| ss(x["version"].as_str().unwrap_or("")))
                        .collect::<Vec<_>>(),
                );
                b.current = s
                    .builds
                    .iter()
                    .take(200)
                    .position(|x| x["version"].as_str() == Some(form.build.as_str()))
                    .map_or(-1, |i| i as i32);
                fields.push(b);
            }
            if form.ty == ni::Type::Vanilla {
                let mut m = field("slider", "memory", &t("common.memory"));
                m.value = ((form.memory_mb / 1024.0 - 1.0) / 15.0) as f32;
                m.text = ss(&crate::kit::format::format_memory(form.memory_mb));
                fields.push(m);
            }
            if form.ty == ni::Type::Fast {
                if let Some(c) = &s.fast {
                    fields.push(field(
                        "note",
                        "",
                        &ni::memory_text(c["memory_mb"].as_f64().unwrap_or(4096.0)),
                    ));
                    for m in c["mods"].as_array().into_iter().flatten() {
                        let id = m["id"].as_str().unwrap_or("");
                        let mut sw = field(
                            "switch",
                            &format!("mod:{id}"),
                            m["title"].as_str().or(m["name"].as_str()).unwrap_or(id),
                        );
                        sw.on = form.fast_mods.contains(id);
                        sw.enabled = m["available"] != false && m["installed"] != true;
                        fields.push(sw);
                    }
                    let mut tune = field(
                        "switch",
                        "tune",
                        &ni::memory_text(c["memory_mb"].as_f64().unwrap_or(4096.0)),
                    );
                    tune.on = form.fast_tune;
                    fields.push(tune);
                }
            }
            fields.push(field(
                "note",
                "",
                &t("instances_new.game_files_come_straight_from_mojang"),
            ));
        }
        if !s.status.is_empty() {
            let mut b = field("banner", "", &s.status);
            b.hint = ss("warning");
            fields.push(b);
        }
        let can = form.can_create() && !s.busy;
        let loader = crate::layout_crit::new_loader(form.ty == ni::Type::Horizon, &form.loader);
        drop(s);
        if let Some(w) = self.ui() {
            w.global::<crate::shell::ui::CritData>()
                .set_new_loader(loader);
        }
        self.dialog_fields(fields);
        let mut buttons = vec![];
        if self
            .ui()
            .is_some_and(|w| w.global::<crate::shell::ui::Skin>().get_xmcl())
        {
            let cg = crate::layout_pages::create_game();
            buttons.push(plain(cg.footer_action.0, &t(cg.footer_action.1)));
        }
        buttons.push(plain("cancel", &t("common.cancel")));
        buttons.push(primary("create", &t("instances_new.create"), can));
        self.dialog_buttons(buttons);
    }

    fn new_field(&mut self, f: &Shared, key: &str, ev: FieldEv) {
        if key == "import-launcher" && matches!(ev, FieldEv::Press) {
            self.dialog_close();
            if let Some(open) = super::IMPORT.get() {
                open(crate::u5::instances::ImportKind::Launcher);
            }
            return;
        }
        {
            let mut s = f.borrow_mut();
            match (key, ev) {
                ("name", FieldEv::Edit(v)) => s.form.name = v,
                ("type", FieldEv::Choose(i)) => {
                    let ty = match i {
                        1 => ni::Type::Fast,
                        2 => ni::Type::Horizon,
                        _ => ni::Type::Vanilla,
                    };
                    s.form.set_type(ty);
                    s.fast = None;
                    s.builds.clear();
                }
                ("channel", FieldEv::Choose(i)) => {
                    s.form.channel = if i == 1 {
                        "native".into()
                    } else {
                        "nightly".into()
                    }
                }
                ("loader", FieldEv::Choose(i)) => {
                    let l = crate::kit::play::LOADER_OPTIONS
                        .get(i as usize)
                        .map_or("", |o| o.0);
                    s.form.set_loader(l);
                }
                ("kind", FieldEv::Choose(i)) => {
                    s.form.kind = ni::KINDS
                        .get(i as usize)
                        .copied()
                        .unwrap_or("release")
                        .into()
                }
                ("version", FieldEv::Edit(v) | FieldEv::Commit(v)) => {
                    let ok = s.versions.as_ref().is_some_and(|vs| {
                        s.form
                            .version_rows(vs)
                            .iter()
                            .any(|r| r["id"] == v.as_str())
                    });
                    s.form.picked = ok.then_some(v);
                }
                ("version", FieldEv::Choose(i)) => {
                    let id = s.versions.as_ref().and_then(|vs| {
                        s.form
                            .version_rows(vs)
                            .get(i as usize)
                            .and_then(|r| r["id"].as_str().map(String::from))
                    });
                    s.form.picked = id;
                }
                ("build", FieldEv::Edit(v)) => s.form.build = v,
                ("build", FieldEv::Choose(i)) => {
                    if let Some(v) = s.builds.get(i as usize).and_then(|b| b["version"].as_str()) {
                        s.form.build = v.to_string();
                    }
                }
                ("builds", FieldEv::Choose(i)) => {
                    if let Some(v) = s.builds.get(i as usize).and_then(|b| b["version"].as_str()) {
                        s.form.build = v.to_string();
                    }
                }
                ("vsearch", FieldEv::Edit(v) | FieldEv::Commit(v)) => s.form.search = v,
                ("memory", FieldEv::Slide(x)) => {
                    s.form.memory_mb = ((1.0 + x * 15.0) * 2.0).round() / 2.0 * 1024.0
                }
                ("tune", FieldEv::Toggle(on)) => s.form.fast_tune = on,
                (k, FieldEv::Toggle(on)) if k.starts_with("mod:") => {
                    if on {
                        s.form.fast_mods.insert(k[4..].into());
                    } else {
                        s.form.fast_mods.remove(&k[4..]);
                    }
                }
                _ => {}
            }
        }
        let reload = matches!(key, "type" | "loader" | "kind");
        if key == "version" {
            self.new_pick_builds(f);
        }
        if key == "vsearch" {
            self.new_pick_version(f);
        }
        if reload {
            // a new kind, loader or type: the loader's supported versions are needed first
            let loader = f.borrow().form.loader.clone();
            if loader.is_empty() {
                self.new_pick_version(f);
                if f.borrow().form.ty == ni::Type::Fast {
                    // Fast is Fabric: handled in set_type
                }
            } else {
                let f2 = f.clone();
                self.run(ni::list_loader_games(&loader), move |c, r| {
                    if let Ok(v) = r {
                        f2.borrow_mut().form.games = Some(
                            v["versions"]
                                .as_array()
                                .map(|a| {
                                    a.iter()
                                        .filter_map(|x| x.as_str().map(String::from))
                                        .collect()
                                })
                                .unwrap_or_default(),
                        );
                    }
                    c.new_pick_version(&f2);
                    c.new_draw(&f2);
                });
            }
        }
        self.new_draw(f);
    }

    fn new_pick_builds(&mut self, f: &Shared) {
        let (mc, loader) = {
            let s = f.borrow();
            (s.form.picked.clone(), s.form.loader.clone())
        };
        if let (Some(mc), false) = (mc, loader.is_empty()) {
            let f2 = f.clone();
            self.run(
                crate::kit::calls::list_loader_versions(&loader, &mc),
                move |c, r| {
                    if let Ok(v) = r {
                        let mut s = f2.borrow_mut();
                        s.builds = v.as_array().cloned().unwrap_or_else(|| {
                            v["versions"].as_array().cloned().unwrap_or_default()
                        });
                        s.form.build = crate::kit::play::pick_build(&s.builds, "")
                            .and_then(|b| b["version"].as_str())
                            .unwrap_or("")
                            .to_string();
                    }
                    c.new_draw(&f2);
                },
            );
        }
    }

    fn new_create(&mut self, f: &Shared) {
        let (call, fast, name) = {
            let mut s = f.borrow_mut();
            if s.busy || !s.form.can_create() {
                return;
            }
            s.busy = true;
            (
                s.form.create_call(),
                s.form.ty == ni::Type::Fast,
                s.form.name.trim().to_string(),
            )
        };
        self.new_draw(f);
        self.dialog_status(None, "");
        let f2 = f.clone();
        self.run(call, move |c, r| match r {
            Err(e) => {
                f2.borrow_mut().busy = false;
                c.dialog_status(None, "");
                c.toast_error(&e.message);
                c.new_draw(&f2);
            }
            Ok(res) => {
                let made = if fast {
                    res["instance"].clone()
                } else {
                    res.clone()
                };
                if fast {
                    let tid = res["task"]["id"].as_str().unwrap_or("").to_string();
                    let (hash, made_name) = (
                        ni::created_hash(&made),
                        made["name"].as_str().unwrap_or(&name).to_string(),
                    );
                    c.wait(&tid, move |c, w| {
                        if w.state == "error" {
                            c.toast_error(&ni::fast_failed_toast(
                                &made_name,
                                w.error.as_deref().unwrap_or(""),
                            ));
                        }
                        c.dialog_close();
                        c.navigate(&hash);
                    });
                } else {
                    c.dialog_close();
                    c.navigate(&ni::created_hash(&made));
                }
            }
        });
    }
}
