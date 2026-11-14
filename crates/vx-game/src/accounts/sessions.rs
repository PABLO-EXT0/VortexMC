//! Sessions (services/sessions.py, sessions_offline.py, account_sessions.py): signing in, keeping tokens fresh,
//! the Horizon owner gate, and what a game launch needs from each kind of account.

use super::elyby::{ElySessions, KIND as ELY};
use super::msa::{active_skin, auth_error, is_token_rejected, sign_in_expired, MicrosoftAuth};
use super::store::{fields, Accounts};
use super::vault::TokenVault;
use serde_json::{json, Map, Value};
use std::sync::{Arc, Mutex};
use vx_core::audit::AuditLog;
use vx_core::config::{microsoft_login_enabled, owner_gate_enabled};
use vx_core::events::EventBus;
use vx_core::tasks::{Task, TaskManager};
use vx_core::{VxError, VxResult};

pub const OFFLINE_TOKEN: &str = "0";
pub const COMING_LATER: &str = "Microsoft sign-in is coming in a later update.";
pub const MARGIN: f64 = 3600.0;
pub const NEEDS_OWNER: &str =
    "Sign in with a Microsoft account that owns Minecraft: Java Edition to use Horizon.";
pub const DOES_NOT_OWN: &str = "This account does not own Minecraft: Java Edition.";

/// The gate's answer for one launch. `session` belongs to the selected account only; `offline` says why it has none.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OwnerPass {
    pub owner: Option<Value>,
    pub session: Option<Value>,
    pub offline: String,
}

pub fn owner_required() -> VxError {
    VxError::new("owner_required", NEEDS_OWNER)
}

/// Python's UNREACHABLE (+ SignInExpired where it is caught with them): the last answer stands.
fn unreachable_or_expired(e: &VxError) -> bool {
    e.is_network()
        || matches!(
            e.code,
            "not_configured" | "auth" | "keychain" | "sign_in_expired"
        )
}

/// Which designed error state the sign-in dialog shows.
pub fn error_kind(e: &VxError) -> String {
    match e.code {
        "rate_limited" => "rate_limited".into(),
        "network" => "offline".into(),
        "not_configured" => "not_configured".into(),
        "keychain" => "keychain".into(),
        _ => e
            .details
            .get("kind")
            .filter(|k| vx_core::bridge::truthy(k))
            .map(vx_core::config::rules::py_str)
            .unwrap_or("refused".into()),
    }
}

fn offline_auth(account: &Value, user_type: &str) -> Value {
    let mut a = account.clone();
    a["token"] = json!(OFFLINE_TOKEN);
    a["xuid"] = json!("0");
    a["user_type"] = json!(user_type);
    a["online"] = json!(false);
    a
}

/// Microsoft sessions (Python's Sessions).
pub struct Sessions {
    pub accounts: Arc<Accounts>,
    pub auth: Arc<MicrosoftAuth>,
    pub vault: Arc<TokenVault>,
    tasks: TaskManager,
    bus: EventBus,
    audit: Option<Arc<AuditLog>>,
    lock: Mutex<()>,
    login: Mutex<Option<Value>>,
}

impl Sessions {
    pub fn new(
        accounts: Arc<Accounts>,
        auth: Arc<MicrosoftAuth>,
        vault: Arc<TokenVault>,
        tasks: TaskManager,
        bus: EventBus,
        audit: Option<Arc<AuditLog>>,
    ) -> Arc<Self> {
        Arc::new(Self {
            accounts,
            auth,
            vault,
            tasks,
            bus,
            audit,
            lock: Mutex::new(()),
            login: Mutex::new(None),
        })
    }

    pub fn view(&self) -> Value {
        let mut v = self.accounts.list();
        v["token_store"] = json!(self.vault.kind());
        v["token_unsaved"] = json!(self.vault.unsaved());
        v
    }

    pub fn publish(&self) -> Value {
        let v = self.view();
        self.bus.emit("accounts", v.clone());
        v
    }

    fn record(&self, action: &str, account: &Value) {
        if let Some(a) = &self.audit {
            a.record(action, &[("label", account["name"].clone())]);
        }
    }

