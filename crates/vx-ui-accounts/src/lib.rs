//! Accounts route state and bridge calls. Fixtures are deterministic screenshot-only data.
pub const ROUTE_ID: &str = "accounts";
pub const ROUTE_TITLE: &str = "Accounts";
pub mod header;
pub mod page;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde_json::{json, Value};
use std::cmp::{max, min};
use vx_ui_bridge::{ApiError, Bridge};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Account {
    pub id: String,
    pub name: String,
    pub kind: AccountKind,
    pub uuid: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AccountKind {
    Microsoft,
    Elyby,
    #[default]
    Offline,
}

impl AccountKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Microsoft => "Microsoft",
            Self::Elyby => "Ely.by",
            Self::Offline => "Offline",
        }
    }

    /// Only offline profiles change skin in the launcher. Microsoft and Ely.by skins are changed on their websites.
    pub fn can_change_skin(self) -> bool {
        self == Self::Offline
    }

    fn parse(value: &str) -> Self {
        match value {
            "microsoft" => Self::Microsoft,
            "elyby" => Self::Elyby,
            _ => Self::Offline,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AccountsModel {
    pub accounts: Vec<Account>,
    pub active_id: Option<String>,
    pub token_store: String,
    pub token_unsaved: bool,
}

impl AccountsModel {
    /// Parse the `list_accounts` bridge response and keep account order from the backend.
    pub fn from_value(value: &Value) -> Self {
        let active_id = value
            .get("active")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let accounts = value
            .get("accounts")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|row| {
                let id = row.get("id")?.as_str()?.to_owned();
                let name = row
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("Unknown player");
                let kind = row
                    .get("type")
                    .and_then(Value::as_str)
                    .map(AccountKind::parse)
                    .unwrap_or_default();
                Some(Account {
                    id,
                    name: name.to_owned(),
                    kind,
                    uuid: row
                        .get("uuid")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_owned(),
                })
            })
            .collect();
        Self {
            accounts,
            active_id,
            token_store: value
                .get("token_store")
                .and_then(Value::as_str)
                .unwrap_or("unknown")
                .to_owned(),
            // The backend sends "" when every sign-in is in the keychain, else "full" or "refused".
            token_unsaved: value
                .get("token_unsaved")
                .and_then(Value::as_str)
                .is_some_and(|state| !state.is_empty()),
        }
    }

    /// Warning for the Accounts page: no keychain at all, or a keychain write that was refused. Empty when all is saved.
    pub fn token_warning(&self) -> &'static str {
        if self.token_store == "memory" {
            "No system keychain found. Sign-ins are kept only while VortexMC is open, so you will need to sign in again next time."
        } else if self.token_unsaved {
            "The system keychain refused to save a sign-in. It is kept only while VortexMC is open."
        } else {
            ""
        }
    }

    pub fn active(&self) -> Option<&Account> {
        self.active_id
            .as_deref()
            .and_then(|id| self.accounts.iter().find(|account| account.id == id))
    }

    pub fn others(&self) -> impl Iterator<Item = &Account> {
        self.accounts
            .iter()
            .filter(|account| Some(account.id.as_str()) != self.active_id.as_deref())
    }

    /// True when the active account is offline, so the Change skin button applies to it.
    pub fn active_can_change_skin(&self) -> bool {
        self.active()
            .is_some_and(|account| account.kind.can_change_skin())
    }

    pub fn other_count(&self) -> usize {
        self.others().count()
    }

    /// Visible inclusive item range (1-based), clamped to the available scrollable rows.
    pub fn visible_range(
        &self,
        first_visible: usize,
        visible_rows: usize,
    ) -> (usize, usize, usize) {
        let total = self.other_count();
        if total == 0 || visible_rows == 0 {
            return (0, 0, total);
        }
        let first = min(max(first_visible, 1), total);
        let last = min(first.saturating_add(visible_rows - 1), total);
        (first, last, total)
    }
}

/// The carousel slot selected before a reload.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Previous {
    Nothing,
    Add,
    Account(String),
}

