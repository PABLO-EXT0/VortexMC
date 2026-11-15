//! components/login.js, login_views.js, elyby_login.js, accounttype.js: the Microsoft device-code dialog and the Ely.by
//! form as state machines. The window feeds them backend answers and events; they say what to show and what to call.
//! Tokens never pass through here: the backend keeps them (a `start_microsoft_login` answer has the user code only), and
//! the Ely.by password lives in `ElyForm` until the answer comes back, then is cleared. `Debug` never prints it.

use crate::bridge::ApiError;
use crate::i18n::{t, t_with};
use serde_json::{json, Value};

pub const DONE_HOLD_MS: u64 = 700; // the success state is read before the dialog leaves

/// accounttype.js: the name of an account's kind, on badges, in the account menu and on Home.
pub fn account_type_name(a: &Value) -> String {
    match a["type"].as_str() {
        Some("microsoft") => t("accounts.microsoft"),
        Some("elyby") => t("accounts.elyby"),
        _ => t("common.offline"),
    }
}

// ---- Microsoft ----------------------------------------------------------------------------------------------------

/// What the player can do next, per failure: (title, hint). The backend's message is the fallback for an unlisted kind.
pub fn failure_text(kind: &str) -> Option<(String, String)> {
    FAILURE_KINDS.contains(&kind).then(|| {
        (
            t(&format!("login.fail_{kind}")),
            t(&format!("login.fail_{kind}_hint")),
        )
    })
}

/// login_views.js `FAILURE_KINDS`, in the order of the JS table (the Accounts dev panel lists them).
pub const FAILURE_KINDS: [&str; 15] = [
    "offline",
    "rate_limited",
    "denied",
    "code_expired",
    "no_license",
    "no_profile",
    "no_xbox",
    "region",
    "adult",
    "child",
    "banned",
    "keychain",
    "not_approved",
    "app_config",
    "not_configured",
];
pub const NO_RETRY: [&str; 6] = [
    "no_license",
    "banned",
    "region",
    "not_approved",
    "app_config",
    "not_configured",
];

/// login.js `kindOf`: the backend's `details.kind`, else the error code's reading.
pub fn kind_of(e: &ApiError) -> String {
    if let Some(k) = e.details.get("kind").and_then(Value::as_str) {
        return k.to_string();
    }
    match e.code.as_str() {
        "rate_limited" => "rate_limited",
        "network" => "offline",
        "not_configured" => "not_configured",
        "keychain" => "keychain",
        _ => "",
    }
    .into()
}

/// login_views.js `clock`.
pub fn clock(s: u64) -> String {
    format!("{}:{:02}", s / 60, s % 60)
}

/// The code timer: the ring's share and the text ("Expires in 4:32"); short (<= 60 s) turns the clock urgent.
#[derive(Debug, Clone, PartialEq)]
pub struct CodeTimer {
    pub share: f64,
    pub text: String,
    pub short: bool,
}

