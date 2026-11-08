"""Ely.by sign-in: the API client, the sessions around it, where the password and tokens go, and what the launcher gets."""
import json
import logging

import pytest

from fakeely import FakeEly
from vortexmc.api import Api
from vortexmc.core.errors import NetworkError, RateLimited, ValidationError
from vortexmc.services.accounts import Accounts
from vortexmc.services.download_hosts import ely_auth_url
from vortexmc.services.ely_sessions import ElySessions
from vortexmc.services.elyby import ElyAuth, ElyAuthError, ElySignInExpired, clean_code
from vortexmc.services.tokenvault import TokenVault

LOGIN = ("steve@example.org", "hunter2")


@pytest.fixture
def ely():
    fake = FakeEly()
    yield fake
    fake.stop()


class Ring:
    """A keychain that is only a dict."""
    def __init__(self):
        self.items = {}

    def get_password(self, service, key):
        return self.items.get((service, key))

    def set_password(self, service, key, value):
        self.items[(service, key)] = value

    def delete_password(self, service, key):
        self.items.pop((service, key), None)


@pytest.fixture
def rig(tmp_path, ely):
    accounts = Accounts(tmp_path / "accounts.json")
    vault = TokenVault(Ring())
    events = []
    sessions = ElySessions(accounts, ElyAuth(ely.base), lambda: vault, lambda: events.append(1) or accounts.list())
    sessions.vault_for_test = vault
    return sessions, accounts, vault, events, tmp_path


def signed_in(rig, ely, code=None):
    sessions, accounts, *_ = rig
    return sessions.sign_in(*LOGIN, code)


# --- the client ---
def test_only_ely_by_gets_a_password():
    assert ely_auth_url("https://authserver.ely.by/auth/authenticate")
    for bad in ("http://authserver.ely.by/auth/authenticate", "https://authserver.ely.by.evil.example/auth", "https://ely.by/auth",
                "https://login.live.com/oauth20_token.srf", "https://user@authserver.ely.by/auth", "https://authserver.ely.by:8443/auth"):
        with pytest.raises(NetworkError):
            ely_auth_url(bad)


def test_a_client_pointed_elsewhere_sends_nothing(ely):
    auth = ElyAuth("https://evil.example")
    with pytest.raises(NetworkError, match="not Ely.by"):
        auth.authenticate(*LOGIN, "c")
    assert ely.requests == []


def test_codes_are_cleaned_and_odd_ones_refused():
    assert clean_code(None) is None and clean_code("") is None
    assert clean_code(" 123 456 ") == "123456"
    for bad in ("12;34", "123", "x" * 17):
        with pytest.raises(ElyAuthError) as e:
            clean_code(bad)
        assert e.value.kind == "bad_totp"


# --- signing in ---
def test_sign_in_saves_the_profile_and_keeps_only_tokens(rig, ely):
    sessions, accounts, vault, events, tmp = rig
    account = signed_in(rig, ely)
    assert account["type"] == "elyby" and account["name"] == "ElySteve" and account["uuid"] == "e" * 32
    assert accounts.active()["id"] == account["id"] and events
    held = vault.get(account["id"])
    assert held["token"].startswith("ELYTOKEN") and held["client_token"]
    everything = (tmp / "accounts.json").read_text()
    assert "hunter2" not in everything and held["token"] not in everything and held["client_token"] not in everything
    assert all("hunter2" not in json.dumps(body) for _m, path, body in ely.requests if path != "/auth/authenticate")


def test_signing_in_again_updates_the_same_row(rig, ely):
    first = signed_in(rig, ely)
    second = signed_in(rig, ely)
    assert first["id"] == second["id"] and len(rig[1].list()["accounts"]) == 1


@pytest.mark.parametrize("login,kind", [(("steve@example.org", "nope"), "bad_credentials"), (("nobody@example.org", "x"), "bad_credentials")])
def test_bad_credentials_save_nothing(rig, ely, login, kind):
    with pytest.raises(ElyAuthError) as e:
        rig[0].sign_in(*login)
    assert e.value.kind == kind and rig[1].list()["accounts"] == [] and ely.tokens == {}


