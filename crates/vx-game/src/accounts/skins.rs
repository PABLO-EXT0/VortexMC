//! Skins (services/skins.py, local_skins.py, saved_skins.py): the Microsoft profile API, local skins for offline
//! profiles, the router that picks one by account type, and the player's saved skins. Every picture is checked as an
//! untrusted PNG header before it is stored or sent.

use super::msa::Body;
use super::sessions::Sessions;
use super::store::{fields, Accounts};
use base64::Engine;
use regex::Regex;
use reqwest::Method;
use serde_json::{json, Map, Value};
use sha1::Digest;
use std::path::PathBuf;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use vx_core::fsutil::{read_json, write_bytes, write_json};
use vx_core::security::safe_join;
use vx_core::{VxError, VxResult};

pub const TEXTURE_HOST: &str = "textures.minecraft.net";
pub const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";
pub const MAX_SKIN_MS: usize = 1024 * 1024;
pub const MAX_SKIN_LOCAL: usize = 256 * 1024;
pub const VARIANTS: &[&str] = &["classic", "slim"];
static ACCOUNT_ID: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z0-9_-]{1,64}\z").unwrap());
static SAVED_ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[0-9a-f]{12}\z").unwrap());
pub const MAX_SAVED: usize = 200;

fn b64(data: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(data)
}

/// Python's `base64.b64decode(data, validate=True)`.
fn unb64(data: &str) -> Option<Vec<u8>> {
    base64::engine::general_purpose::STANDARD.decode(data).ok()
}

fn size_of(png: &[u8]) -> (u32, u32) {
    (
        u32::from_be_bytes(png[16..20].try_into().unwrap()),
        u32::from_be_bytes(png[20..24].try_into().unwrap()),
    )
}

/// A PNG that is all there: the signature, then whole chunks from `IHDR` to `IEND`. A cut-off download or a web page
/// sent in a texture's place fails.
fn whole_png(data: &[u8]) -> bool {
    let Some(mut rest) = data.strip_prefix(PNG) else {
        return false;
    };
    if rest.get(4..8) != Some(b"IHDR") {
        return false;
    }
    while let Some((head, _)) = rest.split_first_chunk::<8>() {
        let len = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize;
        // length, name, data and checksum
        let Some(next) = len.checked_add(12).and_then(|n| rest.get(n..)) else {
            return false;
        };
        if &head[4..] == b"IEND" {
            return true;
        }
        rest = next;
    }
    false
}

/// skins.py `check_skin` (Microsoft uploads: 1 MiB, 24-byte header minimum).
pub fn check_skin(data: &str) -> VxResult<Vec<u8>> {
    let png = unb64(data).ok_or_else(|| VxError::validation("That file could not be read"))?;
    if png.len() > MAX_SKIN_MS {
        return Err(VxError::validation("That image is too large for a skin"));
    }
    if png.len() < 24 || !png.starts_with(PNG) || &png[12..16] != b"IHDR" {
        return Err(VxError::validation("A skin must be a PNG image"));
    }
    let (w, h) = size_of(&png);
    if !matches!((w, h), (64, 64) | (64, 32)) {
        return Err(VxError::validation(format!(
            "A skin must be 64x64 or 64x32 pixels, this one is {w}x{h}"
        )));
    }
    Ok(png)
}

/// local_skins.py `check_png_skin` (256 KiB, 33-byte minimum, its own wording).
pub fn check_png_skin(data: &str) -> VxResult<Vec<u8>> {
    let png = unb64(data).ok_or_else(|| VxError::validation("That file could not be read"))?;
    if png.len() > MAX_SKIN_LOCAL {
        return Err(VxError::validation(
            "That image is too large for a skin (256 KB at most)",
        ));
    }
    if png.len() < 33 || !png.starts_with(PNG) || &png[12..16] != b"IHDR" {
        return Err(VxError::validation("A skin must be a PNG image"));
    }
    let (w, h) = size_of(&png);
    if !matches!((w, h), (64, 64) | (64, 32)) {
        return Err(VxError::validation(format!(
            "A skin must be 64x64 or 64x32 pixels; this one is {w}x{h}"
        )));
    }
    Ok(png)
}

