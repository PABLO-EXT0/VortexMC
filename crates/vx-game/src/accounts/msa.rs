//! Microsoft sign-in for Minecraft (services/msa.py): device code, Xbox Live, XSTS, Minecraft services. Every
//! request passes `auth_url`, so a token only ever goes to the hosts in AUTH_HOSTS.

use base64::Engine;
use regex::Regex;
use reqwest::Method;
use serde_json::{json, Map, Value};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};
use vx_core::secrets::MsApp;
use vx_core::tasks::Task;
use vx_core::{VxError, VxResult};
use vx_net::hosts::{auth_url, sign_in_page};
use vx_net::net::api_call;

pub const DEVICE_GRANT: &str = "urn:ietf:params:oauth:grant-type:device_code";
pub const DEFAULT_LINK: &str = "https://www.microsoft.com/link";
static USER_CODE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z0-9-]{4,32}\z").unwrap());
pub const MC: &str = "the Minecraft services";
pub const OWNED: &[&str] = &["game_minecraft", "product_minecraft"];
pub const EXPIRED_GRANT: &[&str] = &[
    "invalid_grant",
    "interaction_required",
    "consent_required",
    "login_required",
];
pub const TOKEN_LIFE: f64 = 86400.0;

fn xsts_error(code: i64) -> (&'static str, String) {
    let (k, m) = match code {
        2148916227 => ("banned", "This account is banned from Xbox Live."),
        2148916233 => ("no_xbox", "This Microsoft account has no Xbox profile yet. Sign in once at xbox.com to create one, then try again."),
        2148916235 => ("region", "Xbox Live is not available in this account's country or region."),
        2148916236 | 2148916237 => ("adult", "This account needs adult verification on xbox.com before it can play."),
        2148916238 => ("child", "This is a child account: an adult has to add it to a Microsoft family first."),
        _ => return ("refused", format!("Xbox Live refused the sign-in (error {code}).")),
    };
    (k, m.to_string())
}

/// A refusal, not an outage (code "auth", details.kind picks the dialog's state).
pub fn auth_error(message: impl Into<String>, kind: &str) -> VxError {
    VxError::new("auth", message).with_details(json!({"kind": kind}))
}

pub fn sign_in_expired(message: impl Into<String>) -> VxError {
    VxError::new("sign_in_expired", message)
}

/// The services refused a token that was not due: renew once and ask again (a NetworkError in Python).
pub fn token_rejected() -> VxError {
    VxError::network("The Minecraft services no longer accept this sign-in")
        .with_details(json!({"token_rejected": true}))
}

pub fn is_token_rejected(e: &VxError) -> bool {
    e.details.get("token_rejected") == Some(&Value::Bool(true))
}

#[derive(Debug, Clone)]
pub struct Endpoints {
    pub microsoft: String,
    pub live: String,
    pub xbox: String,
    pub xsts: String,
    pub minecraft: String,
}

impl Default for Endpoints {
    fn default() -> Self {
        Self {
            microsoft: "https://login.microsoftonline.com/consumers/oauth2/v2.0".into(),
            live: "https://login.live.com".into(),
            xbox: "https://user.auth.xboxlive.com/user/authenticate".into(),
            xsts: "https://xsts.auth.xboxlive.com/xsts/authorize".into(),
            minecraft: "https://api.minecraftservices.com".into(),
        }
    }
}

/// One display claim of a JWT. Never trusted: the token only goes back to Mojang.
pub fn jwt_claim(token: &str, name: &str) -> Option<String> {
    let payload = token.split('.').nth(1)?;
    let raw = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload.trim_end_matches('='))
        .ok()?;
    let v: Value = serde_json::from_slice(&raw).ok()?;
    let c = v.get(name)?;
    vx_core::bridge::truthy(c).then(|| vx_core::config::rules::py_str(c))
}

fn s(v: Option<&Value>) -> String {
    v.map(|x| {
        if x.is_null() {
            String::new()
        } else {
            vx_core::config::rules::py_str(x)
        }
    })
    .unwrap_or_default()
}

