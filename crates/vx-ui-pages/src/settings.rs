//! Settings sections in the screenshot tour (mockups 37-53). The Settings page's own sections only
//! change SettingsState; the others (Launcher to Usage) are drawn by SettingsMoreHost, which the
//! settings_more page fills from the bridge (or from the mockup copy in the tour).
use super::route::RouteDispatch;
use super::tour;
use slint::ComponentHandle;
use vx_ui_slint::{AppWindow, SettingsState};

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

/// Sections drawn by SettingsMoreHost, which take the tour's fixture copy.
fn section_is_more(section: &str) -> bool {
    !matches!(
        section,
        "Appearance" | "Interface" | "Home & startup" | "Motion & sound" | "Tab order & visibility"
    )
}

fn show(ui: &AppWindow, state: &str) {
    let Some((section, subsection)) = section_for(state) else {
        return;
    };
    let s = ui.global::<SettingsState>();
    // The tour account greets by name in the Appearance card (mockup 37: "Hello, Pablo").
    s.set_account_name("Pablo".into());
    s.set_section(section.into());
    if !subsection.is_empty() {
        s.set_subsection(subsection.into());
    }
    if section_is_more(section) {
        vx_ui_settings_more::page::fill_tour(ui);
    }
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
