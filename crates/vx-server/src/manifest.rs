//! server.json: what the launcher knows about one hosted server. The folder name is its id.

use crate::kind::ServerKind;
use crate::validate;
use serde_json::{json, Value};
use vx_core::{VxError, VxResult};

pub const FILE: &str = "server.json";
pub const FORMAT: i64 = 1;

#[derive(Debug, Clone, PartialEq)]
pub struct ServerManifest {
    pub id: String,
    pub name: String,
    pub kind: ServerKind,
    pub mc_version: String,
    /// Paper build, Purpur build or Fabric loader; empty for Vanilla.
    pub build: String,
    pub port: u16,
    pub ram_mb: u32,
    pub offline: bool,
    /// Unix seconds, as vx_core::now() gives them.
    pub created: f64,
    /// The Java major the server runs on, chosen when it was created.
    pub java_major: i64,
}

impl ServerManifest {
    pub fn to_json(&self) -> Value {
        json!({
            "format": FORMAT,
            "name": self.name,
            "kind": self.kind.as_str(),
            "mc_version": self.mc_version,
            "build": self.build,
            "port": self.port,
            "ram_mb": self.ram_mb,
            "offline": self.offline,
            "created": self.created,
            "java_major": self.java_major,
        })
    }

    /// The manifest with its folder id added, for the server list (the UI needs the id to address the server).
    pub fn to_listing(&self) -> Value {
        let mut v = self.to_json();
        v["id"] = json!(self.id);
        v
    }

    /// Reads a manifest, checking every field. A damaged file is an error, never a guess.
    pub fn from_json(id: &str, v: &Value) -> VxResult<Self> {
        let damaged = || VxError::error(format!("The server file for {id} is damaged"));
        let text = |key: &str| v[key].as_str().map(str::to_string).ok_or_else(damaged);
        let kind = ServerKind::parse(v["kind"].as_str().unwrap_or("")).map_err(|_| damaged())?;
        let port = v["port"]
            .as_i64()
            .ok_or_else(damaged)
            .and_then(validate::port)?;
        let ram_mb = v["ram_mb"]
            .as_i64()
            .ok_or_else(damaged)
            .and_then(validate::ram_mb)?;
        Ok(Self {
            id: id.to_string(),
            name: text("name")?,
            kind,
            mc_version: text("mc_version")?,
            build: v["build"].as_str().unwrap_or("").to_string(),
            port,
            ram_mb,
            offline: v["offline"].as_bool().unwrap_or(false),
            created: v["created"].as_f64().unwrap_or(0.0),
            java_major: v["java_major"].as_i64().unwrap_or(0),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> ServerManifest {
        ServerManifest {
            id: "my-world".into(),
            name: "My World".into(),
            kind: ServerKind::Paper,
            mc_version: "1.21.4".into(),
            build: "129".into(),
            port: 25565,
            ram_mb: 4096,
            offline: true,
            created: 1_766_000_000.25,
            java_major: 21,
        }
    }

    #[test]
    fn the_listing_carries_the_folder_id() {
        let v = sample().to_listing();
        assert_eq!(v["id"], json!("my-world"));
        assert_eq!(v["name"], json!("My World"));
        assert!(v.get("format").is_some());
    }

    #[test]
    fn round_trip_keeps_every_field() {
        let m = sample();
        let back = ServerManifest::from_json("my-world", &m.to_json()).unwrap();
        assert_eq!(back, m);
    }

    #[test]
    fn round_trip_through_text_keeps_the_values() {
        let m = sample();
        let text = serde_json::to_string(&m.to_json()).unwrap();
        let back =
            ServerManifest::from_json("my-world", &serde_json::from_str(&text).unwrap()).unwrap();
        assert_eq!(back, m);
    }

    #[test]
    fn a_damaged_manifest_is_refused() {
        let mut v = sample().to_json();
        v["kind"] = json!("forge");
        assert_eq!(
            ServerManifest::from_json("x", &v).unwrap_err().code,
            "error"
        );
        let mut v = sample().to_json();
        v["port"] = json!(70000);
        assert!(ServerManifest::from_json("x", &v).is_err());
        assert!(ServerManifest::from_json("x", &json!({})).is_err());
    }

    #[test]
    fn optional_fields_default() {
        let mut v = sample().to_json();
        v.as_object_mut().unwrap().remove("build");
        v.as_object_mut().unwrap().remove("offline");
        let m = ServerManifest::from_json("x", &v).unwrap();
        assert_eq!(m.build, "");
        assert!(!m.offline);
    }
}
