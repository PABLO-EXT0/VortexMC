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
/// CurseForge is reached only through our own Cloudflare Worker proxy (proxy/), which holds the API key; the launcher
/// never has one. A release build bakes the Worker URL from `VORTEX_BUILD_CF_PROXY_URL`; override it at run time with
/// `CURSEFORGE_PROXY_URL`. The default is the project Worker; the placeholder (never the default) would keep CurseForge off (see `Secrets::curseforge_proxy`).
pub const CURSEFORGE_PROXY_PLACEHOLDER: &str = "https://cf-proxy.example.workers.dev";
pub const CURSEFORGE_PROXY_URL: &str = match option_env!("VORTEX_BUILD_CF_PROXY_URL") {
    Some(u) => u,
    None => "https://cf-proxy.vortexmc.workers.dev",
};

/// The public home of the project: Modrinth, CurseForge and Mojang see it in the User-Agent.
pub fn project_url() -> String {
    if UPDATE_REPO.is_empty() {
        String::new()
    } else {
        format!("https://github.com/{UPDATE_REPO}")
    }
}