pub fn oauth_error(body: &Map<String, Value>) -> VxError {
    let error = s(body.get("error"));
    let text = s(body.get("error_description"));
    match error.as_str() {
        "authorization_declined" => {
            return auth_error("Sign-in was declined in the browser.", "denied")
        }
        "expired_token" => {
            return auth_error("The sign-in code expired. Start again.", "code_expired")
        }
        "bad_verification_code" => {
            return auth_error(
                "The sign-in code was not recognised. Start again.",
                "code_expired",
            )
        }
        _ => {}
    }
    if text.contains("AADSTS70002") || text.contains("AADSTS7000218") {
        return auth_error("The Azure app does not allow this sign-in. Turn on 'Allow public client flows' in its Authentication settings.", "app_config");
    }
    if text.contains("AADSTS700016")
        || text.contains("AADSTS700038")
        || error == "unauthorized_client"
        || error == "invalid_client"
    {
        return auth_error("Microsoft does not recognise this client ID. Check VORTEX_MS_CLIENT_ID and that the app accepts personal accounts.", "app_config");
    }
    let short: String = error.chars().take(64).collect();
    auth_error(
        format!(
            "Microsoft refused the sign-in ({}).",
            if short.is_empty() {
                "unknown error".into()
            } else {
                short
            }
        ),
        "refused",
    )
}

fn number(v: Option<&Value>, default: f64) -> f64 {
    match v {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(default),
        Some(Value::String(t)) => t.trim().parse().unwrap_or(default),
        Some(Value::Bool(b)) => f64::from(u8::from(*b)),
        _ => default,
    }
}

pub fn lifetime(body: &Map<String, Value>) -> f64 {
    let v = body
        .get("expires_in")
        .filter(|v| vx_core::bridge::truthy(v));
    number(v, TOKEN_LIFE).clamp(0.0, 7.0 * 86400.0)
}

/// The display fields of a profile that accounts.json keeps.
pub fn active_skin(profile: &Value) -> Map<String, Value> {
    let skins: Vec<&Value> = profile["skins"]
        .as_array()
        .map(|a| a.iter().filter(|s| s.is_object()).collect())
        .unwrap_or_default();
    let empty = json!({});
    let skin = skins
        .iter()
        .find(|s| s["state"] == "ACTIVE")
        .copied()
        .or(skins.first().copied())
        .unwrap_or(&empty);
    let url = if vx_core::bridge::truthy(&skin["url"]) {
        vx_core::config::rules::py_str(&skin["url"])
    } else {
        String::new()
    };
    let slim = vx_core::config::rules::py_str(&skin["variant"]).to_uppercase() == "SLIM";
    json!({"skin_url": url, "variant": if slim { "slim" } else { "classic" }})
        .as_object()
        .unwrap()
        .clone()
}

pub type AppFn = Arc<dyn Fn() -> VxResult<MsApp> + Send + Sync>;

pub enum Body {
    None,
    Form(Vec<(String, String)>),
    Json(Value),
    Multipart(Vec<(String, String)>, Vec<u8>),
}

pub struct MicrosoftAuth {
    app: AppFn,
    pub ep: Endpoints,
    pub tick: Duration,
    pub min_interval: f64,
}

impl MicrosoftAuth {
    pub fn new(app: AppFn, ep: Endpoints) -> Self {
        Self {
            app,
            ep,
            tick: Duration::from_millis(200),
            min_interval: 1.0,
        }
    }

    /// The one way out: the host is checked before anything is sent.
    pub fn call(
        &self,
        method: Method,
        url: &str,
        label: &str,
        token: Option<&str>,
        body: Body,
    ) -> VxResult<(u16, Map<String, Value>)> {
        let url = auth_url(url)?;
        api_call(method, &url, label, token, move |r| match body {
            Body::None => r,
            Body::Form(f) => r.form(&f),
            Body::Json(j) => r.json(&j),
            Body::Multipart(fields, png) => {
                let mut form = reqwest::multipart::Form::new();
                for (k, v) in fields {
                    form = form.text(k, v);
                }
                let part = reqwest::multipart::Part::bytes(png)
                    .file_name("skin.png")
                    .mime_str("image/png")
                    .unwrap();
                r.multipart(form.part("file", part))
            }
        })
    }

    fn urls(&self, app: &MsApp) -> (String, String) {
        if app.live() {
            (
                format!("{}/oauth20_connect.srf", self.ep.live),
                format!("{}/oauth20_token.srf", self.ep.live),
            )
        } else {
            (
                format!("{}/devicecode", self.ep.microsoft),
                format!("{}/token", self.ep.microsoft),
            )
        }
    }

