//! pages/instance/header.js: the plate at the top of an instance page: its skyline, its name, what it is, what it is
//! doing, and the one thing to do here. The Play button is the kit's `play_view`.

use super::card::{channel_name, instance_hash, open_instance_folder};
use super::{s, Call};
use crate::i18n::t;
use crate::kit::menu::{Entry, Item};
use crate::kit::play::{self, Inst, Status};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlateAction {
    OpenFolder,
    AddContent,
    Packs,
    Delete,
}

pub fn menu() -> Vec<(Entry, Option<PlateAction>)> {
    let it = |id: &str, label: String, icon: &str, danger: bool, a| {
        (
            Entry::Item(Item {
                icon: icon.into(),
                danger,
                ..Item::new(id, &label)
            }),
            Some(a),
        )
    };
    vec![
        it(
            "folder",
            t("instance.open_folder"),
            "folder",
            false,
            PlateAction::OpenFolder,
        ),
        it(
            "content",
            t("instance.add_content"),
            "compass",
            false,
            PlateAction::AddContent,
        ),
        it(
            "packs",
            t("packs.packs"),
            "image",
            false,
            PlateAction::Packs,
        ),
        (Entry::Separator, None),
        it(
            "delete",
            t("common.delete"),
            "trash-2",
            true,
            PlateAction::Delete,
        ),
    ]
}

pub enum Effect {
    Go(String),
    Call(Call),
    Delete,
}

pub fn effect(a: PlateAction, id: &str) -> Effect {
    let enc = crate::router::percent_encode(id);
    match a {
        PlateAction::OpenFolder => Effect::Call(open_instance_folder(id)),
        PlateAction::AddContent => Effect::Go(format!("#/discover?instance={enc}")),
        PlateAction::Packs => Effect::Go(format!("#/packs?id={enc}")),
        PlateAction::Delete => Effect::Delete,
    }
}

pub struct Plate {
    pub name: String,
    pub sub: String,
    pub channel: Option<String>,
    pub status: Status,
    /// The run clock, only while running.
    pub clock: Option<String>,
    pub more_label: String,
    pub page_title: String,
}

pub fn plate(
    instance: &Value,
    games_state: Option<&str>,
    started: f64,
    worst: &str,
    tasks: &[crate::kit::tasks::Task],
    now_s: f64,
) -> Plate {
    let inst = Inst::from_value(instance);
    let status = play::instance_status(&inst, games_state, started, worst, tasks);
    let clock = (status.id == "running" && status.started > 0.0)
        .then(|| play::clock(now_s - status.started));
    Plate {
        name: s(instance, "name").into(),
        sub: play::instance_label(&inst),
        channel: (s(instance, "type") == "horizon")
            .then(|| channel_name(s(instance, "horizon_channel"))),
        status,
        clock,
        more_label: t("instance.more_actions"),
        page_title: s(instance, "name").into(),
    }
}

/// A Horizon Native instance whose game is not built (or no longer matches its mods) is not "Ready": the header says what
/// the build panel says. `build` is `horizon_native_view`'s `status.state`.
pub fn with_build(status: &mut Status, build: &str) {
    if status.id != "ready"
        || !matches!(build, "needs_rebuild" | "not_built" | "failed" | "mismatch")
    {
        return;
    }
    let (label, kind) = crate::pages::hz::prepare::state_badge(build);
    (status.id, status.kind, status.label) = ("issues", kind, label);
}

/// After the plate's own delete: go to the list (the undo goes back to the instance).
pub fn after_delete_hash() -> &'static str {
    "#/instances"
}
pub fn undo_hash(id: &str) -> String {
    instance_hash(id, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::u5::testing::js_calls;
    use serde_json::json;

    #[test]
    fn menu_and_effects() {
        crate::i18n::set_locale("en");
        let m = menu();
        assert_eq!(m.len(), 5);
        assert!(matches!(m[3].0, Entry::Separator));
        let Effect::Go(h) = effect(PlateAction::Packs, "a b") else {
            panic!()
        };
        assert_eq!(h, "#/packs?id=a%20b");
        let Effect::Go(h) = effect(PlateAction::AddContent, "i") else {
            panic!()
        };
        assert_eq!(h, "#/discover?instance=i");
        assert!(matches!(effect(PlateAction::Delete, "i"), Effect::Delete));
        let Effect::Call(c) = effect(PlateAction::OpenFolder, "i") else {
            panic!()
        };
        assert_eq!(c.name, "open_instance_folder");
        assert!(js_calls("pages/instance/header.js", "open_instance_folder"));
        assert_eq!(
            (after_delete_hash(), undo_hash("i")),
            ("#/instances", "#/instance?id=i".to_string())
        );
    }

    #[test]
    fn the_header_says_what_the_build_says() {
        crate::i18n::set_locale("en");
        let inst = json!({"id":"h","name":"H","type":"horizon","mc_version":"1.21","horizon_channel":"native"});
        let ready = plate(&inst, None, 0.0, "", &[], 0.0).status;
        for (build, label) in [
            ("needs_rebuild", "Needs rebuild"),
            ("not_built", "Not built"),
        ] {
            let mut st = ready.clone();
            with_build(&mut st, build);
            assert_eq!((st.label.as_str(), st.kind), (label, "warn"));
        }
        for build in ["up_to_date", "plain", ""] {
            let mut st = ready.clone();
            with_build(&mut st, build);
            assert_eq!(st, ready);
        }
        // a running game keeps saying so
        let mut running = plate(&inst, Some("running"), 1.0, "", &[], 2.0).status;
        let was = running.clone();
        with_build(&mut running, "needs_rebuild");
        assert_eq!(running, was);
    }

    #[test]
    fn plate_shows_the_clock_only_while_running() {
        crate::i18n::set_locale("en");
        let inst = json!({"id":"i","name":"Pack","mc_version":"1.21","loader":"fabric","loader_version":"0.15"});
        let p = plate(&inst, Some("running"), 100.0, "", &[], 190.0);
        assert_eq!(p.clock.as_deref(), Some("1:30"));
        assert_eq!(p.sub, "Fabric 0.15 · Minecraft 1.21");
        assert!(p.channel.is_none());
        let p = plate(&inst, None, 0.0, "", &[], 190.0);
        assert!(p.clock.is_none());
        let h = json!({"id":"h","name":"H","type":"horizon","mc_version":"1.21","horizon_channel":"native"});
        assert_eq!(
            plate(&h, None, 0.0, "", &[], 0.0).channel.unwrap(),
            channel_name("native")
        );
    }
}