pub fn check_cape(png: &[u8]) -> VxResult<Vec<u8>> {
    if png.len() > MAX_SKIN_LOCAL * 4
        || png.len() < 33
        || !png.starts_with(PNG)
        || &png[12..16] != b"IHDR"
    {
        return Err(VxError::validation(
            "A cape must be a PNG image of reasonable size",
        ));
    }
    let (w, h) = size_of(png);
    if ![64, 128, 256, 512].contains(&w) || h * 2 != w {
        return Err(VxError::validation(format!(
            "A cape must be 64x32 pixels (or the same scaled up); this one is {w}x{h}"
        )));
    }
    Ok(png.to_vec())
}

pub fn check_variant(v: &str) -> VxResult<String> {
    if VARIANTS.contains(&v) {
        Ok(v.into())
    } else {
        Err(VxError::validation("The arm style must be classic or slim"))
    }
}

// --- Microsoft -------------------------------------------------------------------------------------------------------
pub struct Skins {
    pub sessions: Arc<Sessions>,
    pub folder: PathBuf,
    pub hosts: Vec<String>,
}

impl Skins {
    fn call(
        &self,
        id: &str,
        method: Method,
        path: &str,
        body: impl Fn() -> Body,
    ) -> VxResult<Map<String, Value>> {
        let url = format!("{}{path}", self.sessions.auth.ep.minecraft);
        let token = self.sessions.fresh(id, false)?["token"]
            .as_str()
            .unwrap_or("")
            .to_string();
        let (mut status, mut out) = self.sessions.auth.call(
            method.clone(),
            &url,
            "the Minecraft services",
            Some(&token),
            body(),
        )?;
        if status == 401 {
            let token = self.sessions.fresh(id, true)?["token"]
                .as_str()
                .unwrap_or("")
                .to_string();
            (status, out) = self.sessions.auth.call(
                method,
                &url,
                "the Minecraft services",
                Some(&token),
                body(),
            )?;
        }
        if status >= 400 {
            let text = [out.get("errorMessage"), out.get("error")]
                .into_iter()
                .flatten()
                .find(|v| vx_core::bridge::truthy(v))
                .map(vx_core::config::rules::py_str)
                .unwrap_or(format!("error {status}"));
            return Err(VxError::error(format!(
                "The Minecraft services refused that: {text}"
            )));
        }
        Ok(out)
    }

    fn microsoft(&self, id: &str) -> VxResult<Value> {
        let a = self.sessions.accounts.get(id)?;
        if a["type"] != "microsoft" {
            return Err(VxError::validation("Skins need a Microsoft account"));
        }
        Ok(a)
    }

    /// A skin or cape as base64, from the cache when seen before (texture URLs are content addressed).
    #[doc(hidden)]
    pub fn texture(&self, url: &str) -> VxResult<Option<String>> {
        let Ok(mut u) = url::Url::parse(url) else {
            return Ok(None);
        };
        let host = u.host_str().unwrap_or("").to_string();
        if !self.hosts.contains(&host) {
            return Ok(None);
        }
        if host == TEXTURE_HOST {
            let _ = u.set_scheme("https"); // the profile lists them as http
        }
        let url = if host == TEXTURE_HOST {
            u.to_string()
        } else {
            url.to_string()
        };
        let path = self.folder.join(format!(
            "{}.png",
            hex::encode(sha1::Sha1::digest(url.as_bytes()))
        ));
        // A kept copy that is not a whole picture is fetched again, or it would be shown (as nothing) for ever.
        let raw = match std::fs::read(&path).ok().filter(|r| whole_png(r)) {
            Some(r) => r,
            None => {
                let r = vx_net::net::fetch_bytes(&url, 2, vx_net::net::MAX_BYTES)?;
                if !whole_png(&r) {
                    return Err(VxError::network(format!("{host} sent a broken picture")));
                }
                write_bytes(&path, &r)?;
                r
            }
        };
        Ok(Some(b64(&raw)))
    }

    fn store(&self, id: &str, profile: &Value) -> VxResult<Map<String, Value>> {
        let mut f = fields(&[("name", profile["name"].clone())]);
        f.extend(super::msa::active_skin(profile));
        self.sessions.accounts.update(id, &f)?;
        self.sessions.publish();
        Ok(f)
    }

