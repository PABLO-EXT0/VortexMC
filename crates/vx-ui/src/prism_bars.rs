//! Prism's toolbar, menu bar and news bar as data (prismlayout/index.js): the buttons, and what each menu holds. Pure: the
//! window draws the buttons (`PrismBar` in ui/layouts.slint) and the Ctl runs the `Do` of the entry that was chosen.

use crate::i18n::t;

#[derive(Clone, Debug, PartialEq)]
pub struct Button {
    pub id: &'static str,
    pub label: String,
    pub icon: &'static str,
    /// Opens a menu (the small arrow) instead of acting.
    pub menu: bool,
}

/// What choosing an entry does.
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    Go(String),
    Open(&'static str),
    AddInstance,
    Shortcuts,
    News,
    About,
    Undo,
    ToggleStatus,
    ToggleMenubar,
    Account(String),
    CloseWindow,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub label: String,
    pub icon: &'static str,
    pub hint: &'static str,
    pub what: Do,
}

fn b(id: &'static str, label: String, icon: &'static str, menu: bool) -> Button {
    Button {
        id,
        label,
        icon,
        menu,
    }
}

/// The main toolbar: Add Instance, Folders, Settings, Help, Update, VortexMC (the account sits at its right).
pub fn toolbar() -> Vec<Button> {
    vec![
        b("add", t("prismlayout.add_instance"), "plus", false),
        b("folders", t("prismlayout.folders"), "folder", true),
        b("settings", t("common.settings"), "settings", false),
        b("help", t("prismlayout.help"), "circle-help", true),
        b("update", t("prismlayout.update"), "download", false),
        b("vortex", t("prismlayout.vortex_group"), "layers", true),
    ]
}

/// The menu bar that replaces the toolbar ("Replace toolbar with menubar").
pub fn menubar() -> Vec<Button> {
    vec![
        b("file", t("prismlayout.menu_file"), "", true),
        b("edit", t("prismlayout.menu_edit"), "", true),
        b("view", t("prismlayout.menu_view"), "", true),
        b("folders", t("prismlayout.folders"), "", true),
        b("accounts", t("routes.accounts"), "", true),
        b("help", t("prismlayout.help"), "", true),
        b("vortex", t("prismlayout.vortex_group"), "", true),
    ]
}

fn e(label: String, icon: &'static str, what: Do) -> Entry {
    Entry {
        label,
        icon,
        hint: "",
        what,
    }
}

/// The entries of one menu. `accounts`: (id, name, active); `statusbar_hidden`: the View menu's check.
pub fn menu(id: &str, accounts: &[(String, String, bool)]) -> Vec<Entry> {
    match id {
        "folders" => vec![
            e(t("prismlayout.folder_root"), "folder", Do::Open("data")),
            e(t("common.instances"), "folder", Do::Open("instances")),
            e(
                t("prismlayout.folder_widget_themes"),
                "folder",
                Do::Open("themes"),
            ),
            e(t("prismlayout.folder_logs"), "folder", Do::Open("logs")),
            e(
                t("prismlayout.folder_backups"),
                "folder",
                Do::Open("backups"),
            ),
            e(
                t("prismlayout.folder_exports"),
                "folder",
                Do::Open("exports"),
            ),
            e(t("common.trash"), "folder", Do::Open("trash")),
        ],
        "help" => vec![
            e(
                t("prismlayout.view_logs"),
                "scroll-text",
                Do::Go("#/settings?section=about".into()),
            ),
            e(
                t("shortcuts.keyboard_shortcuts"),
                "circle-help",
                Do::Shortcuts,
            ),
            e(t("prismlayout.more_news"), "bell", Do::News),
            e(
                t("prismlayout.update"),
                "download",
                Do::Go("#/settings?section=updates".into()),
            ),
            e(
                t("prismlayout.about"),
                "info",
                Do::Go("#/settings?section=about".into()),
            ),
            e(t("prismlayout.about_layout"), "info", Do::About),
        ],
        "vortex" => vec![
            e(t("routes.home"), "house", Do::Go("#/home".into())),
            e(t("common.discover"), "compass", Do::Go("#/discover".into())),
            e(t("common.horizon"), "zap", Do::Go("#/horizon".into())),
            e(t("common.trash"), "trash-2", Do::Go("#/trash".into())),
            e(
                t("common.security_privacy"),
                "shield-check",
                Do::Go("#/security".into()),
            ),
            e(t("lab.title"), "palette", Do::Go("#/themelab".into())),
            e(
                t("routes.design_gallery"),
                "layers",
                Do::Go("#/design".into()),
            ),
        ],
        "file" => vec![
            Entry {
                hint: "Ctrl+N",
                ..e(t("prismlayout.add_instance"), "plus", Do::AddInstance)
            },
            Entry {
                hint: "Ctrl+,",
                ..e(
                    t("common.settings"),
                    "settings",
                    Do::Go("#/settings".into()),
                )
            },
            Entry {
                hint: "Ctrl+W",
                ..e(t("prismlayout.close_window"), "", Do::CloseWindow)
            },
        ],
        "edit" => vec![Entry {
            hint: "Ctrl+Z",
            ..e(t("prismlayout.undo_delete"), "rotate-ccw", Do::Undo)
        }],
        "view" => vec![
            e(t("prismlayout.status_bar"), "", Do::ToggleStatus),
            e(t("prismlayout.menubar_instead"), "", Do::ToggleMenubar),
        ],
        "accounts" => {
            let mut v: Vec<Entry> = accounts
                .iter()
                .enumerate()
                .map(|(i, (aid, name, _))| Entry {
                    hint: [
                        "Ctrl+1", "Ctrl+2", "Ctrl+3", "Ctrl+4", "Ctrl+5", "Ctrl+6", "Ctrl+7",
                        "Ctrl+8", "Ctrl+9",
                    ]
                    .get(i)
                    .copied()
                    .unwrap_or(""),
                    ..e(name.clone(), "user", Do::Account(aid.clone()))
                })
                .collect();
            v.push(e(
                t("prismlayout.manage_accounts"),
                "settings",
                Do::Go("#/accounts".into()),
            ));
            v.push(e(
                t("prismlayout.manage_skins"),
                "palette",
                Do::Go("#/skin".into()),
            ));
            v
        }
        _ => vec![],
    }
}