pub fn code_timer(total: u64, left: u64) -> CodeTimer {
    CodeTimer {
        share: left as f64 / total.max(1) as f64,
        text: t_with("login.expires_in", &[("time", &clock(left))]),
        short: left <= 60,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum View {
    /// Three skeleton lines.
    Starting,
    Code {
        code: String,
        uri: String,
        /// `Some` for a "Sign in again": step 3 names the account.
        name: Option<String>,
        total: u64,
        status: String,
    },
    Signing {
        message: String,
    },
    Done {
        name: String,
        owner: bool,
    },
    Failed {
        title: String,
        body: String,
    },
}

/// The dialog's buttons, per state.
#[derive(Debug, Clone, PartialEq)]
pub struct Buttons {
    pub again_visible: bool,
    pub cancel_visible: bool,
    pub cancel_label: String,
}

/// What the window does after an event.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    None,
    /// Close the dialog after `DONE_HOLD_MS`, then toast `message` (info when the account has no licence, else success).
    FinishLater {
        message: String,
        info: bool,
    },
    /// The login was cancelled on the backend side: close now.
    Close,
}

pub struct MsLogin {
    account: Option<(String, String)>, // (id, name) of a "Sign in again"
    pub view: View,
    pub buttons: Buttons,
    task: Option<String>,
    signing: bool,
}

impl MsLogin {
    pub fn new(account: Option<(&str, &str)>) -> Self {
        Self {
            account: account.map(|(i, n)| (i.into(), n.into())),
            view: View::Starting,
            buttons: Buttons {
                again_visible: false,
                cancel_visible: true,
                cancel_label: t("common.cancel"),
            },
            task: None,
            signing: false,
        }
    }

    pub fn title(&self) -> String {
        match &self.account {
            Some((_, name)) => t_with("login.sign_in_as", &[("name", name)]),
            None => t("common.sign_in_with_microsoft"),
        }
    }

    /// `api.start_microsoft_login(...(account ? [account.id] : []))`.
    pub fn start_args(&self) -> Vec<Value> {
        self.account.iter().map(|(id, _)| json!(id)).collect()
    }

    /// Back to the starting view (Try again, or the first start).
    pub fn restart(&mut self) {
        self.buttons.again_visible = false;
        self.buttons.cancel_label = t("common.cancel");
        self.buttons.cancel_visible = true;
        self.signing = false;
        self.task = None;
        self.view = View::Starting;
    }

    /// The answer to `start_microsoft_login`.
    pub fn started(&mut self, res: Result<Value, ApiError>) {
        match res {
            Err(e) => self.failed(&kind_of(&e), &e.message),
            Ok(begun) => {
                self.task = begun["task_id"].as_str().map(String::from);
                self.view = View::Code {
                    code: begun["user_code"].as_str().unwrap_or("").into(),
                    uri: begun["verification_uri"].as_str().unwrap_or("").into(),
                    name: self.account.as_ref().map(|(_, n)| n.clone()),
                    total: begun["expires_in"]
                        .as_u64()
                        .filter(|n| *n > 0)
                        .unwrap_or(900),
                    status: t("login.waiting_for_you_to_finish_in"),
                };
            }
        }
    }

    pub fn task_id(&self) -> Option<&str> {
        self.task.as_deref()
    }

    /// True while the code is on screen and the countdown runs.
    pub fn counting(&self) -> bool {
        matches!(self.view, View::Code { .. })
    }

    fn failed(&mut self, kind: &str, message: &str) {
        self.task = None;
        let (title, body) =
            failure_text(kind).unwrap_or_else(|| (t("login.fail_generic"), message.into()));
        self.view = View::Failed { title, body };
        self.buttons.again_visible = !NO_RETRY.contains(&kind);
        self.buttons.cancel_label = t("common.close");
    }

    /// A `task` event: the code is accepted once the login task moves past waiting (progress > 0, not finished); from
    /// there it is only the Xbox and Minecraft checks. Returns true when the view changed.
    pub fn on_task(&mut self, task: &Value) -> bool {
        let Some(id) = self.task.as_deref() else {
            return false;
        };
        if task["id"].as_str() != Some(id) || task["finished"].as_f64().is_some_and(|f| f > 0.0) {
            return false;
        }
        if task["progress"].as_f64().is_none_or(|p| p <= 0.0) {
            return false;
        }
        let message = task["message"].as_str().unwrap_or("").to_string();
        self.signing = true;
        self.view = View::Signing { message };
        true
    }

    /// A `login` event for this task.
    pub fn on_login(&mut self, e: &Value) -> Effect {
        if e["task_id"].as_str() != self.task.as_deref() || self.task.is_none() {
            return Effect::None;
        }
        match e["state"].as_str().unwrap_or("") {
            "retrying" => {
                if let View::Code { status, .. } = &mut self.view {
                    *status = t("login.connection_lost_still_trying");
                }
                Effect::None
            }
            "error" => {
                self.failed(
                    e["kind"].as_str().unwrap_or(""),
                    e["message"].as_str().unwrap_or(""),
                );
                Effect::None
            }
            "done" => {
                let name = e["message"].as_str().unwrap_or("").to_string();
                let owner = e["owner"].as_bool() != Some(false);
                self.task = None;
                self.buttons.cancel_visible = false;
                self.view = View::Done {
                    name: name.clone(),
                    owner,
                };
                let key = if owner {
                    "login.signed_in_as_message"
                } else {
                    "login.signed_in_no_license"
                };
                Effect::FinishLater {
                    message: t_with(key, &[("message", &name)]),
                    info: !owner,
                }
            }
            _ => {
                self.task = None;
                Effect::Close
            }
        }
    }

    /// The dialog closed: the running task is cancelled (`api.cancel_task(task)`, failures ignored).
    pub fn closed(&mut self) -> Option<String> {
        self.signing = false;
        self.task.take()
    }
}

/// login_views.js `doneView`: the title, and the hint only for an account without the game.
pub fn done_text(name: &str, owner: bool) -> (String, Option<String>) {
    (
        t_with("login.signed_in_title", &[("name", name)]),
        (!owner).then(|| t("login.fail_no_license_hint")),
    )
}

pub fn signing_text(message: &str) -> (String, String) {
    (
        t("login.signing_in"),
        if message.is_empty() {
            t("login.checking_licence")
        } else {
            message.into()
        },
    )
}

// ---- Ely.by -------------------------------------------------------------------------------------------------------

fn ely_message(kind: &str) -> Option<String> {
    matches!(
        kind,
        "bad_credentials"
            | "bad_totp"
            | "banned"
            | "refused"
            | "no_profile"
            | "other_account"
            | "offline"
            | "rate_limited"
            | "keychain"
    )
    .then(|| t(&format!("elyby.{kind}")))
}

fn ely_kind(e: &ApiError) -> String {
    if let Some(k) = e.details.get("kind").and_then(Value::as_str) {
        return k.to_string();
    }
    match e.code.as_str() {
        "rate_limited" => "rate_limited",
        "network" => "offline",
        "keychain" => "keychain",
        _ => "",
    }
    .into()
}

#[derive(Debug, Clone, PartialEq)]
pub enum ElyOutcome {
    /// Signed in: the new `accounts` view, and the toast text.
    SignedIn { view: Value, toast: String },
    /// Stay in the dialog; the form shows `error` (maybe empty), the code field if `need_code`.
    Stay,
}

pub struct ElyForm {
    pub account: Option<(String, String)>,
    pub user: String,
    password: String,
    pub code: String,
    pub need_code: bool,
    pub error: String,
    pub busy: bool,
}

impl std::fmt::Debug for ElyForm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ElyForm")
            .field("user", &self.user)
            .field("password", &"<redacted>")
            .field("need_code", &self.need_code)
            .field("error", &self.error)
            .finish()
    }
}

