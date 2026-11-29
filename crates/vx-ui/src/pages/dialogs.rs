//! The interactive dialogs of the flows as plain data (no window): what to show (`blocks`, `buttons`), what each edit does
//! (`check`, `text`, `select`, `press`), and where the answer goes. The Slint layer (`u6view`) only draws a `Form` and
//! forwards events, so every rule here (a button asleep until the word is typed, the review gate) is tested headless.

use super::import::{Back, Screen, Wizard};
use super::port::*;
use super::review::ReviewForm;
use crate::i18n::t;
use crate::kit::ui::BannerKind;
use serde_json::Value;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Blk {
    /// text | dim | warn | mono | heading | kv | banner-<kind> | item | check | input | type | select | link | progress | version
    pub kind: &'static str,
    pub title: String,
    pub text: String,
    pub checked: bool,
    pub enabled: bool,
    pub id: String,
    pub value: f32,
    /// The current value of an input.
    pub initial: String,
    /// `version` rows: the line under the facts (why it cannot be installed, or what is checked), and the button's label.
    pub note: String,
    pub btn: String,
    /// `item` rows: the picture's link (fetched through the icon cache), empty for a letter tile.
    pub icon: String,
}

impl Blk {
    pub fn new(kind: &'static str, title: &str, text: &str) -> Self {
        Self {
            kind,
            title: title.into(),
            text: text.into(),
            enabled: true,
            ..Self::default()
        }
    }
    pub fn id(mut self, id: &str) -> Self {
        self.id = id.into();
        self
    }
    pub fn initial(mut self, v: &str) -> Self {
        self.initial = v.into();
        self
    }
    pub fn note(mut self, note: &str, btn: &str) -> Self {
        self.note = note.into();
        self.btn = btn.into();
        self
    }
    pub fn checked(mut self, on: bool) -> Self {
        self.checked = on;
        self
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Act {
    pub id: String,
    pub label: String,
    pub icon: &'static str,
    /// "" (secondary) | primary | danger | ghost
    pub kind: &'static str,
    pub enabled: bool,
}

impl Act {
    pub fn new(id: &str, label: String, kind: &'static str, enabled: bool) -> Self {
        Self {
            id: id.into(),
            label,
            icon: "",
            kind,
            enabled,
        }
    }
}

pub fn banner_kind(k: BannerKind) -> &'static str {
    match k {
        BannerKind::Info => "banner-info",
        BannerKind::Success => "banner-success",
        BannerKind::Warning => "banner-warning",
        BannerKind::Danger | BannerKind::Offline => "banner-danger",
    }
}

pub trait Form: Send {
    fn title(&self) -> String;
    fn shape(&self) -> &'static str {
        "modal"
    }
    fn blocks(&self) -> Vec<Blk>;
    fn buttons(&self) -> Vec<Act>;
    fn options(&self) -> Vec<String> {
        vec![]
    }
    fn selected(&self) -> usize {
        0
    }
    fn typed(&self) -> String {
        String::new()
    }
    fn check(&mut self, _id: &str, _on: bool) {}
    fn text(&mut self, _id: &str, _text: &str) {}
    fn select(&mut self, _i: usize) {}
    /// A block row was pressed.
    fn link(&mut self, _id: &str) {}
    /// true: the dialog closes.
    fn press(&mut self, id: &str) -> bool;
    /// The X, Esc, or the dialog was replaced without an answer.
    fn dismissed(&mut self);
    /// The wizard's source list, drawn as Crit's Import page instead of a dialog.
    fn import_page(&self) -> Option<ImportPage> {
        None
    }
}

/// What Crit's Import page shows: still looking, nothing found, or the launchers' instances.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportPage {
    pub state: &'static str,
    pub groups: Vec<super::import::Group>,
}

// ---- Ask ----

pub struct AskForm {
    ask: Ask,
    selected: usize,
    typed: String,
    ticked: std::collections::BTreeSet<&'static str>,
    inputs: std::collections::BTreeMap<String, String>,
    tx: Option<Sender<Reply>>,
}

impl AskForm {
    pub fn new(ask: Ask, tx: Sender<Reply>) -> Self {
        Self {
            ask,
            selected: 0,
            typed: String::new(),
            ticked: Default::default(),
            inputs: Default::default(),
            tx: Some(tx),
        }
    }
    /// Every `required` checkbox is ticked.
    fn gate_open(&self) -> bool {
        self.ask.blocks.iter().all(|b| match b {
            Block::Check {
                id, required: true, ..
            } => self.ticked.contains(id),
            _ => true,
        })
    }
    fn word(&self) -> Option<&str> {
        self.ask.blocks.iter().find_map(|b| match b {
            Block::TypeToConfirm { word, .. } => Some(word.as_str()),
            _ => None,
        })
    }
    fn answer(&mut self, r: Reply) {
        if let Some(tx) = self.tx.take() {
            let _ = tx.send(r);
        }
    }
}

