//! Optional variants of the screenshot tour. The normal route hook fills the underlying page,
//! then a "+variant" suffix opens one of its dialogs or selects a nested workspace. No action
//! that installs, signs in, deletes a file, or launches a game is invoked by these fixtures.
use slint::{ComponentHandle, Model, ModelRc, SharedString};
use vx_ui_core::model;
use vx_ui_slint::{
    AccountsState, AddonItem, AppWindow, BlockedFinding, BlockedFix, CloseState, ConsoleLine,
    DiscoverState, InstanceMoreState, InstanceState, JoinInstance, LogViewerState,
    NewInstanceState, SavedServer, ServersState, TransferItem, TransferState,
};

// Same text as IGNORE_RED_MESSAGE in vx-ui-instance_more (kept in step by hand: that const is private).
const IGNORE_RED_MESSAGE: &str = "This problem normally stops the game from launching. If you ignore it, VortexMC will launch anyway, and the game may crash or damage your worlds. You can undo this under Ignored warnings.";

fn strings(rows: &[&str]) -> ModelRc<SharedString> {
    model(rows.iter().map(|s| (*s).into()).collect())
}

pub(super) fn clear(ui: &AppWindow) {
    ui.set_tour_variant("".into());
    ui.set_play_blocked_shown(false);
    ui.global::<CloseState>().set_open(false);
    ui.global::<LogViewerState>().set_open(false);
    ui.global::<AccountsState>().set_show_elyby_dialog(false);
    ui.global::<AccountsState>().set_show_ms_dialog(false);
    ui.global::<AccountsState>().set_show_offline_dialog(false);
    ui.global::<NewInstanceState>().set_open(false);
    ui.global::<TransferState>().set_dialog("".into());
    ui.global::<DiscoverState>().set_review_open(false);
    ui.global::<ServersState>().set_create_open(false);
    ui.global::<InstanceState>().set_versions_open(false);
    ui.global::<InstanceState>().set_confirm_open(false);
    ui.global::<InstanceMoreState>().set_confirm_open(false);
    ui.global::<InstanceMoreState>()
        .set_server_dialog_open(false);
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
            ui.set_play_blocked_findings(model(vec![
                BlockedFinding {
                    id: "dependency".into(),
                    title: "Missing dependency".into(),
                    detail: "A mod requires Fabric API. Install it, or remove the mods that need it. Until then the game will not start here.".into(),
                    severity: "error".into(),
                    fixes: model(vec![BlockedFix { index: 0, label: "Install Fabric API".into() }]),
                },
                BlockedFinding {
                    id: "java".into(),
                    title: "Java is too old".into(),
                    detail: "This version needs Java 21. Install it, or pick a different Java in settings.".into(),
                    severity: "warning".into(),
                    fixes: model(vec![BlockedFix { index: 0, label: "Use Java 21".into() }]),
                },
            ]));
            ui.set_play_blocked_shown(true);
        }
        "ely" => ui.global::<AccountsState>().set_show_elyby_dialog(true),
        "confirm" => {
            let s = ui.global::<InstanceMoreState>();
            s.set_confirm_title("Build the modded game?".into());
            s.set_confirm_message("This compiles and runs code from these mods on your computer.\nSome of these mods are unsigned and did not come from Horizon's registry. Nobody has reviewed them. Only continue if you trust their author and have read the source.".into());
            s.set_confirm_label("Build".into());
            s.set_confirm_open(true);
        }
        "ignore" => {
            let s = ui.global::<InstanceMoreState>();
            s.set_confirm_title("Ignore this problem?".into());
            s.set_confirm_message(IGNORE_RED_MESSAGE.into());
            s.set_confirm_label("Ignore anyway".into());
            s.set_confirm_open(true);
        }
        "switch" => {
            let s = ui.global::<InstanceState>();
            s.set_confirm_title("Switch to Sodium 0.6.13?".into());
            s.set_confirm_problems(strings(&[
                "Sodium 0.6.13 needs Fabric Loader 0.16.9 or newer, and this instance has 0.15.11. Update the loader first, or the game will not start with this build.",
                "Iris 1.8.0 was built for Sodium 0.6.10. Switching may leave shaders broken until Iris is updated as well.",
            ]));
            s.set_confirm_open(true);
        }
        "offline" => ui.global::<AccountsState>().set_show_offline_dialog(true),
        "microsoft" => {
            let s = ui.global::<AccountsState>();
            s.set_ms_user_code("ABCD-1234".into());
            s.set_show_ms_dialog(true);
        }
        "addserver2" => {
            let s = ui.global::<InstanceMoreState>();
            s.set_server_dialog_title("Add server".into());
            s.set_server_dialog_name("Vortex SMP".into());
            s.set_server_dialog_address("play.vortex.example:25565".into());
            s.set_server_dialog_error("The server did not answer at play.vortex.example:25565 within 10 seconds. Check the address, make sure the server is online, and try again. If it still fails, the server may block this launcher.".into());
            s.set_server_dialog_open(true);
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
