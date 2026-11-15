//! components/wizard/*.js: the first-run setup as a state machine. The step is saved after every move, so closing the app
//! mid-way resumes where it stopped; skipping or finishing saves "done" and the setup never opens by itself again
//! (Settings > Setup runs it again). Esc is the same as Skip setup. A step describes its footer; the window draws it.

use crate::bridge::ApiError;
use crate::i18n::{t, t_count, t_with};
use serde_json::{json, Map, Value};

/// The footer a step asks for: Back (unless the first step), an optional extra control, the primary button.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Footer {
    pub back: bool,
    pub primary: Option<Primary>,
    /// Extra button label (the instance step's "Skip for now", the done step's "Open <name>") and what it does.
    pub extra: Option<(String, Action)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Primary {
    pub label: String,
    pub icon: Option<&'static str>,
    pub disabled: bool,
    pub busy: bool,
    pub action: Action,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Next,
    CreateProfile,
    CreateInstance,
    /// Finish the setup, then go to this route (`/` or `/instance?id=...`).
    Finish(String),
    RestartNow,
    ImportInstances,
}

pub const NAME_RE_MIN: usize = 3;
pub const NAME_RE_MAX: usize = 16;
/// `/^[A-Za-z0-9_]{3,16}$/`
pub fn player_name_ok(s: &str) -> bool {
    (NAME_RE_MIN..=NAME_RE_MAX).contains(&s.chars().count())
        && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

pub fn welcome_points() -> [(&'static str, String, String); 3] {
    [
        (
            "box",
            t("wizard_welcome.instances_that_stay_apart"),
            t("wizard_welcome.every_instance_has_its_own_version"),
        ),
        (
            "shield-check",
            t("wizard_welcome.checked_before_you_play"),
            t("wizard_welcome.vortexmc_looks_for_broken_mods_and"),
        ),
        (
            "zap",
            t("wizard_welcome.horizon_included"),
            t("wizard_welcome.vanilla_fabric_quilt_forge_neoforge_and"),
        ),
    ]
}

#[derive(Debug, Clone, PartialEq)]
pub enum Close {
    /// Skipped: toast "Setup skipped...", `onFinished(null)`.
    Skipped,
    /// Finished: go to the route (default `/`).
    Finished(String),
}

pub struct Wizard {
    pub order: Vec<String>,
    pub step: String,
    pub closing: bool,
    /// The instance made in this run (what the steps tell each other).
    pub made: Option<Value>,
}

impl Wizard {
    /// `onboarding` is `api.get_onboarding()`: `{steps: [...], step}`; an unknown saved step starts at welcome.
    pub fn new(onboarding: &Value) -> Self {
        let order: Vec<String> = onboarding["steps"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|s| s.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();
        let saved = onboarding["step"].as_str().unwrap_or("");
        let step = if order.iter().any(|s| s == saved) {
            saved.to_string()
        } else {
            "welcome".into()
        };
        Self {
            order,
            step,
            closing: false,
            made: None,
        }
    }

    pub fn index(&self) -> usize {
        self.order.iter().position(|s| *s == self.step).unwrap_or(0)
    }
    pub fn dialog_label(&self) -> String {
        t("wizard_index.set_up_vortexmc")
    }
    /// The dots' accessible name (the JS says `Step n of m` in English only).
    pub fn progress_label(&self) -> String {
        format!("Step {} of {}", self.index() + 1, self.order.len())
    }
    /// (past, now) per dot.
    pub fn dots(&self) -> Vec<&'static str> {
        let at = self.index();
        (0..self.order.len())
            .map(|i| {
                if i < at {
                    "past"
                } else if i == at {
                    "now"
                } else {
                    ""
                }
            })
            .collect()
    }

    /// Move to another step; the call that saves it. None when there is nowhere to go or the dialog is closing.
    pub fn go(&mut self, to: Option<String>) -> Option<(&'static str, Vec<Value>)> {
        let to = to?;
        if self.closing || !self.order.contains(&to) {
            return None;
        }
        self.step = to.clone();
        Some(("set_onboarding_step", vec![json!(to)]))
    }
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> Option<(&'static str, Vec<Value>)> {
        let to = self.order.get(self.index() + 1).cloned();
        self.go(to)
    }
    pub fn back(&mut self) -> Option<(&'static str, Vec<Value>)> {
        let to = self
            .index()
            .checked_sub(1)
            .and_then(|i| self.order.get(i))
            .cloned();
        self.go(to)
    }

    /// Skip setup (and Esc): `finish_onboarding(true)`; a failure keeps the dialog open with the backend's words.
    pub fn skip_call(&self) -> (&'static str, Vec<Value>) {
        ("finish_onboarding", vec![json!(true)])
    }
    pub fn finish_call(&self) -> (&'static str, Vec<Value>) {
        ("finish_onboarding", vec![json!(false)])
    }
    pub fn skipped(&mut self) -> (Close, String) {
        self.closing = true;
        (
            Close::Skipped,
            t("wizard_index.setup_skipped_you_can_run_it"),
        )
    }
    pub fn finished(&mut self, target: &str) -> Close {
        self.closing = true;
        Close::Finished(if target.is_empty() {
            "/".into()
        } else {
            target.into()
        })
    }

    /// The footer of the current step in its first state.
    pub fn footer(&self) -> Footer {
        let first = self.index() == 0;
        let next = |label: String| {
            Some(Primary {
                label,
                icon: None,
                disabled: false,
                busy: false,
                action: Action::Next,
            })
        };
        match self.step.as_str() {
            "welcome" => Footer {
                back: false,
                primary: next(t("wizard_welcome.get_started")),
                extra: None,
            },
            "look" => Footer {
                back: !first,
                primary: next(t("common.continue")),
                extra: None,
            },
            "folder" => Footer {
                back: !first,
                primary: next(t("wizard_folder.use_this_folder")),
                extra: None,
            },
            "profile" => Footer {
                back: !first,
                primary: next(t("common.continue")),
                extra: None,
            }, // an existing profile; the form says Create profile
            "import" => Footer {
                back: !first,
                primary: next(t("common.continue")),
                extra: None,
            },
            "instance" => Footer {
                back: !first,
                primary: None,
                extra: None,
            },
            "done" => Footer {
                back: !first,
                primary: Some(Primary {
                    label: t("wizard_done.open_home"),
                    icon: None,
                    disabled: false,
                    busy: false,
                    action: Action::Finish("/".into()),
                }),
                extra: self.made.as_ref().map(|m| {
                    (
                        t_with(
                            "common.open_name",
                            &[("name", m["name"].as_str().unwrap_or(""))],
                        ),
                        Action::Finish(format!(
                            "/instance?id={}",
                            super::accounts::encode_component(m["id"].as_str().unwrap_or(""))
                        )),
                    )
                }),
            },
            _ => Footer::default(),
        }
    }
}

// ---- look.js ------------------------------------------------------------------------------------------------------

pub const ACCENTS: [&str; 8] = [
    "#f7a830", "#7c8cff", "#c58bff", "#ff7eb6", "#ff6b6b", "#ffc552", "#7fd18a", "#4fd0d8",
];

/// The six base theme cards (id, name); picking one commits `{theme, theme_id, colors: {}, surface_style: 'auto', preset_id: ''}`.
pub fn theme_cards() -> Vec<(&'static str, String)> {
    crate::presets::BASES
        .iter()
        .map(|(id, name)| {
            (
                *id,
                if name.contains('.') {
                    t(name)
                } else {
                    (*name).to_string()
                },
            )
        })
        .collect()
}
pub fn theme_patch(id: &str) -> Map<String, Value> {
    let mut m = Map::new();
    m.insert("theme".into(), json!(id));
    m.insert("theme_id".into(), json!(id));
    m.insert("colors".into(), json!({}));
    m.insert("surface_style".into(), json!("auto"));
    m.insert("preset_id".into(), json!(""));
    m
}
pub fn accent_patch(hex: &str) -> Map<String, Value> {
    let mut m = Map::new();
    m.insert("accent".into(), json!(hex));
    m.insert("preset_id".into(), json!(""));
    m
}
/// settings/theme.js HEX: `#?` and six hex digits; the value is stored lower-cased with `#`.
pub fn parse_accent(input: &str) -> Option<String> {
    let s = input.trim();
    let s = s.strip_prefix('#').unwrap_or(s);
    (s.len() == 6 && s.chars().all(|c| c.is_ascii_hexdigit()))
        .then(|| format!("#{}", s.to_lowercase()))
}

// ---- profile.js ---------------------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub enum ProfileStep {
    /// An account exists: show it (name) and continue.
    Have {
        name: String,
    },
    Form,
}
pub fn profile_step(accounts: &Value) -> ProfileStep {
    let list = accounts["accounts"].as_array().cloned().unwrap_or_default();
    match super::accounts::active_account(accounts)
        .cloned()
        .or_else(|| list.first().cloned())
    {
        Some(a) => ProfileStep::Have {
            name: a["name"].as_str().unwrap_or("").into(),
        },
        None => ProfileStep::Form,
    }
}
pub fn profile_hint() -> &'static str {
    "3 to 16 letters, digits or underscores." // the JS hint is English-only text
}
/// Submit: the error for a bad name, else the call.
pub fn profile_submit(input: &str) -> Result<(&'static str, Vec<Value>), String> {
    let v = input.trim();
    if !player_name_ok(v) {
        return Err(t("wizard_profile.use_3_to_16_letters_digits"));
    }
    Ok(("add_offline_account", vec![json!(v)]))
}

