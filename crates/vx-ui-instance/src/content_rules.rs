//! The pure rules of the instance content tabs (Mods, Resource packs, Shaders): which rows a tab shows, what a
//! row's switch, remove, reveal and add buttons send, the row detail line, the scroll clamp and the banner text.
//! Slint-free, so they are tested here; vx-ui-pages only applies their results to the window.
use crate::{ContentItem, InstanceIntent, InstanceViewModel};

pub const MODS: &str = "mods";
pub const RESOURCE_PACKS: &str = "resource-packs";
pub const SHADERS: &str = "shaders";

/// Rows the content list draws at once (content.slint shows three).
const WINDOW: usize = 3;

/// The rows of a content tab. Any other tab name shows the mods.
pub fn tab_items<'a>(m: &'a InstanceViewModel, tab: &str) -> &'a [ContentItem] {
    match tab {
        RESOURCE_PACKS => &m.resource_packs,
        SHADERS => &m.shaders,
        _ => &m.mods,
    }
}

/// The row whose file is `file`.
pub fn find_item<'a>(items: &'a [ContentItem], file: &str) -> Option<&'a ContentItem> {
    items.iter().find(|item| item.file == file)
}

/// The first visible row after a scroll, kept inside the list: never below 0 or past the last full window.
pub fn clamp_scroll(offset: i32, len: usize) -> i32 {
    let last = len.saturating_sub(WINDOW) as i32;
    offset.clamp(0, last)
}

/// "v1.4.2   /   1.21.4" for a row; a missing part is left out rather than shown blank.
pub fn item_detail(version: &str, game_version: &str) -> String {
    let version = if version.is_empty() {
        String::new()
    } else {
        format!("v{version}")
    };
    [version.as_str(), game_version]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("   /   ")
}

/// The bridge call behind a row's enable switch. Shaders have one active pack, so turning one on selects it and
/// turning it off selects none (an empty pack id).
pub fn toggle_intent(
    tab: &str,
    horizon: bool,
    instance_id: String,
    item: &ContentItem,
    enabled: bool,
) -> Option<InstanceIntent> {
    Some(match (tab, horizon) {
        (MODS, true) => InstanceIntent::ToggleHorizonMod {
            instance_id,
            file: item.file.clone(),
            enabled,
        },
        (MODS, false) => InstanceIntent::ToggleMod {
            instance_id,
            path: item.file.clone(),
            enabled,
        },
        (RESOURCE_PACKS, _) => InstanceIntent::TogglePack {
            instance_id,
            pack: item.id.clone(),
            enabled,
        },
        (SHADERS, _) => InstanceIntent::SelectShader {
            instance_id,
            pack: if enabled {
                item.id.clone()
            } else {
                String::new()
            },
        },
        _ => return None,
    })
}

/// The bridge call that removes a row. Packs and shaders are removed by pack id.
pub fn remove_intent(
    tab: &str,
    horizon: bool,
    instance_id: String,
    item: &ContentItem,
) -> Option<InstanceIntent> {
    Some(match (tab, horizon) {
        (MODS, true) => InstanceIntent::RemoveHorizonMod {
            instance_id,
            file: item.file.clone(),
        },
        (MODS, false) => InstanceIntent::RemoveMod {
            instance_id,
            path: item.file.clone(),
        },
        (RESOURCE_PACKS | SHADERS, _) => InstanceIntent::RemovePack {
            instance_id,
            pack: item.id.clone(),
        },
        _ => return None,
    })
}

/// What the reveal button does: a Horizon mod's folder is revealed on its own; other rows open the instance folder.
pub fn reveal_intent(
    tab: &str,
    horizon: bool,
    instance_id: String,
    item: &ContentItem,
) -> InstanceIntent {
    if tab == MODS && horizon {
        InstanceIntent::RevealMod {
            instance_id,
            path: item.file.clone(),
        }
    } else {
        InstanceIntent::OpenInstanceFolder { instance_id }
    }
}

/// Where "Add" goes. Horizon mods take a file here; normal mods are added from Discover, which has no
/// file-based bridge call; packs and shaders take a file through the picker.
#[derive(Debug, PartialEq)]
pub enum AddAction {
    Perform(InstanceIntent),
    Discover,
}

pub fn add_action(tab: &str, horizon: bool, instance_id: String) -> AddAction {
    match (tab, horizon) {
        (RESOURCE_PACKS, _) => AddAction::Perform(InstanceIntent::AddPack {
            instance_id,
            kind: "resourcepack".into(),
        }),
        (SHADERS, _) => AddAction::Perform(InstanceIntent::AddPack {
            instance_id,
            kind: "shader".into(),
        }),
        (_, true) => AddAction::Perform(InstanceIntent::AddHorizonMod { instance_id }),
        _ => AddAction::Discover,
    }
}

