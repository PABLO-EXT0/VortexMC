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
    /// text | dim | warn | mono | heading | kv | banner-<kind> | item | check | input | type | select | link | progress
    pub kind: &'static str,
    pub title: String,
    pub text: String,
    pub checked: bool,
    pub enabled: bool,
    pub id: String,
    pub value: f32,
    /// The current value of an input.
    pub initial: String,
}

impl Blk {
    pub fn new(kind: &'static str, title: &str, text: &str) -> Self {
        Self { kind, title: title.into(), text: text.into(), enabled: true, ..Self::default() }
    }
    pub fn id(mut self, id: &str) -> Self {
        self.id = id.into();
        self
    }
    pub fn initial(mut self, v: &str) -> Self {
        self.initial = v.into();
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
        Self { id: id.into(), label, icon: "", kind, enabled }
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
}

// ---- Ask ----

pub struct AskForm {
    ask: Ask,
    selected: usize,
    typed: String,
    tx: Option<Sender<Reply>>,
}

impl AskForm {
    pub fn new(ask: Ask, tx: Sender<Reply>) -> Self {
        Self { ask, selected: 0, typed: String::new(), tx: Some(tx) }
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
                Block::Text { text, dim, warn } => out.push(Blk::new(if *warn { "warn" } else if *dim { "dim" } else { "text" }, "", text)),
                Block::Banner { kind, title, body } => out.push(Blk::new(banner_kind(*kind), title.as_deref().unwrap_or(""), body)),
                Block::List { label, items } => {
                    out.push(Blk::new("heading", "", label));
                    out.extend(items.iter().map(|i| {
                        Blk::new("item", &i.title, &[i.sub.clone(), i.notes.join(" · ")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · "))
                    }));
                }
                Block::Select { label, .. } => out.push(Blk::new("select", label, "")),
                Block::TypeToConfirm { label, word } => out.push(Blk::new("type", label, word)),
            }
        }
        out
    }
    fn buttons(&self) -> Vec<Act> {
        let wake = self.word().is_none_or(|w| self.typed.trim() == w);
        let mut v = vec![Act::new("cancel", if self.ask.has_confirm { t("common.cancel") } else { t("common.close") }, "", true)];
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
                wake || b.id != "confirm",
            )
        }));
        v
    }
    fn options(&self) -> Vec<String> {
        self.ask.blocks.iter().find_map(|b| if let Block::Select { options, .. } = b { Some(options.clone()) } else { None }).unwrap_or_default()
    }
    fn selected(&self) -> usize {
        self.selected
    }
    fn typed(&self) -> String {
        self.typed.clone()
    }
    fn text(&mut self, _id: &str, text: &str) {
        self.typed = text.into();
    }
    fn select(&mut self, i: usize) {
        self.selected = i;
    }
    fn press(&mut self, id: &str) -> bool {
        if id == "cancel" {
            self.answer(Reply::default());
            return true;
        }
        if id == "confirm" && self.word().is_some_and(|w| self.typed.trim() != w) {
            return false; // the button is asleep; a stray press does nothing
        }
        let r = Reply { button: Some(id.into()), selected: self.selected, text: self.typed.clone() };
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
        Self { instance: form.is_instance(), form, tx: Some(tx) }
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
        Block::Banner { kind, title, body } => Some(Blk::new(banner_kind(*kind), title.as_deref().unwrap_or(""), body)),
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
            out.push(Blk::new("item", &x.title, &x.reason));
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
        out.push(Blk::new("input", label, placeholder).id("version").initial(&form.version));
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
            Act::new("confirm", if self.instance { t("packreview.import") } else { t("common.install") }, "primary", v),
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
}

