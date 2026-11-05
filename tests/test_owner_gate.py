"""M20: the Horizon owner gate: owner, non-owner, offline, expired, revoked. Real HTTP against tests/fakemsa."""
import time

import pytest

from fakemsa import FakeMsa
from vortexmc.api import Api
from vortexmc.services.msa import MicrosoftAuth
from vortexmc.services.sessions import OwnerRequired
from vortexmc.services.skins import Skins
from vortexmc.services.tokenvault import TokenVault


class Ring:
    priority = 5

    def __init__(self):
        self.items, self.locked, self.no_write, self.no_delete = {}, False, False, False

    def get_password(self, service, key):
        if self.locked:
            raise OSError("locked")
        return self.items.get(key)

    def set_password(self, service, key, value):
        if self.no_write or self.locked:
            raise OSError("refused")
        self.items[key] = value

    def delete_password(self, service, key):
        if self.no_delete:
            raise OSError("refused")
        del self.items[key]


@pytest.fixture(autouse=True)
def login_on(monkeypatch):
    monkeypatch.setenv("VORTEX_MS_LOGIN", "1")
    monkeypatch.setenv("VORTEX_OWNER_GATE", "1")
    monkeypatch.setenv("VORTEX_MS_CLIENT_ID", "client")
    monkeypatch.setenv("VORTEX_MS_REDIRECT_URI", "https://login.microsoftonline.com/common/oauth2/nativeclient")
    monkeypatch.setenv("VORTEX_MS_SCOPE", "XboxLive.signin offline_access")


@pytest.fixture
def msa():
    fake = FakeMsa()
    yield fake
    fake.stop()


@pytest.fixture
def ring():
    return Ring()


@pytest.fixture
def api(ctx, msa, ring):
    a = Api(ctx)
    s = a._game.sessions
    s.vault = TokenVault(ring)
    s.auth = MicrosoftAuth(ctx.secrets.microsoft, msa.endpoints)
    s.auth.min_interval, s.auth.tick = 0.01, 0.01
    a._game.skins = Skins(s, ctx.paths.root / "skins", hosts=("127.0.0.1",))
    return a


def run_login(api, ctx, target=None):
    seen = []
    off = ctx.bus.subscribe(lambda name, data: seen.append(data) if name == "login" else None)
    res = api.start_microsoft_login(target) if target else api.start_microsoft_login()
    assert res["ok"], res
    for _ in range(400):
        if api._ctx.tasks.get(res["data"]["task_id"]).finished:
            break
        time.sleep(0.02)
    if callable(off):
        off()
    return seen[-1]


def second_profile(msa, name="Other", uuid="b" * 32):
    original = msa.profile
    msa.profile = lambda: {**original(), "id": uuid, "name": name}
    msa.polls = []


# --- owner gate: owner, non-owner, offline, expired, revoked ------------------------------------------------------
def signed(api, ctx, msa):
    msa.polls = []
    assert run_login(api, ctx)["state"] == "done"
    return api.list_accounts()["data"]["accounts"][0]


def test_refused_token_is_renewed_once_for_the_gate(api, ctx, msa):
    account = signed(api, ctx, msa)
    msa.revoked.add("MCTOKEN1")
    passed = api._game.sessions.owner_launch(account["id"])
    assert passed.session["access_token"] == "MCTOKEN2" and msa.refreshes == 1


def test_revoked_sign_in_plays_offline_on_the_last_answer_and_asks_to_sign_in(api, ctx, msa):
    account = signed(api, ctx, msa)
    s = api._game.sessions
    s.vault.put(account["id"], {**s.vault.get(account["id"]), "expires_at": 0})
    msa.refresh_error = "invalid_grant"
    passed = s.owner_launch(account["id"])
    assert passed.owner["id"] == account["id"] and passed.session is None and "expired" in passed.offline
    assert api.list_accounts()["data"]["accounts"][0]["needs_login"] is True


def test_signed_out_owner_no_longer_passes(api, ctx, msa):
    account = signed(api, ctx, msa)
    api.sign_out_account(account["id"])
    with pytest.raises(OwnerRequired):
        api._game.sessions.owner_launch(account["id"])
    assert api.horizon_status()["data"]["owner"] is False


