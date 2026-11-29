//! The signed update manifest: parsing, validation, signature and version checks (update_manifest.py). Pure functions, no
//! network. update.json is signed with an Ed25519 key whose public half ships inside the launcher.

use base64::Engine;
use regex::Regex;
use serde_json::{json, Map, Value};
use std::sync::LazyLock;
use vx_core::{VxError, VxResult};

pub const FORMAT: &str = "vortexmc-update";
pub const MAX_MANIFEST: usize = 64 * 1024;
pub const MAX_ASSET_BYTES: u64 = 600 * 1024 * 1024;
/// platform key -> (kind, file extension)
pub const PLATFORMS: &[(&str, &str, &str)] = &[
    ("windows-x64", "installer", ".exe"),
    ("linux-x64", "appimage", ".appimage"),
];
static VERSION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\d{1,4})\.(\d{1,4})\.(\d{1,4})(?:-([0-9A-Za-z.]{1,32}))?$").unwrap()
});
static NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z0-9][A-Za-z0-9._-]{0,100}$").unwrap());
static SHA256: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[0-9a-f]{64}$").unwrap());

/// `UpdateError` (code "update").
pub fn update_error(message: impl Into<String>) -> VxError {
    VxError::new("update", message)
}

/// (major, minor, patch, release?, prerelease): a plain release sorts above its own pre-releases.
pub type Version = (u32, u32, u32, u8, String);

pub fn parse_version(text: &str) -> Option<Version> {
    let m = VERSION.captures(text)?;
    let n = |i: usize| m[i].parse::<u32>().ok();
    let pre = m.get(4).map(|p| p.as_str().to_string());
    Some((
        n(1)?,
        n(2)?,
        n(3)?,
        u8::from(pre.is_none()),
        pre.unwrap_or_default(),
    ))
}

pub fn is_newer(candidate: &str, current: &str) -> bool {
    match (parse_version(candidate), parse_version(current)) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

/// `platform_key(sys.platform, platform.machine())`.
pub fn platform_key(platform: &str, machine: &str) -> Option<&'static str> {
    let arch = machine.to_lowercase();
    let x64 = matches!(arch.as_str(), "amd64" | "x86_64");
    if platform == "win32" && x64 {
        Some("windows-x64")
    } else if platform.starts_with("linux") && x64 {
        Some("linux-x64")
    } else {
        None
    }
}

/// The key for the computer this runs on.
pub fn this_platform() -> Option<&'static str> {
    let (os, arch) = (std::env::consts::OS, std::env::consts::ARCH);
    platform_key(if os == "windows" { "win32" } else { os }, arch)
}

fn std64(text: &[u8]) -> Option<Vec<u8>> {
    base64::engine::general_purpose::STANDARD.decode(text).ok()
}

/// Ok unless `signature_b64` (base64 of 64 bytes) is a valid Ed25519 signature of `data` under `public_key`.
pub fn verify_signature(public_key: &str, data: &[u8], signature_b64: &[u8]) -> VxResult<()> {
    let malformed = || update_error("The update signature is malformed, so the update was refused");
    let key = std64(public_key.as_bytes()).ok_or_else(malformed)?;
    let sig = std64(signature_b64.trim_ascii()).ok_or_else(malformed)?;
    let (Ok(key), Ok(sig)) = (
        <[u8; 32]>::try_from(key.as_slice()),
        <[u8; 64]>::try_from(sig.as_slice()),
    ) else {
        return Err(malformed());
    };
    // an all-zero or off-curve key can not verify anything
    let key = ed25519_dalek::VerifyingKey::from_bytes(&key).map_err(|_| malformed())?;
    use ed25519_dalek::Verifier;
    key.verify(data, &ed25519_dalek::Signature::from_bytes(&sig))
        .map_err(|_| {
            update_error("The update is not signed by the VortexMC maintainer, so it was refused")
        })
}

/// Python's `str.isprintable` for the characters that matter (controls and non-space whitespace are not printable).
fn printable(c: char) -> bool {
    c == ' ' || c == '\n' || c == '\t' || (!c.is_control() && !c.is_whitespace())
}

fn text(value: Option<&Value>, limit: usize) -> String {
    let raw = match value {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(v) => v.to_string(),
    };
    let kept: String = raw.chars().filter(|c| printable(*c)).take(limit).collect();
    kept.trim().to_string()
}

/// The verified manifest as {version, released, notes, assets}. Signature first, then every field is checked.
pub fn parse_manifest(data: &[u8], public_key: &str, signature: &[u8]) -> VxResult<Value> {
    if data.len() > MAX_MANIFEST {
        return Err(update_error(
            "The update information is too large, so it was refused",
        ));
    }
    verify_signature(public_key, data, signature)?;
    let raw: Value = std::str::from_utf8(data)
        .ok()
        .and_then(|s| serde_json::from_str(s).ok())
        .ok_or_else(|| update_error("The update information is unreadable"))?;
    let Some(raw) = raw
        .as_object()
        .filter(|o| o.get("format") == Some(&json!(FORMAT)))
    else {
        return Err(update_error("The update information has an unknown format"));
    };
    let version = raw
        .get("version")
        .and_then(Value::as_str)
        .filter(|v| parse_version(v).is_some())
        .ok_or_else(|| update_error("The update has an invalid version number"))?;
    let assets_raw = raw
        .get("assets")
        .and_then(Value::as_object)
        .filter(|a| a.len() <= 8)
        .ok_or_else(|| update_error("The update lists no downloads"))?;
    let mut assets = Map::new();
    for (key, a) in assets_raw {
        let Some(&(_, kind, ext)) = PLATFORMS.iter().find(|p| p.0 == key) else {
            continue; // a platform this launcher does not know is simply not for it
        };
        let Some(a) = a.as_object() else { continue };
        let name = a.get("name").and_then(Value::as_str);
        let size = a.get("size").and_then(Value::as_u64);
        let sha = a.get("sha256").and_then(Value::as_str);
        let ok = matches!((name, size, sha), (Some(n), Some(s), Some(h))
            if NAME.is_match(n) && n.to_lowercase().ends_with(ext)
                && a.get("kind") == Some(&json!(kind))
                && s > 0 && s <= MAX_ASSET_BYTES && SHA256.is_match(h));
        if !ok {
            return Err(update_error(format!(
                "The download listed for {key} is invalid"
            )));
        }
        assets.insert(
            key.clone(),
            json!({"name": name, "size": size, "sha256": sha, "kind": kind}),
        );
    }
    Ok(json!({
        "version": version,
        "released": text(raw.get("released"), 32),
        "notes": text(raw.get("notes"), 4000),
        "assets": assets,
    }))
}
