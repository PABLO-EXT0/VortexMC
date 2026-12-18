//! VortexMC shell: the native window host and the bridge dispatch. See
//! docs/rust-rewrite/adr/0001-shell.md.

pub mod app;
pub mod boot;
pub mod crash;
pub mod dialogs;
pub use vx_discord as discord_ipc;
pub mod dispatch;
pub mod handlers;
pub mod home;
#[cfg(feature = "native")]
pub mod native;
#[cfg(target_os = "linux")]
pub mod portal;
pub mod presence;
pub mod taskbar;
pub mod tray_win;
pub mod window_ctl;
pub mod window_state;

/// Methods the native interface added, with no Python method behind them (so no row in the ledger).
pub use vx_content::content::bridge::NATIVE_ONLY;

/// Names of every bridge method the Rust backend handles (the pywebview-visible names), across all crates.
pub fn registered_methods() -> &'static [&'static str] {
    static ALL: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let mut v: Vec<&'static str> = handlers::METHODS.to_vec();
        v.extend(home::METHODS);
        v.extend(vx_net::bridge::METHODS);
        v.extend(vx_game::accounts::bridge::METHODS);
        v.extend(vx_game::launch::bridge::METHODS);
        v.extend(vx_game::loaders::bridge::METHODS);
        v.extend(vx_content::bridge::METHODS);
        v.extend(vx_content::content::bridge::METHODS);
        v.extend(vx_content::modpack::bridge::METHODS);
        v.extend(vx_health::bridge::METHODS);
        v.extend(vx_health::services::METHODS);
        v.extend(vx_import::bridge::METHODS);
        v.extend(vx_horizon::bridge::METHODS);
        v.extend(vx_server::bridge::METHODS);
        v.sort();
        v
    })
}

/// Where the window icons are: `assets/` next to the executable (a shipped build), then the source checkout's
/// `packaging/icons` (a development build).
pub fn icon_dir() -> std::path::PathBuf {
    let beside = vx_core::context::project_root().join("assets");
    if beside.join("vortexmc.ico").is_file() {
        return beside;
    }
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packaging/icons")
}
