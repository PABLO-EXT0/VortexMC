//! pages/instance/fastmods.js: the "Add performance mods" dialog: the curated Fabric list, checked against this instance's
//! Minecraft version.

use super::new_instance::{fast_mode_catalog, install_fast_mods};
use super::{b, Call};
use crate::i18n::t;
use serde_json::Value;
use std::collections::BTreeSet;

pub fn catalog(mc: &str, instance: &str) -> Call {
    fast_mode_catalog(mc, Some(instance))
}
pub fn install(instance: &str, picked: &BTreeSet<String>) -> Call {
    install_fast_mods(instance, &picked.iter().cloned().collect::<Vec<_>>())
}

/// Install is enabled once something is picked.
pub fn can_install(picked: &BTreeSet<String>) -> bool {
    !picked.is_empty()
}

/// Whether anything can still be added; otherwise an info banner explains.
pub fn usable(res: &Value) -> bool {
    res["mods"]
        .as_array()
        .is_some_and(|a| a.iter().any(|m| b(m, "available") && !b(m, "installed")))
}

pub struct Texts {
    pub title: String,
    pub cancel: String,
    pub go: String,
    pub nothing_title: String,
    pub nothing_body: String,
}

pub fn texts() -> Texts {
    Texts {
        title: t("instance_fastmods.performance_mods"),
        cancel: t("common.cancel"),
        go: t("instance_fastmods.add_to_this_instance"),
        nothing_title: t("instance_fastmods.nothing_to_add"),
        nothing_body: t("instance_fastmods.everything_that_exists_for_this_version"),
    }
}

pub fn intro(mc: &str) -> String {
    crate::i18n::t_with("instance_fastmods.well_known_text", &[("mc", mc)])
}
pub fn added_toast(message: &str) -> String {
    if message.is_empty() {
        t("instance_fastmods.performance_mods_added")
    } else {
        message.into()
    }
}
pub fn failed_toast(error: &str) -> String {
    if error.is_empty() {
        t("instance_fastmods.could_not_add_the_mods")
    } else {
        error.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::u5::testing::js_calls;
    use serde_json::json;

    #[test]
    fn usable_only_when_something_is_available_and_missing() {
        assert!(usable(
            &json!({"mods":[{"available":true,"installed":false}]})
        ));
        assert!(!usable(
            &json!({"mods":[{"available":true,"installed":true},{"available":false}]})
        ));
        assert!(!usable(&json!({})));
    }

    #[test]
    fn install_call_and_gate() {
        let mut p = BTreeSet::new();
        assert!(!can_install(&p));
        p.insert("sodium".to_string());
        p.insert("lithium".to_string());
        assert!(can_install(&p));
        assert_eq!(
            install("i", &p).args,
            vec![json!("i"), json!(["lithium", "sodium"])]
        );
        assert_eq!(catalog("1.21", "i").args, vec![json!("1.21"), json!("i")]);
        assert!(
            js_calls("pages/instance/fastmods.js", "fast_mode_catalog")
                && js_calls("pages/instance/fastmods.js", "install_fast_mods")
        );
        crate::i18n::set_locale("en");
        assert!(intro("1.21").contains("1.21") && !texts().go.is_empty());
        assert_eq!(added_toast("3 added"), "3 added");
        assert_eq!(
            added_toast(""),
            t("instance_fastmods.performance_mods_added")
        );
        assert_eq!(
            failed_toast(""),
            t("instance_fastmods.could_not_add_the_mods")
        );
        assert_eq!(failed_toast("x"), "x");
    }
}
