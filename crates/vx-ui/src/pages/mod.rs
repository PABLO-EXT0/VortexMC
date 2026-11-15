//! Pages of phase U6: Discover, Modpacks (flows), Packs and shaders, Trash, the Import wizard and the shared content
//! cards. Each page is a headless controller (state machine plus view model) over the three seams of `port`; the Slint
//! views (`ui/u6.slint`, `u6view`) only draw what these produce.

pub mod content;
pub mod dialogs;
pub mod discover;
pub mod hz;
pub mod import;
pub mod install;
pub mod modpacks;
pub mod packs;
pub mod port;
pub mod removal;
pub mod review;
pub mod snap;
pub mod transfer;
pub mod trash;
pub mod updates;

#[cfg(test)]
mod keys {
    /// Every i18n key the U6 modules ask for exists in the English dictionary (a missing key would show itself on screen).
    #[test]
    fn every_key_used_exists() {
        crate::i18n::set_locale("en");
        let sources = [
            include_str!("content.rs"),
            include_str!("discover.rs"),
            include_str!("import.rs"),
            include_str!("install.rs"),
            include_str!("modpacks.rs"),
            include_str!("packs.rs"),
            include_str!("removal.rs"),
            include_str!("review.rs"),
            include_str!("transfer.rs"),
            include_str!("trash.rs"),
            include_str!("updates.rs"),
        ];
        let mut missing = vec![];
        for src in sources {
            for call in ["t(\"", "t_with(\"", "t_count(\""] {
                let mut rest = src;
                while let Some(i) = rest.find(call) {
                    let after = &rest[i + call.len()..];
                    let key = &after[..after.find('"').unwrap()];
                    let ok =
                        crate::i18n::has_key(key) || crate::i18n::has_key(&format!("{key}.other"));
                    if key.contains('.') && !ok {
                        missing.push(key.to_string());
                    }
                    rest = after;
                }
            }
        }
        // keys built with a prefix are listed in the dictionary under their own names
        assert!(missing.is_empty(), "missing i18n keys: {missing:?}");
    }
}
// U4: Home, Accounts, Skins, the setup wizard and the sign-in dialogs (Slint side: ui/pages_u4.slint, wired by ui_u4).

pub mod accounts;
pub mod home;
pub mod login;
pub mod skin;
pub mod wizard;