/// What a toolbar button does when it is not a menu.
pub fn act(id: &str) -> Option<Do> {
    match id {
        "add" => Some(Do::AddInstance),
        "settings" => Some(Do::Go("#/settings".into())),
        "update" => Some(Do::Go("#/settings?section=updates".into())),
        _ => None,
    }
}

/// The news bar's two buttons: the line about this version, and More News.
pub fn news_line(version: &str) -> String {
    crate::i18n::t_with("prismlayout.news_line", &[("version", version)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toolbar_and_menubar_buttons_match_index_js() {
        crate::i18n::set_locale("en");
        let ids: Vec<_> = toolbar().iter().map(|b| b.id).collect();
        assert_eq!(
            ids,
            ["add", "folders", "settings", "help", "update", "vortex"]
        );
        let menus: Vec<_> = toolbar().iter().filter(|b| b.menu).map(|b| b.id).collect();
        assert_eq!(menus, ["folders", "help", "vortex"]);
        let ids: Vec<_> = menubar().iter().map(|b| b.id).collect();
        assert_eq!(
            ids,
            ["file", "edit", "view", "folders", "accounts", "help", "vortex"]
        );
        assert!(menubar().iter().all(|b| b.menu));
    }

    #[test]
    fn every_menu_the_bars_open_has_entries() {
        crate::i18n::set_locale("en");
        for b in toolbar().iter().chain(menubar().iter()).filter(|b| b.menu) {
            assert!(
                !menu(b.id, &[("a".into(), "Alex".into(), true)]).is_empty(),
                "{}",
                b.id
            );
        }
        let acc = menu(
            "accounts",
            &[
                ("a".into(), "Alex".into(), true),
                ("b".into(), "Bo".into(), false),
            ],
        );
        assert_eq!(acc[0].hint, "Ctrl+1");
        assert_eq!(acc[1].what, Do::Account("b".into()));
        assert_eq!(
            acc.len(),
            4,
            "the accounts, then Manage accounts and Manage skins"
        );
        assert_eq!(act("add"), Some(Do::AddInstance));
        assert_eq!(act("folders"), None);
    }

    #[test]
    fn every_key_exists_in_the_locale() {
        crate::i18n::set_locale("en");
        for k in [
            "prismlayout.add_instance",
            "prismlayout.folders",
            "prismlayout.help",
            "prismlayout.update",
            "prismlayout.vortex_group",
            "prismlayout.menu_file",
            "prismlayout.menu_edit",
            "prismlayout.menu_view",
            "prismlayout.folder_root",
            "prismlayout.folder_widget_themes",
            "prismlayout.folder_logs",
            "prismlayout.folder_backups",
            "prismlayout.folder_exports",
            "prismlayout.view_logs",
            "prismlayout.more_news",
            "prismlayout.about",
            "prismlayout.about_layout",
            "prismlayout.close_window",
            "prismlayout.undo_delete",
            "prismlayout.status_bar",
            "prismlayout.menubar_instead",
            "prismlayout.manage_accounts",
            "prismlayout.manage_skins",
            "prismlayout.news",
            "prismlayout.open_whats_new",
            "prismlayout.no_news",
            "prismlayout.nothing_to_undo",
        ] {
            assert!(crate::i18n::has_key(k), "{k}");
        }
    }
}