// ---- instance.js --------------------------------------------------------------------------------------------------

pub const INSTANCE_TYPES: [&str; 4] = ["vanilla", "modded", "fast", "horizon"];
pub fn instance_type_cards() -> Vec<(&'static str, &'static str, String, String)> {
    vec![
        (
            "vanilla",
            "box",
            t("wizard_instance.vanilla"),
            t("wizard_instance.plain_minecraft_latest_release"),
        ),
        (
            "modded",
            "puzzle",
            t("wizard_instance.modded"),
            t("wizard_instance.fabric_ready_for_mods_from_discover"),
        ),
        (
            "fast",
            "cpu",
            t("wizard_instance.fast"),
            t("wizard_instance.fabric_with_performance_mods_and_tuned"),
        ),
        (
            "horizon",
            "zap",
            t("common.horizon"),
            t("wizard_instance.the_native_rust_version_of_minecraft"),
        ),
    ]
}

/// The Minecraft version of a new instance: the latest release (vanilla), or for Fabric the newest release it supports.
pub fn pick_version(kind: &str, versions: &Value, fabric_games: &Value) -> Result<String, String> {
    if kind == "vanilla" {
        return versions["latest"]["release"]
            .as_str()
            .map(String::from)
            .ok_or_else(|| "No release version is listed yet.".into());
    }
    let games: Vec<&str> = fabric_games["versions"]
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    versions["versions"]
        .as_array()
        .and_then(|l| {
            l.iter()
                .filter(|v| v["type"] == "release")
                .find(|v| v["id"].as_str().is_some_and(|id| games.contains(&id)))
        })
        .and_then(|v| v["id"].as_str().map(String::from))
        .ok_or_else(|| "Fabric does not list a Minecraft release yet.".into())
}