def test_offline_name_plays_behind_the_owner_without_its_session(api, ctx, msa):
    signed(api, ctx, msa)
    api.add_offline_account("Steve")
    offline = next(a for a in api.list_accounts()["data"]["accounts"] if a["type"] == "offline")
    passed = api._game.sessions.owner_launch(offline["id"])
    assert passed.owner is not None and passed.session is None and passed.offline == ""


def test_selected_non_owner_plays_offline_and_never_borrows_a_session(api, ctx, msa):
    owner = signed(api, ctx, msa)
    second_profile(msa)
    msa.owned = False
    run_login(api, ctx)
    other = next(a for a in api.list_accounts()["data"]["accounts"] if a["id"] != owner["id"])
    msa.owned = True
    original = api._game.sessions.auth.owns_game
    api._game.sessions.auth.owns_game = lambda token: token == "MCTOKEN1" and original(token)
    msa.profile = lambda: {"id": owner["uuid"], "name": owner["name"], "skins": [], "capes": []}
    passed = api._game.sessions.owner_launch(other["id"])
    assert passed.owner["id"] == owner["id"] and passed.session is None and "does not own" in passed.offline


def test_a_token_for_another_profile_is_refused(api, ctx, msa):
    account = signed(api, ctx, msa)
    second_profile(msa)
    with pytest.raises(OwnerRequired):
        api._game.sessions.vault.put(account["id"], {**api._game.sessions.vault.get(account["id"]), "owns": False})
        api._game.sessions.owner_launch(account["id"])
    assert api.list_accounts()["data"]["accounts"][0]["needs_login"] is True


def test_due_tokens_renew_quietly_and_fresh_ones_are_left_alone(api, ctx, msa):
    account = signed(api, ctx, msa)
    s = api._game.sessions
    s.renew_due()
    assert msa.refreshes == 0
    s.vault.put(account["id"], {**s.vault.get(account["id"]), "expires_at": time.time() + 600})
    s.renew_due()
    assert msa.refreshes == 1
    msa.refresh_error = "invalid_grant"
    s.vault.put(account["id"], {**s.vault.get(account["id"]), "expires_at": 0})
    s.renew_due()
    assert api.list_accounts()["data"]["accounts"][0]["needs_login"] is True


# --- the lock wall switched off: sign-in works, nothing is refused ------------------------------------------------
@pytest.fixture
def no_wall(monkeypatch):
    monkeypatch.delenv("VORTEX_OWNER_GATE")


def test_no_account_locks_nothing(api, no_wall):
    assert api.horizon_status()["data"]["owner"] is True
    assert api.app_info()["data"]["features"]["owner_gate"] is False
    api._ctx.tasks.start = lambda *a, **k: type("T", (), {"to_dict": lambda s: {"id": "t"}})()
    assert api.horizon_install()["ok"] and api.horizon_prepare()["ok"]
    assert api._game.sessions.owner_launch() == (None, None, "")


def test_failed_login_locks_nothing(api, ctx, msa, no_wall):
    msa.polls = ["authorization_declined"]
    assert run_login(api, ctx)["state"] == "error"
    assert api.horizon_status()["data"]["owner"] is True


def test_non_owner_and_signed_out_play_offline(api, ctx, msa, no_wall):
    account = signed(api, ctx, msa)
    msa.owned = False
    passed = api._game.sessions.owner_launch(account["id"])
    assert passed.owner is None and passed.session is None and "does not own" in passed.offline
    api.sign_out_account(account["id"])
    assert api._game.sessions.owner_launch(account["id"]).session is None


def test_owner_still_gets_a_session(api, ctx, msa, no_wall):
    account = signed(api, ctx, msa)
    assert api._game.sessions.owner_launch(account["id"]).session["access_token"] == "MCTOKEN1"


def test_expired_sign_in_starts_java_offline(api, ctx, msa, no_wall):
    account = signed(api, ctx, msa)
    s = api._game.sessions
    s.vault.put(account["id"], {**s.vault.get(account["id"]), "expires_at": 0})
    msa.refresh_error = "invalid_grant"
    assert s.game_auth(account)["online"] is False
    made = api._game.instances.create("x", "1.21")
    res = api.launch_instance(made["id"])
    assert res["ok"] or res["error"]["code"] != "sign_in_expired"
