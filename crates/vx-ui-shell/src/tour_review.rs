//! Optional variants of the screenshot tour. The normal route hook fills the underlying page,
//! then a "+variant" suffix opens one of its dialogs or selects a nested workspace. No action
//! that installs, signs in, deletes a file, or launches a game is invoked by these fixtures.
use slint::{ComponentHandle, Model, ModelRc, SharedString};
use vx_ui_core::model;
use vx_ui_slint::{
    AccountsState, AddonItem, AppWindow, BlockedFinding, CloseState, ConsoleLine, DiscoverState,
    InstanceMoreState, InstanceState, JoinInstance, LogViewerState, NewInstanceState, SavedServer,
    ServersState, TransferItem, TransferState,
};

fn strings(rows: &[&str]) -> ModelRc<SharedString> {
    model(rows.iter().map(|s| (*s).into()).collect())
}

pub(super) fn clear(ui: &AppWindow) {
    ui.set_tour_variant("".into());
    ui.set_play_blocked_shown(false);
    ui.global::<CloseState>().set_open(false);
    ui.global::<LogViewerState>().set_open(false);
    ui.global::<AccountsState>().set_show_elyby_dialog(false);
    ui.global::<NewInstanceState>().set_open(false);
    ui.global::<TransferState>().set_dialog("".into());
    ui.global::<DiscoverState>().set_review_open(false);
    ui.global::<ServersState>().set_create_open(false);
    ui.global::<InstanceState>().set_versions_open(false);
    ui.global::<InstanceMoreState>().set_confirm_open(false);
}

pub(super) fn apply(ui: &AppWindow, variant: &str) {
    ui.set_tour_variant(variant.into());
    match variant {
        "servers" | "createserver" | "addserver" => {
            let s = ui.global::<ServersState>();
            s.set_saved(model(vec![SavedServer {
                id: "smp".into(),
                name: "Vortex SMP".into(),
                address: "play.vortex.example".into(),
                motd: "Survival and building".into(),
                version: "1.21.4".into(),
                status: "online".into(),
                online: "12".into(),
                max: "64".into(),
                latency_ms: 34,
                bars: 4,
                ..Default::default()
            }]));
            s.set_saved_selected(0);
            s.set_join_instances(model(vec![JoinInstance {
                id: "fixture-northstar".into(),
                name: "Northstar".into(),
            }]));
            s.set_join_index(0);
            s.set_create_open(variant == "createserver");
        }
        "addons" | "settings" | "join" | "console" => {
            let s = ui.global::<ServersState>();
            s.set_detail_kind("Paper".into());
            s.set_addon_label("Plugins".into());
            s.set_detail_tab(variant.into());
            s.set_join_address("localhost:25565".into());
            s.set_join_lan(strings(&["192.0.2.10:25565"]));
            s.set_addon_installed(model(vec![AddonItem {
                title: "LuckPerms".into(),
                detail: "5.4.158".into(),
                file_name: "LuckPerms.jar".into(),
                enabled: true,
                ..Default::default()
            }]));
        }
        "versions" => {
            let s = ui.global::<InstanceState>();
            s.set_versions_title("Change version".into());
            s.set_versions_subtitle("Sodium · Fabric · Minecraft 1.21.4".into());
            s.set_versions_names(strings(&[
                "Sodium 0.6.13",
                "Sodium 0.6.12",
                "Sodium 0.6.10",
            ]));
            s.set_versions_ids(strings(&["v13", "v12", "v10"]));
            s.set_versions_channels(strings(&["Release", "Release", "Beta"]));
            s.set_versions_installed(model(vec![false, true, false]));
            s.set_versions_open(true);
        }
        "logs" => {
            let s = ui.global::<LogViewerState>();
            s.set_instance_name("Northstar".into());
            s.set_lines(model(vec![
                ConsoleLine {
                    level: "info".into(),
                    text: "Preparing Minecraft 1.21.4".into(),
                },
                ConsoleLine {
                    level: "info".into(),
                    text: "Loaded 24 mods".into(),
                },
            ]));
            s.set_total_lines(2);
            s.set_open(true);
        }
        "newinstance" => {
            let s = ui.global::<NewInstanceState>();
            s.set_name_hint("Minecraft 1.21.4".into());
            s.set_versions(strings(&["1.21.4", "1.21.3"]));
            s.set_version_index(0);
            s.set_open(true);
        }
        "import" | "transfer" => {
            let s = ui.global::<TransferState>();
            let sample = TransferItem {
                id: "meadow".into(),
                title: "Meadowcraft".into(),
                detail: "Fabric · 1.21.4".into(),
                enabled: true,
                ..Default::default()
            };
            if variant == "import" {
                s.set_step("sources".into());
                s.set_sources(model(vec![sample]));
                s.set_dialog("import".into());
            } else {
                s.set_world_title("Northstar Base".into());
                s.set_targets(model(vec![sample]));
                s.set_step("pick".into());
                s.set_dialog("world".into());
            }
        }
        "review" => {
            let s = ui.global::<DiscoverState>();
            s.set_review_pack_name("Better Adventures".into());
            s.set_review_needs_skipped(true);
            s.set_review_skipped(strings(&["Optional resource pack"]));
            s.set_review_open(true);
        }
        "blocked" => {
            ui.set_play_blocked_message("One issue was found in Northstar.".into());
            ui.set_play_blocked_findings(model(vec![BlockedFinding {
                id: "dependency".into(),
                title: "Missing dependency".into(),
                detail: "A mod requires Fabric API.".into(),
                severity: "warning".into(),
                ..Default::default()
            }]));
            ui.set_play_blocked_shown(true);
        }
        "ely" => ui.global::<AccountsState>().set_show_elyby_dialog(true),
        "confirm" => {
            let s = ui.global::<InstanceMoreState>();
            s.set_confirm_title("Move to trash?".into());
            s.set_confirm_message("Northstar can be restored from Trash.".into());
            s.set_confirm_label("Move to trash".into());
            s.set_confirm_open(true);
        }
        "close" => {
            let s = ui.global::<CloseState>();
            s.set_games(true);
            s.set_open(true);
        }
        _ => {}
    }
}