    pub fn head(&self, id: &str) -> VxResult<Value> {
        let a = self.sessions.accounts.get(id)?;
        let Some(url) = a["skin_url"].as_str().filter(|s| !s.is_empty()) else {
            return Ok(Value::Null);
        };
        match self.texture(url) {
            Ok(Some(d)) => Ok(
                json!({"data": d, "variant": a.get("variant").cloned().unwrap_or(json!("classic"))}),
            ),
            Ok(None) => {
                tracing::warn!("The account's skin is not on a texture site VortexMC reads");
                Ok(Value::Null)
            }
            Err(e) if e.is_network() => {
                tracing::warn!("Could not load the account's skin: {}", e.message);
                Ok(Value::Null)
            }
            Err(e) => Err(e),
        }
    }

    pub fn profile(&self, id: &str) -> VxResult<Value> {
        let a = self.microsoft(id)?;
        let body = match self.call(id, Method::GET, "/minecraft/profile", || Body::None) {
            Ok(b) => Value::Object(b),
            Err(e) if e.is_network() => {
                let head = self.head(id)?;
                return Ok(
                    json!({"name": a["name"], "skin": head.get("data").cloned().unwrap_or(Value::Null),
                                 "variant": a.get("variant").cloned().unwrap_or(json!("classic")), "capes": [], "stale": true, "reason": e.message}),
                );
            }
            Err(e) => return Err(e),
        };
        let f = self.store(id, &body)?;
        let mut capes = vec![];
        for cape in body["capes"].as_array().cloned().unwrap_or_default() {
            let url = if cape["url"].is_null() {
                String::new()
            } else {
                vx_core::config::rules::py_str(&cape["url"])
            };
            let image = match self.texture(&url) {
                Ok(i) => i.map(Value::String).unwrap_or(Value::Null),
                Err(e) if e.is_network() => Value::Null,
                Err(e) => return Err(e),
            };
            let alias = if vx_core::bridge::truthy(&cape["alias"]) {
                vx_core::config::rules::py_str(&cape["alias"])
            } else {
                "Cape".into()
            };
            capes.push(json!({"id": vx_core::config::rules::py_str(&cape["id"]), "alias": alias, "active": cape["state"] == "ACTIVE", "image": image}));
        }
        // A skin that cannot be downloaded must not take the name and capes with it.
        let url = f["skin_url"].as_str().unwrap_or("");
        let mut reason = None;
        let skin = if url.is_empty() {
            Value::Null
        } else {
            match self.texture(url) {
                Ok(i) => i.map(Value::String).unwrap_or(Value::Null),
                Err(e) if e.is_network() => {
                    reason = Some(e.message);
                    Value::Null
                }
                Err(e) => return Err(e),
            }
        };
        let mut out = json!({"name": f["name"], "skin": skin, "variant": f["variant"], "capes": capes, "stale": reason.is_some()});
        if let Some(reason) = reason {
            out["reason"] = json!(reason);
        }
        Ok(out)
    }

    pub fn upload(&self, id: &str, data: &str, variant: &str) -> VxResult<Value> {
        self.microsoft(id)?;
        let png = check_skin(data)?;
        let v = check_variant(variant)?;
        self.call(id, Method::POST, "/minecraft/profile/skins", || {
            Body::Multipart(vec![("variant".into(), v.clone())], png.clone())
        })?;
        self.profile(id)
    }

    pub fn set_variant(&self, id: &str, variant: &str) -> VxResult<Value> {
        let a = self.microsoft(id)?;
        let Some(url) = a["skin_url"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(String::from)
        else {
            return Err(VxError::validation("This account has no skin to change"));
        };
        let v = check_variant(variant)?;
        self.call(id, Method::POST, "/minecraft/profile/skins", || {
            Body::Json(json!({"variant": v, "url": url}))
        })?;
        self.profile(id)
    }

    pub fn reset(&self, id: &str) -> VxResult<Value> {
        self.microsoft(id)?;
        self.call(
            id,
            Method::DELETE,
            "/minecraft/profile/skins/active",
            || Body::None,
        )?;
        self.profile(id)
    }

    pub fn set_cape(&self, id: &str, cape: Option<&str>) -> VxResult<Value> {
        self.microsoft(id)?;
        match cape.filter(|c| !c.is_empty()) {
            Some(c) => self.call(id, Method::PUT, "/minecraft/profile/capes/active", || {
                Body::Json(json!({"capeId": c}))
            })?,
            None => self.call(
                id,
                Method::DELETE,
                "/minecraft/profile/capes/active",
                || Body::None,
            )?,
        };
        self.profile(id)
    }
}

// --- local skins for offline profiles ----------------------------------------------------------------------------------
pub struct LocalSkins {
    pub folder: PathBuf,
    pub accounts: Arc<Accounts>,
    pub publish: Arc<dyn Fn() + Send + Sync>,
}

impl LocalSkins {
    fn offline(&self, id: &str) -> VxResult<Value> {
        let a = self.accounts.get(id)?;
        if a["type"] != "offline" {
            return Err(VxError::validation(
                "This profile's skin is managed by its Microsoft account",
            ));
        }
        Ok(a)
    }