/// The carousel index to show after a reload. Slots run through the accounts in backend order, then the add slot.
/// The same account stays selected while it exists, the add slot stays selected, and otherwise the active account
/// (or the first slot) is shown.
pub fn selection_index(previous: &Previous, accounts: &[Account], active: Option<&str>) -> usize {
    let active_index = active
        .and_then(|id| accounts.iter().position(|a| a.id == id))
        .unwrap_or(0);
    match previous {
        Previous::Add => accounts.len(),
        Previous::Account(id) => accounts
            .iter()
            .position(|a| &a.id == id)
            .unwrap_or(active_index),
        Previous::Nothing => active_index,
    }
}

pub const fn screenshot_states() -> &'static [&'static str] {
    &[
        "default",
        "3_players",
        "20_players",
        "23-accounts-3-players",
        "24-accounts-20-players",
        "windows_23_accounts_3_players",
        "linux_23_accounts_3_players",
        "windows_24_accounts_20_players",
        "linux_24_accounts_20_players",
        "empty",
        "loading",
        "error",
    ]
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScreenshotFixture {
    pub model: AccountsModel,
    pub loading: bool,
    pub message: String,
    pub first_visible: usize,
}

/// Construct fake data only for named screenshots; never used by live bridge loading.
pub fn screenshot_fixture(state: &str) -> Option<ScreenshotFixture> {
    if state == "loading" {
        return Some(ScreenshotFixture {
            loading: true,
            ..ScreenshotFixture::default()
        });
    }
    if state == "error" {
        return Some(ScreenshotFixture {
            message: "Could not load accounts. Try again.".into(),
            ..ScreenshotFixture::default()
        });
    }
    let (others, active_kind) = match state {
        "default"
        | "3_players"
        | "23-accounts-3-players"
        | "windows_23_accounts_3_players"
        | "linux_23_accounts_3_players" => (2, "microsoft"),
        "20_players"
        | "24-accounts-20-players"
        | "windows_24_accounts_20_players"
        | "linux_24_accounts_20_players" => (19, "microsoft"),
        "empty" => (0, "offline"),
        _ => return None,
    };
    let mut list = Vec::with_capacity(others + if others > 0 { 1 } else { 0 });
    if others > 0 {
        list.push(
            json!({"id":"active", "name":"Pablo", "type":active_kind, "uuid":"fixture-active"}),
        );
        for index in 1..=others {
            let (name, kind) = match index {
                1 => ("Mika".to_owned(), "elyby"),
                2 => ("Rowan".to_owned(), "microsoft"),
                8 => ("Kian".to_owned(), "elyby"),
                9 => ("Ash".to_owned(), "microsoft"),
                10 => ("Sage".to_owned(), "elyby"),
                11 => ("Frost".to_owned(), "microsoft"),
                _ => (
                    format!("Player {index}"),
                    if index % 2 == 0 {
                        "microsoft"
                    } else {
                        "offline"
                    },
                ),
            };
            list.push(json!({"id":format!("fixture-{index}"), "name":name, "type":kind, "uuid":format!("fixture-{index}")}));
        }
    }
    Some(ScreenshotFixture {
        model: AccountsModel::from_value(
            &json!({"accounts":list,"active":if others > 0 {Some("active")} else {None},"token_store":"keychain","token_unsaved":""}),
        ),
        first_visible: if matches!(
            state,
            "20_players"
                | "24-accounts-20-players"
                | "windows_24_accounts_20_players"
                | "linux_24_accounts_20_players"
        ) {
            8
        } else {
            1
        },
        ..ScreenshotFixture::default()
    })
}

pub fn load<T, F>(bridge: &Bridge, weak: slint::Weak<T>, apply: F)
where
    T: slint::ComponentHandle + 'static,
    F: FnOnce(T, Result<AccountsModel, String>) + Send + 'static,
{
    bridge.spawn("list_accounts", vec![], move |result| {
        let result = result
            .map(|value| AccountsModel::from_value(&value))
            .map_err(|error| error.message);
        vx_ui_core::upgrade_in_event_loop(weak, move |ui| apply(ui, result));
    });
}

/// Send an account mutation on a worker; callers update the model only after success.
pub fn action(
    bridge: &Bridge,
    method: &'static str,
    args: Vec<Value>,
    done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn(method, args, done);
}

/// Decodes the account's skin (the base64 PNG from `get_account_skin`) into the whole front-view figure the carousel
/// shows. The buffer is Send; Slint::Image itself must be constructed on the UI thread. Ok(None) for a picture that is
/// not a skin, so that account keeps its initial.
pub fn decode_figure(
    data: &str,
) -> Result<Option<slint::SharedPixelBuffer<slint::Rgba8Pixel>>, String> {
    const MAX_ENCODED: usize = 4 * 1024 * 1024;
    let encoded = STANDARD
        .decode(data)
        .map_err(|_| "Invalid account skin encoding".to_owned())?;
    if encoded.len() > MAX_ENCODED {
        return Err("Account skin is too large".into());
    }
    let texture = vx_ui_skin::Texture::decode_png(&encoded)
        .map_err(|_| "Could not read account skin".to_owned())?;
    Ok(vx_ui_skin::head::body_pixels(&texture))
}

/// Fetch and decode the account head texture on a bridge worker; offline/missing textures use the initials fallback.
pub fn load_avatar<T, F>(bridge: &Bridge, weak: slint::Weak<T>, id: String, apply: F)
where
    T: slint::ComponentHandle + 'static,
    F: FnOnce(T, String, Result<Option<slint::Image>, String>) + Send + 'static,
{
    bridge.spawn("get_account_skin", vec![json!(id)], move |result| {
        let avatar = match result {
            Ok(value) => value
                .get("data")
                .and_then(Value::as_str)
                .map_or(Ok(None), decode_figure),
            Err(error) => Err(error.message),
        };
        let id = id.clone();
        vx_ui_core::upgrade_in_event_loop(weak, move |ui| {
            let avatar = avatar.map(|buffer| buffer.map(slint::Image::from_rgba8));
            apply(ui, id, avatar);
        });
    });
}

/// Offline names follow the Minecraft rule: 3 to 16 ASCII letters, digits or underscores.
pub fn valid_offline_name(name: &str) -> bool {
    (3..=16).contains(&name.chars().count())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

pub fn add_offline(name: &str) -> (&'static str, Vec<Value>) {
    ("add_offline_account", vec![json!(name.trim())])
}
pub fn set_active(id: &str) -> (&'static str, Vec<Value>) {
    ("set_active_account", vec![json!(id)])
}
pub fn remove_account(id: &str) -> (&'static str, Vec<Value>) {
    ("remove_account", vec![json!(id)])
}
pub fn sign_out(id: &str) -> (&'static str, Vec<Value>) {
    ("sign_out_account", vec![json!(id)])
}
pub fn sign_in_elyby(
    username: &str,
    password: &str,
    code: Option<&str>,
    account_id: Option<&str>,
) -> (&'static str, Vec<Value>) {
    (
        "sign_in_elyby",
        vec![
            json!(username),
            json!(password),
            code.map_or(Value::Null, |v| json!(v)),
            account_id.map_or(Value::Null, |v| json!(v)),
        ],
    )
}
pub fn start_microsoft_login(account_id: Option<&str>) -> (&'static str, Vec<Value>) {
    (
        "start_microsoft_login",
        vec![account_id.map_or(Value::Null, |v| json!(v))],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parser_preserves_order_and_identifies_provider() {
        let model = AccountsModel::from_value(&json!({
            "accounts":[{"id":"a","name":"Pablo","type":"microsoft"},{"id":"b","name":"Mika","type":"elyby"},{"id":"c","name":"Local","type":"offline"}],
            "active":"a","token_store":"keychain","token_unsaved":"refused"
        }));
        assert_eq!(
            model
                .accounts
                .iter()
                .map(|a| a.id.as_str())
                .collect::<Vec<_>>(),
            ["a", "b", "c"]
        );
        assert_eq!(model.active().unwrap().name, "Pablo");
        assert_eq!(model.accounts[1].kind.label(), "Ely.by");
        assert_eq!(model.accounts[2].kind.label(), "Offline");
        assert!(model.token_unsaved);
        assert_eq!(model.token_store, "keychain");
    }

    #[test]
    fn token_state_is_parsed_from_backend_strings() {
        let parse = |store: &str, unsaved: &str| {
            AccountsModel::from_value(
                &json!({"accounts":[], "token_store":store, "token_unsaved":unsaved}),
            )
        };
        assert!(!parse("keychain", "").token_unsaved, "all saved");
        assert!(
            parse("keychain", "refused").token_unsaved,
            "refused counts as unsaved"
        );
        assert!(
            parse("keychain", "full").token_unsaved,
            "full counts as unsaved"
        );
        assert_eq!(parse("memory", "").token_store, "memory");
        assert_eq!(parse("keychain", "").token_warning(), "");
        assert!(parse("memory", "")
            .token_warning()
            .starts_with("No system keychain found"));
        assert!(parse("keychain", "refused")
            .token_warning()
            .starts_with("The system keychain refused"));
    }

    #[test]
    fn scroll_range_is_clamped_and_empty_safe() {
        let model = screenshot_fixture("20_players").unwrap();
        assert_eq!(
            model.model.visible_range(model.first_visible, 4),
            (8, 11, 19)
        );
        assert_eq!(model.model.visible_range(100, 4), (19, 19, 19));
        assert_eq!(AccountsModel::default().visible_range(1, 4), (0, 0, 0));
    }

    #[test]
    fn screenshot_states_have_expected_counts() {
        assert_eq!(
            screenshot_fixture("3_players")
                .unwrap()
                .model
                .accounts
                .len(),
            3
        );
        assert_eq!(
            screenshot_fixture("20_players")
                .unwrap()
                .model
                .other_count(),
            19
        );
        assert_eq!(screenshot_fixture("empty").unwrap().model.accounts.len(), 0);
        assert!(screenshot_fixture("loading").unwrap().loading);
        assert!(screenshot_fixture("error")
            .unwrap()
            .message
            .contains("Could not load"));
        for state in [
            "windows_23_accounts_3_players",
            "linux_23_accounts_3_players",
            "windows_24_accounts_20_players",
            "linux_24_accounts_20_players",
        ] {
            assert!(screenshot_fixture(state).is_some());
        }
        assert!(screenshot_fixture("typo").is_none());
    }

    #[test]
    fn calls_match_bridge_argument_order() {
        assert_eq!(
            sign_in_elyby("user", "secret", Some("123456"), None).1,
            vec![json!("user"), json!("secret"), json!("123456"), Value::Null]
        );
        assert_eq!(add_offline(" Pablo ").1, vec![json!("Pablo")]);
    }

    #[test]
    fn change_skin_only_for_active_offline_profile() {
        assert!(AccountKind::Offline.can_change_skin());
        assert!(!AccountKind::Microsoft.can_change_skin());
        assert!(!AccountKind::Elyby.can_change_skin());
        let model = |active: &str| {
            AccountsModel::from_value(&json!({
                "accounts":[{"id":"ms","name":"Pablo","type":"microsoft"},{"id":"ely","name":"Mika","type":"elyby"},{"id":"off","name":"Local","type":"offline"}],
                "active":active
            }))
        };
        assert!(!model("ms").active_can_change_skin());
        assert!(!model("ely").active_can_change_skin());
        assert!(model("off").active_can_change_skin());
        assert!(!model("missing").active_can_change_skin());
        assert!(!AccountsModel::default().active_can_change_skin());
    }

    #[test]
    fn selection_follows_the_account_or_the_add_slot() {
        let accounts: Vec<Account> = ["a", "b", "c"]
            .iter()
            .map(|id| Account {
                id: (*id).into(),
                ..Account::default()
            })
            .collect();
        assert_eq!(selection_index(&Previous::Nothing, &accounts, Some("b")), 1);
        assert_eq!(selection_index(&Previous::Nothing, &accounts, None), 0);
        assert_eq!(
            selection_index(&Previous::Account("c".into()), &accounts, Some("a")),
            2
        );
        assert_eq!(
            selection_index(&Previous::Account("gone".into()), &accounts, Some("b")),
            1
        );
        assert_eq!(selection_index(&Previous::Add, &accounts, Some("a")), 3);
        assert_eq!(selection_index(&Previous::Add, &[], None), 0);
    }

    #[test]
    fn offline_name_rule_matches_minecraft() {
        assert!(valid_offline_name("Steve_2"));
        assert!(valid_offline_name("abc"));
        assert!(valid_offline_name("ABCDEFGHIJKLMNOP"));
        assert!(!valid_offline_name("ab"));
        assert!(!valid_offline_name("ABCDEFGHIJKLMNOPQ"));
        assert!(!valid_offline_name("Steve 2"));
        assert!(!valid_offline_name("Éclair"));
        assert!(!valid_offline_name("a-b-c"));
    }
}