impl Form for AskForm {
    fn title(&self) -> String {
        self.ask.title.clone()
    }
    fn blocks(&self) -> Vec<Blk> {
        let mut out = vec![];
        for b in &self.ask.blocks {
            match b {
                Block::Text { text, dim, warn } => out.push(Blk::new(
                    if *warn {
                        "warn"
                    } else if *dim {
                        "dim"
                    } else {
                        "text"
                    },
                    "",
                    text,
                )),
                Block::Banner { kind, title, body } => out.push(Blk::new(
                    banner_kind(*kind),
                    title.as_deref().unwrap_or(""),
                    body,
                )),
                Block::List { label, items } => {
                    out.push(Blk::new("heading", "", label));
                    out.extend(items.iter().map(|i| {
                        Blk::new(
                            "item",
                            &i.title,
                            &[i.sub.clone(), i.notes.join(" · ")]
                                .into_iter()
                                .filter(|x| !x.is_empty())
                                .collect::<Vec<_>>()
                                .join(" · "),
                        )
                    }));
                }
                Block::Select { label, .. } => out.push(Blk::new("select", label, "")),
                Block::TypeToConfirm { label, word } => out.push(Blk::new("type", label, word)),
                Block::Check {
                    id, label, hint, ..
                } => out.push(
                    Blk::new("check", label, hint)
                        .id(id)
                        .checked(self.ticked.contains(id)),
                ),
                Block::Choice {
                    id,
                    label,
                    hint,
                    enabled,
                } => {
                    let mut b = Blk::new("link", label, hint).id(id);
                    b.enabled = *enabled;
                    out.push(b)
                }
                Block::Mono { text } => out.push(Blk::new("mono", "", text)),
                Block::Area { id, label, initial } => out.push(
                    Blk::new("area", label, "").id(id).initial(
                        self.inputs
                            .get(*id)
                            .map_or(initial.as_str(), String::as_str),
                    ),
                ),
                Block::Input { id, label, initial } => out.push(
                    Blk::new("input", label, "").id(id).initial(
                        self.inputs
                            .get(*id)
                            .map_or(initial.as_str(), String::as_str),
                    ),
                ),
            }
        }
        out
    }
    fn buttons(&self) -> Vec<Act> {
        let wake = self.word().is_none_or(|w| self.typed.trim() == w) && self.gate_open();
        let mut v = vec![Act::new(
            "cancel",
            if self.ask.has_confirm {
                t("common.cancel")
            } else {
                t("common.close")
            },
            "",
            true,
        )];
        v.extend(self.ask.buttons.iter().map(|b| {
            Act::new(
                b.id,
                b.label.clone(),
                match b.kind {
                    ButtonKind::Plain => "",
                    ButtonKind::Primary => "primary",
                    ButtonKind::Danger => "danger",
                },
                // the typed word gates every confirming button
                b.enabled && (wake || b.id != "confirm"),
            )
        }));
        v
    }
    fn options(&self) -> Vec<String> {
        self.ask
            .blocks
            .iter()
            .find_map(|b| {
                if let Block::Select { options, .. } = b {
                    Some(options.clone())
                } else {
                    None
                }
            })
            .unwrap_or_default()
    }
    fn selected(&self) -> usize {
        self.selected
    }
    fn typed(&self) -> String {
        self.typed.clone()
    }
    fn text(&mut self, id: &str, text: &str) {
        let known = self.ask.blocks.iter().any(
            |b| matches!(b, Block::Input { id: k, .. } | Block::Area { id: k, .. } if *k == id),
        );
        if known {
            self.inputs.insert(id.to_string(), text.to_string());
        } else {
            self.typed = text.into();
        }
    }
    fn check(&mut self, id: &str, on: bool) {
        let known = self.ask.blocks.iter().find_map(|b| match b {
            Block::Check { id: k, .. } if *k == id => Some(*k),
            _ => None,
        });
        if let Some(k) = known {
            if on {
                self.ticked.insert(k);
            } else {
                self.ticked.remove(k);
            }
        }
    }
    fn select(&mut self, i: usize) {
        self.selected = i;
    }
    fn link(&mut self, id: &str) {
        let live = self
            .ask
            .blocks
            .iter()
            .any(|b| matches!(b, Block::Choice { id: k, enabled: true, .. } if k == id));
        if live {
            self.answer(Reply {
                button: Some(id.into()),
                ..Reply::default()
            });
        }
    }
    fn press(&mut self, id: &str) -> bool {
        if id == "cancel" {
            self.answer(Reply::default());
            return true;
        }
        if id == "confirm"
            && (self.word().is_some_and(|w| self.typed.trim() != w) || !self.gate_open())
        {
            return false; // the button is asleep; a stray press does nothing
        }
        let r = Reply {
            button: Some(id.into()),
            selected: self.selected,
            text: self.typed.clone(),
            checks: self.ticked.iter().map(|c| c.to_string()).collect(),
            inputs: self
                .ask
                .blocks
                .iter()
                .filter_map(|b| match b {
                    Block::Input { id, initial, .. } | Block::Area { id, initial, .. } => Some((
                        id.to_string(),
                        self.inputs
                            .get(*id)
                            .cloned()
                            .unwrap_or_else(|| initial.clone()),
                    )),
                    _ => None,
                })
                .collect(),
        };
        self.answer(r);
        true
    }
    fn dismissed(&mut self) {
        self.answer(Reply::default());
    }
}

// ---- the import review dialog ----

pub struct ReviewDialog {
    form: ReviewForm,
    tx: Option<Sender<Option<Value>>>,
    instance: bool,
}

impl ReviewDialog {
    pub fn new(review: &Value, tx: Sender<Option<Value>>) -> Self {
        let form = ReviewForm::new(review);
        Self {
            instance: form.is_instance(),
            form,
            tx: Some(tx),
        }
    }
    fn send(&mut self, v: Option<Value>) {
        if let Some(tx) = self.tx.take() {
            let _ = tx.send(v);
        }
    }
}