/// The calls of "Create instance" in order: `list_versions(false)` (and `list_loader_games('fabric', false)` for the
/// modded kinds), then the creation.
pub fn create_call(kind: &str, name: &str, mc: &str) -> (&'static str, Vec<Value>) {
    let name = name.trim();
    match kind {
        "horizon" => (
            "create_instance",
            vec![json!({"type": "horizon", "name": name})],
        ),
        "fast" => (
            "create_fast_instance",
            vec![json!({"name": name, "mc_version": mc})],
        ),
        "modded" => (
            "create_instance",
            vec![json!({"name": name, "mc_version": mc, "loader": "fabric", "loader_version": ""})],
        ),
        _ => (
            "create_instance",
            vec![json!({"name": name, "mc_version": mc, "loader": "", "loader_version": ""})],
        ),
    }
}
/// `create_fast_instance` answers `{instance}`; the others the instance itself.
pub fn made_instance(kind: &str, answer: &Value) -> Value {
    if kind == "fast" {
        answer["instance"].clone()
    } else {
        answer.clone()
    }
}
pub fn creating_footer(busy: bool) -> Footer {
    Footer {
        back: true,
        primary: Some(Primary {
            label: if busy {
                t("wizard_instance.creating")
            } else {
                t("wizard_instance.create_instance")
            },
            icon: None,
            disabled: busy,
            busy,
            action: Action::CreateInstance,
        }),
        extra: Some((t("wizard_instance.skip_for_now"), Action::Next)),
    }
}
pub fn create_error(e: &ApiError) -> (String, String) {
    (
        t("wizard_instance.could_not_create_the_instance"),
        e.message.clone(),
    )
}