    fn file(&self, id: &str) -> VxResult<PathBuf> {
        if !ACCOUNT_ID.is_match(id) {
            return Err(VxError::validation("That profile id is not valid"));
        }
        safe_join(&self.folder, &format!("{id}.png"))
    }

    fn read(&self, id: &str) -> VxResult<Option<Vec<u8>>> {
        let p = self.file(id)?;
        let Ok(data) = std::fs::read(&p) else {
            return Ok(None);
        };
        match check_png_skin(&b64(&data)) {
            Ok(d) => Ok(Some(d)),
            Err(_) => {
                tracing::warn!("Ignoring a custom skin that is no longer a valid skin file");
                Ok(None)
            }
        }
    }

    pub fn path_for(&self, id: &str) -> VxResult<Option<(PathBuf, String)>> {
        let a = self.offline(id)?;
        Ok(self.read(id)?.map(|_| {
            (
                self.file(id).unwrap(),
                a["variant"].as_str().unwrap_or("classic").to_string(),
            )
        }))
    }

    pub fn cape_path(&self, id: &str) -> VxResult<Option<PathBuf>> {
        self.offline(id)?;
        if !ACCOUNT_ID.is_match(id) {
            return Ok(None);
        }
        let p = safe_join(&self.folder, &format!("{id}.cape.png"))?;
        Ok(std::fs::read(&p)
            .ok()
            .filter(|b| check_cape(b).is_ok())
            .map(|_| p))
    }

    pub fn set_cape_png(
        &self,
        id: &str,
        cape_id: Option<&str>,
        png: Option<&[u8]>,
    ) -> VxResult<()> {
        self.offline(id)?;
        let path = self.file(id)?.with_file_name(format!("{id}.cape.png"));
        match png {
            None => {
                let _ = std::fs::remove_file(&path);
            }
            Some(b) => {
                let ok = check_cape(b)?;
                std::fs::create_dir_all(&self.folder)
                    .map_err(|e| VxError::fs(format!("Could not save the cape: {e}")))?;
                write_bytes(&path, &ok)?;
            }
        }
        let cape = if png.is_some() {
            cape_id.map(|c| json!(c)).unwrap_or(Value::Null)
        } else {
            Value::Null
        };
        self.accounts.update(id, &fields(&[("cape", cape)]))?;
        (self.publish)();
        Ok(())
    }

    pub fn head(&self, id: &str) -> VxResult<Value> {
        let a = self.offline(id)?;
        Ok(match self.read(id)? {
            Some(d) => {
                json!({"data": b64(&d), "variant": a.get("variant").cloned().unwrap_or(json!("classic"))})
            }
            None => Value::Null,
        })
    }

    pub fn profile(&self, id: &str) -> VxResult<Value> {
        let a = self.offline(id)?;
        let d = self.read(id)?;
        let variant = if d.is_some() {
            a.get("variant").cloned().unwrap_or(json!("classic"))
        } else {
            json!("classic")
        };
        Ok(
            json!({"name": a["name"], "skin": d.map(|d| b64(&d)), "variant": variant, "capes": [],
                  "cape_id": a.get("cape").cloned().unwrap_or(Value::Null), "stale": false, "local": true}),
        )
    }

    pub fn upload(&self, id: &str, data: &str, variant: &str) -> VxResult<Value> {
        self.offline(id)?;
        let png = check_png_skin(data)?;
        let v = check_variant(variant)?;
        std::fs::create_dir_all(&self.folder)
            .map_err(|e| VxError::fs(format!("Could not save the skin: {e}")))?;
        write_bytes(&self.file(id)?, &png)?;
        let stamp = &hex::encode(sha1::Sha1::digest(&png))[..12];
        self.accounts.update(
            id,
            &fields(&[
                ("skin_url", json!(format!("local:{stamp}"))),
                ("variant", json!(v)),
            ]),
        )?;
        (self.publish)();
        self.profile(id)
    }