impl WizardForm {
    pub fn new(w: Arc<Mutex<Wizard>>, tx: Sender<WizardCmd>) -> Self {
        Self { w, tx }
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
        let w = self.w.lock().unwrap();
        let mut out = vec![];
        if let Some(n) = w.screen.step() {
            let names = super::import::steps();
            out.push(Blk::new("heading", &t_step(n), &names.iter().enumerate().map(|(i, s)| format!("{}{}", if i + 1 == n { "● " } else if i + 1 < n { "✓ " } else { "" }, s)).collect::<Vec<_>>().join("  ›  ")));
        }
        match &w.screen {
            Screen::Loading => out.push(Blk::new("dim", "", "…")),
            Screen::Sources(groups) => {
                out.push(Blk::new("dim", "", &t("import.sources_intro")));
                for g in groups {
                    out.push(Blk::new("heading", "", &format!("{} ({})", g.launcher, g.rows.len())));
                    for r in &g.rows {
                        let mut b = Blk::new("link", &r.name, &[r.line.clone(), r.path.clone()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("\n")).id(&r.id);
                        b.enabled = !r.disabled;
                        out.push(b);
                    }
                }
            }
            Screen::NoSources { title, body } => {
                out.push(Blk::new("heading", "", title));
                out.push(Blk::new("dim", "", body));
            }
            Screen::Banner { danger, title, body, .. } => out.push(Blk::new(if *danger { "banner-danger" } else { "banner-info" }, title, body)),
            Screen::Preview(p) => {
                out.push(Blk::new("heading", "", &p.name));
                if let Some(b) = &p.blocked {
                    out.push(Blk::new("banner-danger", &t("import.cannot_import"), b));
                }
                out.push(Blk::new("heading", "", &t("import.what_to_bring")));
                for r in &p.rows {
                    out.push(Blk::new("check", &format!("{}  ·  {}", r.label, r.facts), "").id(&format!("cat:{}", r.id)).checked(r.on));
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
                    out.extend(import_extras(&w));
                }
            }
            Screen::Progress { name, task } => {
                out.push(Blk::new("heading", "", name));
                let mut p = Blk::new("progress", &t("import.progress"), &t("import.copying")).id(task);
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
    fn buttons(&self) -> Vec<Act> {
        let w = self.w.lock().unwrap();
        match &w.screen {
            Screen::Loading => vec![],
            Screen::Sources(_) | Screen::NoSources { .. } => vec![
                btn("zip", t("import.import_a_zip"), "ghost", true),
                btn("folder", t("import.choose_a_folder"), if matches!(w.screen, Screen::NoSources { .. }) { "primary" } else { "" }, true),
            ],
            Screen::Banner { back, .. } => vec![match back {
                Back::Sources => btn("sources", t("common.back"), "", true),
                Back::Review => btn("review", t("common.back"), "", true),
                Back::TryAgain => btn("again", t("common.try_again"), "", true),
            }],
            Screen::Preview(p) => vec![btn("back", t("common.back"), "", true), btn("continue", t("common.continue"), "primary", p.ready)],
            Screen::Review => vec![
                btn("back", t("common.back"), "", true),
                btn("install", t("packreview.import"), "primary", w.form.as_ref().is_some_and(|f| f.valid())),
            ],
            Screen::Progress { .. } => vec![btn("cancel", t("common.cancel"), "", true)],
            Screen::Done { .. } => vec![btn("again", t("import.import_another"), "", true), btn("done", t("import.done"), "primary", true)],
        }
    }
    fn check(&mut self, id: &str, on: bool) {
        let mut w = self.w.lock().unwrap();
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
    fn text(&mut self, id: &str, text: &str) {
        let mut w = self.w.lock().unwrap();
        if let Some(f) = w.form.as_mut() {
            review_text(f, id, text);
        }
    }
    fn link(&mut self, id: &str) {
        let _ = self.tx.send(WizardCmd::Pick(id.into()));
    }
    fn press(&mut self, id: &str) -> bool {
        let cmd = match id {
            "folder" => WizardCmd::PickFolder,
            "zip" => WizardCmd::FromZip,
            "continue" => WizardCmd::Continue,
            "back" => WizardCmd::Back,
            "install" => {
                if self.w.lock().unwrap().options().is_none() {
                    return false; // the gate
                }
                WizardCmd::Install
            }
            "cancel" => WizardCmd::Cancel,
            "again" | "sources" => WizardCmd::TryAgain,
            "review" => WizardCmd::Continue,
            "done" => WizardCmd::Done,
            _ => return false,
        };
        let close = matches!(cmd, WizardCmd::Done | WizardCmd::FromZip);
        let _ = self.tx.send(cmd);
        close
    }
    fn dismissed(&mut self) {
        let _ = self.tx.send(WizardCmd::Done);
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
    out.push(Blk::new("kv", &t("packreview.loader"), &format!("{} {}", l.choice.loader, l.choice.build)));
    out.push(Blk::new("heading", "", &t("import.copy_or_move")));
    out.push(Blk::new("dim", "", &t("import.copy_note")));
    out.push(Blk::new("check", &t("import.move_instead"), "").id("move").checked(w.extra.move_));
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
            blocks: vec![Block::TypeToConfirm { label: "Type Alpha".into(), word: "Alpha".into() }],
            buttons: vec![Button::new("confirm", "Delete".into(), ButtonKind::Danger)],
            has_confirm: true,
        }
    }

    #[test]
    fn the_typed_word_wakes_the_confirm_button_and_a_stray_press_does_nothing() {
        crate::i18n::set_locale("en");
        let (tx, rx) = channel();
        let mut f = AskForm::new(typed_ask(), tx);
        assert!(!f.buttons().iter().find(|b| b.id == "confirm").unwrap().enabled);
        assert!(f.buttons().iter().find(|b| b.id == "cancel").unwrap().enabled);
        assert!(!f.press("confirm"), "asleep");
        assert!(rx.try_recv().is_err());
        f.text("type", " Alpha ");
        assert!(f.buttons().iter().find(|b| b.id == "confirm").unwrap().enabled);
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
        let mut f = AskForm::new(Ask { title: "x".into(), blocks: vec![Block::Select { label: "W".into(), options: vec!["a".into(), "b".into()] }], buttons: vec![Button::new("confirm", "Go".into(), ButtonKind::Primary)], has_confirm: true }, tx);
        assert_eq!(f.options(), ["a", "b"]);
        f.select(1);
        assert!(f.press("confirm"));
        assert_eq!(rx.recv().unwrap().selected, 1);
    }

    #[test]
    fn the_review_dialog_will_not_send_options_until_the_gate_is_open() {
        crate::i18n::set_locale("en");
        let r = sample(json!({"skipped":[{"title":"x","reason":"y","page":""}],"program_count":1,"programs":["a.sh"],"needs_version":true}));
        let (tx, rx) = channel();
        let mut d = ReviewDialog::new(&r, tx);
        assert!(!d.buttons()[1].enabled);
        assert!(!d.press("confirm") && rx.try_recv().is_err());
        d.check("ok_skipped", true);
        d.check("ok_programs", true);
        assert!(!d.press("confirm"), "the Minecraft version is still missing");
        d.text("version", "1.21.1");
        assert!(d.buttons()[1].enabled);
        assert!(d.press("confirm"));
        let a = rx.recv().unwrap().unwrap();
        assert_eq!((a["accept_skipped"].clone(), a["accept_programs"].clone()), (json!(true), json!(true)));
        let ids: Vec<String> = d.blocks().iter().map(|b| b.id.clone()).filter(|i| !i.is_empty()).collect();
        assert!(ids.contains(&"ok_skipped".to_string()) && ids.contains(&"opt:mods/lumen.jar".to_string()));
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
        assert!(!f.buttons().iter().find(|b| b.id == "install").unwrap().enabled);
        assert!(!f.press("install") && rx.try_recv().is_err());
        f.check("ok_programs", true);
        assert!(f.buttons().iter().find(|b| b.id == "install").unwrap().enabled);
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
        let before: Vec<_> = f.blocks().iter().filter(|b| b.kind == "dim").map(|b| b.title.clone() + &b.text).collect();
        f.check("cat:saves", true);
        let after: Vec<_> = f.blocks().iter().filter(|b| b.kind == "dim").map(|b| b.title.clone() + &b.text).collect();
        assert_ne!(before, after);
        f.check("cat:mods", false);
        f.check("cat:saves", false);
        assert!(!f.buttons().iter().find(|b| b.id == "continue").unwrap().enabled, "nothing chosen");
    }
}
