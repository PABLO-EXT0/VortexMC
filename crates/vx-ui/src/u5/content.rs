//! pages/instance/content.js: the mod list is the page; what it depends on (loader, packs, modpack) stands beside it.
//! A loader makes the list; without one the tab asks for a loader.

use crate::i18n::t;

#[derive(Debug, PartialEq)]
pub enum Main {
    Mods,
    NoLoader {
        title: String,
        body: String,
        action: String,
    },
}

/// `sync()`: with a loader the mods card exists (and reloads when it already does); without one it is dropped and the
/// empty state offers the loader picker.
pub fn main(loader: &str) -> Main {
    if loader.is_empty() {
        Main::NoLoader {
            title: t("instance_content.no_loader_title"),
            body: t("instance_content.no_loader_body"),
            action: t("instance_content.choose_a_loader"),
        }
    } else {
        Main::Mods
    }
}

/// What the sync does to the mods card: build it, reload it, or free it.
#[derive(Debug, PartialEq)]
pub enum Sync {
    Build,
    Reload,
    Free,
    Nothing,
}

pub fn sync(loader: &str, have_mods_card: bool) -> Sync {
    match (loader.is_empty(), have_mods_card) {
        (false, false) => Sync::Build,
        (false, true) => Sync::Reload,
        (true, true) => Sync::Free,
        (true, false) => Sync::Nothing,
    }
}

pub struct Packs {
    pub title: String,
    pub text: String,
    pub open: String,
}

pub fn packs() -> Packs {
    Packs {
        title: t("packs.packs"),
        text: t("instance_content.packs_text"),
        open: t("instance_content.open_packs"),
    }
}

pub fn packs_hash(id: &str) -> String {
    format!("#/packs?id={}", crate::router::percent_encode(id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loader_decides_the_main_column() {
        crate::i18n::set_locale("en");
        assert_eq!(main("fabric"), Main::Mods);
        assert!(matches!(main(""), Main::NoLoader { .. }));
        assert_eq!(sync("fabric", false), Sync::Build);
        assert_eq!(sync("fabric", true), Sync::Reload);
        assert_eq!(sync("", true), Sync::Free);
        assert_eq!(sync("", false), Sync::Nothing);
        assert_eq!(packs_hash("a b"), "#/packs?id=a%20b");
        assert!(!packs().open.is_empty());
    }
}