#[derive(Debug, Clone, PartialEq)]
pub enum InstanceStep {
    /// An instance exists already (made in this run or earlier): show it and Continue.
    Done {
        name: String,
        text: String,
    },
    Form,
}
pub fn instance_step(made: Option<&Value>, instances: &[Value]) -> InstanceStep {
    match made.or_else(|| instances.first()) {
        Some(i) if made.is_some() || !instances.is_empty() => InstanceStep::Done {
            name: i["name"].as_str().unwrap_or("").into(),
            text: if instances.len() > 1 {
                t_count("wizard.more_instances", instances.len() as i64 - 1, &[])
            } else {
                t("wizard_instance.ready_on_the_instances_page")
            },
        },
        _ => InstanceStep::Form,
    }
}

// ---- import.js ----------------------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub enum ImportStep {
    Found { title: String, launchers: String },
    Nothing(String),
    Failed { title: String, body: String },
}
pub fn import_step(answer: &Result<Value, ApiError>) -> ImportStep {
    match answer {
        Err(e) => ImportStep::Failed {
            title: t("wizard_import.could_not_look"),
            body: e.message.clone(),
        },
        Ok(v) => {
            let usable: Vec<&Value> = v["sources"]
                .as_array()
                .map(|l| {
                    l.iter()
                        .filter(|s| s["problem"].is_null() || s["problem"] == "")
                        .collect()
                })
                .unwrap_or_default();
            if usable.is_empty() {
                return ImportStep::Nothing(t("wizard_import.nothing_found"));
            }
            let mut names: Vec<&str> = vec![];
            for s in &usable {
                let l = s["launcher"].as_str().unwrap_or("");
                if !names.contains(&l) {
                    names.push(l);
                }
            }
            ImportStep::Found {
                title: t_count("wizard_import.found", usable.len() as i64, &[]),
                launchers: names.join(", "),
            }
        }
    }
}

// ---- folder.js (the data-folder panel, shared with Settings) -----------------------------------------------------------