/// Hold the chosen scenery and matching accent across route-specific tour fixtures.
pub(super) fn match_wallpaper(ui: &AppWindow, id: &str, accent: slint::Color) {
    let settings = ui.global::<vx_ui_slint::SettingsState>();
    settings.set_wallpaper_selected(id.into());
    if let Some(preview) = settings
        .get_wallpaper_ids()
        .iter()
        .position(|name| name.as_str() == id)
        .and_then(|index| settings.get_wallpaper_images().row_data(index))
    {
        settings.set_theme_preview(preview);
    }
    settings.set_wallpaper_accent(accent);
    settings.set_has_wallpaper_accent(true);
    settings.set_match_accent(true);
    ui.global::<vx_ui_slint::Tokens>().set_accent(accent);
}

/// Wait for asynchronously loaded, non-placeholder screens during a fixed-wallpaper review.
pub(super) fn waiting(ui: &AppWindow, shot: &str) -> bool {
    use vx_ui_slint::{HomeState, InstancesState, PanelsState, SettingsState, TrashState};
    let route = shot
        .split('@')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    match route.as_str() {
        "trash" => !ui.global::<TrashState>().get_loaded(),
        "settings" => ui.global::<SettingsState>().get_state() == "loading",
        "instances" => ui.global::<InstancesState>().get_loading(),
        "home" => ui.global::<HomeState>().get_loading(),
        "account" | "downloads" | "notifications" => ui.global::<PanelsState>().get_loading(),
        s if s.starts_with("instance=") => {
            ui.global::<InstanceState>().get_page_status() == "loading"
        }
        _ => false,
    }
}
