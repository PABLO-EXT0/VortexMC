//! Minisign signature checks, verify only (minisign.py). A public key is base64 of `Ed` + 8-byte key id + 32-byte key; a
//! signature is four lines (untrusted comment, `Ed`/`ED` + key id + signature, trusted comment, global signature).
//! `Ed` signs the file, `ED` its BLAKE2b-512 hash. Both signatures must verify.

use crate::release::{b64, ed25519_verify};
use blake2::Digest;
use serde_json::Value;
use vx_core::{VxError, VxResult};

pub const TRUSTED: &str = "trusted comment: ";
pub const UNTRUSTED: &str = "untrusted comment:";
pub const MAX_SIGNATURE_TEXT: usize = 4096;

/// `BadSignature` (a ValidationError with its own code).
pub fn bad(message: &str) -> VxError {
    VxError::new("bad_signature", message)
}

#[derive(Debug, Clone, PartialEq)]
pub struct PublicKey {
    pub key_id: Vec<u8>,
    pub key: Vec<u8>,
}

fn decode(text: &str) -> VxResult<Vec<u8>> {
    b64(text.trim()).ok_or_else(|| bad("The signature is not readable"))
}

/// A bare base64 key (`RWT...`) or a whole `.pub` file.
pub fn read_key(text: &Value) -> VxResult<PublicKey> {
    let text = match text.as_str() {
        Some(t) if !t.trim().is_empty() => t,
        _ => return Err(bad("The signing key is not readable")),
    };
    let lines: Vec<&str> = text
        .trim()
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with(UNTRUSTED))
        .collect();
    if lines.len() != 1 {
        return Err(bad("The signing key is not readable"));
    }
    let raw = decode(lines[0])?;
    if raw.len() != 42 || &raw[..2] != b"Ed" {
        return Err(bad("The signing key is not a minisign key"));
    }
    Ok(PublicKey {
        key_id: raw[2..10].to_vec(),
        key: raw[10..].to_vec(),
    })
}

/// The trusted comment if `signature` is `key`'s over `data`; `bad_signature` otherwise.
pub fn check(data: &[u8], signature: &Value, key: &PublicKey) -> VxResult<String> {
    let sig = match signature.as_str() {
        Some(s) if s.chars().count() <= MAX_SIGNATURE_TEXT => s,
        _ => return Err(bad("The signature is not readable")),
    };
    let norm = sig.replace("\r\n", "\n");
    let lines: Vec<&str> = norm.trim_matches('\n').split('\n').collect();
    if lines.len() != 4 || !lines[0].starts_with(UNTRUSTED) || !lines[2].starts_with(TRUSTED) {
        return Err(bad("The signature is not readable"));
    }
    let (raw, global) = (decode(lines[1])?, decode(lines[3])?);
    if raw.len() != 74 || global.len() != 64 {
        return Err(bad("The signature is not readable"));
    }
    let (algorithm, key_id, sig) = (&raw[..2], &raw[2..10], &raw[10..]);
    if key_id != key.key_id.as_slice() {
        return Err(bad(
            "The file is signed with a different key than this project's",
        ));
    }
    let message = match algorithm {
        b"ED" => blake2::Blake2b512::digest(data).to_vec(),
        b"Ed" => data.to_vec(),
        _ => return Err(bad("The signature uses an unknown method")),
    };
    if !ed25519_verify(&key.key, &message, sig) {
        return Err(bad("The signature does not match this file"));
    }
    let comment = &lines[2][TRUSTED.len()..];
    let mut signed = sig.to_vec();
    signed.extend_from_slice(comment.as_bytes());
    if !ed25519_verify(&key.key, &signed, &global) {
        return Err(bad("The signature's trusted comment was changed"));
    }
    Ok(comment.to_string())
}
