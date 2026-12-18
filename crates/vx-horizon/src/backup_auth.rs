//! The optional bearer token for the backup release repository. It is sent only to that repository's host.

use vx_core::fsutil::write_bytes;
use vx_core::{VxError, VxResult};
use vx_net::downloader::{is_valid, Item};

/// `VORTEX_HORIZON_BACKUP_TOKEN`, when it is set and not blank.
pub fn env_token() -> Option<String> {
    std::env::var("VORTEX_HORIZON_BACKUP_TOKEN")
        .ok()
        .filter(|s| !s.trim().is_empty())
}

/// The token, but only when `url` is on the same host as the configured `release_url`.
pub fn token_for<'a>(url: &str, release_url: &str, token: Option<&'a str>) -> Option<&'a str> {
    let host = |u: &str| {
        url::Url::parse(u)
            .ok()
            .and_then(|p| p.host_str().map(str::to_ascii_lowercase))
    };
    match (host(url), host(release_url)) {
        (Some(a), Some(b)) if a == b => token,
        _ => None,
    }
}

/// Downloads `item` with the bearer token, then checks it against its signed checksum.
pub fn download(item: &Item, bearer: &str) -> VxResult<()> {
    let bytes =
        vx_net::net::fetch_bytes_with_bearer(&item.url, 2, vx_net::net::MAX_BYTES, Some(bearer))?;
    write_bytes(&item.dest, &bytes)?;
    if !is_valid(item, true) {
        let _ = std::fs::remove_file(&item.dest);
        return Err(VxError::error(
            "The Horizon download did not match its signed checksum.",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_goes_only_to_the_configured_host() {
        let release = "https://api.github.com/repos/o/r/releases";
        let t = Some("secret");
        assert_eq!(token_for(release, release, t), t);
        assert_eq!(
            token_for("https://API.github.com/repos/o/r/x", release, t),
            t
        );
        assert_eq!(token_for("https://github.com/o/r/a.zip", release, t), None);
        assert_eq!(token_for("https://evil.example/a.zip", release, t), None);
        assert_eq!(
            token_for("https://api.github.com.evil.example/", release, t),
            None
        );
        assert_eq!(token_for("not a url", release, t), None);
        assert_eq!(token_for(release, release, None), None);
    }
}
