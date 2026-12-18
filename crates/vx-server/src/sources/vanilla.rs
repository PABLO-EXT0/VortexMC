//! Mojang: the version manifest, a version's JSON, and its `downloads.server` entry.

use super::{get_json, Resolved};
use crate::kind::ServerKind;
use serde_json::Value;
use vx_core::{VxError, VxResult};
use vx_net::net::fetch_json;

pub const MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

/// (url, sha1) of a version's JSON, from the manifest.
pub fn version_entry(manifest: &Value, mc: &str) -> VxResult<(String, Option<String>)> {
    let entry = manifest["versions"]
        .as_array()
        .ok_or_else(|| VxError::network("Mojang sent an unexpected version list"))?
        .iter()
        .find(|v| v["id"].as_str() == Some(mc))
        .ok_or_else(|| {
            VxError::not_found(format!("Minecraft {mc} is not in Mojang's version list"))
        })?;
    let url = entry["url"]
        .as_str()
        .ok_or_else(|| VxError::network("Mojang sent a version without a link"))?;
    Ok((url.to_string(), entry["sha1"].as_str().map(str::to_string)))
}

/// Release ids in the manifest's own order (newest first). Snapshots are left out.
pub fn list(manifest: &Value) -> VxResult<Vec<String>> {
    let versions = manifest["versions"]
        .as_array()
        .ok_or_else(|| VxError::network("Mojang sent an unexpected version list"))?;
    Ok(versions
        .iter()
        .filter(|v| v["type"].as_str() == Some("release"))
        .filter_map(|v| v["id"].as_str().map(str::to_string))
        .collect())
}

/// The version JSON's `downloads.server`. A version with no server jar (very old ones) is an error.
pub fn parse_server_download(
    meta: &Value,
    mc: &str,
) -> VxResult<(String, Option<String>, Option<u64>)> {
    let server = &meta["downloads"]["server"];
    let url = server["url"].as_str().ok_or_else(|| {
        VxError::not_found(format!(
            "Minecraft {mc} has no dedicated server to download"
        ))
    })?;
    Ok((
        url.to_string(),
        server["sha1"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_string),
        server["size"].as_u64(),
    ))
}

/// The Java major a version asks for (`javaVersion.majorVersion`), or None when the JSON does not say.
pub fn java_major(meta: &Value) -> Option<i64> {
    meta["javaVersion"]["majorVersion"]
        .as_i64()
        .filter(|m| *m != 0)
}

/// The version JSON for `mc`, checked against the manifest's sha1.
pub fn fetch_version_json(mc: &str) -> VxResult<Value> {
    let manifest = get_json(MANIFEST_URL)?;
    let (url, sha1) = version_entry(&manifest, mc)?;
    fetch_json(&url, sha1.as_deref()).map(|(v, _)| v)
}

pub fn resolve(mc: &str, meta: &Value) -> VxResult<Resolved> {
    let (url, sha1, size) = parse_server_download(meta, mc)?;
    Ok(Resolved {
        kind: ServerKind::Vanilla,
        mc_version: mc.to_string(),
        build: String::new(),
        url,
        size,
        sha1,
        sha256: None,
        md5: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn manifest() -> Value {
        json!({"latest": {"release": "1.21.4", "snapshot": "25w01a"}, "versions": [
            {"id": "25w01a", "type": "snapshot", "url": "https://piston-meta.mojang.com/v1/packages/a/25w01a.json", "sha1": "aa"},
            {"id": "1.21.4", "type": "release", "url": "https://piston-meta.mojang.com/v1/packages/b/1.21.4.json", "sha1": "bb"},
            {"id": "1.21.1", "type": "release", "url": "https://piston-meta.mojang.com/v1/packages/c/1.21.1.json", "sha1": "cc"}
        ]})
    }

    #[test]
    fn lists_releases_in_manifest_order() {
        assert_eq!(list(&manifest()).unwrap(), ["1.21.4", "1.21.1"]);
    }

    #[test]
    fn finds_the_version_json_entry() {
        let (url, sha1) = version_entry(&manifest(), "1.21.1").unwrap();
        assert_eq!(
            url,
            "https://piston-meta.mojang.com/v1/packages/c/1.21.1.json"
        );
        assert_eq!(sha1.as_deref(), Some("cc"));
        assert_eq!(
            version_entry(&manifest(), "1.0").unwrap_err().code,
            "not_found"
        );
    }

    #[test]
    fn reads_the_server_download_and_java_major() {
        let meta = json!({"javaVersion": {"component": "java-runtime-delta", "majorVersion": 21},
            "downloads": {"server": {"sha1": "dd", "size": 123, "url": "https://piston-data.mojang.com/v1/objects/dd/server.jar"}}});
        let (url, sha1, size) = parse_server_download(&meta, "1.21.4").unwrap();
        assert_eq!(
            url,
            "https://piston-data.mojang.com/v1/objects/dd/server.jar"
        );
        assert_eq!(sha1.as_deref(), Some("dd"));
        assert_eq!(size, Some(123));
        assert_eq!(java_major(&meta), Some(21));
        let r = resolve("1.21.4", &meta).unwrap();
        assert_eq!(r.kind, ServerKind::Vanilla);
        assert_eq!(r.build, "");
        assert_eq!(r.sha256, None);
    }

    #[test]
    fn a_version_without_a_server_jar_is_refused() {
        let meta = json!({"downloads": {"client": {"url": "x"}}});
        assert_eq!(
            parse_server_download(&meta, "1.2.5").unwrap_err().code,
            "not_found"
        );
        assert_eq!(java_major(&json!({})), None);
    }
}
