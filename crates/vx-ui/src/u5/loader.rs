//! pages/instance/loader.js: the mod loader of one instance. Changing it happens in a drawer, because it is rare and it
//! rewrites the instance (config is backed up first, mods are not touched).

use super::{call, s, Call};
use crate::i18n::t;
use crate::kit::play::loader_name;
use serde_json::Value;

pub fn set_instance_loader(id: &str, loader: &str, build: &str) -> Call {
    call(
        "set_instance_loader",
        vec![id.into(), loader.into(), build.into()],
    )
}
pub fn get_instance(id: &str) -> Call {
    call("get_instance", vec![id.into()])
}

pub struct Card {
    pub title: String,
    pub line: String,
    pub dim: bool,
    pub button: String,
}

pub fn card(instance: &Value) -> Card {
    let l = s(instance, "loader");
    Card {
        title: t("common.mod_loader"),
        line: if l.is_empty() {
            t("instance_loader.no_loader_plain_minecraft")
        } else {
            format!("{} {}", loader_name(l), s(instance, "loader_version"))
        },
        dim: l.is_empty(),
        button: t(if l.is_empty() {
            "instance_content.choose_a_loader"
        } else {
            "instance_loader.change"
        }),
    }
}

/// The drawer: what is chosen, and when Apply is allowed.
pub struct Picker {
    pub loader: String,
    pub build: String,
    pub busy: bool,
    pub current_loader: String,
    pub current_build: String,
}

impl Picker {
    pub fn new(instance: &Value) -> Self {
        Self {
            loader: s(instance, "loader").into(),
            build: String::new(),
            busy: false,
            current_loader: s(instance, "loader").into(),
            current_build: s(instance, "loader_version").into(),
        }
    }
    /// Choosing a loader forgets the build until the build list answers.
    pub fn choose(&mut self, loader: &str) {
        self.loader = loader.into();
        self.build.clear();
    }
    pub fn builds_visible(&self) -> bool {
        !self.loader.is_empty()
    }
    /// The build the list should start on: the current one when the loader did not change.
    pub fn current_for_list(&self) -> &str {
        if self.loader == self.current_loader {
            &self.current_build
        } else {
            ""
        }
    }
    pub fn same(&self) -> bool {
        self.loader == self.current_loader
            && (self.loader.is_empty() || self.build == self.current_build)
    }
    pub fn apply_disabled(&self, running: bool) -> bool {
        self.busy || running || self.same() || (!self.loader.is_empty() && self.build.is_empty())
    }
    pub fn note(&self, running: bool) -> String {
        if running {
            t("instance_loader.stop_the_game_before_changing_the")
        } else {
            String::new()
        }
    }
    pub fn apply_call(&self, id: &str) -> Call {
        set_instance_loader(id, &self.loader, &self.build)
    }
}

pub fn drawer() -> (String, String, String, String, String) {
    (
        t("common.mod_loader"),
        t("instance_loader.switching_text"),
        t("instance_loader.apply"),
        t("common.cancel"),
        t("instance_loader.the_loader_could_not_be_installed"),
    )
}

pub fn updated_toast() -> String {
    t("instance_loader.loader_updated")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::u5::testing::js_calls;
    use serde_json::json;

    #[test]
    fn card_words() {
        crate::i18n::set_locale("en");
        let c = card(&json!({"loader":"fabric","loader_version":"0.15"}));
        assert_eq!((c.line.as_str(), c.dim), ("Fabric 0.15", false));
        assert_eq!(c.button, t("instance_loader.change"));
        let v = card(&json!({}));
        assert!(v.dim && v.button == t("instance_content.choose_a_loader"));
    }

    #[test]
    fn apply_only_when_something_changes_and_a_build_is_chosen() {
        let inst = json!({"loader":"fabric","loader_version":"0.15"});
        let mut p = Picker::new(&inst);
        p.build = "0.15".into();
        assert!(p.apply_disabled(false)); // same loader and build
        p.build = "0.16".into();
        assert!(!p.apply_disabled(false));
        assert!(p.apply_disabled(true)); // the game runs
        p.choose("quilt");
        assert!(p.apply_disabled(false)); // no build yet
        assert_eq!(p.current_for_list(), "");
        p.build = "0.9".into();
        assert!(!p.apply_disabled(false));
        p.busy = true;
        assert!(p.apply_disabled(false));
        p.busy = false;
        p.choose("");
        assert!(!p.builds_visible() && !p.apply_disabled(false)); // going vanilla needs no build
        assert_eq!(Picker::new(&inst).current_for_list(), "0.15");
        let none = Picker::new(&json!({}));
        assert!(none.apply_disabled(false)); // nothing to change
    }

    #[test]
    fn calls_match_the_js() {
        let mut p = Picker::new(&json!({}));
        p.choose("fabric");
        p.build = "0.15".into();
        assert_eq!(
            p.apply_call("i").args,
            vec![json!("i"), json!("fabric"), json!("0.15")]
        );
        assert!(
            js_calls("pages/instance/loader.js", "set_instance_loader")
                && js_calls("pages/instance/loader.js", "get_instance")
        );
        assert_eq!(get_instance("i").name, "get_instance");
        crate::i18n::set_locale("en");
        assert!(
            p.note(true).len() > 3
                && p.note(false).is_empty()
                && !drawer().2.is_empty()
                && !updated_toast().is_empty()
        );
    }
}
