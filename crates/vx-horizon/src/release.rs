//! Where Horizon builds come from: the signed `nightly` GitHub release (horizon_release.py), or, when GitHub cannot
//! serve it, the same signed files on Horizon's own download site.

use base64::Engine;
use regex::Regex;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::sync::LazyLock;
use vx_core::{VxError, VxResult};

pub const RELEASE_URL: &str =
    "https://api.github.com/repos/horizon-rust/horizon/releases/tags/nightly";
/// Tried only after [`RELEASE_URL`] fails. Signed with the same key.
pub const MIRROR_URL: &str = "https://dl.playhorizon.dev/nightly";
/// Final fallback: backup releases repository, checked against the same signed checksums.
pub const BACKUP_RELEASES_URL: &str =
    "https://api.github.com/repos/PABLO-EXT0/horizon-backup/releases";
/// crates/horizon-release-sign/release-keys.txt; public by nature. Rotation adds a line there first.
pub const RELEASE_KEYS: &[&str] = &["MU4oiIQcCxkZvbwSjjXs7SySCuM6ywRQ3nGaJYZG0gw="];
pub const SUMS: &str = "SHA256SUMS";
pub const SIGNATURE: &str = "SHA256SUMS.sig";
const SDK: &str = "sdk.json";
pub const NIGHTLY_MESSAGE: &[u8] = b"horizon release nightly\n";
static TITLE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^Nightly (\d{4}-\d{2}-\d{2}) · ([0-9a-f]{1,40})$").unwrap());
static HEX64: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[0-9a-f]{64}$").unwrap());

#[derive(Debug, Clone, PartialEq)]
pub struct Release {
    pub id: String,
    pub title: String,
    pub asset: String,
    pub url: String,
    pub size: u64,
    pub sha256: String,
}

/// The archive for this computer, or None where Horizon publishes no build. `system` is Python's `sys.platform`.
pub fn asset_name(system: &str, machine: &str) -> Option<&'static str> {
    let machine = machine.to_lowercase();
    let m = machine.as_str();
    if system == "win32" {
        return matches!(m, "amd64" | "x86_64").then_some("horizon-windows-x64.zip");
    }
    if system == "darwin" {
        return match m {
            "arm64" => Some("horizon-macos-arm64.zip"),
            "x86_64" => Some("horizon-macos-x64.zip"),
            _ => None,
        };
    }
    if system.starts_with("linux") {
        return matches!(m, "x86_64" | "amd64").then_some("horizon-linux-x86_64.tar.gz");
    }
    None
}

/// `platform.machine()` as Python spells it on each system.
pub fn machine() -> &'static str {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => "arm64",
        ("windows", "x86_64") => "AMD64",
        ("windows", "aarch64") => "ARM64",
        (_, a) => a,
    }
}

/// The asset for the computer this runs on.
pub fn host_asset() -> Option<&'static str> {
    asset_name(crate::platform(), machine())
}

/// A Nightly's lasting name: the `nightly` tag moves, so the tag cannot identify a build.
pub fn release_id(title: &str, sha256: &str) -> String {
    match TITLE.captures(title) {
        Some(c) => format!("nightly-{}-{}", &c[1], &c[2]),
        None => format!("nightly-{}", &sha256[..sha256.len().min(12)]),
    }
}

/// Python's `ed25519.verify` (RFC 8032, cofactorless): false on any malformed key or signature.
pub fn ed25519_verify(public_key: &[u8], message: &[u8], signature: &[u8]) -> bool {
    let (Ok(key), Ok(sig)) = (
        <[u8; 32]>::try_from(public_key),
        <[u8; 64]>::try_from(signature),
    ) else {
        return false;
    };
    let Ok(key) = ed25519_dalek::VerifyingKey::from_bytes(&key) else {
        return false;
    };
    use ed25519_dalek::Verifier;
    key.verify(message, &ed25519_dalek::Signature::from_bytes(&sig))
        .is_ok()
}

/// Does this key decode to a curve point (Python's `ed25519._decode(raw) is not None`)?
pub fn is_point(raw: &[u8]) -> bool {
    <[u8; 32]>::try_from(raw).is_ok_and(|k| ed25519_dalek::VerifyingKey::from_bytes(&k).is_ok())
}

/// `base64.b64decode(text, validate=True)`.
pub fn b64(text: &str) -> Option<Vec<u8>> {
    base64::engine::general_purpose::STANDARD.decode(text).ok()
}

/// The asset's SHA-256 from SHA256SUMS, once a Horizon release key is shown to have signed it.
pub fn signed_digest(
    sums: &[u8],
    signature: &[u8],
    asset: &str,
    keys: &[String],
) -> VxResult<String> {
    let mut message = NIGHTLY_MESSAGE.to_vec();
    message.extend_from_slice(sums);
    let wanted: Vec<Vec<u8>> = keys.iter().filter_map(|k| b64(k)).collect();
    let text = String::from_utf8_lossy(signature);
    let signed = text.split_whitespace().any(|line| {
        b64(line).is_some_and(|raw| wanted.iter().any(|k| ed25519_verify(k, &message, &raw)))
    });
    if !signed {
        return Err(VxError::error(
            "This Horizon build is not signed by Horizon's release key, so it was not installed.",
        ));
    }
    for line in String::from_utf8_lossy(sums).lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() == 2 && parts[1].trim_start_matches('*') == asset && HEX64.is_match(parts[0])
        {
            return Ok(parts[0].to_string());
        }
    }
    Err(VxError::error(format!(
        "Horizon's signed checksums do not list {asset}."
    )))
}

