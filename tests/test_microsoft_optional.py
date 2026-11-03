"""Until M13 sign-in works but a missing or failed one never stops anything."""
from fakemsa import FakeMsa  # noqa: F401
from test_microsoft import api, expire, msa, signed_in  # noqa: F401
from vortexmc.api import Api


def test_no_account_is_needed_while_the_gate_is_off(api):
    assert api.app_info()["data"]["features"]["owner_gate"] is False
    assert api.horizon_status()["data"]["owner"] is True
    api._ctx.tasks.start = lambda *a, **k: type("T", (), {"to_dict": lambda s: {"id": "t"}})()
    assert api.horizon_install()["ok"] and api.horizon_prepare()["ok"]
    assert api._game.sessions.owner_launch() == (None, None)
    api.add_offline_account("Steve")
    made = api.create_instance({"type": "horizon"})["data"]
    assert api.launch_instance(made["id"])["error"]["code"] == "horizon_setup"  # past the gate


def test_sign_in_works_with_the_gate_off(api, msa):
    account = signed_in(api)
    owner, session = api._game.sessions.owner_launch()
    assert owner["id"] == account["id"] and session["access_token"] == "MCTOKEN1"


def test_missing_client_id_is_still_only_a_message(ctx):
    assert Api(ctx).start_microsoft_login()["error"]["code"] == "not_configured"


def test_non_owner_is_not_blocked(api, msa):
    signed_in(api)
    msa.owned = False
    assert api._game.sessions.owner_launch() == (None, None)


def test_dead_sign_in_never_blocks_a_launch(api, msa):
    account = signed_in(api)
    expire(api, account)
    msa.refresh_error = "invalid_grant"
    s = api._game.sessions
    assert s.owner_launch()[1] is None  # no session: the game starts unauthenticated
    account = api.list_accounts()["data"]["accounts"][0]
    assert account["needs_login"] is True
    auth = s.game_auth(account)
    assert auth["online"] is False and auth["token"] == "0" and auth["name"] == "Notch2"
    made = api._game.instances.create("x", "1.21")
    assert api.launch_instance(made["id"])["ok"] is True
    api.stop_instance(made["id"])


def test_offline_profile_ignores_a_signed_in_account(api, msa):
    signed_in(api)
    data = api.add_offline_account("Steve")["data"]
    steve = next(a for a in data["accounts"] if a["name"] == "Steve")
    api.set_active_account(steve["id"])
    before = len(msa.requests)
    assert api._game.sessions.owner_launch() == (None, None) and len(msa.requests) == before
