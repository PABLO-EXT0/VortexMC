//! pages/instances/new.js and fast.js: the New instance dialog (Minecraft, Fast, Horizon) and the Fast option's mod
//! list. The page holds the widgets; this is the state machine and the calls.

use super::{call, s, Call};
use crate::i18n::{t, t_with};
use crate::kit::fastlist;
use crate::kit::play::loader_name;
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub const KINDS: [&str; 3] = ["release", "snapshot", "old"];

pub fn kind_labels() -> Vec<(&'static str, String)> {
    vec![
        ("release", t("instances_new.releases")),
        ("snapshot", t("instances_new.snapshots")),
        ("old", t("instances_new.old")),
    ]
}

/// `inKind`: old versions are every `old_*` type.
pub fn in_kind(version_type: &str, kind: &str) -> bool {
    if kind == "old" {
        version_type.starts_with("old")
    } else {
        version_type == kind
    }
}

pub fn list_versions() -> Call {
    call("list_versions", vec![false.into()])
}
pub fn list_loader_games(loader: &str) -> Call {
    call("list_loader_games", vec![loader.into(), false.into()])
}
pub fn fast_mode_catalog(mc: &str, instance: Option<&str>) -> Call {
    let mut a = vec![json!(mc)];
    if let Some(i) = instance {
        a.push(json!(i));
    }
    call("fast_mode_catalog", a)
}
pub fn install_fast_mods(id: &str, mods: &[String]) -> Call {
    call("install_fast_mods", vec![id.into(), json!(mods)])
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Type {
    Vanilla,
    Fast,
    Horizon,
}

#[derive(Debug, Clone)]
pub struct Form {
    pub name: String,
    pub kind: String,
    pub ty: Type,
    pub loader: String,
    pub picked: Option<String>,
    pub build: String,
    pub memory_mb: f64,
    pub channel: String,
    pub fast_ok: bool,
    pub fast_tune: bool,
    pub fast_mods: BTreeSet<String>,
    /// Minecraft versions the loader supports (`None` while loading).
    pub games: Option<BTreeSet<String>>,
    /// Prism's Search box under the version table.
    pub search: String,
}

impl Default for Form {
    fn default() -> Self {
        Self {
            name: String::new(),
            kind: "release".into(),
            ty: Type::Vanilla,
            loader: String::new(),
            picked: None,
            build: String::new(),
            memory_mb: 4096.0,
            channel: "nightly".into(),
            fast_ok: false,
            fast_tune: true,
            fast_mods: BTreeSet::new(),
            games: None,
            search: String::new(),
        }
    }
}

impl Form {
    /// Create stays disabled until what the type needs is chosen.
    pub fn can_create(&self) -> bool {
        match self.ty {
            Type::Horizon => true,
            _ => {
                self.picked.is_some()
                    && !(!self.loader.is_empty() && self.build.is_empty())
                    && !(self.ty == Type::Fast && !self.fast_ok)
            }
        }
    }

    /// Versions of the chosen kind that the chosen loader supports.
    pub fn version_rows<'a>(&self, versions: &'a Value) -> Vec<&'a Value> {
        versions["versions"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter(|v| {
                        in_kind(s(v, "type"), &self.kind)
                            && (self.search.trim().is_empty()
                                || s(v, "id")
                                    .to_lowercase()
                                    .contains(&self.search.trim().to_lowercase()))
                            && (self.loader.is_empty()
                                || self.games.as_ref().is_some_and(|g| g.contains(s(v, "id"))))
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Choosing Fast picks Fabric and hides loader and memory; leaving it resets the loader.
    pub fn set_type(&mut self, ty: Type) {
        let was = self.ty;
        self.ty = ty;
        if ty == Type::Fast {
            self.loader = "fabric".into();
            self.games = None;
            self.fast_ok = false;
        } else if was == Type::Fast {
            self.loader.clear();
            self.games = None;
        }
        self.build.clear();
    }

    pub fn set_loader(&mut self, l: &str) {
        self.loader = l.into();
        self.games = None;
        self.build.clear();
    }

    pub fn name_placeholder(&self) -> String {
        match self.ty {
            Type::Vanilla => t("instances_new.uses_the_version_if_left_empty"),
            Type::Fast => t("instances_new.uses_the_version_and_fast"),
            Type::Horizon => t("common.horizon"),
        }
    }

    pub fn no_versions_text(&self) -> String {
        if self.loader.is_empty() {
            t("instances_new.no_versions_of_this_kind")
        } else {
            t_with(
                "instances_new.no_loadername_support_for_this_kind",
                &[("loaderName", &loader_name(&self.loader))],
            )
        }
    }

    pub fn fast_hint(mc_ok: bool) -> String {
        if mc_ok {
            String::new()
        } else {
            t("instances_new.could_not_reach_mojang_showing_the")
        }
    }

    /// The bridge call that makes it: `create_fast_instance({...})` or `create_instance(spec)`.
    pub fn create_call(&self) -> Call {
        let name = self.name.trim();
        match self.ty {
            Type::Fast => call(
                "create_fast_instance",
                vec![json!({
                    "name": name,
                    "mc_version": self.picked,
                    "loader_version": self.build,
                    "mods": self.fast_mods.iter().collect::<Vec<_>>(),
                    "tune": self.fast_tune,
                })],
            ),
            Type::Horizon => call(
                "create_instance",
                vec![json!({"type": "horizon", "name": name, "channel": self.channel})],
            ),
            Type::Vanilla => call(
                "create_instance",
                vec![json!({
                    "name": name,
                    "mc_version": self.picked,
                    "memory_mb": self.memory_mb,
                    "loader": self.loader,
                    "loader_version": self.build,
                })],
            ),
        }
    }
}

/// "Name was created but the mods failed": the toast after a Fast instance whose task errored.
pub fn fast_failed_toast(name: &str, error: &str) -> String {
    let e = if error.is_empty() {
        t("instances_new.unknown_error")
    } else {
        error.to_string()
    };
    t_with(
        "instances_new.name_was_created_but_the_mods",
        &[("name", name), ("error", &e)],
    )
}

/// Where to go after creating.
pub fn created_hash(made: &Value) -> String {
    super::card::instance_hash(s(made, "id"), None)
}

/// Fast panel (fast.js): the list for `mc`, with the memory tuning default.
pub fn memory_text(mb: f64) -> String {
    let gb = (mb / 1024.0 * 10.0).round() / 10.0;
    t_with(
        "instances_fast.set_memory_to_gb_and_a",
        &[("gb", &format!("{gb} GB"))],
    )
}

pub fn fast_rows(mods: &[Value], selected: &mut BTreeSet<String>) -> Vec<fastlist::Row> {
    fastlist::rows(mods, selected)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::u5::testing::{js, js_calls};

    #[test]
    fn kinds_match_the_js() {
        assert!(in_kind("release", "release") && !in_kind("snapshot", "release"));
        assert!(
            in_kind("old_beta", "old") && in_kind("old_alpha", "old") && !in_kind("release", "old")
        );
        assert!(js("pages/instances/new.js").contains("startsWith('old')"));
    }

    #[test]
    fn create_stays_disabled_until_it_can_work() {
        let mut f = Form::default();
        assert!(!f.can_create());
        f.picked = Some("1.21".into());
        assert!(f.can_create());
        f.set_loader("fabric");
        assert!(!f.can_create()); // a loader needs a build
        f.build = "0.15".into();
        assert!(f.can_create());
        f.set_type(Type::Fast);
        assert_eq!(f.loader, "fabric");
        f.build = "0.15".into();
        assert!(!f.can_create()); // the fast list has not arrived
        f.fast_ok = true;
        assert!(f.can_create());
        f.set_type(Type::Vanilla);
        assert!(f.loader.is_empty());
        f.set_type(Type::Horizon);
        f.picked = None;
        assert!(f.can_create());
    }

    #[test]
    fn versions_are_filtered_by_kind_and_loader() {
        let v = json!({"versions": [{"id":"1.21","type":"release"},{"id":"24w01","type":"snapshot"},{"id":"b1.7","type":"old_beta"}]});
        let mut f = Form::default();
        assert_eq!(f.version_rows(&v).len(), 1);
        f.kind = "old".into();
        assert_eq!(f.version_rows(&v)[0]["id"], "b1.7");
        f.kind = "release".into();
        f.loader = "fabric".into();
        assert!(f.version_rows(&v).is_empty()); // support list still loading
        f.games = Some(["1.21".to_string()].into());
        assert_eq!(f.version_rows(&v).len(), 1);
    }

    #[test]
    fn calls_have_the_js_shape_and_order() {
        let mut f = Form {
            name: " My ".into(),
            picked: Some("1.21".into()),
            ..Form::default()
        };
        let c = f.create_call();
        assert_eq!(c.name, "create_instance");
        assert_eq!(
            c.args[0],
            json!({"name":"My","mc_version":"1.21","memory_mb":4096.0,"loader":"","loader_version":""})
        );
        f.ty = Type::Horizon;
        assert_eq!(
            f.create_call().args[0],
            json!({"type":"horizon","name":"My","channel":"nightly"})
        );
        f.ty = Type::Fast;
        f.fast_mods.insert("sodium".into());
        let c = f.create_call();
        assert_eq!(c.name, "create_fast_instance");
        assert_eq!(c.args[0]["mods"], json!(["sodium"]));
        assert_eq!(c.args[0]["tune"], json!(true));
        assert_eq!(list_versions().args, vec![json!(false)]);
        assert_eq!(
            list_loader_games("fabric").args,
            vec![json!("fabric"), json!(false)]
        );
        assert_eq!(fast_mode_catalog("1.21", None).args.len(), 1);
        assert_eq!(fast_mode_catalog("1.21", Some("i")).args.len(), 2);
        assert_eq!(
            install_fast_mods("i", &["a".into()]).args,
            vec![json!("i"), json!(["a"])]
        );
        for (file, name) in [
            ("pages/instances/new.js", "list_versions"),
            ("pages/instances/new.js", "list_loader_games"),
            ("pages/instances/new.js", "create_fast_instance"),
            ("pages/instances/new.js", "create_instance"),
            ("pages/instances/fast.js", "fast_mode_catalog"),
            ("pages/instance/fastmods.js", "install_fast_mods"),
        ] {
            assert!(js_calls(file, name), "{file} {name}");
        }
    }

    #[test]
    fn texts() {
        crate::i18n::set_locale("en");
        assert_eq!(
            memory_text(4096.0),
            "Set memory to 4 GB and a matching Java tuning preset"
        );
        assert_eq!(
            memory_text(2560.0),
            "Set memory to 2.5 GB and a matching Java tuning preset"
        );
    }
}
