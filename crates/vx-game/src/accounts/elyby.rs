//! Ely.by sign-in (services/elyby.py + ely_sessions.py). The password goes to authserver.ely.by once and is never
//! kept; every request passes `ely_auth_url`.

use super::store::{fields, Accounts};
use super::vault::TokenVault;
use regex::Regex;
use serde_json::{json, Map, Value};
use std::sync::{Arc, LazyLock, Mutex};
use vx_core::audit::AuditLog;
use vx_core::{VxError, VxResult};
use vx_net::hosts::ely_auth_url;
use vx_net::net::api_call;

pub const API: &str = "https://authserver.ely.by";
pub const LABEL: &str = "Ely.by";
pub const KIND: &str = "elyby";
pub const SIGN_IN_AGAIN: &str = "Sign in to this Ely.by account again on the Accounts page.";
static UUID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[0-9a-f]{32}\z").unwrap());
static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[^\x00-\x1f\x7f]{1,32}\z").unwrap());
static CODE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z0-9]{4,16}\z").unwrap());
const DENIED: &[u16] = &[400, 401, 403];

pub fn ely_error(message: impl Into<String>, kind: &str) -> VxError {
    VxError::new("auth", message).with_details(json!({"kind": kind}))
}

fn expired() -> VxError {
    VxError::new("sign_in_expired", SIGN_IN_AGAIN)
}

/// The two-factor code as typed (spaces dropped), None when none was given.
pub fn clean_code(value: &Value) -> VxResult<Option<String>> {
    if value.is_null() || value.as_str() == Some("") {
        return Ok(None);
    }
    let text: String = vx_core::config::rules::py_str(value)
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    if !CODE.is_match(&text) {
        return Err(ely_error(
            "A two-factor code is letters or digits, 4 to 16 of them.",
            "bad_totp",
        ));
    }
    Ok(Some(text))
}

pub fn failure(status: u16, body: &Map<String, Value>, used_code: bool) -> VxError {
    let message: String = body
        .get("errorMessage")
        .map(vx_core::config::rules::py_str)
        .unwrap_or_default()
        .chars()
        .take(200)
        .collect();
    let low = message.to_lowercase();
    if low.contains("two factor") || low.contains("two-factor") {
        return ely_error("This account uses two-factor authentication. Enter the code from your authenticator app.", "two_factor");
    }
    if low.contains("invalid credentials")
        || low.contains("invalid email")
        || low.contains("invalid username")
    {
        return ely_error(
            "The username, password or code was not accepted.",
            if used_code {
                "bad_totp"
            } else {
                "bad_credentials"
            },
        );
    }
    if ["suspend", "banned", "blocked"]
        .iter()
        .any(|w| low.contains(w))
    {
        return ely_error("Ely.by has suspended this account.", "banned");
    }
    if DENIED.contains(&status) {
        return ely_error("Ely.by did not accept that sign-in.", "refused");
    }
    VxError::network(format!(
        "Ely.by is having problems (error {status}). Try again later."
    ))
}

/// token, client_token, uuid and name out of an answer. A malformed answer is refused whole.
pub fn profile_of(body: &Map<String, Value>, client_token: &str) -> VxResult<Map<String, Value>> {
    let token = body
        .get("accessToken")
        .and_then(Value::as_str)
        .filter(|t| !t.is_empty());
    let p = body.get("selectedProfile").filter(|p| p.is_object());
    let field = |k: &str| {
        p.map(|p| {
            if vx_core::bridge::truthy(&p[k]) {
                vx_core::config::rules::py_str(&p[k])
            } else {
                String::new()
            }
        })
        .unwrap_or_default()
    };
    let uuid = field("id").replace('-', "").to_lowercase();
    let name = field("name");
    let Some(token) = token else {
        return Err(ely_error(
            "Ely.by sent an answer VortexMC could not use. Try again.",
            "refused",
        ));
    };
    if !UUID.is_match(&uuid) || !NAME.is_match(&name) {
        return Err(ely_error("This Ely.by account has no player profile yet. Open ely.by, finish the setup, then sign in again.", "no_profile"));
    }
    let ct = body
        .get("clientToken")
        .filter(|v| vx_core::bridge::truthy(v))
        .map(vx_core::config::rules::py_str)
        .unwrap_or(client_token.to_string());
    Ok(
        json!({"token": token, "client_token": ct, "uuid": uuid, "name": name})
            .as_object()
            .unwrap()
            .clone(),
    )
}

pub struct ElyAuth {
    pub base: String,
}

impl Default for ElyAuth {
    fn default() -> Self {
        Self { base: API.into() }
    }
}

impl ElyAuth {
    pub fn call(&self, path: &str, body: Value) -> VxResult<(u16, Map<String, Value>)> {
        let url = ely_auth_url(&format!("{}{path}", self.base.trim_end_matches('/')))?;
        api_call(reqwest::Method::POST, &url, LABEL, None, move |r| {
            r.json(&body)
        })
    }

