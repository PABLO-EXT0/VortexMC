//! Leather's own page text (docs/layouts/Leather): the strings the bodies in `ui/layout_leather_pages.slint` draw, set when
//! the layout is on (so no other layout holds them). A few labels have no key in the locale file (it is shared with the
//! webview, which checks that every key is used there): they are English only.

use crate::i18n::t;
use crate::shell::ui::{AppWindow, LeatherData};
use slint::ComponentHandle;

// Crit draws the same Addons body as Leather (Reference/Addons.png is the same page), so it shares the flag and the strings,
// without the page title (the bar already says "Addons").
pub fn paint(win: &AppWindow, leather: bool, crit: bool) {
    let on = leather || crit;
    crate::skin::set_leather_on(on);
    if !on {
        return;
    }
    let d = win.global::<LeatherData>();
    d.set_inst_title(t("common.instances").into());
    d.set_inst_sub(t("critlayout.instances_sub").into());
    d.set_new_label(t("critlayout.new").into());
    d.set_grid_label(t("instances.view_grid").into());
    d.set_list_label(t("instances.view_list").into());
    d.set_add_title(if crit {
        "".into()
    } else {
        t("critlayout.addons").into()
    });
    d.set_add_sub(if crit {
        "".into()
    } else {
        "Browse Modrinth for mods, resource packs, modpacks and shaders.".into()
    });
    d.set_search_label(t("critlayout.search").into());
    d.set_install_label(t("common.install").into());
    d.set_deps_label("With dependencies".into());
    d.set_acc_title(t("routes.accounts").into());
    d.set_acc_sub(t("critlayout.accounts_sub").into());
    d.set_add_label(t("critlayout.add").into());
    d.set_add_acc_title(t("critlayout.add_account").into());
    d.set_add_acc_sub(t("critlayout.add_account_sub").into());
    d.set_ely_sub(t("critlayout.ely_sub").into());
    d.set_ms_sub(t("critlayout.ms_sub").into());
    d.set_offline_sub(t("critlayout.offline_sub").into());
    d.set_offline_label(t("common.offline").into());
    d.set_close_label(t("common.close").into());
    d.set_row_labels(slint::ModelRc::new(slint::VecModel::from(
        [
            "Add to desktop".to_string(),
            t("critlayout.view_screenshots"),
            t("critlayout.view_addons"),
            t("critlayout.open_console"),
            t("critlayout.open_game_folder"),
            t("critlayout.delete_instance"),
        ]
        .into_iter()
        .map(slint::SharedString::from)
        .collect::<Vec<_>>(),
    )));
    d.set_remove_label(t("common.remove").into());
    d.set_active_label(t("accounts.active").into());
    d.set_launch_label(t("home_launch.launch").into());
    d.set_account_word("account".into());
    d.set_addons_suffix(t("critlayout.view_addons").into());
    d.set_filter_label(t("critlayout.filter").into());
    d.set_packs_label(t("critlayout.resource_packs").into());
    d.set_shaders_label(t("critlayout.shaders").into());
}

static ADDONS_VIEW: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The Instances row's "view addons" button opens Reference/InstanesViewAddons.png's dialog (layout_leather_pages.slint
/// `LeatherViewAddons`) on the instance route instead of the wide instance modal; any other route clears it.
pub fn set_addons_view(on: bool) {
    ADDONS_VIEW.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn addons_view(route: &str) -> bool {
    route == "instance" && ADDONS_VIEW.load(std::sync::atomic::Ordering::Relaxed)
}