fn unexpected() -> VxError {
    VxError::network("GitHub sent an unexpected release description")
}

/// A release as GitHub describes it, checked against its signed checksums.
pub fn read_release(
    data: &Value,
    asset: &str,
    fetch: &dyn Fn(&str) -> VxResult<Vec<u8>>,
    keys: &[String],
) -> VxResult<Release> {
    let Some(assets) = data.get("assets").and_then(Value::as_array) else {
        return Err(unexpected());
    };
    let mut files = serde_json::Map::new();
    for a in assets.iter().filter(|a| a.is_object()) {
        // a later entry of one name wins, as in Python's dict comprehension
        files.insert(crate::pystr(&a["name"]), a.clone());
    }
    if !files.contains_key(asset) {
        return Err(VxError::error(format!(
            "The current Horizon build has no {asset}."
        )));
    }
    if !files.contains_key(SUMS) || !files.contains_key(SIGNATURE) {
        return Err(VxError::error(
            "The current Horizon build has no signed checksums, so it was not installed.",
        ));
    }
    let url_of = |n: &str| -> VxResult<String> {
        match files[n].get("browser_download_url") {
            Some(v) => Ok(crate::pystr(v)),
            None => Err(unexpected()),
        }
    };
    let url = url_of(asset)?;
    let size = match &files[asset]["size"] {
        Value::Number(n) if n.as_u64().is_some() => n.as_u64().unwrap(),
        Value::Number(n) if n.as_f64().is_some_and(|f| f >= 0.0) => n.as_f64().unwrap() as u64,
        Value::String(s) => s.trim().parse::<u64>().map_err(|_| unexpected())?,
        Value::Bool(b) => *b as u64,
        _ => return Err(unexpected()),
    };
    let (sums_url, sig_url) = (url_of(SUMS)?, url_of(SIGNATURE)?);
    let sha256 = signed_digest(&fetch(&sums_url)?, &fetch(&sig_url)?, asset, keys)?;
    let title = match data.get("name") {
        Some(v) if vx_core::bridge::truthy(v) => crate::pystr(v),
        _ => "Horizon Nightly".to_string(),
    };
    Ok(Release {
        id: release_id(&title, &sha256),
        title,
        asset: asset.to_string(),
        url,
        size,
        sha256,
    })
}

/// The Nightly on the download site. It has no release description, so the build is named from the signed `sdk.json`;
/// the size is not published there (0), leaving the signed checksum to judge the download.
pub fn read_mirror(
    base: &str,
    asset: &str,
    fetch: &dyn Fn(&str) -> VxResult<Vec<u8>>,
    keys: &[String],
) -> VxResult<Release> {
    let at = |n: &str| format!("{base}/{n}");
    let (sums, signature) = (fetch(&at(SUMS))?, fetch(&at(SIGNATURE))?);
    let sha256 = signed_digest(&sums, &signature, asset, keys)?;
    let sdk = fetch(&at(SDK))?;
    if hex::encode(Sha256::digest(&sdk)) != signed_digest(&sums, &signature, SDK, keys)? {
        return Err(VxError::error(
            "Horizon's build description does not match its signed checksums.",
        ));
    }
    let sdk: Value = serde_json::from_slice(&sdk).unwrap_or_default();
    let text = |k: &str| sdk["build"][k].as_str().unwrap_or("");
    // the title GitHub gives the same build, so both sources name it alike
    let title = format!(
        "Nightly {} · {}",
        text("date"),
        crate::cut(text("commit"), 7)
    );
    if !TITLE.is_match(&title) {
        return Err(VxError::error(
            "Horizon's build description does not say which build it is.",
        ));
    }
    Ok(Release {
        id: release_id(&title, &sha256),
        title,
        asset: asset.to_string(),
        url: at(asset),
        size: 0,
        sha256,
    })
}

/// Newest non-draft `nightly-*` release from a GitHub releases list (used by the backup repository).
pub fn read_backup_releases(
    data: &Value,
    asset: &str,
    fetch: &dyn Fn(&str) -> VxResult<Vec<u8>>,
    keys: &[String],
) -> VxResult<Release> {
    let Some(list) = data.as_array() else {
        return Err(unexpected());
    };
    let Some(rel) = list.iter().find(|r| {
        !r["draft"].as_bool().unwrap_or(false)
            && r["tag_name"]
                .as_str()
                .is_some_and(|t| t.starts_with("nightly-"))
    }) else {
        return Err(VxError::network("Horizon backup has no nightly release"));
    };
    read_release(rel, asset, fetch, keys)
}