    pub fn set_variant(&self, id: &str, variant: &str) -> VxResult<Value> {
        self.offline(id)?;
        if self.read(id)?.is_none() {
            return Err(VxError::validation("Choose a skin first"));
        }
        self.accounts
            .update(id, &fields(&[("variant", json!(check_variant(variant)?))]))?;
        (self.publish)();
        self.profile(id)
    }

    pub fn reset(&self, id: &str) -> VxResult<Value> {
        self.offline(id)?;
        self.forget(id);
        self.accounts.update(
            id,
            &fields(&[("skin_url", Value::Null), ("variant", json!("classic"))]),
        )?;
        (self.publish)();
        self.profile(id)
    }

    pub fn forget(&self, id: &str) {
        if let Ok(p) = self.file(id) {
            let _ = std::fs::remove_file(&p);
            let _ = std::fs::remove_file(p.with_file_name(format!("{id}.cape.png")));
        }
    }
}

/// Offline profiles -> LocalSkins, Ely.by -> ElySkins, Microsoft -> Skins (or "not yet" when sign-in is off).
pub struct SkinRouter {
    pub accounts: Arc<Accounts>,
    pub local: Arc<LocalSkins>,
    pub remote: Option<Arc<Skins>>,
    pub ely: Option<Arc<super::ely_skins::ElySkins>>,
}

impl SkinRouter {
    fn remote(&self) -> VxResult<&Arc<Skins>> {
        self.remote
            .as_ref()
            .ok_or_else(|| VxError::not_configured(super::sessions::COMING_LATER))
    }

    fn offline(&self, id: &str) -> VxResult<bool> {
        Ok(self.accounts.get(id)?["type"] == "offline")
    }

    fn is_ely(&self, id: &str) -> VxResult<bool> {
        Ok(self.ely.is_some() && self.accounts.get(id)?["type"] == "elyby")
    }

    pub fn head(&self, id: &str) -> VxResult<Value> {
        if self.is_ely(id)? {
            return self.ely.as_ref().unwrap().head(id);
        }
        if self.offline(id)? {
            self.local.head(id)
        } else {
            self.remote()?.head(id)
        }
    }
    pub fn profile(&self, id: &str) -> VxResult<Value> {
        if self.is_ely(id)? {
            return self.ely.as_ref().unwrap().profile(id);
        }
        if self.offline(id)? {
            self.local.profile(id)
        } else {
            self.remote()?.profile(id)
        }
    }
    pub fn upload(&self, id: &str, data: &str, variant: &str) -> VxResult<Value> {
        if self.is_ely(id)? {
            return Err(VxError::validation(super::ely_skins::MANAGED));
        }
        if self.offline(id)? {
            self.local.upload(id, data, variant)
        } else {
            self.remote()?.upload(id, data, variant)
        }
    }
    pub fn set_variant(&self, id: &str, variant: &str) -> VxResult<Value> {
        if self.is_ely(id)? {
            return Err(VxError::validation(super::ely_skins::MANAGED));
        }
        if self.offline(id)? {
            self.local.set_variant(id, variant)
        } else {
            self.remote()?.set_variant(id, variant)
        }
    }
    pub fn reset(&self, id: &str) -> VxResult<Value> {
        if self.is_ely(id)? {
            return Err(VxError::validation(super::ely_skins::MANAGED));
        }
        if self.offline(id)? {
            self.local.reset(id)
        } else {
            self.remote()?.reset(id)
        }
    }
    pub fn set_cape(&self, id: &str, cape: Option<&str>) -> VxResult<Value> {
        if self.is_ely(id)? {
            return Err(VxError::validation(super::ely_skins::MANAGED));
        }
        if self.offline(id)? {
            Err(VxError::validation("Capes need a Microsoft account"))
        } else {
            self.remote()?.set_cape(id, cape)
        }
    }
    pub fn forget(&self, id: &str) {
        self.local.forget(id);
        if let Some(e) = &self.ely {
            e.forget(id);
        }
    }

