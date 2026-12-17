//! Settings sections in the screenshot tour (mockups 37-53). The Settings page's own sections only
//! change SettingsState; the others (Launcher to Usage) also fill SettingsMoreState, which
//! SettingsMoreHost draws. The values are the mockup's copy and are set only by the tour.
use super::route::RouteDispatch;
use super::tour;
use slint::ComponentHandle;
use vx_ui_slint::{AppWindow, SettingsMoreState, SettingsState};

/// The Settings section and appearance tab a tour state opens.
fn section_for(state: &str) -> Option<(&'static str, &'static str)> {
    Some(match state {
        "37-settings-appearance" => ("Appearance", "Theme"),
        "38-settings-wallpapers" => ("Appearance", "Wallpapers"),
        "39-settings-presets" => ("Appearance", "Presets"),
        "40-settings-interface" => ("Interface", ""),
        "41-settings-home-startup" => ("Home & startup", ""),
        "42-settings-motion-sound" => ("Motion & sound", ""),
        "43-settings-launcher" => ("Launcher", ""),
        "44-settings-java" => ("Java", ""),
        "45-settings-downloads" => ("Downloads", ""),
        "46-settings-storage" => ("Storage", ""),
        "47-settings-security-privacy" => ("Security & privacy", ""),
        "48-settings-updates" => ("Updates", ""),
        "49-settings-about" => ("About", ""),
        "51-settings-tab-order" => ("Tab order & visibility", ""),
        "52-settings-audit-log" => ("Audit log", ""),
        "53-settings-usage" => ("Usage", ""),
        _ => return None,
    })
}

/// Copy for the sections SettingsMorePage draws. Filled whole, since only the open section shows.
fn fill_more(ui: &AppWindow) {
    let s = ui.global::<SettingsMoreState>();
    s.set_launcher_discord_detail("full".into());
    s.set_cfg_minimize(true);
    s.set_cfg_prefetch(true);
    s.set_cfg_tray(true);
    s.set_cfg_close_to_tray(false);
    s.set_cfg_discord_rpc(true);
    s.set_cfg_check_updates(true);
    s.set_java_major("21".into());
    s.set_java_runtime_one("OpenJDK 21".into());
    s.set_java_runtime_one_id("openjdk-21".into());
    s.set_java_runtime_two("OpenJDK 17".into());
    s.set_java_runtime_two_id("openjdk-17".into());
    s.set_downloads_parallel("6".into());
    s.set_downloads_resume("ask".into());
    s.set_storage_used("72.4 GB".into());
    s.set_storage_free("286 GB".into());
    s.set_storage_fill(0.2);
    s.set_trash_days("30 days".into());
    s.set_trash_limit("5 GB".into());
    s.set_update_status("VortexMC is up to date".into());
    s.set_update_last_checked("Today, 16:42".into());
    s.set_app_platform("Linux".into());
    s.set_app_version("0.1.0".into());
    s.set_audit_event_one("Launched Northstar".into());
    s.set_audit_time_one("12 min ago".into());
    s.set_audit_event_two("Installed Sodium".into());
    s.set_audit_time_two("Yesterday".into());
    s.set_audit_event_three("Signed in".into());
    s.set_audit_time_three("3 days ago".into());
    s.set_audit_event_four("Changed Java path".into());
    s.set_audit_time_four("5 days ago".into());
    s.set_audit_event_five("Imported Cherry Grove".into());
    s.set_audit_time_five("1 week ago".into());
    s.set_usage_instances("41 GB".into());
    s.set_usage_worlds("13 GB".into());
    s.set_usage_java("7 GB".into());
    s.set_usage_backups("6 GB".into());
    s.set_usage_screenshots("4 GB".into());
    s.set_usage_trash("1.4 GB".into());
    s.set_usage_instances_fill(0.56);
    s.set_usage_worlds_fill(0.18);
    s.set_usage_java_fill(0.09);
    s.set_usage_backups_fill(0.08);
    s.set_usage_screenshots_fill(0.05);
    s.set_usage_trash_fill(0.02);
}

fn show(ui: &AppWindow, state: &str) {
    let Some((section, subsection)) = section_for(state) else {
        return;
    };
    let s = ui.global::<SettingsState>();
    s.set_section(section.into());
    if !subsection.is_empty() {
        s.set_subsection(subsection.into());
    }
    fill_more(ui);
}

pub fn attach(ui: &AppWindow, routes: &mut RouteDispatch) {
    let w = ui.as_weak();
    routes.add(move |route| {
        if route != "settings" {
            return;
        }
        if let Some(ui) = w.upgrade() {
            if let Some(state) = tour::state_for(&ui, route) {
                show(&ui, &state);
            }
        }
    });
}
