//! What an `accounts` event shows of the active account. Home and the Skin page compare each event with the one
//! before it, so a switch, a rename or a new skin reloads only what it changes.
use serde_json::Value;

/// The active account as an `accounts` event shows it: its id, its name and its skin (the stored skin link and
/// arms, which change with the picture).
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    pub active: Option<String>,
    pub name: Option<String>,
    pub skin: Option<String>,
}

pub fn seen_of(data: &Value) -> Seen {
    let active = data["active"]
        .as_str()
        .filter(|id| !id.is_empty())
        .map(str::to_owned);
    let row = data["accounts"]
        .as_array()
        .and_then(|rows| rows.iter().find(|r| r["id"].as_str() == active.as_deref()));
    Seen {
        name: row.and_then(|r| r["name"].as_str()).map(str::to_owned),
        skin: row.map(|r| {
            format!(
                "{}|{}",
                r["skin_url"].as_str().unwrap_or_default(),
                r["variant"].as_str().unwrap_or_default()
            )
        }),
        active,
    }
}

/// What an `accounts` event changes on the page.
#[derive(Debug, PartialEq)]
pub enum Change {
    Nothing,
    /// The active account or its name changed (or the first event): reload the page.
    Reload,
    /// Only the active account's skin changed: redraw the figure of this account.
    Figure(String),
}

/// Compares an event with the one before it. The first event counts as a change.
pub fn classify(last: Option<&Seen>, now: &Seen) -> Change {
    match last {
        None => Change::Reload,
        Some(last) if last.active != now.active || last.name != now.name => Change::Reload,
        Some(last) if last.skin != now.skin => match &now.active {
            Some(id) => Change::Figure(id.clone()),
            None => Change::Nothing,
        },
        Some(_) => Change::Nothing,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn event(active: &str, name: &str, skin: &str) -> Value {
        json!({
            "active": active,
            "accounts": [{"id": active, "name": name, "skin_url": skin, "variant": "classic"}],
        })
    }

    #[test]
    fn the_first_accounts_event_counts_as_a_change() {
        let now = seen_of(&event("a", "Pablo", "local:1"));
        assert_eq!(classify(None, &now), Change::Reload);
    }

    #[test]
    fn a_switch_or_a_rename_reloads_the_page() {
        let before = seen_of(&event("a", "Pablo", "local:1"));
        let other = seen_of(&event("b", "Mika", "local:1"));
        assert_eq!(classify(Some(&before), &other), Change::Reload);
        let renamed = seen_of(&event("a", "Pablo2", "local:1"));
        assert_eq!(classify(Some(&before), &renamed), Change::Reload);
    }

    #[test]
    fn a_new_skin_on_the_same_account_redraws_only_the_figure() {
        let before = seen_of(&event("a", "Pablo", "local:1"));
        let skinned = seen_of(&event("a", "Pablo", "local:2"));
        assert_eq!(
            classify(Some(&before), &skinned),
            Change::Figure("a".into())
        );
    }

    #[test]
    fn a_token_refresh_changes_nothing() {
        let before = seen_of(&event("a", "Pablo", "local:1"));
        let again = seen_of(&event("a", "Pablo", "local:1"));
        assert_eq!(classify(Some(&before), &again), Change::Nothing);
    }
}