    pub fn remove(&self, id: &str) -> VxResult<Value> {
        let account = self.accounts.get(id)?;
        if account["type"] == "microsoft" {
            self.vault.delete(id)?;
            self.record("sign_out", &account);
        }
        self.accounts.remove(id)?;
        Ok(self.publish())
    }

    pub fn sign_out(&self, id: &str) -> VxResult<Value> {
        let account = self.accounts.get(id)?;
        if account["type"] != "microsoft" {
            return Err(VxError::error("Only Microsoft accounts sign out"));
        }
        self.vault.delete(id)?;
        self.accounts.update(
            id,
            &fields(&[("needs_login", json!(true)), ("owner", json!(false))]),
        )?;
        self.record("sign_out", &account);
        Ok(self.publish())
    }

    pub fn start_login(self: &Arc<Self>, target: Option<&str>) -> VxResult<Value> {
        if !microsoft_login_enabled() {
            return Err(VxError::not_configured(
                "Microsoft sign-in is not switched on in this version",
            ));
        }
        let expected = match target {
            Some(t) => Some(self.accounts.get(t)?),
            None => None,
        };
        let device = self.auth.device_code()?;
        let mut login = self.login.lock().unwrap();
        if let Some(old) = login.as_ref() {
            let _ = self.tasks.cancel(old["task_id"].as_str().unwrap_or(""), "");
        }
        let (me, dev) = (self.clone(), device.clone());
        let task = self.tasks.start("Microsoft sign-in", true, move |t| {
            me.run_login(t, &dev, expected.as_ref())
                .map(|_| Value::Null)
        });
        let view = json!({"task_id": task.id, "user_code": device["user_code"], "verification_uri": device["verification_uri"], "expires_in": device["expires_in"]});
        *login = Some(view.clone());
        Ok(view)
    }

    pub fn login_page(&self) -> VxResult<String> {
        match self.login.lock().unwrap().as_ref() {
            Some(l) => Ok(l["verification_uri"].as_str().unwrap_or("").to_string()),
            None => Err(VxError::error("Start signing in first")),
        }
    }

    fn signed_in(
        &self,
        tokens: &Map<String, Value>,
        task: &Task,
        expected: Option<&Value>,
    ) -> VxResult<Value> {
        task.update(Some(0.4), Some("Signing in to Xbox Live"), None);
        let minecraft = self.auth.minecraft_login(
            tokens
                .get("access_token")
                .and_then(Value::as_str)
                .unwrap_or(""),
        )?;
        task.check_cancelled()?;
        task.update(Some(0.8), Some("Reading the Minecraft profile"), None);
        let tok = minecraft["token"].as_str().unwrap_or("");
        let owner = self.auth.owns_game(tok)?;
        let Some(profile) = self.auth.profile(tok)? else {
            return Err(if owner {
                auth_error("This account has no Minecraft profile yet. Choose a player name at minecraft.net, then sign in again.", "no_profile")
            } else {
                auth_error(
                    "This Microsoft account does not own Minecraft: Java Edition.",
                    "no_license",
                )
            });
        };
        if let Some(e) = expected {
            if profile["id"] != e["uuid"] {
                return Err(auth_error(
                    format!(
                        "That is a different account. Sign in as {}, or add it as a new account.",
                        e["name"].as_str().unwrap_or("")
                    ),
                    "other_account",
                ));
            }
        }
        let mut f = fields(&[
            ("name", profile["name"].clone()),
            ("uuid", profile["id"].clone()),
            ("owner", json!(owner)),
            ("needs_login", json!(false)),
        ]);
        f.extend(active_skin(&profile));
        let account = self
            .accounts
            .save_signed_in("microsoft", &f, expected.is_none())?;
        let mut secrets = fields(&[(
            "refresh_token",
            tokens.get("refresh_token").cloned().unwrap_or(json!("")),
        )]);
        secrets.extend(minecraft);
        secrets.insert("owns".into(), json!(owner));
        self.vault.put(account["id"].as_str().unwrap(), &secrets);
        self.record("sign_in", &account);
        self.publish();
        Ok(account)
    }