def test_two_factor_asks_then_accepts_the_code(rig, ely):
    ely.users["steve@example.org"]["totp"] = "246810"
    with pytest.raises(ElyAuthError) as e:
        rig[0].sign_in(*LOGIN)
    assert e.value.kind == "two_factor" and rig[1].list()["accounts"] == []
    with pytest.raises(ElyAuthError) as e:
        rig[0].sign_in(*LOGIN, "000000")
    assert e.value.kind == "bad_totp"
    assert rig[0].sign_in(*LOGIN, "246 810")["name"] == "ElySteve"
    sent = [b for _m, p, b in ely.requests if p == "/auth/authenticate"][-1]
    assert sent["password"] == "hunter2:246810"


def test_a_suspended_account_says_so(rig, ely):
    ely.users["steve@example.org"]["suspended"] = True
    with pytest.raises(ElyAuthError) as e:
        rig[0].sign_in(*LOGIN)
    assert e.value.kind == "banned"


def test_outages_and_rate_limits_are_not_refusals(rig, ely):
    ely.status["/auth/authenticate"] = 429
    with pytest.raises(RateLimited):
        rig[0].sign_in(*LOGIN)
    ely.status["/auth/authenticate"] = 503
    with pytest.raises(NetworkError):
        rig[0].sign_in(*LOGIN)
    assert rig[1].list()["accounts"] == []


def test_an_empty_form_is_refused_before_any_request(rig, ely):
    with pytest.raises(ValidationError):
        rig[0].sign_in("  ", "x")
    assert ely.requests == []


def test_sign_in_again_for_another_account_is_refused_and_ended(rig, ely):
    ely.users["other@example.org"] = {"password": "pw", "uuid": "f" * 32, "name": "Other", "totp": None}
    mine = signed_in(rig, ely)
    with pytest.raises(ElyAuthError) as e:
        rig[0].sign_in("other@example.org", "pw", None, mine["id"])
    assert e.value.kind == "other_account"
    assert [a["name"] for a in rig[1].list()["accounts"]] == ["ElySteve"]
    assert len(ely.tokens) == 1      # the stray sign-in was ended on the server again


def test_names_that_would_break_a_command_line_are_refused(rig, ely):
    ely.users["steve@example.org"]["name"] = "Bad\nname"
    with pytest.raises(ElyAuthError) as e:
        rig[0].sign_in(*LOGIN)
    assert e.value.kind == "no_profile" and rig[1].list()["accounts"] == []


# --- keeping the sign-in ---
def test_fresh_leaves_a_valid_token_alone(rig, ely):
    account = signed_in(rig, ely)
    before = rig[2].get(account["id"])["token"]
    assert rig[0].fresh(account["id"])["token"] == before
    assert [p for _m, p, _b in ely.requests].count("/auth/refresh") == 0


def test_fresh_renews_a_rejected_token_and_keeps_the_new_one(rig, ely):
    account = signed_in(rig, ely)
    old = rig[2].get(account["id"])["token"]
    ely.status["/auth/validate"] = 401      # Ely.by stopped accepting it; the refresh still works
    got = rig[0].fresh(account["id"])
    assert got["token"] != old and rig[2].get(account["id"])["token"] == got["token"]
    assert old not in ely.tokens and got["token"] in ely.tokens


def test_a_refused_refresh_marks_the_row_and_an_outage_does_not(rig, ely):
    account = signed_in(rig, ely)
    ely.tokens.clear()
    ely.status["/auth/validate"] = 503
    with pytest.raises(NetworkError):
        rig[0].fresh(account["id"])
    assert not rig[1].get(account["id"]).get("needs_login")
    with pytest.raises(ElySignInExpired):
        rig[0].fresh(account["id"])
    assert rig[1].get(account["id"])["needs_login"] is True


