//! Crit's page bodies as data for the `CritData` global (ui/layout_crit.slint): the glyph pattern, the Home artwork (decoded
//! only while Home is open), the current instance, the card and row lines, and the translated labels. Nothing is built while
//! another layout is active (`paint` with `on == false` empties what it filled).

use crate::i18n::t;
use crate::kit::play;
use crate::shell::ui::{AppWindow, CritData, LayoutTheme};
use serde_json::Value;
use slint::{ComponentHandle, Image, Rgba8Pixel, SharedPixelBuffer};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};

static ON: AtomicBool = AtomicBool::new(false);

/// Whether Crit is the layout on screen (the Instances page lays its cards out Crit's way).
pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// Which of Crit's five loader buttons (Vanilla, Fabric, Forge, NeoForge, Horizon) a form shows as chosen; -1 for a loader the row has no
/// button for (Quilt).
pub fn new_loader(horizon: bool, loader: &str) -> i32 {
    if horizon {
        return 4;
    }
    match loader {
        "" => 0,
        "fabric" => 1,
        "forge" => 2,
        "neoforge" => 3,
        _ => -1,
    }
}

/// The create card's marker key in `IData.card_rows`.
pub const CREATE_KEY: &str = "__create";

const PATTERN: &str = include_str!("../../../vortexmc/ui/assets/critlayout/pattern.svg");
const ART: &[u8] = include_bytes!("../../../vortexmc/ui/assets/critlayout/home-bg.webp");

thread_local! {
    static PATTERN_IMG: RefCell<Option<Image>> = const { RefCell::new(None) };
}

fn s<'a>(i: &'a Value, k: &str) -> &'a str {
    i[k].as_str().unwrap_or("")
}

/// Grid card line two (`sub`, instances.js): "Fabric 26.2", or Horizon's own label.
pub fn card_sub(i: &Value) -> String {
    if s(i, "type") == "horizon" {
        return play::instance_label(&play::Inst::from_value(i));
    }
    let loader = s(i, "loader");
    let l = if loader.is_empty() {
        t("instance_card.vanilla")
    } else {
        play::loader_name(loader)
    };
    format!("{l} {}", s(i, "mc_version"))
}

/// List row line two (`meta`): "26.2 · Fabric 0.20.1".
pub fn row_meta(i: &Value) -> String {
    let what = if s(i, "type") == "horizon" {
        t("common.horizon")
    } else if s(i, "loader").is_empty() {
        t("instance_card.vanilla")
    } else {
        format!(
            "{} {}",
            play::loader_name(s(i, "loader")),
            s(i, "loader_version")
        )
        .trim()
        .to_string()
    };
    format!("{} · {}", s(i, "mc_version"), what)
}

/// The play time of a card or row, only from a minute on.
pub fn played(i: &Value) -> String {
    let secs = i["playtime_s"].as_f64().unwrap_or(0.0);
    if secs >= 60.0 {
        crate::u5::card::format_playtime(secs)
    } else {
        String::new()
    }
}

/// The dashed outline of the create card, drawn black (the page tints it).
pub fn dashed(w: f32, h: f32) -> Image {
    dashed_r(w, h, 11.0)
}

pub fn dashed_r(w: f32, h: f32, r: f32) -> Image {
    let svg = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='{w}' height='{h}' viewBox='0 0 {w} {h}'><rect x='0.5' y='0.5' width='{}' height='{}' rx='{r}' fill='none' stroke='#000' stroke-width='1' stroke-dasharray='5 4'/></svg>",
        w - 1.0,
        h - 1.0
    );
    Image::load_from_svg_data(svg.as_bytes()).unwrap_or_default()
}

fn art() -> Image {
    let Ok(img) = image::load_from_memory(ART) else {
        return Image::default();
    };
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
        rgba.as_raw(),
        w,
        h,
    ))
}

/// Wire the page's own callbacks (a click on a card picks it like a click on the rail does).
pub fn install(win: &AppWindow) {
    let w = win.as_weak();
    win.global::<CritData>().on_pick(move |id| {
        if let Some(w) = w.upgrade() {
            w.global::<LayoutTheme>().invoke_pick_instance(id);
        }
    });
}

