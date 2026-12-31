//! ely_skins.py: the skin of an Ely.by account, read from Ely.by's skin system and kept as a copy on this computer.
//! Ely.by owns the skin: it is changed on ely.by, so every change call here says so. VortexMC only reads it, for its own
//! screens and to hand to games that draw offline skins. The copy is checked like any untrusted image (PNG, 64x64 or
//! 64x32, size cap) each time it is read. `SkinRouter` sends the calls of `elyby` accounts here.

use super::skins::{check_png_skin, MAX_SKIN_LOCAL};
use super::store::Accounts;
use base64::Engine;
use regex::Regex;
use serde_json::{json, Map, Value};
use sha1::{Digest, Sha1};
use std::path::PathBuf;
use std::sync::{Arc, LazyLock};
use vx_core::fsutil::write_bytes;
use vx_core::security::safe_join;
use vx_core::{VxError, VxResult};
use vx_net::net::{api_call, fetch_bytes};

pub const SKIN_SYSTEM: &str = "https://skinsystem.ely.by";
pub const MANAGE_URL: &str = "https://ely.by/skins";
pub const MANAGED: &str = "Skins of an Ely.by account are changed on ely.by.";
/// seconds a copy counts as current when a game is about to start with it
pub const FRESH_FOR: f64 = 3600.0;
static ACCOUNT_ID: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z0-9_-]{1,64}\z").unwrap());

fn b64(b: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(b)
}

pub struct ElySkins {
    pub folder: PathBuf,
    pub accounts: Arc<Accounts>,
    pub publish: Arc<dyn Fn() + Send + Sync>,
    /// tests point it at the Ely.by fake
    pub skin_system: String,
}

impl ElySkins {
    pub fn new(
        folder: PathBuf,
        accounts: Arc<Accounts>,
        publish: Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        Self {
            folder,
            accounts,
            publish,
            skin_system: SKIN_SYSTEM.into(),
        }
    }

    fn ely(&self, id: &str) -> VxResult<Value> {
        let a = self.accounts.get(id)?;
        if a["type"] != "elyby" {
            return Err(VxError::validation("This is not an Ely.by account"));
        }
        Ok(a)
    }

    fn file(&self, id: &str) -> VxResult<PathBuf> {
        if !ACCOUNT_ID.is_match(id) {
            return Err(VxError::validation("That profile id is not valid"));
        }
        safe_join(&self.folder, &format!("{id}.png"))
    }

    fn read(&self, id: &str) -> Option<Vec<u8>> {
        let data = std::fs::read(self.file(id).ok()?)
            .ok()
            .filter(|d| !d.is_empty())?;
        check_png_skin(&b64(&data)).ok() // re-checked: the file could be swapped
    }

    /// (file, arms) of the copy, for a game that draws it itself. None when there is none.
    pub fn path_for(&self, id: &str) -> VxResult<Option<(PathBuf, String)>> {
        let a = self.ely(id)?;
        Ok(self.read(id).map(|_| {
            (
                self.file(id).unwrap(),
                a["variant"].as_str().unwrap_or("classic").to_string(),
            )
        }))
    }

