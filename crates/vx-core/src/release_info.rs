//! Release identity (vortexmc/release_info.py, vortexmc/__init__.py). Public values only.

pub const APP_NAME: &str = "VortexMC";
/// The workspace version; kept equal to `vortexmc.__version__` until cutover.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const UPDATE_REPO: &str = "PABLO-EXT0/VortexMC-releases";
pub const UPDATE_PUBLIC_KEY: &str = "iTd8FgCbEXimze0Az/HGM6ZB/H3vlogAz6/GUTAfuvo=";
pub const MS_CLIENT_ID: &str = "00000000402b5328";
pub const MS_REDIRECT_URI: &str = "https://login.live.com/oauth20_desktop.srf";
pub const MS_SCOPE: &str = "service::user.auth.xboxlive.com::MBI_SSL offline_access";
pub const DISCORD_CLIENT_ID: &str = "1567595329434427412";
/// The CurseForge key is not public: a release build bakes it from `VORTEX_BUILD_CF_API_KEY` (Python's
/// packaging/build.py writes `_build_keys.py` the same way). A development build reads VORTEX_CF_API_KEY at run time.
pub const CURSEFORGE_API_KEY: &str = match option_env!("VORTEX_BUILD_CF_API_KEY") {
    Some(k) => k,
    None => "",
};

/// The public home of the project: Modrinth, CurseForge and Mojang see it in the User-Agent.
pub fn project_url() -> String {
    if UPDATE_REPO.is_empty() {
        String::new()
    } else {
        format!("https://github.com/{UPDATE_REPO}")
    }
}