    pub fn authenticate(
        &self,
        username: &str,
        password: &str,
        client_token: &str,
        code: Option<&str>,
    ) -> VxResult<Map<String, Value>> {
        let pw = match code {
            Some(c) => format!("{password}:{c}"),
            None => password.to_string(),
        };
        let (status, body) = self.call("/auth/authenticate", json!({"username": username, "password": pw, "clientToken": client_token, "requestUser": false}))?;
        if status != 200 {
            return Err(failure(status, &body, code.is_some()));
        }
        profile_of(&body, client_token)
    }

    pub fn refresh(&self, token: &str, client_token: &str) -> VxResult<Map<String, Value>> {
        let (status, body) = self.call(
            "/auth/refresh",
            json!({"accessToken": token, "clientToken": client_token, "requestUser": false}),
        )?;
        if status == 200 {
            return profile_of(&body, client_token);
        }
        if DENIED.contains(&status) {
            return Err(expired());
        }
        Err(VxError::network(format!(
            "Ely.by is having problems (error {status}). Try again later."
        )))
    }

    pub fn validate(&self, token: &str) -> VxResult<bool> {
        let (status, _) = self.call("/auth/validate", json!({"accessToken": token}))?;
        if status == 200 {
            return Ok(true);
        }
        if DENIED.contains(&status) {
            return Ok(false);
        }
        Err(VxError::network(format!(
            "Ely.by is having problems (error {status}). Try again later."
        )))
    }

    pub fn invalidate(&self, token: &str, client_token: &str) -> VxResult<()> {
        self.call(
            "/auth/invalidate",
            json!({"accessToken": token, "clientToken": client_token}),
        )
        .map(|_| ())
    }
}

/// What ElySessions needs from the Ely.by skin copies (services/ely_skins.py).
pub trait ElySkinHooks: Send + Sync {
    fn refresh(&self, account_id: &str) -> VxResult<()>;
    fn forget(&self, account_id: &str);
}

pub type Publish = Arc<dyn Fn() -> Value + Send + Sync>;
pub type VaultFn = Arc<dyn Fn() -> Arc<TokenVault> + Send + Sync>;

pub struct ElySessions {
    pub accounts: Arc<Accounts>,
    pub auth: ElyAuth,
    vault: VaultFn,
    pub publish: Mutex<Option<Publish>>,
    audit: Option<Arc<AuditLog>>,
    pub skins: Option<Arc<dyn ElySkinHooks>>,
    lock: Mutex<()>,
}

impl ElySessions {
    pub fn new(
        accounts: Arc<Accounts>,
        auth: ElyAuth,
        vault: VaultFn,
        audit: Option<Arc<AuditLog>>,
        skins: Option<Arc<dyn ElySkinHooks>>,
    ) -> Self {
        Self {
            accounts,
            auth,
            vault,
            publish: Mutex::new(None),
            audit,
            skins,
            lock: Mutex::new(()),
        }
    }

    pub fn vault(&self) -> Arc<TokenVault> {
        (self.vault)()
    }

    fn publish(&self) -> Value {
        self.publish
            .lock()
            .unwrap()
            .as_ref()
            .map(|p| p())
            .unwrap_or(Value::Null)
    }

    fn record(&self, action: &str, account: &Value) {
        if let Some(a) = &self.audit {
            a.record(
                action,
                &[
                    ("label", account["name"].clone()),
                    ("provider", json!("ely.by")),
                ],
            );
        }
    }

    fn ely(&self, id: &str) -> VxResult<Value> {
        let a = self.accounts.get(id)?;
        if a["type"] != KIND {
            return Err(VxError::validation("That is not an Ely.by account"));
        }
        Ok(a)
    }

    pub fn accounts_of_kind(&self) -> Vec<Value> {
        self.accounts.list()["accounts"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|a| a["type"] == KIND)
            .cloned()
            .collect()
    }

    pub fn sign_in(
        &self,
        username: &str,
        password: &str,
        code: &Value,
        target: Option<&str>,
    ) -> VxResult<Value> {
        let username = username.trim();
        if username.is_empty() || password.is_empty() {
            return Err(VxError::validation(
                "Enter your Ely.by username or email and your password",
            ));
        }
        let expected = match target {
            Some(t) => Some(self.ely(t)?),
            None => None,
        };
        let client_token = uuid::Uuid::new_v4().simple().to_string();
        let got = self.auth.authenticate(
            username,
            password,
            &client_token,
            clean_code(code)?.as_deref(),
        )?;
        if let Some(e) = &expected {
            if got["uuid"] != e["uuid"] {
                self.forget_on_server(
                    got["token"].as_str().unwrap(),
                    got["client_token"].as_str().unwrap(),
                );
                return Err(ely_error(
                    format!(
                        "That is a different account. Sign in as {}, or add it as a new account.",
                        e["name"].as_str().unwrap_or("")
                    ),
                    "other_account",
                ));
            }
        }
        let account = self.accounts.save_signed_in(
            KIND,
            &fields(&[
                ("name", got["name"].clone()),
                ("uuid", got["uuid"].clone()),
                ("needs_login", json!(false)),
            ]),
            expected.is_none(),
        )?;
        let id = account["id"].as_str().unwrap().to_string();
        self.vault().put(
            &id,
            &fields(&[
                ("token", got["token"].clone()),
                ("client_token", got["client_token"].clone()),
            ]),
        );
        self.record("sign_in", &account);
        self.skin(&id);
        self.publish();
        self.accounts.get(&id)
    }