    /// No copy, or one older than an hour: worth asking Ely.by again before a game draws it.
    pub fn is_stale(&self, id: &str) -> bool {
        self.file(id)
            .ok()
            .and_then(|f| std::fs::metadata(f).ok())
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.elapsed().ok())
            .is_none_or(|e| e.as_secs_f64() > FRESH_FOR)
    }

    /// Asks Ely.by for the current skin and keeps a copy. None when the account has none (or an unusable one).
    pub fn refresh(&self, id: &str) -> VxResult<Option<Vec<u8>>> {
        let a = self.ely(id)?;
        let name = percent_encoding::utf8_percent_encode(
            a["name"].as_str().unwrap_or(""),
            percent_encoding::NON_ALPHANUMERIC,
        )
        .to_string();
        let (_, body) = api_call(
            reqwest::Method::GET,
            &format!("{}/textures/{name}", self.skin_system),
            "the Ely.by skin system",
            None,
            |r| r,
        )?;
        let skin = body
            .get("SKIN")
            .filter(|s| s.is_object())
            .cloned()
            .unwrap_or(json!({}));
        let Some(url) = skin["url"].as_str().filter(|u| !u.is_empty()) else {
            return self.none(id, &a);
        };
        let arms = if skin["metadata"]["model"] == "slim" {
            "slim"
        } else {
            "classic"
        };
        let png = match fetch_bytes(url, 2, MAX_SKIN_LOCAL).and_then(|b| check_png_skin(&b64(&b))) {
            Ok(p) => p,
            Err(e) if e.code == "validation" => {
                tracing::info!(
                    "Ignoring an Ely.by skin VortexMC cannot show: {}",
                    e.message
                );
                return self.none(id, &a);
            }
            Err(e) => return Err(e),
        };
        std::fs::create_dir_all(&self.folder)
            .map_err(|e| VxError::fs(format!("Could not save the skin: {e}")))?;
        write_bytes(&self.file(id)?, &png)
            .map_err(|e| VxError::fs(format!("Could not save the skin: {}", e.message)))?;
        self.remember(
            id,
            &a,
            Some(format!("ely:{}", &hex::encode(Sha1::digest(&png))[..12])),
            arms,
        )?;
        Ok(Some(png))
    }

    fn none(&self, id: &str, a: &Value) -> VxResult<Option<Vec<u8>>> {
        self.forget(id);
        self.remember(id, a, None, "classic")?;
        Ok(None)
    }

    /// skin_url changes with the picture, so every cached face and model redraws.
    fn remember(&self, id: &str, a: &Value, skin_url: Option<String>, arms: &str) -> VxResult<()> {
        let url = skin_url.map(Value::from).unwrap_or(Value::Null);
        // Writing the key even for "no skin" records that Ely.by has answered.
        if a.get("skin_url") != Some(&url) || a["variant"] != arms {
            let mut f = Map::new();
            f.insert("skin_url".into(), url);
            f.insert("variant".into(), json!(arms));
            self.accounts.update(id, &f)?;
            (self.publish)();
        }
        Ok(())
    }

    pub fn head(&self, id: &str) -> VxResult<Value> {
        let a = self.ely(id)?;
        let mut data = self.read(id);
        // No `skin_url` at all: Ely.by was never reached (offline at sign-in), so it is asked now.
        if data.is_none()
            && (a.get("skin_url").is_none() || vx_core::bridge::truthy(&a["skin_url"]))
        {
            // the copy was cleared: fetch it again, once
            match self.refresh(id) {
                Ok(d) => data = d,
                Err(e) if e.is_network() || e.code == "filesystem" => return Ok(Value::Null),
                Err(e) => return Err(e),
            }
        }
        Ok(match data {
            Some(d) => {
                json!({"data": b64(&d), "variant": self.accounts.get(id)?["variant"].as_str().unwrap_or("classic")})
            }
            None => Value::Null,
        })
    }

    /// The full picture for the skin page. Without a network it shows the saved copy, marked stale.
    pub fn profile(&self, id: &str) -> VxResult<Value> {
        let a = self.ely(id)?;
        let extra = |mut v: Value| {
            v["capes"] = json!([]);
            v["managed"] = json!("elyby");
            v["manage_url"] = json!(MANAGE_URL);
            v
        };
        match self.refresh(id) {
            Err(e) if e.is_network() => {
                let data = self.read(id);
                Ok(extra(
                    json!({"name": a["name"], "skin": data.map(|d| b64(&d)), "variant": a["variant"].as_str().unwrap_or("classic"), "stale": true, "reason": e.message}),
                ))
            }
            Err(e) => Err(e),
            Ok(data) => {
                let arms = self.accounts.get(id)?["variant"]
                    .as_str()
                    .unwrap_or("classic")
                    .to_string();
                let has = data.is_some();
                Ok(extra(
                    json!({"name": a["name"], "skin": data.map(|d| b64(&d)), "variant": if has { arms } else { "classic".into() }, "stale": false}),
                ))
            }
        }
    }

    pub fn forget(&self, id: &str) {
        if let Ok(f) = self.file(id) {
            let _ = std::fs::remove_file(f);
        }
    }
}