/// The review body as blocks: shared by the dialog and the wizard's review step.
pub fn review_blocks(form: &ReviewForm) -> Vec<Blk> {
    let v = form.view();
    let mut out: Vec<Blk> = v.kv.iter().map(|(k, val)| Blk::new("kv", k, val)).collect();
    if !v.summary.is_empty() {
        out.push(Blk::new("dim", "", &v.summary));
    }
    let banner = |b: &Block| match b {
        Block::Banner { kind, title, body } => Some(Blk::new(
            banner_kind(*kind),
            title.as_deref().unwrap_or(""),
            body,
        )),
        _ => None,
    };
    out.extend(v.notes.iter().filter_map(banner));
    out.extend(v.jars.iter().filter_map(banner));
    if let Some(s) = &v.server_only {
        out.push(Blk::new("dim", "", s));
    }
    if let Some((sec, list)) = &v.skipped {
        out.extend(banner(&sec.banner));
        for x in list {
            let mut b = Blk::new("item", &x.title, &x.reason);
            b.icon = x.icon.clone();
            out.push(b);
        }
        if let Some(m) = &sec.more {
            out.push(Blk::new("dim", "", m));
        }
    }
    if let Some(sec) = &v.programs {
        out.extend(banner(&sec.banner));
        for r in &sec.rows {
            out.push(Blk::new("mono", "", r));
        }
        if let Some(m) = &sec.more {
            out.push(Blk::new("dim", "", m));
        }
    }
    out.push(Blk::new("heading", "", &v.args_heading));
    if let Some(n) = &v.args_none {
        out.push(Blk::new("dim", "", n));
    }
    out.extend(v.args.iter().filter_map(banner));
    if let Some(l) = &v.use_args {
        out.push(Blk::new("check", l, "").id("use_args"));
    }
    if let Some((h, note, opts, more)) = &v.optional {
        out.push(Blk::new("heading", "", h));
        out.push(Blk::new("dim", "", note));
        for (path, label) in opts {
            out.push(Blk::new("check", label, "").id(&format!("opt:{path}")));
        }
        if let Some(m) = more {
            out.push(Blk::new("dim", "", m));
        }
    }
    if let Some((label, placeholder, hint)) = &v.needs_version {
        out.push(
            Blk::new("input", label, placeholder)
                .id("version")
                .initial(&form.version),
        );
        out.push(Blk::new("dim", "", hint));
    }
    if let Some(label) = &v.name_label {
        out.push(Blk::new("input", label, "").id("name").initial(&form.name));
    }
    if let Some(l) = &v.ok_skipped {
        out.push(Blk::new("check", l, "").id("ok_skipped"));
    }
    if let Some(l) = &v.ok_programs {
        out.push(Blk::new("check", l, "").id("ok_programs"));
    }
    for b in out.iter_mut().filter(|b| b.kind == "check") {
        b.checked = form.checked(&b.id);
    }
    out
}

pub fn review_check(form: &mut ReviewForm, id: &str, on: bool) {
    match id {
        "ok_skipped" => form.set_ok_skipped(on),
        "ok_programs" => form.set_ok_programs(on),
        "use_args" => form.set_use_args(on),
        _ => {
            if let Some(path) = id.strip_prefix("opt:") {
                form.set_optional(path, on);
            }
        }
    }
}

pub fn review_text(form: &mut ReviewForm, id: &str, text: &str) {
    match id {
        "name" => form.set_name(text),
        "version" => form.set_version(text),
        _ => {}
    }
}

impl Form for ReviewDialog {
    fn title(&self) -> String {
        self.form.view().title
    }
    fn shape(&self) -> &'static str {
        "wide"
    }
    fn blocks(&self) -> Vec<Blk> {
        // check states are held by the form; show them
        review_blocks(&self.form)
    }
    fn buttons(&self) -> Vec<Act> {
        let v = self.form.valid();
        vec![
            Act::new("cancel", t("common.cancel"), "", true),
            Act::new(
                "confirm",
                if self.instance {
                    t("packreview.import")
                } else {
                    t("common.install")
                },
                "primary",
                v,
            ),
        ]
    }
    fn check(&mut self, id: &str, on: bool) {
        review_check(&mut self.form, id, on);
    }
    fn text(&mut self, id: &str, text: &str) {
        review_text(&mut self.form, id, text);
    }
    fn press(&mut self, id: &str) -> bool {
        if id == "confirm" {
            // the gate: only an open gate sends options
            return match self.form.confirm() {
                Some(a) => {
                    self.send(Some(a));
                    true
                }
                None => false,
            };
        }
        self.send(None);
        true
    }
    fn dismissed(&mut self) {
        self.send(None);
    }
}

// ---- the import wizard ----

/// What the wizard dialog asks of its worker thread (anything that calls the backend).
#[derive(Debug, Clone, PartialEq)]
pub enum WizardCmd {
    Pick(String),
    PickFolder,
    FromZip,
    FromPack,
    Continue,
    Back,
    Install,
    Cancel,
    TryAgain,
    Done,
}

pub struct WizardForm {
    pub w: Arc<Mutex<Wizard>>,
    tx: Sender<WizardCmd>,
    /// What was last drawn: shown (buttons asleep) while the worker holds the wizard on a backend call, so the UI never waits.
    shown: Mutex<(Vec<Blk>, Vec<Act>)>,
    page: Mutex<Option<ImportPage>>,
}

impl WizardForm {
    pub fn new(w: Arc<Mutex<Wizard>>, tx: Sender<WizardCmd>) -> Self {
        Self {
            w,
            tx,
            shown: Mutex::new((vec![], vec![])),
            page: Mutex::new(None),
        }
    }
}

fn btn(id: &str, label: String, kind: &'static str, enabled: bool) -> Act {
    Act::new(id, label, kind, enabled)
}

