//! Purpur API v2: the version list, the latest build of a version, and a build's md5.

use super::{get_json, id_text, sort_desc, token, Resolved};
use crate::kind::ServerKind;
use serde_json::Value;
use vx_core::{VxError, VxResult};

pub const PROJECT_URL: &str = "https://api.purpurmc.org/v2/purpur";

pub fn parse_versions(v: &Value) -> VxResult<Vec<String>> {
    let list = v["versions"]
        .as_array()
        .ok_or_else(|| VxError::network("Purpur sent an unexpected version list"))?;
    let mut out: Vec<String> = list
        .iter()
        .filter_map(|s| s.as_str().map(str::to_string))
        .collect();
    sort_desc(&mut out);
    Ok(out)
}

pub fn list(project: &Value) -> VxResult<Vec<String>> {
    parse_versions(project)
}

/// `builds.latest` of one version's info.
pub fn parse_latest(v: &Value) -> VxResult<String> {
    id_text(&v["builds"]["latest"])
        .ok_or_else(|| VxError::not_found("Purpur has no build for this version"))
}

/// The md5 a build's info publishes, checked for shape (32 hex digits).
pub fn parse_md5(v: &Value) -> VxResult<String> {
    let md5 = v["md5"]
        .as_str()
        .filter(|s| s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(|| VxError::network("Purpur sent a build without a checksum"))?;
    Ok(md5.to_ascii_lowercase())
}

pub fn download_url(mc: &str, build: &str) -> String {
    format!("{PROJECT_URL}/{mc}/{build}/download")
}

pub fn resolve(mc: &str, build: Option<&str>) -> VxResult<Resolved> {
    let build = match build {
        Some(b) => token("build", b)?,
        None => parse_latest(&get_json(&format!("{PROJECT_URL}/{mc}"))?)?,
    };
    let info = get_json(&format!("{PROJECT_URL}/{mc}/{build}"))?;
    let md5 = parse_md5(&info)?;
    Ok(Resolved {
        kind: ServerKind::Purpur,
        mc_version: mc.to_string(),
        url: download_url(mc, &build),
        build,
        size: None,
        sha1: None,
        sha256: None,
        md5: Some(md5),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn versions_newest_first() {
        let v = json!({"project": "purpur", "versions": ["1.20.1", "1.21.4", "1.21"]});
        assert_eq!(parse_versions(&v).unwrap(), ["1.21.4", "1.21", "1.20.1"]);
        assert!(parse_versions(&json!({})).is_err());
    }

    #[test]
    fn latest_build_is_a_number_or_a_string() {
        assert_eq!(
            parse_latest(&json!({"builds": {"latest": 2140, "all": []}})).unwrap(),
            "2140"
        );
        assert_eq!(
            parse_latest(&json!({"builds": {"latest": "2141"}})).unwrap(),
            "2141"
        );
        assert_eq!(
            parse_latest(&json!({"builds": {}})).unwrap_err().code,
            "not_found"
        );
    }

    #[test]
    fn md5_must_look_like_one() {
        let good = "D41D8CD98F00B204E9800998ECF8427E";
        assert_eq!(
            parse_md5(&json!({"md5": good, "result": "SUCCESS"})).unwrap(),
            good.to_ascii_lowercase()
        );
        assert!(parse_md5(&json!({"md5": "xyz"})).is_err());
        assert!(parse_md5(&json!({})).is_err());
    }

    #[test]
    fn download_path_is_per_build() {
        assert_eq!(
            download_url("1.21.4", "2140"),
            "https://api.purpurmc.org/v2/purpur/1.21.4/2140/download"
        );
    }
}