/// The Mods banner: names the clashing pair when two mods clash, or counts flagged mods. Empty when none does.
pub fn conflict_text(mods: &[ContentItem]) -> String {
    let flagged: Vec<&ContentItem> = mods.iter().filter(|m| !m.warning.is_empty()).collect();
    match flagged.len() {
        0 => String::new(),
        1 => "1 mod needs attention — see Diagnostics".into(),
        2 if !flagged[0].peers.is_empty() && !flagged[1].peers.is_empty() => format!(
            "{} clashes with {} — see Diagnostics",
            flagged[0].name, flagged[1].name
        ),
        n => format!("{n} mods conflict — see Diagnostics"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, file: &str) -> ContentItem {
        ContentItem {
            id: id.into(),
            file: file.into(),
            name: "Name".into(),
            ..Default::default()
        }
    }

    #[test]
    fn conflict_banner_counts_the_flagged_mods() {
        let flagged = |name: &str| ContentItem {
            name: name.into(),
            warning: "Bad".into(),
            warning_tone: "red".into(),
            ..Default::default()
        };
        assert_eq!(conflict_text(&[item("", "a.jar")]), "");
        assert_eq!(
            conflict_text(&[flagged("a")]),
            "1 mod needs attention — see Diagnostics"
        );
        assert_eq!(
            conflict_text(&[flagged("a"), flagged("b"), item("", "c.jar")]),
            "2 mods conflict — see Diagnostics"
        );
    }

    #[test]
    fn conflict_banner_names_the_clashing_pair_when_peers_are_present() {
        let a = ContentItem {
            name: "Bridging Mod".into(),
            warning: "These native mods cannot build together".into(),
            detail: "Every native mod must pin the same Horizon commit".into(),
            peers: vec!["Chop".into()],
            warning_tone: "red".into(),
            ..Default::default()
        };
        let b = ContentItem {
            name: "Chop".into(),
            warning: "These native mods cannot build together".into(),
            detail: "Every native mod must pin the same Horizon commit".into(),
            peers: vec!["Bridging Mod".into()],
            warning_tone: "red".into(),
            ..Default::default()
        };
        assert_eq!(
            conflict_text(&[a, b, item("", "c.jar")]),
            "Bridging Mod clashes with Chop — see Diagnostics"
        );
    }

    #[test]
    fn scroll_stays_between_the_first_row_and_the_last_full_window() {
        assert_eq!(clamp_scroll(-2, 10), 0);
        assert_eq!(clamp_scroll(4, 10), 4);
        assert_eq!(clamp_scroll(9, 10), 7);
        assert_eq!(clamp_scroll(2, 2), 0);
        assert_eq!(clamp_scroll(1, 0), 0);
    }

    #[test]
    fn shaders_select_on_enable_and_select_none_on_disable() {
        let shader = item("shaderpacks/bloom.zip", "bloom.zip");
        assert_eq!(
            toggle_intent(SHADERS, false, "n".into(), &shader, true),
            Some(InstanceIntent::SelectShader {
                instance_id: "n".into(),
                pack: "shaderpacks/bloom.zip".into()
            })
        );
        assert_eq!(
            toggle_intent(SHADERS, false, "n".into(), &shader, false),
            Some(InstanceIntent::SelectShader {
                instance_id: "n".into(),
                pack: String::new()
            })
        );
    }

    #[test]
    fn packs_and_mods_send_their_own_identifiers() {
        let pack = item("resourcepacks/faithful.zip", "faithful.zip");
        assert_eq!(
            toggle_intent(RESOURCE_PACKS, true, "n".into(), &pack, false),
            Some(InstanceIntent::TogglePack {
                instance_id: "n".into(),
                pack: "resourcepacks/faithful.zip".into(),
                enabled: false
            })
        );
        assert_eq!(
            remove_intent(RESOURCE_PACKS, true, "n".into(), &pack),
            Some(InstanceIntent::RemovePack {
                instance_id: "n".into(),
                pack: "resourcepacks/faithful.zip".into()
            })
        );
        let horizon_mod = item("", "horizon/map.jar");
        assert_eq!(
            remove_intent(MODS, true, "n".into(), &horizon_mod),
            Some(InstanceIntent::RemoveHorizonMod {
                instance_id: "n".into(),
                file: "horizon/map.jar".into()
            })
        );
        assert_eq!(
            remove_intent(MODS, false, "n".into(), &horizon_mod),
            Some(InstanceIntent::RemoveMod {
                instance_id: "n".into(),
                path: "horizon/map.jar".into()
            })
        );
        assert_eq!(remove_intent("unknown", false, "n".into(), &pack), None);
    }

    #[test]
    fn reveal_of_a_horizon_mod_reveals_the_file_and_other_rows_open_the_folder() {
        let m = item("", "mods/a.jar");
        assert_eq!(
            reveal_intent(MODS, true, "n".into(), &m),
            InstanceIntent::RevealMod {
                instance_id: "n".into(),
                path: "mods/a.jar".into()
            }
        );
        assert_eq!(
            reveal_intent(SHADERS, false, "n".into(), &m),
            InstanceIntent::OpenInstanceFolder {
                instance_id: "n".into()
            }
        );
    }

    #[test]
    fn add_sends_each_tab_to_its_own_picker_and_normal_mods_to_discover() {
        assert_eq!(
            add_action(MODS, true, "n".into()),
            AddAction::Perform(InstanceIntent::AddHorizonMod {
                instance_id: "n".into()
            })
        );
        assert_eq!(add_action(MODS, false, "n".into()), AddAction::Discover);
        assert_eq!(
            add_action(SHADERS, false, "n".into()),
            AddAction::Perform(InstanceIntent::AddPack {
                instance_id: "n".into(),
                kind: "shader".into()
            })
        );
    }

    #[test]
    fn find_item_matches_the_file_and_item_detail_skips_missing_parts() {
        let items = vec![item("a", "a.jar"), item("b", "b.jar")];
        assert_eq!(find_item(&items, "b.jar").map(|i| i.id.as_str()), Some("b"));
        assert!(find_item(&items, "c.jar").is_none());
        assert_eq!(item_detail("1.2", "1.21"), "v1.2   /   1.21");
        assert_eq!(item_detail("", "1.21"), "1.21");
        assert_eq!(item_detail("", ""), "");
    }
}
