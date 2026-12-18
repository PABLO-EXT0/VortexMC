//! Where the launcher may download from (services/download_hosts.py). Every URL and every redirect hop is checked
//! here, HTTPS only.

use std::sync::atomic::{AtomicBool, Ordering};
use vx_core::security::host_in;
use vx_core::{VxError, VxResult};

pub const ALLOWED_HOSTS: &[&str] = &[
    "mojang.com",
    "minecraft.net",
    "minecraftservices.com",
    "modrinth.com",
    "forgecdn.net",
    "curseforge.com",
    "adoptium.net",
    "github.com",
    "githubusercontent.com",
    "fabricmc.net",
    "papermc.io",
    "purpurmc.org",
    "quiltmc.org",
    "minecraftforge.net",
    "neoforged.net",
    "maven.org",
    "maven.apache.org",
    "gitlab.com",
    "playhorizon.dev",
    "horizon-rust.github.io",
    "static.rust-lang.org",
    "ely.by",
    "laby.net",
];
pub const MAX_REDIRECTS: usize = 5;
pub const AUTH_HOSTS: &[&str] = &[
    "login.microsoftonline.com",
    "login.live.com",
    "user.auth.xboxlive.com",
    "xsts.auth.xboxlive.com",
    "api.minecraftservices.com",
];
pub const ELY_AUTH_HOSTS: &[&str] = &["authserver.ely.by"];
pub const SIGN_IN_PAGE_HOSTS: &[&str] = &["microsoft.com", "microsoftonline.com", "live.com"];

static LOOPBACK_FOR_TESTS: AtomicBool = AtomicBool::new(false);

/// Test suites only (Python's `ALLOW_LOOPBACK_FOR_TESTS`): code, never a setting, file or environment variable.
#[doc(hidden)]
pub fn allow_loopback_for_tests(on: bool) {
    LOOPBACK_FOR_TESTS.store(on, Ordering::SeqCst);
}

fn loopback(url: &str) -> bool {
    LOOPBACK_FOR_TESTS.load(Ordering::SeqCst)
        && (url.starts_with("http://127.0.0.1") || url.starts_with("http://localhost"))
}

pub fn url_allowed(url: &str) -> bool {
    host_in(url, ALLOWED_HOSTS) || loopback(url)
}

fn host_of(text: &str) -> Option<String> {
    url::Url::parse(text)
        .ok()
        .and_then(|u| u.host_str().map(str::to_string))
}

/// The URL to fetch, or a network error. Old version files name allowed hosts over plain http: those move to https.
pub fn trusted_url(url: &str) -> VxResult<String> {
    let mut text = url.to_string();
    if text.starts_with("http://") && !loopback(&text) {
        text = format!("https://{}", &text[7..]);
    }
    if !url_allowed(&text) {
        let host = host_of(if text.is_empty() { url } else { &text })
            .unwrap_or_else(|| "an unknown site".into());
        let host: String = host.chars().take(80).collect();
        return Err(VxError::network(format!(
            "Refused a download from {host}: it is not on the list of trusted sites"
        ))
        .with_details(serde_json::json!({"url": url.chars().take(300).collect::<String>()})));
    }
    Ok(text)
}

fn strict(url: &str, hosts: &[&str]) -> bool {
    let Ok(u) = url::Url::parse(url) else {
        return false;
    };
    u.scheme() == "https"
        && u.host_str().is_some_and(|h| hosts.contains(&h))
        && matches!(u.port(), None | Some(443))
        && u.username().is_empty()
        && u.password().is_none()
}

/// The address a sign-in request may go to. Fails before any token leaves the machine.
pub fn auth_url(url: &str) -> VxResult<String> {
    if loopback(url) || strict(url, AUTH_HOSTS) {
        return Ok(url.to_string());
    }
    Err(VxError::network(
        "Sign-in tried to reach a site that is not Microsoft, Xbox Live or Minecraft",
    ))
}

pub fn ely_auth_url(url: &str) -> VxResult<String> {
    if loopback(url) || strict(url, ELY_AUTH_HOSTS) {
        return Ok(url.to_string());
    }
    Err(VxError::network(
        "Sign-in tried to reach a site that is not Ely.by",
    ))
}

/// Is this an https page of Microsoft's own, safe to open for the player?
pub fn sign_in_page(url: &str) -> bool {
    let Ok(u) = url::Url::parse(url) else {
        return false;
    };
    let host = u.host_str().unwrap_or("");
    u.scheme() == "https"
        && u.username().is_empty()
        && SIGN_IN_PAGE_HOSTS
            .iter()
            .any(|h| host == *h || host.ends_with(&format!(".{h}")))
}