    /// What a game that draws offline skins needs: {"skin": path, "model": ..., "cape"?: path} or {}. `refresh` asks Ely.by
    /// again first when its copy is old.
    pub fn look_with(&self, account: &Value, refresh: bool) -> Value {
        if account["type"] == "elyby" {
            let Some(e) = &self.ely else { return json!({}) };
            let id = account["id"].as_str().unwrap_or("");
            if refresh && e.is_stale(id) {
                if let Err(err) = e.refresh(id) {
                    tracing::info!("Ely.by skin refresh: {}", err.code); // outage or an odd image: the copy already here is used
                }
            }
            return match e.path_for(id) {
                Ok(Some((p, m))) => json!({"skin": p.to_string_lossy(), "model": m}),
                _ => json!({}),
            };
        }
        self.look(account)
    }

    /// What a game that draws offline skins needs for an offline profile.
    pub fn look(&self, account: &Value) -> Value {
        if account["type"] != "offline" {
            return json!({});
        }
        let id = account["id"].as_str().unwrap_or("");
        let found = self.local.path_for(id).ok().flatten();
        if let Ok(Some(cape)) = self.local.cape_path(id) {
            return json!({"skin": found.as_ref().map(|f| f.0.to_string_lossy().to_string()).unwrap_or_default(),
                          "model": found.as_ref().map(|f| f.1.clone()).unwrap_or("classic".into()), "cape": cape.to_string_lossy()});
        }
        match found {
            Some((p, m)) => json!({"skin": p.to_string_lossy(), "model": m}),
            None => json!({}),
        }
    }
}

// --- saved skins -----------------------------------------------------------------------------------------------------
pub struct SavedSkins {
    pub folder: PathBuf,
    /// Held around every read-modify-write of `index.json`, so two saves (or a save and a delete) cannot drop a row.
    lock: Mutex<()>,
}

impl SavedSkins {
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Self {
            folder: folder.into(),
            lock: Mutex::new(()),
        }
    }

    fn index(&self) -> Vec<Value> {
        match read_json(&self.folder.join("index.json")) {
            Some(Value::Array(rows)) => rows
                .into_iter()
                .filter(|r| {
                    r.is_object() && SAVED_ID.is_match(&vx_core::config::rules::py_str(&r["id"]))
                })
                .collect(),
            _ => vec![],
        }
    }

    pub fn list(&self) -> Value {
        Value::Array(
            self.index()
                .into_iter()
                .filter_map(|mut r| {
                    let data =
                        std::fs::read(self.folder.join(format!("{}.png", r["id"].as_str()?)))
                            .ok()?;
                    r["data"] = json!(b64(&data));
                    Some(r)
                })
                .collect(),
        )
    }

    pub fn save(
        &self,
        name: &str,
        data: &str,
        variant: &str,
        origin_id: Option<String>,
    ) -> VxResult<Value> {
        let png = check_png_skin(data)?;
        let v = check_variant(variant)?;
        let name: String = name
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(40)
            .collect();
        if name.is_empty() {
            return Err(VxError::validation("Give the skin a name"));
        }
        let _g = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        let mut rows = self.index();
        if rows.len() >= MAX_SAVED {
            return Err(VxError::validation(format!(
                "You can keep {MAX_SAVED} saved skins; delete one first"
            )));
        }
        let row = json!({"id": hex::encode(rand::random::<[u8; 6]>()), "name": name, "variant": v, "saved": vx_core::now() as i64,
            "origin_id": origin_id.filter(|s| !s.is_empty())});
        write_bytes(
            &safe_join(
                &self.folder,
                &format!("{}.png", row["id"].as_str().unwrap()),
            )?,
            &png,
        )?;
        rows.push(row.clone());
        write_json(&self.folder.join("index.json"), &Value::Array(rows), false)?;
        Ok(row)
    }

    pub fn delete(&self, id: &str) -> VxResult<()> {
        let _g = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        let rows = self.index();
        if !SAVED_ID.is_match(id) || !rows.iter().any(|r| r["id"] == id) {
            return Err(VxError::not_found("That saved skin does not exist"));
        }
        write_json(
            &self.folder.join("index.json"),
            &Value::Array(rows.into_iter().filter(|r| r["id"] != id).collect()),
            false,
        )?;
        let _ = std::fs::remove_file(safe_join(&self.folder, &format!("{id}.png"))?);
        Ok(())
    }
}