impl Form for WizardForm {
    fn title(&self) -> String {
        t("import.title")
    }
    fn shape(&self) -> &'static str {
        "wide"
    }
    fn blocks(&self) -> Vec<Blk> {
        let Ok(w) = self.w.try_lock() else {
            return self.shown.lock().unwrap().0.clone();
        };
        let out = wizard_blocks(&w);
        self.shown.lock().unwrap().0 = out.clone();
        out
    }
    fn buttons(&self) -> Vec<Act> {
        let Ok(w) = self.w.try_lock() else {
            return self
                .shown
                .lock()
                .unwrap()
                .1
                .iter()
                .cloned()
                .map(|mut a| {
                    a.enabled = false;
                    a
                })
                .collect();
        };
        let out = wizard_buttons(&w);
        self.shown.lock().unwrap().1 = out.clone();
        out
    }
    fn check(&mut self, id: &str, on: bool) {
        let Ok(mut w) = self.w.try_lock() else { return };
        wizard_check(&mut w, id, on);
    }
    fn text(&mut self, id: &str, text: &str) {
        let Ok(mut w) = self.w.try_lock() else { return };
        if let Some(f) = w.form.as_mut() {
            review_text(f, id, text);
        }
    }
    fn link(&mut self, id: &str) {
        let _ = self.tx.send(WizardCmd::Pick(id.into()));
    }
    fn press(&mut self, id: &str) -> bool {
        self.press_inner(id)
    }
    fn dismissed(&mut self) {
        let _ = self.tx.send(WizardCmd::Done);
    }
    fn import_page(&self) -> Option<ImportPage> {
        let Ok(w) = self.w.try_lock() else {
            return self.page.lock().unwrap().clone(); // the worker holds the wizard: what was last drawn
        };
        let page = match &w.screen {
            Screen::Loading => Some(ImportPage {
                state: "loading",
                groups: vec![],
            }),
            Screen::NoSources { .. } => Some(ImportPage {
                state: "empty",
                groups: vec![],
            }),
            Screen::Sources(g) => Some(ImportPage {
                state: "ready",
                groups: g.clone(),
            }),
            _ => None,
        };
        *self.page.lock().unwrap() = page.clone();
        page
    }
}