impl ElyForm {
    pub fn new(account: Option<(&str, &str)>) -> Self {
        Self {
            user: account.map(|(_, n)| n.to_string()).unwrap_or_default(),
            account: account.map(|(i, n)| (i.into(), n.into())),
            password: String::new(),
            code: String::new(),
            need_code: false,
            error: String::new(),
            busy: false,
        }
    }

    pub fn title(&self) -> String {
        match &self.account {
            Some((_, n)) => t_with("login.sign_in_as", &[("name", n)]),
            None => t("elyby.title"),
        }
    }

    pub fn set_password(&mut self, p: &str) {
        self.password = p.to_string();
    }

    pub fn password_len(&self) -> usize {
        self.password.chars().count()
    }

    /// The dialog closed: nothing of the password stays.
    pub fn closed(&mut self) {
        self.password.clear();
    }

    /// `go()` before the call: Err(error) when a field is empty, else the arguments of `sign_in_elyby`
    /// (name, secret, code or null, account id or null).
    pub fn begin(&mut self) -> Result<Vec<Value>, String> {
        let name = self.user.trim().to_string();
        if name.is_empty() || self.password.is_empty() {
            self.error = t("elyby.fill_in");
            return Err(self.error.clone());
        }
        self.error.clear();
        self.busy = true;
        let code = if self.need_code && !self.code.trim().is_empty() {
            json!(self.code.trim())
        } else {
            Value::Null
        };
        Ok(vec![
            json!(name),
            json!(self.password),
            code,
            self.account
                .as_ref()
                .map(|(i, _)| json!(i))
                .unwrap_or(Value::Null),
        ])
    }

