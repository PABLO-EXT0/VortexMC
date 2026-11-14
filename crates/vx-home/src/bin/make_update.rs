//! Maintainer tool (packaging/make_update.py): make the signing key once, then sign each release's update.json.
//!
//!     vx-make-update keygen --out ~/secrets/vortexmc-update.key
//!     vx-make-update pubkey --key ~/secrets/vortexmc-update.key
//!     vx-make-update manifest --key <key> --version 1.2.3 [--dist dist] [--notes notes.txt]
//!
//! The key file is the base64 of the 32-byte Ed25519 seed (the same file the Python tool writes). The private key never
//! goes in the repository. `manifest` writes dist/update.json and dist/update.json.sig and checks the result with the
//! same code the launcher uses, so a manifest the launcher would refuse is never produced.

use base64::Engine;
use ed25519_dalek::{Signer, SigningKey};
use serde_json::json;
use std::path::{Path, PathBuf};
use vx_home::manifest::{parse_manifest, FORMAT};

const ASSETS: &[(&str, &str, &str)] = &[
    ("windows-x64", "VortexMC-{v}-setup.exe", "installer"),
    ("linux-x64", "VortexMC-{v}-x86_64.AppImage", "appimage"),
];

fn b64(b: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(b)
}

fn load_key(path: &Path) -> Result<SigningKey, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let seed = base64::engine::general_purpose::STANDARD
        .decode(text.trim())
        .map_err(|_| "the key file is not base64".to_string())?;
    let seed: [u8; 32] = seed
        .try_into()
        .map_err(|_| "the key is not 32 bytes".to_string())?;
    Ok(SigningKey::from_bytes(&seed))
}

fn public_b64(key: &SigningKey) -> String {
    b64(key.verifying_key().as_bytes())
}

fn keygen(out: &Path) -> Result<(), String> {
    if out.exists() {
        return Err(format!(
            "{} already exists. Refusing to overwrite a signing key.",
            out.display()
        ));
    }
    let key = SigningKey::from_bytes(&rand::random::<[u8; 32]>());
    if let Some(p) = out.parent() {
        std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut opts, 0o600);
    use std::io::Write;
    writeln!(
        opts.open(out).map_err(|e| e.to_string())?,
        "{}",
        b64(&key.to_bytes())
    )
    .map_err(|e| e.to_string())?;
    println!(
        "Private key written to {} (owner-only). Back it up somewhere safe and never commit it.",
        out.display()
    );
    println!("Put this in vortexmc/release_info.py and vx-core's release_info.rs as UPDATE_PUBLIC_KEY:\n\n    {}", public_b64(&key));
    Ok(())
}

fn manifest(key_path: &Path, dist: &Path, version: &str, notes: &str) -> Result<(), String> {
    let key = load_key(key_path)?;
    let mut assets = serde_json::Map::new();
    for (plat, pattern, kind) in ASSETS {
        let f = dist.join(pattern.replace("{v}", version));
        if let Ok(bytes) = std::fs::read(&f) {
            use sha2::Digest;
            assets.insert(
                plat.to_string(),
                json!({"name": f.file_name().unwrap().to_string_lossy(), "kind": kind, "size": bytes.len(),
                    "sha256": hex::encode(sha2::Sha256::digest(&bytes))}),
            );
        }
    }
    if assets.is_empty() {
        return Err(format!(
            "No release files for {version} in {}. Build them first.",
            dist.display()
        ));
    }
    let doc = json!({"format": FORMAT, "version": version, "released": today(), "notes": notes, "assets": assets});
    let data = serde_json::to_vec_pretty(&doc).map_err(|e| e.to_string())?;
    let sig = b64(&key.sign(&data).to_bytes());
    parse_manifest(&data, &public_b64(&key), sig.as_bytes())
        .map_err(|e| format!("The launcher would refuse this manifest: {}", e.message))?; // exactly what the launcher will do
    std::fs::write(dist.join("update.json"), &data).map_err(|e| e.to_string())?;
    std::fs::write(dist.join("update.json.sig"), sig).map_err(|e| e.to_string())?;
    println!("Wrote update.json and update.json.sig for {version}.");
    Ok(())
}

/// YYYY-MM-DD in UTC (days since the epoch, civil-from-days).
fn today() -> String {
    let days = (vx_core::now() / 86400.0) as i64 + 719_468;
    let era = days.div_euclid(146_097);
    let doe = days.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let path = |name: &str| {
        flag(name)
            .map(PathBuf::from)
            .ok_or(format!("{name} is required"))
    };
    let result = match args.first().map(String::as_str) {
        Some("keygen") => path("--out").and_then(|p| keygen(&p)),
        Some("pubkey") => path("--key")
            .and_then(|p| load_key(&p))
            .map(|k| println!("{}", public_b64(&k))),
        Some("manifest") => (|| {
            let notes = match flag("--notes") {
                Some(n) => std::fs::read_to_string(n)
                    .map_err(|e| e.to_string())?
                    .chars()
                    .take(4000)
                    .collect(),
                None => String::new(),
            };
            let version =
                flag("--version").unwrap_or_else(|| vx_core::release_info::VERSION.into());
            manifest(
                &path("--key")?,
                &flag("--dist").map(PathBuf::from).unwrap_or("dist".into()),
                &version,
                &notes,
            )
        })(),
        _ => Err("usage: vx-make-update keygen|pubkey|manifest (see the file header)".into()),
    };
    if let Err(e) = result {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