    fn run_login(&self, task: &Task, device: &Value, expected: Option<&Value>) -> VxResult<()> {
        let report = |state: &str, message: &str, more: Value| {
            let mut v = json!({"task_id": task.id, "state": state, "message": message});
            if let Value::Object(m) = more {
                for (k, x) in m {
                    v[k] = x;
                }
            }
            self.bus.emit("login", v);
        };
        task.update(None, Some("Waiting for you to finish in the browser"), None);
        let result = self
            .auth
            .poll(device, task, &|| report("retrying", "", json!({})))
            .and_then(|tokens| self.signed_in(&tokens, task, expected));
        match result {
            Ok(account) => {
                report(
                    "done",
                    account["name"].as_str().unwrap_or(""),
                    json!({"owner": account["owner"]}),
                );
                Ok(())
            }
            Err(e) if e.code == "cancelled" => {
                report("cancelled", "", json!({}));
                Err(e)
            }
            Err(e) => {
                report("error", &e.message, json!({"kind": error_kind(&e)}));
                Err(e)
            }
        }
    }

    fn mark_expired(&self, id: &str) {
        let _ = self
            .accounts
            .update(id, &fields(&[("needs_login", json!(true))]));
        self.publish();
    }

    /// The account's secrets with a usable Minecraft token, renewing it when due.
    pub fn fresh(&self, id: &str, force: bool) -> VxResult<Map<String, Value>> {
        let _g = self.lock.lock().unwrap();
        let mut secrets = self.vault.get(id)?.unwrap_or_default();
        let rt = secrets
            .get("refresh_token")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        if rt.is_empty() {
            self.mark_expired(id);
            return Err(sign_in_expired(
                "Sign in to this Microsoft account again on the Accounts page.",
            ));
        }
        let expires = secrets
            .get("expires_at")
            .and_then(Value::as_f64)
            .unwrap_or(0.0);
        if !force
            && vx_core::bridge::truthy(secrets.get("token").unwrap_or(&Value::Null))
            && expires > vx_core::now() + MARGIN
        {
            return Ok(secrets);
        }
        let tokens = match self.auth.refresh(&rt) {
            Err(e) if e.code == "sign_in_expired" => {
                self.mark_expired(id);
                return Err(e);
            }
            other => other?,
        };
        let new_rt = tokens
            .get("refresh_token")
            .filter(|v| vx_core::bridge::truthy(v))
            .cloned()
            .unwrap_or(json!(rt));
        secrets.insert("refresh_token".into(), new_rt);
        self.vault.put(id, &secrets); // Microsoft may rotate it: keep the new one before anything else can fail
        let minecraft = self.auth.minecraft_login(
            tokens
                .get("access_token")
                .and_then(Value::as_str)
                .unwrap_or(""),
        )?;
        secrets.extend(minecraft);
        self.vault.put(id, &secrets);
        Ok(secrets)
    }

    pub fn renew_due(&self) {
        for a in self.microsoft_accounts(None) {
            if let Err(e) = self.fresh(a["id"].as_str().unwrap_or(""), false) {
                tracing::info!("Renewing {}: {}", a["name"].as_str().unwrap_or(""), e.code);
            }
        }
    }

    fn ask(&self, secrets: &Map<String, Value>) -> VxResult<(bool, Option<Value>)> {
        let tok = secrets.get("token").and_then(Value::as_str).unwrap_or("");
        let owns = self.auth.owns_game(tok)?;
        Ok((owns, if owns { self.auth.profile(tok)? } else { None }))
    }

    fn check(&self, account: &mut Value) -> VxResult<(bool, Map<String, Value>)> {
        let id = account["id"].as_str().unwrap_or("").to_string();
        let mut secrets = self.fresh(&id, false)?;
        let (mut owns, profile) = match self.ask(&secrets) {
            Err(e) if is_token_rejected(&e) => {
                secrets = self.fresh(&id, true)?;
                self.ask(&secrets)?
            }
            other => other?,
        };
        match &profile {
            None => owns = false,
            Some(p) if p["id"] != account["uuid"] => {
                self.mark_expired(&id);
                return Err(auth_error(
                    format!(
                        "The sign-in for {} now belongs to another profile. Sign in again.",
                        account["name"].as_str().unwrap_or("")
                    ),
                    "other_account",
                ));
            }
            _ => {}
        }
        let mut f = fields(&[("owner", json!(owns))]);
        if let Some(p) = &profile {
            f.insert("name".into(), p["name"].clone());
            f.extend(active_skin(p));
        }
        if secrets.get("owns") != Some(&json!(owns)) {
            secrets.insert("owns".into(), json!(owns));
            self.vault.put(&id, &secrets);
        }
        if f.iter().any(|(k, v)| account.get(k) != Some(v)) {
            self.accounts.update(&id, &f)?;
            for (k, v) in f {
                account[k] = v;
            }
            self.publish();
        }
        Ok((owns, secrets))
    }