/// The footer under the folder panel: with a new folder chosen the only way forward is a restart (everything made after
/// this point would land in the old one), and the setup comes back on the next step (`set_onboarding_step('profile')`).
pub fn folder_footer(view: &Value, first: bool) -> Footer {
    let pending = view["pending"].as_str().is_some_and(|p| !p.is_empty());
    Footer {
        back: !first,
        primary: Some(if pending {
            Primary {
                label: t("wizard_folder.restart_now"),
                icon: Some("refresh-cw"),
                disabled: false,
                busy: false,
                action: Action::RestartNow,
            }
        } else {
            Primary {
                label: t("wizard_folder.use_this_folder"),
                icon: None,
                disabled: false,
                busy: false,
                action: Action::Next,
            }
        }),
        extra: None,
    }
}
pub fn folder_restart_calls() -> [(&'static str, Vec<Value>); 2] {
    [
        ("set_onboarding_step", vec![json!("profile")]),
        ("restart_app", vec![]),
    ]
}

// ---- done.js ------------------------------------------------------------------------------------------------------

/// The summary rows: (label, value). The data folder is filled in when `get_data_folder` answers (`...` meanwhile).
pub fn done_rows(
    look_name: Option<&str>,
    account: Option<&Value>,
    instance: Option<&Value>,
    folder: Option<&Result<Value, ApiError>>,
) -> Vec<(String, String)> {
    vec![
        (
            t("wizard_done.look"),
            look_name
                .map(String::from)
                .unwrap_or_else(|| t("wizard_done.custom")),
        ),
        (
            t("common.player"),
            account
                .and_then(|a| a["name"].as_str())
                .map(String::from)
                .unwrap_or_else(|| t("wizard_done.none_yet_add_one_on_the")),
        ),
        (
            t("common.instance"),
            instance
                .and_then(|a| a["name"].as_str())
                .map(String::from)
                .unwrap_or_else(|| t("wizard_done.none_yet")),
        ),
        (
            t("common.data_folder"),
            match folder {
                None => "...".into(),
                Some(Ok(v)) => v["path"].as_str().unwrap_or("").into(),
                Some(Err(_)) => t("wizard_done.unknown"),
            },
        ),
    ]
}

/// Whether the wizard opens at start: a first run, or a setup left half-done (`get_onboarding().show`).
pub fn should_open(onboarding: &Result<Value, ApiError>) -> bool {
    onboarding
        .as_ref()
        .is_ok_and(|o| o["show"].as_bool() == Some(true))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ob(step: &str) -> Value {
        json!({"steps": ["welcome", "look", "folder", "profile", "import", "instance", "done"], "step": step})
    }

    #[test]
    fn steps_resume_and_save_after_every_move() {
        let mut w = Wizard::new(&ob("profile"));
        assert_eq!((w.step.as_str(), w.index()), ("profile", 3));
        assert_eq!(Wizard::new(&ob("nonsense")).step, "welcome");
        assert_eq!(
            w.next(),
            Some(("set_onboarding_step", vec![json!("import")]))
        );
        assert_eq!(w.step, "import");
        assert_eq!(
            w.back(),
            Some(("set_onboarding_step", vec![json!("profile")]))
        );
        let mut first = Wizard::new(&ob("welcome"));
        assert_eq!(first.back(), None);
        assert!(!first.footer().back);
        let mut last = Wizard::new(&ob("done"));
        assert_eq!(last.next(), None);
        assert_eq!(w.dots(), ["past", "past", "past", "now", "", "", ""]);
        assert_eq!(w.progress_label(), "Step 4 of 7");
        w.closing = true;
        assert_eq!(w.next(), None, "nothing moves while closing");
    }

    #[test]
    fn skip_finish_and_close() {
        let mut w = Wizard::new(&ob("look"));
        assert_eq!(w.skip_call(), ("finish_onboarding", vec![json!(true)]));
        assert_eq!(w.finish_call(), ("finish_onboarding", vec![json!(false)]));
        let (c, toast) = w.skipped();
        assert_eq!(
            (c, toast.as_str()),
            (
                Close::Skipped,
                "Setup skipped. You can run it again in Settings."
            )
        );
        let mut w = Wizard::new(&ob("done"));
        assert_eq!(w.finished(""), Close::Finished("/".into()));
        assert_eq!(
            Wizard::new(&ob("done")).finished("/instance?id=a"),
            Close::Finished("/instance?id=a".into())
        );
    }

    #[test]
    fn footers_per_step() {
        let f = |s: &str| Wizard::new(&ob(s)).footer();
        assert_eq!(f("welcome").primary.unwrap().label, "Get started");
        assert_eq!(f("look").primary.unwrap().label, "Continue");
        assert_eq!(f("folder").primary.unwrap().label, "Use this folder");
        assert!(f("instance").primary.is_none());
        let mut w = Wizard::new(&ob("done"));
        assert_eq!(w.footer().extra, None);
        w.made = Some(json!({"id": "a b", "name": "Alpha"}));
        let fo = w.footer();
        assert_eq!(fo.primary.unwrap().action, Action::Finish("/".into()));
        assert_eq!(
            fo.extra,
            Some((
                "Open Alpha".into(),
                Action::Finish("/instance?id=a%20b".into())
            ))
        );
    }

    #[test]
    fn look_step_commits_the_same_patches_as_settings() {
        assert_eq!(theme_cards().len(), 6);
        assert_eq!(theme_cards()[2], ("amoled", "AMOLED".to_string()));
        let p = theme_patch("glass-dark");
        assert_eq!(
            (
                p["theme"].clone(),
                p["theme_id"].clone(),
                p["colors"].clone(),
                p["surface_style"].clone(),
                p["preset_id"].clone()
            ),
            (
                json!("glass-dark"),
                json!("glass-dark"),
                json!({}),
                json!("auto"),
                json!("")
            )
        );
        assert_eq!(accent_patch("#7c8cff")["preset_id"], "");
        assert_eq!(parse_accent("  #7C8CFF "), Some("#7c8cff".into()));
        assert_eq!(parse_accent("7c8cff"), Some("#7c8cff".into()));
        assert_eq!(parse_accent("#12345"), None);
        assert_eq!(parse_accent("#12345g"), None);
        assert_eq!(ACCENTS.len(), 8);
    }

    #[test]
    fn profile_step_rules() {
        assert_eq!(
            profile_step(&json!({"accounts": [], "active": null})),
            ProfileStep::Form
        );
        assert_eq!(
            profile_step(&json!({"accounts": [{"id": "a", "name": "A"}], "active": null})),
            ProfileStep::Have { name: "A".into() }
        );
        assert_eq!(
            profile_submit("ab").unwrap_err(),
            "Use 3 to 16 letters, digits or underscores."
        );
        assert!(
            profile_submit("a-b-c").is_err() && profile_submit("a".repeat(17).as_str()).is_err()
        );
        assert_eq!(
            profile_submit("  Steve_1 ").unwrap(),
            ("add_offline_account", vec![json!("Steve_1")])
        );
        assert!(player_name_ok("abc") && !player_name_ok("ab c"));
    }

    #[test]
    fn instance_step_versions_and_calls() {
        let versions = json!({"latest": {"release": "1.21.4"}, "versions": [{"id": "1.22-pre", "type": "snapshot"}, {"id": "1.21.4", "type": "release"}, {"id": "1.21.3", "type": "release"}]});
        assert_eq!(
            pick_version("vanilla", &versions, &Value::Null).unwrap(),
            "1.21.4"
        );
        assert_eq!(
            pick_version("modded", &versions, &json!({"versions": ["1.21.3"]})).unwrap(),
            "1.21.3",
            "the newest release Fabric supports"
        );
        assert_eq!(
            pick_version("fast", &versions, &json!({"versions": []})).unwrap_err(),
            "Fabric does not list a Minecraft release yet."
        );
        assert_eq!(
            create_call("vanilla", " N ", "1.21.4"),
            (
                "create_instance",
                vec![
                    json!({"name": "N", "mc_version": "1.21.4", "loader": "", "loader_version": ""})
                ]
            )
        );
        assert_eq!(create_call("modded", "", "1.21.3").1[0]["loader"], "fabric");
        assert_eq!(create_call("fast", "", "1.21.3").0, "create_fast_instance");
        assert_eq!(
            create_call("horizon", "H", "").1,
            vec![json!({"type": "horizon", "name": "H"})]
        );
        assert_eq!(
            made_instance("fast", &json!({"instance": {"id": "x"}})),
            json!({"id": "x"})
        );
        assert_eq!(
            made_instance("vanilla", &json!({"id": "y"})),
            json!({"id": "y"})
        );
        assert_eq!(
            instance_type_cards()
                .iter()
                .map(|c| c.0)
                .collect::<Vec<_>>(),
            INSTANCE_TYPES
        );
        let f = creating_footer(true);
        assert!(f.primary.clone().unwrap().disabled && f.primary.unwrap().label == "Creating");
        assert_eq!(instance_step(None, &[]), InstanceStep::Form);
        assert_eq!(
            instance_step(None, &[json!({"name": "A"})]),
            InstanceStep::Done {
                name: "A".into(),
                text: "Ready on the Instances page".into()
            }
        );
        assert_eq!(
            instance_step(
                Some(&json!({"name": "M"})),
                &[
                    json!({"name": "M"}),
                    json!({"name": "B"}),
                    json!({"name": "C"})
                ]
            ),
            InstanceStep::Done {
                name: "M".into(),
                text: "and 2 more instances".into()
            }
        );
        assert_eq!(
            create_error(&ApiError {
                code: "x".into(),
                message: "Boom".into(),
                details: json!({})
            }),
            ("Could not create the instance".into(), "Boom".into())
        );
    }

    #[test]
    fn import_and_folder_steps() {
        let sources = json!({"sources": [{"launcher": "Prism", "problem": null}, {"launcher": "Prism"}, {"launcher": "MultiMC", "problem": "locked"}, {"launcher": "ATLauncher", "problem": ""}]});
        assert_eq!(
            import_step(&Ok(sources)),
            ImportStep::Found {
                title: "Found 3 instances".into(),
                launchers: "Prism, ATLauncher".into()
            }
        );
        assert_eq!(
            import_step(&Ok(json!({"sources": []}))),
            ImportStep::Nothing("No other launcher found. You can still choose a folder.".into())
        );
        assert!(matches!(
            import_step(&Err(ApiError {
                code: "x".into(),
                message: "m".into(),
                details: json!({})
            })),
            ImportStep::Failed { .. }
        ));
        let pending = folder_footer(&json!({"pending": "/new"}), false);
        assert_eq!(pending.primary.unwrap().action, Action::RestartNow);
        assert_eq!(
            folder_footer(&json!({"pending": null}), false)
                .primary
                .unwrap()
                .label,
            "Use this folder"
        );
        assert_eq!(
            folder_restart_calls()[0],
            ("set_onboarding_step", vec![json!("profile")])
        );
        assert_eq!(folder_restart_calls()[1].0, "restart_app");
    }

    #[test]
    fn done_rows_and_opening() {
        let r = done_rows(None, None, None, None);
        assert_eq!(r[0], ("Look".into(), "Custom".into()));
        assert_eq!(r[1].1, "None yet: add one on the Accounts page");
        assert_eq!(r[3].1, "...");
        let r = done_rows(
            Some("Dark"),
            Some(&json!({"name": "S"})),
            Some(&json!({"name": "I"})),
            Some(&Ok(json!({"path": "/data"}))),
        );
        assert_eq!(
            r.iter().map(|x| x.1.as_str()).collect::<Vec<_>>(),
            ["Dark", "S", "I", "/data"]
        );
        assert_eq!(
            done_rows(
                None,
                None,
                None,
                Some(&Err(ApiError {
                    code: "x".into(),
                    message: "m".into(),
                    details: json!({})
                }))
            )[3]
            .1,
            "Unknown"
        );
        assert!(should_open(&Ok(json!({"show": true}))));
        assert!(!should_open(&Ok(json!({"show": false}))));
        assert!(
            !should_open(&Err(ApiError {
                code: "x".into(),
                message: "m".into(),
                details: json!({})
            })),
            "a failed read just means no wizard"
        );
        assert_eq!(welcome_points().len(), 3);
    }
}