    /// The answer. On success the dialog closes; otherwise the password is cleared, the form redraws and focus goes to
    /// the code field (when needed) or the password.
    pub fn answer(&mut self, res: Result<Value, ApiError>) -> ElyOutcome {
        self.busy = false;
        match res {
            Ok(view) => {
                let active = view["active"].as_str().unwrap_or("");
                let name = view["accounts"]
                    .as_array()
                    .and_then(|l| l.iter().find(|a| a["id"].as_str() == Some(active)))
                    .and_then(|a| a["name"].as_str())
                    .unwrap_or(&self.user)
                    .to_string();
                self.password.clear();
                ElyOutcome::SignedIn {
                    view,
                    toast: t_with("login.signed_in_as_message", &[("message", &name)]),
                }
            }
            Err(e) => {
                let kind = ely_kind(&e);
                if kind == "two_factor" {
                    self.need_code = true;
                    self.error.clear();
                } else if kind == "bad_totp" {
                    self.need_code = true;
                    self.error = ely_message(&kind).unwrap_or_default();
                } else {
                    self.error = ely_message(&kind).unwrap_or(e.message);
                }
                self.password.clear(); // never keep the password around once it has been tried
                ElyOutcome::Stay
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn err(code: &str, kind: Option<&str>, msg: &str) -> ApiError {
        ApiError {
            code: code.into(),
            message: msg.into(),
            details: kind.map(|k| json!({"kind": k})).unwrap_or(json!({})),
        }
    }

    #[test]
    fn kinds_and_copy() {
        assert_eq!(kind_of(&err("network", None, "x")), "offline");
        assert_eq!(kind_of(&err("auth", Some("denied"), "x")), "denied");
        assert_eq!(kind_of(&err("weird", None, "x")), "");
        for k in FAILURE_KINDS {
            let (a, b) = failure_text(k).unwrap();
            assert!(
                !a.is_empty() && !b.is_empty() && !a.starts_with("login."),
                "{k}"
            );
        }
        assert!(failure_text("nope").is_none());
        assert_eq!(failure_text("offline").unwrap().0, "You seem to be offline");
    }

    #[test]
    fn happy_path_follows_the_backend() {
        let mut l = MsLogin::new(None);
        assert_eq!(l.title(), "Sign in with Microsoft");
        assert!(l.start_args().is_empty());
        l.started(Ok(json!({"task_id": "t1", "user_code": "K7QX-M2PD", "verification_uri": "https://www.microsoft.com/link", "expires_in": 900})));
        assert!(matches!(&l.view, View::Code { code, total: 900, .. } if code == "K7QX-M2PD"));
        assert!(l.counting());
        // events of another task are ignored
        assert!(!l.on_task(&json!({"id": "other", "progress": 0.4})));
        assert!(!l.on_task(&json!({"id": "t1", "progress": 0.0})));
        assert!(
            l.on_task(&json!({"id": "t1", "progress": 0.4, "message": "Signing in to Xbox Live"}))
        );
        assert_eq!(
            l.view,
            View::Signing {
                message: "Signing in to Xbox Live".into()
            }
        );
        assert!(!l.counting());
        let fx = l.on_login(
            &json!({"task_id": "t1", "state": "done", "message": "MockPlayer", "owner": true}),
        );
        assert_eq!(
            fx,
            Effect::FinishLater {
                message: "Signed in as MockPlayer".into(),
                info: false
            }
        );
        assert!(!l.buttons.cancel_visible);
        assert_eq!(l.closed(), None); // finished: nothing to cancel
    }

    #[test]
    fn no_licence_is_an_info_toast_with_a_hint() {
        let mut l = MsLogin::new(Some(("ms1", "Quill")));
        assert_eq!(l.title(), "Sign in as Quill");
        assert_eq!(l.start_args(), vec![json!("ms1")]);
        l.started(Ok(
            json!({"task_id": "t", "user_code": "A", "verification_uri": "u"}),
        ));
        assert!(matches!(&l.view, View::Code { total: 900, name: Some(n), .. } if n == "Quill"));
        let fx = l.on_login(
            &json!({"task_id": "t", "state": "done", "message": "Quill", "owner": false}),
        );
        assert!(matches!(fx, Effect::FinishLater { info: true, .. }));
        assert!(matches!(&l.view, View::Done { owner: false, .. }));
        assert!(done_text("Quill", false).1.is_some() && done_text("Quill", true).1.is_none());
    }

    #[test]
    fn failures_show_copy_and_gate_retry() {
        for (k, retry) in [
            ("offline", true),
            ("denied", true),
            ("no_license", false),
            ("banned", false),
            ("not_configured", false),
        ] {
            let mut l = MsLogin::new(None);
            l.started(Ok(
                json!({"task_id": "t", "user_code": "A", "verification_uri": "u"}),
            ));
            l.on_login(
                &json!({"task_id": "t", "state": "error", "kind": k, "message": "Mock failure"}),
            );
            assert!(matches!(l.view, View::Failed { .. }), "{k}");
            assert_eq!(l.buttons.again_visible, retry, "{k}");
            assert_eq!(l.buttons.cancel_label, "Close");
            assert_eq!(
                l.closed(),
                None,
                "a failed login has no task left to cancel"
            );
        }
        // an unlisted kind shows the backend's own message under the generic title
        let mut l = MsLogin::new(None);
        l.started(Err(err("boom", None, "Raw backend words")));
        assert_eq!(
            l.view,
            View::Failed {
                title: t("login.fail_generic"),
                body: "Raw backend words".into()
            }
        );
        assert!(l.buttons.again_visible);
        l.restart();
        assert_eq!(l.view, View::Starting);
        assert!(!l.buttons.again_visible);
    }

    #[test]
    fn retrying_and_cancel() {
        let mut l = MsLogin::new(None);
        l.started(Ok(
            json!({"task_id": "t", "user_code": "A", "verification_uri": "u", "expires_in": 600}),
        ));
        assert_eq!(
            l.on_login(&json!({"task_id": "t", "state": "retrying"})),
            Effect::None
        );
        assert!(
            matches!(&l.view, View::Code { status, total: 600, .. } if status == "Connection lost. Still trying while the code is valid…")
        );
        assert_eq!(
            l.on_login(&json!({"task_id": "t", "state": "cancelled"})),
            Effect::Close
        );
        let mut l = MsLogin::new(None);
        l.started(Ok(
            json!({"task_id": "t9", "user_code": "A", "verification_uri": "u"}),
        ));
        assert_eq!(l.closed().as_deref(), Some("t9")); // closing mid-login cancels the task
    }

    #[test]
    fn timer_ring_and_clock() {
        let a = code_timer(900, 272);
        assert_eq!(a.text, "Expires in 4:32");
        assert!(!a.short && (a.share - 272.0 / 900.0).abs() < 1e-9);
        assert!(code_timer(900, 60).short && code_timer(900, 0).text.ends_with("0:00"));
    }

    #[test]
    fn ely_flow_matches_the_mock_backend() {
        // mock_elyby.js: any name and password work except "wrong", a name with "2fa" (code 123456), "banned", "nonet"
        let mut f = ElyForm::new(None);
        assert_eq!(f.title(), "Sign in with Ely.by");
        f.user = "  ".into();
        f.set_password("x");
        assert_eq!(
            f.begin().unwrap_err(),
            "Enter your username or email and your password."
        );
        f.user = "alice2fa".into();
        f.set_password("pw");
        let args = f.begin().unwrap();
        assert_eq!(
            args,
            vec![json!("alice2fa"), json!("pw"), Value::Null, Value::Null]
        );
        // the backend asks for the code: the field appears, no error, the password is gone
        assert_eq!(
            f.answer(Err(err(
                "auth",
                Some("two_factor"),
                "Two-factor code needed"
            ))),
            ElyOutcome::Stay
        );
        assert!(f.need_code && f.error.is_empty() && f.password_len() == 0 && !f.busy);
        f.set_password("pw");
        f.code = " 000000 ".into();
        assert_eq!(f.begin().unwrap()[2], json!("000000"));
        f.answer(Err(err("auth", Some("bad_totp"), "Wrong code")));
        assert_eq!(
            f.error,
            "That code was not accepted. Check the code and try again."
        );
        f.set_password("pw");
        f.code = "123456".into();
        f.begin().unwrap();
        let view = json!({"accounts": [{"id": "e1", "name": "Alice"}], "active": "e1"});
        assert_eq!(
            f.answer(Ok(view.clone())),
            ElyOutcome::SignedIn {
                view,
                toast: "Signed in as Alice".into()
            }
        );
        assert_eq!(f.password_len(), 0);
    }

    #[test]
    fn ely_errors_use_the_listed_copy_else_the_backend_words() {
        let mut f = ElyForm::new(Some(("e1", "Alice")));
        assert_eq!(f.title(), "Sign in as Alice");
        assert_eq!(f.user, "Alice");
        f.set_password("wrong");
        assert_eq!(f.begin().unwrap()[3], json!("e1"));
        f.answer(Err(err(
            "auth",
            Some("bad_credentials"),
            "Invalid credentials",
        )));
        assert_eq!(f.error, "Ely.by did not accept that username or password.");
        f.set_password("p");
        f.answer(Err(err("network", None, "Could not reach Ely.by")));
        assert_eq!(f.error, t("elyby.offline"));
        f.set_password("p");
        f.answer(Err(err("weird", None, "Raw words")));
        assert_eq!(f.error, "Raw words");
    }

    #[test]
    fn the_password_never_reaches_a_debug_print_or_survives_close() {
        let mut f = ElyForm::new(None);
        f.set_password("hunter2-secret");
        assert!(!format!("{f:?}").contains("hunter2"));
        f.closed();
        assert_eq!(f.password_len(), 0);
    }
}