    pub fn game_auth(&self, account: &Value) -> VxResult<Value> {
        if account["type"] != "microsoft" {
            return Ok(offline_auth(account, "legacy"));
        }
        match self.fresh(account["id"].as_str().unwrap_or(""), false) {
            Ok(s) => {
                let mut a = account.clone();
                a["token"] = s["token"].clone();
                a["xuid"] = s
                    .get("xuid")
                    .filter(|x| vx_core::bridge::truthy(x))
                    .cloned()
                    .unwrap_or(json!("0"));
                a["user_type"] = json!("msa");
                a["online"] = json!(true);
                Ok(a)
            }
            Err(e) if unreachable_or_expired(&e) => {
                if e.code == "sign_in_expired" && owner_gate_enabled() {
                    return Err(e);
                }
                tracing::warn!(
                    "Could not renew {}: {}",
                    account["name"].as_str().unwrap_or(""),
                    e.code
                );
                Ok(offline_auth(account, "msa"))
            }
            Err(e) => Err(e),
        }
    }

    fn microsoft_accounts(&self, first: Option<&str>) -> Vec<Value> {
        let data = self.accounts.list();
        let first = first
            .map(String::from)
            .or(data["active"].as_str().map(String::from));
        let mut found: Vec<Value> = data["accounts"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|a| a["type"] == "microsoft")
            .cloned()
            .collect();
        found.sort_by_key(|a| a["id"].as_str() != first.as_deref()); // stable: the chosen one first
        found
    }

    fn last_answer(&self, account: &Value) -> bool {
        match self.vault.get(account["id"].as_str().unwrap_or("")) {
            Ok(Some(s)) => vx_core::bridge::truthy(s.get("owns").unwrap_or(&Value::Null)),
            _ => false,
        }
    }

    pub fn has_owner(&self) -> bool {
        self.microsoft_accounts(None)
            .iter()
            .any(|a| self.last_answer(a))
    }

    pub fn horizon_open(&self) -> bool {
        !(microsoft_login_enabled() && owner_gate_enabled()) || self.has_owner()
    }

    pub fn require_owner(&self) -> VxResult<()> {
        if self.horizon_open() {
            Ok(())
        } else {
            Err(owner_required())
        }
    }

    /// Horizon's owner gate (see sessions.py for the rules, which this follows line for line).
    pub fn owner_launch(&self, selected: Option<&str>) -> VxResult<OwnerPass> {
        if !microsoft_login_enabled() {
            return Ok(OwnerPass::default());
        }
        let selected = selected
            .map(String::from)
            .or(self.accounts.list()["active"].as_str().map(String::from));
        let mut pass = OwnerPass::default();
        for mut account in self.microsoft_accounts(selected.as_deref()) {
            let plays = account["id"].as_str() == selected.as_deref();
            let (owns, secrets, said) = match self.check(&mut account) {
                Ok((owns, s)) => (
                    owns,
                    Some(s),
                    if owns {
                        String::new()
                    } else {
                        DOES_NOT_OWN.to_string()
                    },
                ),
                Err(e) if unreachable_or_expired(&e) => {
                    tracing::info!(
                        "Owner check for {}: {}",
                        account["name"].as_str().unwrap_or(""),
                        e.code
                    );
                    (self.last_answer(&account), None, e.message)
                }
                Err(e) => return Err(e),
            };
            if plays {
                pass.offline = said;
                if let (true, Some(s)) = (owns, &secrets) {
                    pass.session = Some(
                        json!({"name": account["name"], "uuid": account["uuid"], "access_token": s["token"], "user_type": "msa",
                                               "xuid": s.get("xuid").filter(|x| vx_core::bridge::truthy(x)).cloned().unwrap_or(json!(""))}),
                    );
                }
            }
            if owns {
                pass.owner = Some(account);
                break;
            }
        }
        if pass.owner.is_none() && owner_gate_enabled() {
            return Err(owner_required());
        }
        Ok(pass)
    }
}

