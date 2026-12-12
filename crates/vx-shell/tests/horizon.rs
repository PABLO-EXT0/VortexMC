//! test_horizon.py: signatures, install, prepare, launch and server, against the Python test suite's own fake
//! Horizon programs (scripts that follow the Launch API) and signed releases.

mod hz;

use serde_json::{json, Value};
use vx_horizon::release::{asset_name, ed25519_verify, release_id};

// --- signatures ---
#[test]
fn ed25519_rfc8032_vectors() {
    let pubk =
        hex::decode("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a").unwrap();
    let sig = hex::decode("e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e065224901555fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b").unwrap();
    assert!(ed25519_verify(&pubk, b"", &sig));
    assert!(!ed25519_verify(&pubk, b"x", &sig));
    let mut bad = sig.clone();
    *bad.last_mut().unwrap() = 0;
    assert!(!ed25519_verify(&pubk, b"", &bad));
    let pub2 =
        hex::decode("3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c").unwrap();
    let sig2 = hex::decode("92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da085ac1e43e15996e458f3613d0f11d8c387b2eaeb4302aeeb00d291612bb0c00").unwrap();
    assert!(ed25519_verify(&pub2, b"\x72", &sig2));
}

#[test]
fn the_built_in_release_key_decodes_to_a_point() {
    let raw = vx_horizon::release::b64(vx_horizon::release::RELEASE_KEYS[0]).unwrap();
    assert!(vx_horizon::release::is_point(&raw));
}

#[test]
fn asset_names_and_release_ids() {
    assert_eq!(
        asset_name("win32", "AMD64"),
        Some("horizon-windows-x64.zip")
    );
    assert_eq!(
        asset_name("linux", "x86_64"),
        Some("horizon-linux-x86_64.tar.gz")
    );
    assert_eq!(
        asset_name("darwin", "arm64"),
        Some("horizon-macos-arm64.zip")
    );
    assert_eq!(
        asset_name("darwin", "x86_64"),
        Some("horizon-macos-x64.zip")
    );
    assert_eq!(asset_name("linux", "aarch64"), None);
    assert_eq!(
        release_id("Nightly 2026-10-28 · 0c02067", &"f".repeat(64)),
        "nightly-2026-10-28-0c02067"
    );
    assert_eq!(
        release_id("something else", &"f".repeat(64)),
        "nightly-ffffffffffff"
    );
}

// --- install ---

// --- the download site as fallback ---

// --- prepare ---

// --- launch ---

// --- server ---

// --- test_horizon_skins.py: what the game's environment gets for an offline name, an Ely.by name, a session ---

#[test]
fn horizon_env_carries_a_cape_with_or_without_a_skin() {
    use vx_horizon::runtime::offline_skin_env;
    let m = |pairs: &[(&str, &str)]| {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect::<std::collections::HashMap<_, _>>()
    };
    assert_eq!(
        offline_skin_env(&json!({"skin": "/s.png", "model": "slim", "cape": "/c.png"})),
        m(&[
            ("HORIZON_OFFLINE_SKIN", "/s.png"),
            ("HORIZON_OFFLINE_SKIN_MODEL", "slim"),
            ("HORIZON_OFFLINE_CAPE", "/c.png")
        ])
    );
    assert_eq!(
        offline_skin_env(&json!({"skin": "", "model": "classic", "cape": "/c.png"})),
        m(&[("HORIZON_OFFLINE_CAPE", "/c.png")])
    );
    assert!(offline_skin_env(&json!({})).is_empty() && offline_skin_env(&Value::Null).is_empty());
}