    pub fn device_code(&self) -> VxResult<Value> {
        let app = (self.app)()?;
        let mut data = vec![
            ("client_id".to_string(), app.client_id.clone()),
            ("scope".into(), app.scope.clone()),
        ];
        if app.live() {
            data.push(("response_type".into(), "device_code".into()));
        }
        let (status, body) = self.call(
            Method::POST,
            &self.urls(&app).0,
            "Microsoft",
            None,
            Body::Form(data),
        )?;
        let code = s(body.get("user_code"));
        if status != 200
            || !vx_core::bridge::truthy(body.get("device_code").unwrap_or(&Value::Null))
            || !USER_CODE.is_match(&code)
        {
            return Err(oauth_error(&body));
        }
        let link = body
            .get("verification_uri")
            .and_then(Value::as_str)
            .unwrap_or("");
        Ok(json!({
            "device_code": s(body.get("device_code")), "user_code": code,
            "verification_uri": if sign_in_page(link) { link } else { DEFAULT_LINK },
            "interval": number(body.get("interval"), 5.0).max(self.min_interval).min(60.0),
            "expires_in": number(body.get("expires_in"), 900.0).clamp(60.0, 1800.0) as i64,
        }))
    }

    fn wait(&self, seconds: f64, task: &Task) -> VxResult<()> {
        let end = Instant::now() + Duration::from_secs_f64(seconds.max(0.0));
        loop {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(());
            }
            task.check_cancelled()?;
            std::thread::sleep(left.min(self.tick));
        }
    }

    /// Waits until the player finishes in the browser. A dropped connection does not end the wait.
    pub fn poll(
        &self,
        device: &Value,
        task: &Task,
        on_trouble: &dyn Fn(),
    ) -> VxResult<Map<String, Value>> {
        let deadline =
            Instant::now() + Duration::from_secs(device["expires_in"].as_u64().unwrap_or(900));
        let mut interval = device["interval"].as_f64().unwrap_or(5.0);
        let app = (self.app)()?;
        let form = vec![
            ("grant_type".to_string(), DEVICE_GRANT.to_string()),
            ("client_id".into(), app.client_id.clone()),
            ("device_code".into(), s(device.get("device_code"))),
        ];
        loop {
            self.wait(interval, task)?;
            if Instant::now() >= deadline {
                return Err(auth_error(
                    "The sign-in code expired. Start again.",
                    "code_expired",
                ));
            }
            let (status, body) = match self.call(
                Method::POST,
                &self.urls(&app).1,
                "Microsoft",
                None,
                Body::Form(form.clone()),
            ) {
                Ok(r) => r,
                Err(e) if e.code == "rate_limited" => {
                    interval += 5.0;
                    continue;
                }
                Err(e) if e.code == "network" => {
                    on_trouble();
                    continue;
                }
                Err(e) => return Err(e),
            };
            if status == 200
                && vx_core::bridge::truthy(body.get("access_token").unwrap_or(&Value::Null))
            {
                return Ok(body);
            }
            match body.get("error").and_then(Value::as_str) {
                Some("slow_down") => interval += 5.0,
                Some("authorization_pending") => {}
                _ => return Err(oauth_error(&body)),
            }
        }
    }

    pub fn refresh(&self, refresh_token: &str) -> VxResult<Map<String, Value>> {
        let app = (self.app)()?;
        let form = vec![
            ("grant_type".to_string(), "refresh_token".to_string()),
            ("client_id".into(), app.client_id.clone()),
            ("refresh_token".into(), refresh_token.to_string()),
            ("scope".into(), app.scope.clone()),
        ];
        let (status, body) = self.call(
            Method::POST,
            &self.urls(&app).1,
            "Microsoft",
            None,
            Body::Form(form),
        )?;
        if status == 200
            && vx_core::bridge::truthy(body.get("access_token").unwrap_or(&Value::Null))
        {
            return Ok(body);
        }
        if body
            .get("error")
            .and_then(Value::as_str)
            .is_some_and(|e| EXPIRED_GRANT.contains(&e))
        {
            return Err(sign_in_expired(
                "This Microsoft sign-in has expired. Sign in again on the Accounts page.",
            ));
        }
        Err(oauth_error(&body))
    }

    /// The Minecraft token from the Microsoft one: {token, expires_at, xuid}.
    pub fn minecraft_login(&self, ms_access: &str) -> VxResult<Map<String, Value>> {
        let live = (self.app)()?.live();
        let ticket = format!("{}={ms_access}", if live { "t" } else { "d" });
        let (status, xbl) = self.call(Method::POST, &self.ep.xbox, "Xbox Live", None, Body::Json(json!({
            "Properties": {"AuthMethod": "RPS", "SiteName": "user.auth.xboxlive.com", "RpsTicket": ticket},
            "RelyingParty": "http://auth.xboxlive.com", "TokenType": "JWT"})))?;
        let xbl_token = xbl
            .get("Token")
            .filter(|t| vx_core::bridge::truthy(t))
            .cloned();
        let Some(xbl_token) = xbl_token.filter(|_| status == 200) else {
            return Err(auth_error("Xbox Live refused the sign-in.", "refused"));
        };
        let (_, xsts) = self.call(
            Method::POST,
            &self.ep.xsts,
            "Xbox Live",
            None,
            Body::Json(json!({
            "Properties": {"SandboxId": "RETAIL", "UserTokens": [xbl_token]},
            "RelyingParty": "rp://api.minecraftservices.com/", "TokenType": "JWT"})),
        )?;
        if let Some(x) = xsts.get("XErr").filter(|v| vx_core::bridge::truthy(v)) {
            let (kind, text) = xsts_error(number(Some(x), 0.0) as i64);
            return Err(auth_error(text, kind));
        }
        let claims = xsts
            .get("DisplayClaims")
            .and_then(|d| d["xui"].get(0))
            .cloned();
        let (Some(claims), Some(tok)) =
            (claims.filter(|c| c.get("uhs").is_some()), xsts.get("Token"))
        else {
            return Err(auth_error("Xbox Live refused the sign-in.", "refused"));
        };
        let identity = format!(
            "XBL3.0 x={};{}",
            vx_core::config::rules::py_str(&claims["uhs"]),
            vx_core::config::rules::py_str(tok)
        );
        let body = self.minecraft_token(&identity)?;
        let token = s(body.get("access_token"));
        let xid = if vx_core::bridge::truthy(&claims["xid"]) {
            vx_core::config::rules::py_str(&claims["xid"])
        } else {
            String::new()
        };
        let xuid = if xid.is_empty() {
            jwt_claim(&token, "xuid").unwrap_or_default()
        } else {
            xid
        };
        Ok(
            json!({"token": token, "expires_at": vx_core::now() + lifetime(&body), "xuid": xuid})
                .as_object()
                .unwrap()
                .clone(),
        )
    }

    fn minecraft_token(&self, identity: &str) -> VxResult<Map<String, Value>> {
        let first = self.call(
            Method::POST,
            &format!("{}/launcher/login", self.ep.minecraft),
            MC,
            None,
            Body::Json(json!({"xtoken": identity, "platform": "PC_LAUNCHER"})),
        );
        match first {
            Ok((200, b))
                if vx_core::bridge::truthy(b.get("access_token").unwrap_or(&Value::Null)) =>
            {
                return Ok(b)
            }
            Err(e) if !e.is_network() => return Err(e),
            _ => {}
        }
        let (status, body) = self.call(
            Method::POST,
            &format!("{}/authentication/login_with_xbox", self.ep.minecraft),
            MC,
            None,
            Body::Json(json!({"identityToken": identity})),
        )?;
        if status == 403 || s(body.get("errorMessage")).contains("Invalid app registration") {
            return Err(auth_error("Mojang has not approved this Azure app yet. Submit its client ID at aka.ms/mce-reviewappid; reviews take days to weeks.", "not_approved"));
        }
        if status != 200
            || !vx_core::bridge::truthy(body.get("access_token").unwrap_or(&Value::Null))
        {
            return Err(auth_error(
                "The Minecraft services refused the sign-in.",
                "refused",
            ));
        }
        Ok(body)
    }

    fn get(&self, path: &str, token: &str) -> VxResult<(u16, Map<String, Value>)> {
        let (status, body) = self.call(
            Method::GET,
            &format!("{}{path}", self.ep.minecraft),
            MC,
            Some(token),
            Body::None,
        )?;
        if status == 401 {
            return Err(token_rejected());
        }
        Ok((status, body))
    }

    pub fn owns_game(&self, token: &str) -> VxResult<bool> {
        let (status, body) = self.get("/entitlements/mcstore", token)?;
        if status != 200 {
            return Err(VxError::network(
                "Could not check which games this account owns",
            ));
        }
        Ok(body
            .get("items")
            .and_then(Value::as_array)
            .is_some_and(|items| {
                items
                    .iter()
                    .any(|i| i["name"].as_str().is_some_and(|n| OWNED.contains(&n)))
            }))
    }

    /// The Minecraft profile, or None when the account has none.
    pub fn profile(&self, token: &str) -> VxResult<Option<Value>> {
        let (status, body) = self.get("/minecraft/profile", token)?;
        if status == 404 {
            return Ok(None);
        }
        let ok = |k: &str| vx_core::bridge::truthy(body.get(k).unwrap_or(&Value::Null));
        if status != 200 || !ok("id") || !ok("name") {
            return Err(VxError::network("Could not read the Minecraft profile"));
        }
        Ok(Some(Value::Object(body)))
    }
}