/// Fill (critlayout) or empty (any other layout) the `CritData` global.
pub fn paint(
    win: &AppWindow,
    on: bool,
    route: &str,
    instances: &[Value],
    pick: Option<&str>,
    account: &str,
    behind: &str,
) {
    ON.store(on, Ordering::Relaxed);
    let g = win.global::<CritData>();
    g.set_on(on);
    if !on {
        g.set_art(Image::default());
        g.set_pattern(Image::default());
        PATTERN_IMG.with(|p| *p.borrow_mut() = None);
        return;
    }
    // the artwork only while Home is open (a 1600 x 900 picture is 5.7 MB decoded)
    let modal = matches!(route, "accounts" | "settings" | "instance");
    if route == "home" || (modal && behind == "home") {
        if g.get_art().size().width == 0 {
            g.set_art(art());
        }
    } else if g.get_art().size().width > 0 {
        g.set_art(Image::default());
    }
    if g.get_pattern().size().width == 0 {
        let img = PATTERN_IMG.with(|p| {
            p.borrow_mut()
                .get_or_insert_with(|| {
                    Image::load_from_svg_data(PATTERN.as_bytes()).unwrap_or_default()
                })
                .clone()
        });
        g.set_pattern(img);
    }
    let cur = crate::layout_pages::current_of(instances, pick);
    g.set_current_id(cur.map_or("", |i| s(i, "id")).into());
    g.set_launch_sub(
        cur.map_or(String::new(), |i| {
            format!("{} · {}", s(i, "name"), s(i, "mc_version"))
        })
        .into(),
    );
    g.set_launch_glyph(
        cur.map_or("", |i| {
            let ic = s(i, "icon");
            if ic == "custom" {
                ""
            } else {
                ic
            }
        })
        .into(),
    );
    g.set_account_name(account.into());
    g.set_title_instances(t("common.instances").into());
    g.set_sub_instances(t("critlayout.instances_sub").into());
    g.set_create_label(t("critlayout.create_instance").to_uppercase().into());
    g.set_import_label(t("instances.import").into());
    g.set_import_title(t("instances.import").into());
    g.set_import_sub(t("critlayout.import_sub").into());
    g.set_folder_label(t("critlayout.use_custom_folder").into());
    g.set_rescan_label(t("critlayout.rescan").into());
    g.set_file_title(t("critlayout.from_a_file").into());
    g.set_pack_label(t("instances.import_modpack").into());
    g.set_zip_label(t("instances.import_instance_zip").into());
    g.set_imp_empty(t("import.nothing_found").into());
    g.set_new_skin_label(t("skinlib.new_skin").into());
    g.set_new_label(t("critlayout.new").into());
    g.set_mods_label(t("common.mods").into());
    g.set_shots_label(t("instance_screenshots.screenshots").into());
    g.set_view_grid(t("instances.view_grid").into());
    g.set_view_list(t("instances.view_list").into());
    g.set_view_addons(t("critlayout.view_addons").into());
    g.set_open_console(t("critlayout.open_console").into());
    g.set_open_folder(t("critlayout.open_game_folder").into());
    g.set_delete_label(t("critlayout.delete_instance").into());
    g.set_desktop_label(t("critlayout.not_available").into());
    g.set_launch_label(t("home_launch.launch").to_uppercase().into());
    g.set_changelog(t("critlayout.changelog").into());
    g.set_open_page_label(
        t("critlayout.open_project_page")
            .replace("{title}", "")
            .trim()
            .into(),
    );
    g.set_versions_label(
        t("instance_mods_row.change_version_of_title")
            .replace("{title}", "")
            .trim()
            .into(),
    );
    g.set_game_window(t("critlayout.game_window").into());
    g.set_game_window_hint(t("critlayout.game_window_hint").into());
    g.set_servers_title(t("critlayout.servers").into());
    g.set_servers_sub(t("critlayout.servers_sub").into());
    g.set_servers_empty(t("critlayout.no_servers").into());
    if route == "servers" {
        if g.get_servers_dash().size().width == 0 {
            g.set_servers_dash(dashed_r(980.0, 150.0, 16.0));
        }
    } else if g.get_servers_dash().size().width > 0 {
        g.set_servers_dash(Image::default());
    }
    if route == "skin" {
        if g.get_new_skin_dash().size().width == 0 {
            g.set_new_skin_dash(dashed_r(133.0, 198.0, 12.0));
        }
    } else if g.get_new_skin_dash().size().width > 0 {
        g.set_new_skin_dash(Image::default());
    }
    g.set_behind(behind.into());
    g.set_frame(
        match route {
            "accounts" | "settings" | "instance" => route,
            _ => "",
        }
        .into(),
    );
    g.set_new_title(t("common.new_instance").into());
    g.set_loaders(slint::ModelRc::new(slint::VecModel::from(
        [
            t("instance_card.vanilla"),
            t("common.fabric"),
            t("loaderpicker.forge"),
            t("loaderpicker.neoforge"),
            t("common.horizon"),
        ]
        .map(slint::SharedString::from)
        .to_vec(),
    )));
    g.set_name_label(t("common.name").into());
    g.set_loader_label(t("discover_filters.loader").into());
    g.set_version_label(t("common.minecraft_version").into());
    g.set_snapshots_label(t("gx.show_snapshots").into());
    g.set_create_button(t("critlayout.create_instance").into());
    g.set_client_title(t("critlayout.use_crit_client").into());
    g.set_client_sub(t("critlayout.crit_client_sub").into());
    g.set_settings_title(t("common.settings").into());
    g.set_skins_title(t("skinlib.skins").into());
    g.set_skins_sub(t("critlayout.skins_sub").into());
    g.set_arm_slim(t("skinlib.slim_arms").into());
    g.set_arm_classic(t("skinlib.classic_arms").into());
    g.set_skins_source(t("skinlib.source").into());
    g.set_skins_view(t("skinlib.view").into());
    g.set_launch_row(t("home_launch.launch").into());
    g.set_run_not(t("critlayout.not_running").into());
    g.set_run_on(t("common.running").into());
    g.set_run_prep(t("play.preparing").into());
    g.set_clear_label(t("critlayout.clear").into());
    g.set_copy_label(t("critlayout.copy").into());
    g.set_accounts_title(t("routes.accounts").into());
    g.set_accounts_sub(t("critlayout.accounts_sub").into());
    g.set_add_label(t("critlayout.add").into());
    g.set_add_account(t("critlayout.add_account").into());
    g.set_add_account_sub(t("critlayout.add_account_sub").into());
    g.set_ely_name(t("accounts.elyby").into());
    g.set_ely_sub(t("critlayout.ely_sub").into());
    g.set_ms_name(t("accounts.microsoft").into());
    g.set_ms_sub(t("critlayout.ms_sub").into());
    g.set_offline_name(t("common.offline").into());
    g.set_offline_sub(t("critlayout.offline_sub").into());
    g.set_back_label(t("common.back").into());
    g.set_add_profile(t("accounts.add_profile").into());
    g.set_player_name(t("accounts.player_name").into());
    g.set_offline_hint(t("accounts.offline_profiles_play_singleplayer_and_offline").into());
    g.set_use_label(t("accounts.use").into());
    g.set_again_label(t("accounts.sign_in_again").into());
    g.set_out_label(t("accounts.sign_out").into());
    g.set_remove_label(t("common.remove").into());
    g.set_close_label(t("common.close").into());
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn lines_follow_crit() {
        let i = json!({"loader":"fabric","mc_version":"26.2","loader_version":"0.20.1","playtime_s":30.0});
        assert_eq!(card_sub(&i), "Fabric 26.2");
        assert_eq!(row_meta(&i), "26.2 · Fabric 0.20.1");
        assert_eq!(played(&i), "");
        assert_eq!(
            (
                new_loader(false, "forge"),
                new_loader(true, ""),
                new_loader(false, "quilt")
            ),
            (2, 4, -1)
        );
    }
}

/// Crit's changelog date: "2026-11-04" as "Nov 4, 2026" (anything that is not that shape stays as it is).
pub fn nice_date(iso: &str) -> String {
    const M: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let p: Vec<&str> = iso.split('-').collect();
    match (p.as_slice(), p.get(1).and_then(|m| m.parse::<usize>().ok())) {
        ([y, _, d], Some(m)) if (1..=12).contains(&m) && d.parse::<u32>().is_ok() => {
            format!("{} {}, {}", M[m - 1], d.parse::<u32>().unwrap_or(0), y)
        }
        _ => iso.to_string(),
    }
}

#[cfg(test)]
mod date_tests {
    #[test]
    fn dates_read_like_the_reference() {
        assert_eq!(super::nice_date("2026-11-04"), "Nov 4, 2026");
        assert_eq!(super::nice_date("soon"), "soon");
    }
}