    fn skin(&self, id: &str) {
        if let Some(s) = &self.skins {
            if let Err(e) = s.refresh(id) {
                tracing::info!("Ely.by skin: {}", e.code);
            }
        }
    }

    fn forget_on_server(&self, token: &str, client_token: &str) {
        if let Err(e) = self.auth.invalidate(token, client_token) {
            if e.is_network() {
                tracing::info!(
                    "Could not end an Ely.by sign-in on the server; it is forgotten here anyway"
                );
            }
        }
    }

    fn end_held(&self, id: &str) -> VxResult<()> {
        if let Some(held) = self.vault().get(id)? {
            if let Some(t) = held
                .get("token")
                .and_then(Value::as_str)
                .filter(|t| !t.is_empty())
            {
                self.forget_on_server(
                    t,
                    held.get("client_token")
                        .and_then(Value::as_str)
                        .unwrap_or(""),
                );
            }
        }
        Ok(())
    }

    pub fn sign_out(&self, id: &str) -> VxResult<Value> {
        let account = self.ely(id)?;
        self.end_held(id)?;
        self.vault().delete(id)?;
        self.accounts
            .update(id, &fields(&[("needs_login", json!(true))]))?;
        self.record("sign_out", &account);
        Ok(self.publish())
    }

    pub fn remove(&self, id: &str) -> VxResult<Value> {
        let account = self.ely(id)?;
        self.end_held(id)?;
        self.vault().delete(id)?;
        self.record("sign_out", &account);
        self.accounts.remove(id)?;
        if let Some(s) = &self.skins {
            s.forget(id);
        }
        Ok(self.publish())
    }

    fn mark_expired(&self, id: &str) {
        let _ = self
            .accounts
            .update(id, &fields(&[("needs_login", json!(true))]));
        self.publish();
    }

    pub fn fresh(&self, id: &str) -> VxResult<Map<String, Value>> {
        let _g = self.lock.lock().unwrap();
        let account = self.ely(id)?;
        let secrets = self.vault().get(id)?.unwrap_or_default();
        let (Some(token), Some(client)) = (
            secrets
                .get("token")
                .and_then(Value::as_str)
                .filter(|t| !t.is_empty())
                .map(String::from),
            secrets
                .get("client_token")
                .and_then(Value::as_str)
                .filter(|t| !t.is_empty())
                .map(String::from),
        ) else {
            self.mark_expired(id);
            return Err(expired());
        };
        if self.auth.validate(&token)? {
            return Ok(secrets);
        }
        let renewed = match self.auth.refresh(&token, &client) {
            Err(e) if e.code == "sign_in_expired" => {
                self.mark_expired(id);
                return Err(e);
            }
            other => other?,
        };
        if renewed["uuid"] != account["uuid"] {
            self.mark_expired(id);
            return Err(ely_error(
                format!(
                    "The sign-in for {} now belongs to another profile. Sign in again.",
                    account["name"].as_str().unwrap_or("")
                ),
                "other_account",
            ));
        }
        let mut s = secrets.clone();
        s.insert("token".into(), renewed["token"].clone());
        s.insert("client_token".into(), renewed["client_token"].clone());
        self.vault().put(id, &s);
        if renewed["name"] != account["name"] {
            self.accounts
                .update(id, &fields(&[("name", renewed["name"].clone())]))?;
            self.publish();
        }
        Ok(s)
    }

    pub fn renew_due(&self) {
        for a in self.accounts_of_kind() {
            if vx_core::bridge::truthy(&a["needs_login"]) {
                continue;
            }
            let id = a["id"].as_str().unwrap_or("");
            match self.fresh(id) {
                Ok(_) => self.skin(id),
                Err(e) => {
                    tracing::info!("Renewing {}: {}", a["name"].as_str().unwrap_or(""), e.code)
                }
            }
        }
    }

    /// What a game command line needs. Never fails for lack of a network.
    pub fn game_auth(&self, account: &Value) -> VxResult<Value> {
        let mut offline = account.clone();
        offline["token"] = json!(super::sessions::OFFLINE_TOKEN);
        offline["xuid"] = json!("0");
        offline["user_type"] = json!("legacy");
        offline["online"] = json!(false);
        match self.fresh(account["id"].as_str().unwrap_or("")) {
            Ok(s) => {
                let mut a = account.clone();
                a["token"] = s["token"].clone();
                a["xuid"] = json!("0");
                a["user_type"] = json!("mojang");
                a["online"] = json!(true);
                a["injector"] = json!(true);
                Ok(a)
            }
            Err(e) if e.code == "not_found" => Err(e),
            Err(e) => {
                tracing::warn!(
                    "Could not renew {}: {}",
                    account["name"].as_str().unwrap_or(""),
                    e.code
                );
                Ok(offline)
            }
        }
    }
}