def test_a_rename_on_ely_by_reaches_the_game(rig, ely):
    account = signed_in(rig, ely)
    ely.users["steve@example.org"]["name"] = "ElyRenamed"
    ely.status["/auth/validate"] = 401
    rig[0].fresh(account["id"])
    assert rig[1].get(account["id"])["name"] == "ElyRenamed"


# --- launching ---
def test_game_auth_online_offline_and_expired(rig, ely):
    account = signed_in(rig, ely)
    online = rig[0].game_auth(account)
    assert online["online"] and online["injector"] and online["user_type"] == "mojang" and online["token"].startswith("ELYTOKEN")
    assert online["uuid"] == "e" * 32 and online["name"] == "ElySteve"
    ely.status["/auth/validate"] = 503     # an outage: the game still starts, without the sign-in
    down = rig[0].game_auth(account)
    assert not down["online"] and down["token"] == "0" and not down.get("injector") and down["name"] == "ElySteve"
    ely.tokens.clear()                     # revoked: also starts, and the row asks for a new sign-in
    gone = rig[0].game_auth(account)
    assert not gone["online"] and rig[1].get(account["id"])["needs_login"] is True


# --- leaving ---
def test_sign_out_ends_it_on_ely_by_and_keeps_the_row(rig, ely):
    account = signed_in(rig, ely)
    token = rig[2].get(account["id"])["token"]
    rig[0].sign_out(account["id"])
    assert token not in ely.tokens and rig[2].get(account["id"]) is None
    assert rig[1].get(account["id"])["needs_login"] is True


def test_sign_out_still_works_when_ely_by_cannot_be_reached(rig, ely):
    account = signed_in(rig, ely)
    ely.status["/auth/invalidate"] = 503
    rig[0].sign_out(account["id"])
    assert rig[2].get(account["id"]) is None


def test_remove_forgets_the_tokens_and_the_row(rig, ely):
    account = signed_in(rig, ely)
    rig[0].remove(account["id"])
    assert rig[1].list()["accounts"] == [] and rig[2].get(account["id"]) is None and ely.tokens == {}


# --- through the bridge ---
@pytest.fixture
def api(ctx, ely, monkeypatch):
    monkeypatch.setenv("VORTEX_MS_LOGIN", "1")
    api = Api(ctx)
    api._game.sessions.ely.auth = ElyAuth(ely.base)
    api._game.sessions.vault = TokenVault(Ring())
    monkeypatch.setattr(type(api._game.skins.ely), "refresh", lambda self, account_id: None)   # the skin side has its own tests
    return api


def test_the_bridge_signs_in_and_never_logs_the_password(api, ely, caplog):
    caplog.set_level(logging.DEBUG)
    res = api.sign_in_elyby(*LOGIN)
    assert res["ok"] and [a["type"] for a in res["data"]["accounts"]] == ["elyby"]
    bad = api.sign_in_elyby("steve@example.org", "wrong-password-xyz")
    assert bad["ok"] is False and bad["error"]["details"]["kind"] == "bad_credentials"
    assert "wrong-password-xyz" not in json.dumps(bad) and "wrong-password-xyz" not in caplog.text and "hunter2" not in caplog.text


def test_the_bridge_asks_for_the_code_and_validates_input(api, ely):
    ely.users["steve@example.org"]["totp"] = "135790"
    asked = api.sign_in_elyby(*LOGIN)
    assert asked["error"]["details"]["kind"] == "two_factor"
    assert api.sign_in_elyby(*LOGIN, "135790")["ok"]
    assert api.sign_in_elyby("", "x")["ok"] is False and api.sign_in_elyby(5, "x")["ok"] is False


def test_removing_and_signing_out_go_through_the_bridge(api, ely):
    view = api.sign_in_elyby(*LOGIN)["data"]
    aid = view["accounts"][0]["id"]
    out = api.sign_out_account(aid)
    assert out["ok"] and out["data"]["accounts"][0]["needs_login"] is True
    assert api.remove_account(aid)["data"]["accounts"] == []
