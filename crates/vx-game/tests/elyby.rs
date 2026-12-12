//! test_elyby.py: the API client, the sessions around it, where the password and tokens go, and what the
//! launcher gets. Against fakeely.py.

use serde_json::{json, Value};
use vx_game::accounts::elyby::{clean_code, ElyAuth};

const LOGIN: (&str, &str) = ("steve@example.org", "hunter2");

#[test]
fn only_ely_by_gets_a_password() {
    use vx_net::hosts::ely_auth_url;
    assert!(ely_auth_url("https://authserver.ely.by/auth/authenticate").is_ok());
    for bad in [
        "http://authserver.ely.by/auth/authenticate",
        "https://authserver.ely.by.evil.example/auth",
        "https://ely.by/auth",
        "https://login.live.com/oauth20_token.srf",
        "https://user@authserver.ely.by/auth",
        "https://authserver.ely.by:8443/auth",
    ] {
        assert_eq!(ely_auth_url(bad).unwrap_err().code, "network", "{bad}");
    }
}

#[test]
fn a_client_pointed_elsewhere_sends_nothing() {
    let auth = ElyAuth {
        base: "https://evil.example".into(),
    };
    let e = auth.authenticate(LOGIN.0, LOGIN.1, "c", None).unwrap_err();
    assert_eq!(e.code, "network");
    assert!(e.message.contains("not Ely.by"), "{}", e.message);
}

#[test]
fn codes_are_cleaned_and_odd_ones_refused() {
    assert_eq!(clean_code(&Value::Null).unwrap(), None);
    assert_eq!(clean_code(&json!("")).unwrap(), None);
    assert_eq!(
        clean_code(&json!(" 123 456 ")).unwrap().as_deref(),
        Some("123456")
    );
    for bad in ["12;34", "123", &"x".repeat(17)] {
        assert_eq!(
            clean_code(&json!(bad)).unwrap_err().details["kind"],
            "bad_totp"
        );
    }
}