/// The one sessions object the app talks to (account_sessions.py): Microsoft (or its offline stand-in) plus Ely.by.
pub struct AccountSessions {
    pub accounts: Arc<Accounts>,
    pub microsoft: Option<Arc<Sessions>>,
    pub ely: Arc<ElySessions>,
    bus: EventBus,
}

impl AccountSessions {
    pub fn new(
        accounts: Arc<Accounts>,
        microsoft: Option<Arc<Sessions>>,
        ely: Arc<ElySessions>,
        bus: EventBus,
    ) -> Arc<Self> {
        let me = Arc::new(Self {
            accounts,
            microsoft,
            ely,
            bus,
        });
        let weak = Arc::downgrade(&me);
        *me.ely.publish.lock().unwrap() = Some(Arc::new(move || {
            weak.upgrade().map(|s| s.publish()).unwrap_or(Value::Null)
        }));
        me
    }

    fn base_view(&self) -> Value {
        match &self.microsoft {
            Some(s) => s.view(),
            None => {
                let mut v = self.accounts.list();
                v["token_store"] = json!("none");
                v
            }
        }
    }

    pub fn view(&self) -> Value {
        let mut view = self.base_view();
        if view["token_store"] == "none" && !self.ely.accounts_of_kind().is_empty() {
            let vault = self.ely.vault();
            view["token_store"] = json!(vault.kind());
            view["token_unsaved"] = json!(vault.unsaved());
        }
        view
    }

    pub fn publish(&self) -> Value {
        let v = self.view();
        self.bus.emit("accounts", v.clone());
        v
    }

    fn is_ely(&self, id: &str) -> VxResult<bool> {
        Ok(self.accounts.get(id)?["type"] == ELY)
    }

    pub fn remove(&self, id: &str) -> VxResult<Value> {
        if self.is_ely(id)? {
            return self.ely.remove(id);
        }
        match &self.microsoft {
            Some(s) => {
                s.remove(id)?;
                Ok(self.publish())
            }
            None => {
                self.accounts.remove(id)?;
                Ok(self.publish())
            }
        }
    }

    pub fn sign_out(&self, id: &str) -> VxResult<Value> {
        if self.is_ely(id)? {
            return self.ely.sign_out(id);
        }
        match &self.microsoft {
            Some(s) => {
                s.sign_out(id)?;
                Ok(self.publish())
            }
            None => Err(VxError::not_configured(COMING_LATER)),
        }
    }

    pub fn start_login(&self, target: Option<&str>) -> VxResult<Value> {
        match &self.microsoft {
            Some(s) => s.start_login(target),
            None => Err(VxError::not_configured(COMING_LATER)),
        }
    }

    pub fn login_page(&self) -> VxResult<String> {
        match &self.microsoft {
            Some(s) => s.login_page(),
            None => Err(VxError::not_configured(COMING_LATER)),
        }
    }

    pub fn game_auth(&self, account: &Value) -> VxResult<Value> {
        if account["type"] == ELY {
            return self.ely.game_auth(account);
        }
        match &self.microsoft {
            Some(s) => s.game_auth(account),
            None => Ok(offline_auth(account, "legacy")),
        }
    }

    pub fn renew_due(&self) {
        if let Some(s) = &self.microsoft {
            s.renew_due();
        }
        self.ely.renew_due();
    }

    pub fn has_owner(&self) -> bool {
        self.microsoft.as_ref().is_some_and(|s| s.has_owner())
    }

    pub fn horizon_open(&self) -> bool {
        self.microsoft.as_ref().is_none_or(|s| s.horizon_open())
    }

    pub fn require_owner(&self) -> VxResult<()> {
        match &self.microsoft {
            Some(s) => s.require_owner(),
            None => Ok(()),
        }
    }

    pub fn owner_launch(&self, selected: Option<&str>) -> VxResult<OwnerPass> {
        match &self.microsoft {
            Some(s) => s.owner_launch(selected),
            None => Ok(OwnerPass::default()),
        }
    }
}