fn wizard_blocks(w: &Wizard) -> Vec<Blk> {
    {
        let mut out = vec![];
        if let Some(n) = w.screen.step() {
            let names = super::import::steps();
            out.push(Blk::new(
                "heading",
                &t_step(n),
                &names
                    .iter()
                    .enumerate()
                    .map(|(i, s)| {
                        format!(
                            "{}{}",
                            if i + 1 == n {
                                "● "
                            } else if i + 1 < n {
                                "✓ "
                            } else {
                                ""
                            },
                            s
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("  ›  "),
            ));
        }
        match &w.screen {
            Screen::Loading => out.push(Blk::new("dim", "", "…")),
            Screen::Sources(groups) => {
                out.push(Blk::new("dim", "", &t("import.sources_intro")));
                for g in groups {
                    out.push(Blk::new(
                        "heading",
                        "",
                        &format!("{} ({})", g.launcher, g.rows.len()),
                    ));
                    for r in &g.rows {
                        let mut b = Blk::new(
                            "link",
                            &r.name,
                            &[r.line.clone(), r.path.clone()]
                                .into_iter()
                                .filter(|x| !x.is_empty())
                                .collect::<Vec<_>>()
                                .join("\n"),
                        )
                        .id(&r.id);
                        b.enabled = !r.disabled;
                        out.push(b);
                    }
                }
            }
            Screen::NoSources { title, body } => {
                out.push(Blk::new("heading", "", title));
                out.push(Blk::new("dim", "", body));
            }
            Screen::Banner {
                danger,
                title,
                body,
                ..
            } => out.push(Blk::new(
                if *danger {
                    "banner-danger"
                } else {
                    "banner-info"
                },
                title,
                body,
            )),
            Screen::Preview(p) => {
                out.push(Blk::new("heading", "", &p.name));
                if let Some(b) = &p.blocked {
                    out.push(Blk::new("banner-danger", &t("import.cannot_import"), b));
                }
                out.push(Blk::new("heading", "", &t("import.what_to_bring")));
                for r in &p.rows {
                    out.push(
                        Blk::new("check", &format!("{}  ·  {}", r.label, r.facts), "")
                            .id(&format!("cat:{}", r.id))
                            .checked(r.on),
                    );
                }
                out.push(Blk::new("dim", "", &p.will_copy));
                if let Some((ti, bo)) = &p.disk {
                    out.push(Blk::new("banner-danger", ti, bo));
                }
                if let Some((h, note, list)) = &p.left_out {
                    out.push(Blk::new("heading", "", h));
                    out.push(Blk::new("dim", "", note));
                    out.push(Blk::new("mono", "", list));
                }
            }
            Screen::Review => {
                if let Some(f) = &w.form {
                    out.extend(review_blocks(f));
                    out.extend(import_extras(w));
                }
            }
            Screen::Progress { name, task } => {
                out.push(Blk::new("heading", "", name));
                let mut p =
                    Blk::new("progress", &t("import.progress"), &t("import.copying")).id(task);
                p.value = -1.0;
                out.push(p);
            }
            Screen::Done { name, lines, note } => {
                out.push(Blk::new("banner-success", name, ""));
                for l in lines {
                    out.push(Blk::new("dim", "", l));
                }
                if let Some(n) = note {
                    out.push(Blk::new("dim", "", n));
                }
            }
        }
        out
    }
}

fn wizard_buttons(w: &Wizard) -> Vec<Act> {
    {
        match &w.screen {
            Screen::Loading => vec![],
            Screen::Sources(_) | Screen::NoSources { .. } => vec![
                btn("zip", t("import.import_a_zip"), "ghost", true),
                btn(
                    "folder",
                    t("import.choose_a_folder"),
                    if matches!(w.screen, Screen::NoSources { .. }) {
                        "primary"
                    } else {
                        ""
                    },
                    true,
                ),
            ],
            Screen::Banner { back, .. } => vec![match back {
                Back::Sources => btn("sources", t("common.back"), "", true),
                Back::Review => btn("review", t("common.back"), "", true),
                Back::TryAgain => btn("again", t("common.try_again"), "", true),
            }],
            Screen::Preview(p) => vec![
                btn("back", t("common.back"), "", true),
                btn("continue", t("common.continue"), "primary", p.ready),
            ],
            Screen::Review => vec![
                btn("back", t("common.back"), "", true),
                btn(
                    "install",
                    t("packreview.import"),
                    "primary",
                    w.form.as_ref().is_some_and(|f| f.valid()),
                ),
            ],
            Screen::Progress { .. } => vec![btn("cancel", t("common.cancel"), "", true)],
            Screen::Done { .. } => vec![
                btn("again", t("import.import_another"), "", true),
                btn("done", t("import.done"), "primary", true),
            ],
        }
    }
}

fn wizard_check(w: &mut Wizard, id: &str, on: bool) {
    if let Some(c) = id.strip_prefix("cat:") {
        w.toggle_category(c, on);
    } else if matches!(id, "use_java" | "identify" | "move") {
        match id {
            "use_java" => w.extra.use_java = on,
            "identify" => w.extra.identify = on,
            _ => w.extra.move_ = on,
        }
    } else if let Some(f) = w.form.as_mut() {
        review_check(f, id, on);
    }
}

impl WizardForm {
    fn press_inner(&mut self, id: &str) -> bool {
        let cmd = match id {
            "folder" => WizardCmd::PickFolder,
            "zip" => WizardCmd::FromZip,
            "pack" => WizardCmd::FromPack,
            "continue" => WizardCmd::Continue,
            "back" => WizardCmd::Back,
            "install" => {
                match self.w.try_lock() {
                    Ok(w) if w.options().is_some() => {}
                    _ => return false, // the gate (or the worker is busy)
                }
                WizardCmd::Install
            }
            "cancel" => WizardCmd::Cancel,
            "again" | "sources" => WizardCmd::TryAgain,
            "review" => WizardCmd::Continue,
            "done" => WizardCmd::Done,
            _ => return false,
        };
        let close = matches!(
            cmd,
            WizardCmd::Done | WizardCmd::FromZip | WizardCmd::FromPack
        );
        let _ = self.tx.send(cmd);
        close
    }
}

fn t_step(n: usize) -> String {
    crate::i18n::t_with("import.step", &[("n", &n.to_string())])
}

/// What only a folder has: loader choice notes, settings carried, Java, Modrinth lookup, copy or move.
fn import_extras(w: &Wizard) -> Vec<Blk> {
    let mut out = vec![];
    let Some(l) = &w.loader else { return out };
    out.push(Blk::new("heading", "", &t("import.game_and_loader")));
    for n in &l.notes {
        out.push(Blk::new("dim", "", n));
    }
    out.push(Blk::new("kv", &t("common.minecraft_version"), &l.choice.mc));
    out.push(Blk::new(
        "kv",
        &t("packreview.loader"),
        &format!("{} {}", l.choice.loader, l.choice.build),
    ));
    out.push(Blk::new("heading", "", &t("import.copy_or_move")));
    out.push(Blk::new("dim", "", &t("import.copy_note")));
    out.push(
        Blk::new("check", &t("import.move_instead"), "")
            .id("move")
            .checked(w.extra.move_),
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::review::sample;
    use serde_json::json;
    use std::sync::mpsc::channel;

    fn typed_ask() -> Ask {
        Ask {
            title: "Delete".into(),
            blocks: vec![Block::TypeToConfirm {
                label: "Type Alpha".into(),
                word: "Alpha".into(),
            }],
            buttons: vec![Button::new("confirm", "Delete".into(), ButtonKind::Danger)],
            has_confirm: true,
        }
    }

    #[test]
    fn the_typed_word_wakes_the_confirm_button_and_a_stray_press_does_nothing() {
        crate::i18n::set_locale("en");
        let (tx, rx) = channel();
        let mut f = AskForm::new(typed_ask(), tx);
        assert!(
            !f.buttons()
                .iter()
                .find(|b| b.id == "confirm")
                .unwrap()
                .enabled
        );
        assert!(
            f.buttons()
                .iter()
                .find(|b| b.id == "cancel")
                .unwrap()
                .enabled
        );
        assert!(!f.press("confirm"), "asleep");
        assert!(rx.try_recv().is_err());
        f.text("type", " Alpha ");
        assert!(
            f.buttons()
                .iter()
                .find(|b| b.id == "confirm")
                .unwrap()
                .enabled
        );
        assert!(f.press("confirm"));
        let r = rx.recv().unwrap();
        assert!(r.pressed("confirm") && r.text.trim() == "Alpha");
    }

    #[test]
    fn cancel_and_dismiss_answer_closed_once() {
        crate::i18n::set_locale("en");
        let (tx, rx) = channel();
        let mut f = AskForm::new(typed_ask(), tx);
        f.dismissed();
        f.dismissed();
        assert_eq!(rx.recv().unwrap(), Reply::default());
        assert!(rx.try_recv().is_err());
        let (tx, rx) = channel();
        let mut f = AskForm::new(
            Ask {
                title: "x".into(),
                blocks: vec![Block::Select {
                    label: "W".into(),
                    options: vec!["a".into(), "b".into()],
                }],
                buttons: vec![Button::new("confirm", "Go".into(), ButtonKind::Primary)],
                has_confirm: true,
            },
            tx,
        );
        assert_eq!(f.options(), ["a", "b"]);
        f.select(1);
        assert!(f.press("confirm"));
        assert_eq!(rx.recv().unwrap().selected, 1);
    }

    #[test]
    fn the_review_dialog_will_not_send_options_until_the_gate_is_open() {
        crate::i18n::set_locale("en");
        let r = sample(
            json!({"skipped":[{"title":"x","reason":"y","page":""}],"program_count":1,"programs":["a.sh"],"needs_version":true}),
        );
        let (tx, rx) = channel();
        let mut d = ReviewDialog::new(&r, tx);
        assert!(!d.buttons()[1].enabled);
        assert!(!d.press("confirm") && rx.try_recv().is_err());
        d.check("ok_skipped", true);
        d.check("ok_programs", true);
        assert!(
            !d.press("confirm"),
            "the Minecraft version is still missing"
        );
        d.text("version", "1.21.1");
        assert!(d.buttons()[1].enabled);
        assert!(d.press("confirm"));
        let a = rx.recv().unwrap().unwrap();
        assert_eq!(
            (a["accept_skipped"].clone(), a["accept_programs"].clone()),
            (json!(true), json!(true))
        );
        let ids: Vec<String> = d
            .blocks()
            .iter()
            .map(|b| b.id.clone())
            .filter(|i| !i.is_empty())
            .collect();
        assert!(
            ids.contains(&"ok_skipped".to_string())
                && ids.contains(&"opt:mods/lumen.jar".to_string())
        );
    }

    #[test]
    fn a_ticked_review_box_is_drawn_ticked_and_gates_install() {
        crate::i18n::set_locale("en");
        let r = sample(
            json!({"skipped":[{"title":"x","reason":"y","icon":"https://media.forgecdn.net/a.png"}],
            "program_count":1,"programs":["a.sh"],"jvm_args":"-Xss1M"}),
        );
        let mut d = ReviewDialog::new(&r, channel().0);
        assert!(d
            .blocks()
            .iter()
            .any(|b| b.kind == "item" && b.icon.ends_with("a.png")));
        for id in [
            "ok_skipped",
            "ok_programs",
            "use_args",
            "opt:mods/lumen.jar",
        ] {
            let ticked = |d: &ReviewDialog| d.blocks().iter().find(|b| b.id == id).unwrap().checked;
            assert!(!ticked(&d), "{id} starts unticked");
            d.check(id, true);
            assert!(ticked(&d), "{id} is drawn ticked");
            d.check(id, false);
            assert!(!ticked(&d), "{id} unticks");
        }
        assert!(!d.buttons()[1].enabled);
        d.check("ok_programs", true);
        d.check("ok_skipped", true);
        assert!(d.buttons()[1].enabled);
        d.check("ok_skipped", false);
        assert!(!d.buttons()[1].enabled);
    }

    #[test]
    fn closing_the_review_dialog_cancels() {
        crate::i18n::set_locale("en");
        let (tx, rx) = channel();
        let mut d = ReviewDialog::new(&sample(json!({})), tx);
        d.dismissed();
        assert_eq!(rx.recv().unwrap(), None);
    }

    #[test]
    fn the_wizard_install_button_obeys_the_same_gate() {
        crate::i18n::set_locale("en");
        use crate::pages::port::testkit::FakeApi;
        let api = FakeApi::new();
        api.ok("review_source_import", sample(json!({"kind":"instance","format":"launcher","handle":"a1","program_count":1,"programs":["x.sh"],
            "categories":[{"id":"mods","files":1,"bytes":1,"on":true}],"disk":{"free":-1,"margin":0},"left_out":[],"identify":{"mods":0}})));
        let mut w = Wizard::new(None);
        w.preview(&api, "a1", "");
        w.to_review();
        let (tx, rx) = channel();
        let w = Arc::new(Mutex::new(w));
        let mut f = WizardForm::new(w.clone(), tx);
        assert!(
            !f.buttons()
                .iter()
                .find(|b| b.id == "install")
                .unwrap()
                .enabled
        );
        assert!(!f.press("install") && rx.try_recv().is_err());
        f.check("ok_programs", true);
        assert!(
            f.buttons()
                .iter()
                .find(|b| b.id == "install")
                .unwrap()
                .enabled
        );
        assert!(!f.press("install"));
        assert_eq!(rx.recv().unwrap(), WizardCmd::Install);
        assert!(f.blocks().iter().any(|b| b.id == "move"));
    }

    #[test]
    fn preview_checks_update_the_numbers() {
        crate::i18n::set_locale("en");
        use crate::pages::port::testkit::FakeApi;
        let api = FakeApi::new();
        api.ok("review_source_import", sample(json!({"kind":"instance","format":"launcher","handle":"a1",
            "categories":[{"id":"mods","files":1,"bytes":1000,"on":true},{"id":"saves","files":2,"bytes":2000,"on":false}],"disk":{"free":-1,"margin":0},"left_out":[],"identify":{"mods":0}})));
        let mut w = Wizard::new(None);
        w.preview(&api, "a1", "");
        let (tx, _rx) = channel();
        let mut f = WizardForm::new(Arc::new(Mutex::new(w)), tx);
        let before: Vec<_> = f
            .blocks()
            .iter()
            .filter(|b| b.kind == "dim")
            .map(|b| b.title.clone() + &b.text)
            .collect();
        f.check("cat:saves", true);
        let after: Vec<_> = f
            .blocks()
            .iter()
            .filter(|b| b.kind == "dim")
            .map(|b| b.title.clone() + &b.text)
            .collect();
        assert_ne!(before, after);
        f.check("cat:mods", false);
        f.check("cat:saves", false);
        assert!(
            !f.buttons()
                .iter()
                .find(|b| b.id == "continue")
                .unwrap()
                .enabled,
            "nothing chosen"
        );
    }
}

// ---- the transfer sheet ----

use super::transfer::{Conflict, Mode, Outcome, Summary, Transfer};

#[derive(Debug, Clone, PartialEq)]
pub enum TransferCmd {
    /// The choice changed: plan again (after the debounce, if no newer change came).
    Replan,
    Start,
    Cancel,
    Undo(String),
    Close,
}

pub struct TransferForm {
    pub t: Arc<Mutex<Transfer>>,
    /// The result lines once the copy ended (the sheet then shows them instead of the choices).
    pub result: Arc<Mutex<Option<Vec<Blk>>>>,
    pub running: Arc<Mutex<Option<String>>>,
    tx: Sender<TransferCmd>,
    title: String,
}

impl TransferForm {
    pub fn new(t: Arc<Mutex<Transfer>>, tx: Sender<TransferCmd>) -> Self {
        let title = crate::i18n::t_with(
            "transfer.title",
            &[("name", super::port::s(&t.lock().unwrap().instance, "name"))],
        );
        Self {
            t,
            tx,
            title,
            result: Arc::new(Mutex::new(None)),
            running: Arc::new(Mutex::new(None)),
        }
    }
}

impl Form for TransferForm {
    fn title(&self) -> String {
        self.title.clone()
    }
    fn shape(&self) -> &'static str {
        "wide"
    }
    fn blocks(&self) -> Vec<Blk> {
        if let Some(r) = self.result.lock().unwrap().as_ref() {
            return r.clone();
        }
        if let Some(name) = self.running.lock().unwrap().as_ref() {
            let mut p = Blk::new(
                "progress",
                &crate::i18n::t_with("transfer.running", &[("name", name)]),
                &t("transfer.keeps_running"),
            );
            p.value = -1.0;
            return vec![p];
        }
        let g = self.t.lock().unwrap();
        let mut out = vec![Blk::new(
            "dim",
            "",
            &crate::i18n::t_with(
                "transfer.from_name",
                &[
                    ("name", super::port::s(&g.instance, "name")),
                    ("version", super::port::s(&g.instance, "mc_version")),
                ],
            ),
        )];
        out.push(Blk::new("heading", "", &t("transfer.worlds")));
        for w in g.worlds_view() {
            let marks = w
                .marks
                .iter()
                .map(|m| m.1.clone())
                .chain(w.name_taken.then(|| t("transfer.name_taken")))
                .chain(w.has_links.then(|| t("transfer.has_links")))
                .chain(w.open_in_game.then(|| t("transfer.open_in_game")))
                .collect::<Vec<_>>()
                .join(" · ");
            out.push(
                Blk::new("check", &w.title, &marks)
                    .id(&format!("w:{}", w.folder))
                    .checked(w.selected),
            );
        }
        out.push(Blk::new("heading", "", &t("transfer.mode")));
        out.push(
            Blk::new(
                "check",
                &t("transfer.move"),
                &t(if g.mode == Mode::Move {
                    "transfer.move_hint"
                } else {
                    "transfer.copy_hint"
                }),
            )
            .id("mode")
            .checked(g.mode == Mode::Move),
        );
        out.push(Blk::new(
            "heading",
            "",
            &t(if g.mode == Mode::Copy {
                "transfer.copy_to"
            } else {
                "transfer.move_to"
            }),
        ));
        let tv = g.targets_view();
        if tv.is_empty() {
            out.push(Blk::new("dim", "", &t("transfer.no_other_instances")));
        }
        for x in tv {
            let extra = x
                .blocked
                .iter()
                .cloned()
                .chain(x.free.clone())
                .collect::<Vec<_>>()
                .join(" · ");
            out.push(
                Blk::new("check", &format!("{}  ·  {}", x.name, x.facts), &extra)
                    .id(&format!("t:{}", x.id))
                    .checked(x.chosen),
            );
        }
        if let Some(o) = g.options_view() {
            out.push(Blk::new("heading", "", &t("transfer.check_before")));
            if let Some((hint, c)) = o.conflict {
                out.push(Blk::new("dim", "", &hint));
                for (id, label) in [
                    ("rename", "transfer.rename"),
                    ("replace", "transfer.replace"),
                    ("skip", "transfer.skip"),
                ] {
                    out.push(
                        Blk::new("check", &t(label), "")
                            .id(&format!("c:{id}"))
                            .checked(c.id() == id),
                    );
                }
            }
            if let Some((l, h, on)) = o.backup {
                out.push(Blk::new("check", &l, &h).id("backup").checked(on));
            }
            for (k, ti, bo) in o.banners {
                out.push(Blk::new(banner_kind(k), &ti, &bo));
            }
            if let Some((l, on)) = o.risk_box {
                out.push(Blk::new("check", &l, "").id("risk").checked(on));
            }
        }
        match g.summary() {
            Summary::Pick(s) => out.push(Blk::new("dim", "", &s)),
            Summary::Planned { line, blocked } => {
                out.push(Blk::new("dim", "", &line));
                if let Some((ti, bo)) = blocked {
                    out.push(Blk::new("banner-danger", &ti, &bo));
                }
            }
        }
        out
    }
    fn buttons(&self) -> Vec<Act> {
        if self.result.lock().unwrap().is_some() {
            return vec![Act::new("close", t("common.close"), "primary", true)];
        }
        if self.running.lock().unwrap().is_some() {
            return vec![
                Act::new("stop", t("transfer.cancel_transfer"), "danger", true),
                Act::new("close", t("common.close"), "", true),
            ];
        }
        let g = self.t.lock().unwrap();
        vec![
            Act::new("cancel", t("common.cancel"), "", true),
            Act::new("start", g.start_label(), "primary", g.ready()),
        ]
    }
    fn check(&mut self, id: &str, on: bool) {
        let mut g = self.t.lock().unwrap();
        match id {
            "mode" => g.set_mode(if on { Mode::Move } else { Mode::Copy }),
            "backup" => g.set_backup(on),
            "risk" => g.set_risk(on),
            _ => {
                if let Some(f) = id.strip_prefix("w:") {
                    g.toggle_world(f, on);
                } else if let Some(t_) = id.strip_prefix("t:") {
                    g.pick_target(t_, on);
                } else if let Some(c) = id.strip_prefix("c:") {
                    g.set_conflict(match c {
                        "replace" => Conflict::Replace,
                        "skip" => Conflict::Skip,
                        _ => Conflict::Rename,
                    });
                }
            }
        }
        drop(g);
        if !matches!(id, "backup" | "risk") && !id.starts_with("c:") {
            let _ = self.tx.send(TransferCmd::Replan);
        }
    }
    fn press(&mut self, id: &str) -> bool {
        match id {
            "start" => {
                if !self.t.lock().unwrap().ready() {
                    return false; // the gate (a blocked plan, an unconfirmed risk)
                }
                let _ = self.tx.send(TransferCmd::Start);
                false
            }
            "stop" => {
                let _ = self.tx.send(TransferCmd::Cancel);
                false
            }
            _ => {
                let _ = self.tx.send(TransferCmd::Close);
                true
            }
        }
    }
    fn dismissed(&mut self) {
        let _ = self.tx.send(TransferCmd::Close);
    }
}

/// The result of a run as blocks (the sheet swaps its body for these).
pub fn transfer_result_blocks(o: &Outcome) -> Vec<Blk> {
    match o {
        Outcome::Failed(m) => vec![Blk::new("banner-danger", "", m)],
        Outcome::Done(v, _) => {
            let mut out = vec![Blk::new("text", "", &v.summary)];
            out.extend(v.done.iter().map(|l| Blk::new("dim", "", l)));
            if let Some(n) = &v.skipped_note {
                out.push(Blk::new("dim", "", n));
                out.extend(v.skipped.iter().map(|l| Blk::new("dim", "", l)));
            }
            if let Some((ti, bo)) = &v.failed {
                out.push(Blk::new("banner-danger", ti, bo));
            }
            out
        }
    }
}

#[cfg(test)]
mod transfer_tests {
    use super::*;
    use crate::pages::port::testkit::*;
    use serde_json::json;
    use std::sync::mpsc::channel;

    #[test]
    fn the_sheet_gates_start_and_replans_on_every_change() {
        crate::i18n::set_locale("en");
        let (api, ui) = (FakeApi::new(), FakeUi::default());
        api.ok("list_instances", json!({"instances":[{"id":"i1","name":"Alpha","mc_version":"1.21","loader":"fabric"},{"id":"i2","name":"Beta","mc_version":"1.20","loader":""}]}));
        let t0 = Transfer::open(
            &api,
            &ui,
            &json!({"id":"i1","name":"Alpha"}),
            &[json!({"folder":"a","title":"A"})],
            &[],
            &[],
            Mode::Copy,
        )
        .unwrap();
        let t_ = Arc::new(Mutex::new(t0));
        let (tx, rx) = channel();
        let mut f = TransferForm::new(t_.clone(), tx);
        assert!(
            !f.buttons()
                .iter()
                .find(|b| b.id == "start")
                .unwrap()
                .enabled
        );
        f.check("w:a", true);
        f.check("t:i2", true);
        assert_eq!(
            (rx.try_recv().unwrap(), rx.try_recv().unwrap()),
            (TransferCmd::Replan, TransferCmd::Replan)
        );
        assert!(!f.press("start"), "no plan yet");
        assert!(rx.try_recv().is_err());
        let tok = t_.lock().unwrap().plan_request().unwrap().0;
        t_.lock().unwrap().apply_plan(tok, Ok(json!({"worlds":[{"folder":"a"}],"targets":[{"id":"i2","worlds":{"a":{"flags":[{"code":"newer","level":"red"}],"conflict":false,"worst":"red"}},"blocked":[],"need":1,"free":9,"enough":true}],"blocked":[],"total":10})));
        assert!(
            !f.buttons()
                .iter()
                .find(|b| b.id == "start")
                .unwrap()
                .enabled,
            "a world from a newer version needs the box"
        );
        assert!(f.blocks().iter().any(|b| b.id == "risk"));
        f.check("risk", true);
        assert!(
            f.buttons()
                .iter()
                .find(|b| b.id == "start")
                .unwrap()
                .enabled
        );
        f.press("start");
        assert_eq!(rx.try_recv().unwrap(), TransferCmd::Start);
    }
}
