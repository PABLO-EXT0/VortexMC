"""M20: error states, sign-out, targeted sign-in, keychain-only tokens, owner gate cases. Real HTTP against tests/fakemsa."""
import json
import time

import pytest

from fakemsa import FakeMsa
from vortexmc.api import Api
from vortexmc.core.errors import NetworkError
from vortexmc.services import download_hosts
from vortexmc.core.secrets import MsApp
from vortexmc.services.msa import Endpoints, MicrosoftAuth
from vortexmc.services.skins import Skins
from vortexmc.services.tokenvault import TokenVault, VaultError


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


# --- every error state has a kind the dialog can show -------------------------------------------------------------
@pytest.mark.parametrize("change, kind", [
    (lambda m: setattr(m, "polls", ["authorization_declined"]), "denied"),
    (lambda m: setattr(m, "polls", ["expired_token"]), "code_expired"),
    (lambda m: setattr(m, "xerr", 2148916233), "no_xbox"),
    (lambda m: setattr(m, "xerr", 2148916235), "region"),
    (lambda m: setattr(m, "xerr", 2148916238), "child"),
    (lambda m: setattr(m, "xerr", 2148916227), "banned"),
    (lambda m: setattr(m, "app_approved", False), "not_approved"),
    (lambda m: (setattr(m, "owned", False), setattr(m, "has_profile", False)), "no_license"),
    (lambda m: setattr(m, "has_profile", False), "no_profile"),
    (lambda m: m.status.update({"/xbl": 429}), "rate_limited"),
    (lambda m: m.status.update({"/mc/entitlements/mcstore": 503}), "offline"),
])
def test_failures_name_their_state_and_save_nothing(api, ctx, msa, change, kind):
    change(msa)
    msa.polls = msa.polls if msa.polls != ["authorization_pending"] else []
    last = run_login(api, ctx)
    assert (last["state"], last["kind"]) == ("error", kind), last
    assert api.list_accounts()["data"]["accounts"] == []


def test_no_network_at_the_start_is_an_ordinary_error(ctx, msa, api):
    msa.stop()
    error = api.start_microsoft_login()["error"]
    assert error["code"] == "network"
    msa.httpd = type("Stopped", (), {"shutdown": lambda s: None, "server_close": lambda s: None})()


def test_rate_limited_poll_keeps_waiting(api, ctx, msa):
    msa.polls = []
    msa.status["/ms/token"] = 429
    api._game.sessions.auth.min_interval = 0.01
    msa_slow = api._game.sessions.auth._wait
    api._game.sessions.auth._wait = lambda s, t: msa_slow(0.01, t)
    assert run_login(api, ctx)["state"] == "done"


def test_a_lost_connection_is_reported_and_the_wait_goes_on(api, ctx, msa):
    calls = {"n": 0}
    real = api._game.sessions.auth.call

    def flaky(method, url, **kw):
        if url.endswith("/token") and not calls["n"]:
            calls["n"] += 1
            raise NetworkError("gone")
        return real(method, url, **kw)
    api._game.sessions.auth.call = flaky
    msa.polls = []
    seen = []
    ctx.bus.subscribe(lambda name, data: seen.append(data.get("state")) if name == "login" else None)
    run_login(api, ctx)
    assert seen[0] == "retrying" and seen[-1] == "done"


def test_a_non_owner_with_a_profile_is_saved_but_not_an_owner(api, ctx, msa):
    msa.owned, msa.polls = False, []
    last = run_login(api, ctx)
    assert last["state"] == "done" and last["owner"] is False
    assert api.list_accounts()["data"]["accounts"][0]["owner"] is False


def test_untrusted_device_answer_is_not_believed(api, msa):
    original = msa.route

    def evil(h, body):
        if h.path == "/ms/devicecode":
            return h.reply(200, {"device_code": "D", "user_code": "ABCD-1234", "verification_uri": "https://evil.example/link",
                                 "expires_in": 10 ** 9, "interval": 10 ** 9})
        return original(h, body)
    msa.route = evil
    device = api._game.sessions.auth.device_code()
    assert device["verification_uri"] == "https://www.microsoft.com/link"
    assert device["expires_in"] == 1800 and device["interval"] == 60
    msa.route = lambda h, body: h.reply(200, {"device_code": "D", "user_code": "<img src=x>"})
    with pytest.raises(Exception):
        api._game.sessions.auth.device_code()


# --- minecraft token ----------------------------------------------------------------------------------------------
def test_launcher_login_is_tried_first_with_login_with_xbox_as_fallback(api, ctx, msa):
    msa.polls = []
    run_login(api, ctx)
    paths = [p for _, p, _ in msa.requests]
    assert "/mc/launcher/login" in paths and "/mc/authentication/login_with_xbox" not in paths
    msa.requests.clear()
    msa.launcher_login = False
    account = api.list_accounts()["data"]["accounts"][0]
    assert api._game.sessions.fresh(account["id"], force=True)["token"].startswith("MCTOKEN")
    assert "/mc/authentication/login_with_xbox" in [p for _, p, _ in msa.requests]


# --- multi-account, sign-out --------------------------------------------------------------------------------------
def test_two_accounts_and_sign_out_clears_the_keychain(api, ctx, msa, ring):
    msa.polls = []
    run_login(api, ctx)
    second_profile(msa)
    run_login(api, ctx)
    view = api.list_accounts()["data"]
    assert len(view["accounts"]) == 2 and view["active"] == view["accounts"][1]["id"]
    first, second = view["accounts"]
    assert any(k.startswith(first["id"]) for k in ring.items)
    after = api.sign_out_account(first["id"])["data"]
    assert not any(k.startswith(first["id"]) for k in ring.items)
    assert any(k.startswith(second["id"]) for k in ring.items)
    row = next(a for a in after["accounts"] if a["id"] == first["id"])
    assert row["needs_login"] is True and row["owner"] is False
    assert api._game.sessions.has_owner() is True          # the other one
    api.remove_account(second["id"])
    assert not ring.items


def test_sign_out_that_the_keychain_refuses_says_so(api, ctx, msa, ring):
    msa.polls = []
    run_login(api, ctx)
    account = api.list_accounts()["data"]["accounts"][0]
    ring.no_delete = True
    assert api.sign_out_account(account["id"])["error"]["code"] == "keychain"
    assert api.remove_account(account["id"])["error"]["code"] == "keychain"
    assert len(api.list_accounts()["data"]["accounts"]) == 1


def test_sign_in_again_is_for_that_account_only(api, ctx, msa):
    msa.polls = []
    run_login(api, ctx)
    account = api.list_accounts()["data"]["accounts"][0]
    api.add_offline_account("Steve")
    offline = next(a for a in api.list_accounts()["data"]["accounts"] if a["type"] == "offline")
    api.set_active_account(offline["id"])
    api.sign_out_account(account["id"])
    second_profile(msa)
    last = run_login(api, ctx, account["id"])
    assert last["kind"] == "other_account"
    view = api.list_accounts()["data"]
    assert len(view["accounts"]) == 2 and api._game.sessions.vault.get(account["id"]) is None
    msa.profile = lambda: {"id": account["uuid"], "name": "Notch2", "skins": [], "capes": []}
    assert run_login(api, ctx, account["id"])["state"] == "done"
    view = api.list_accounts()["data"]
    assert view["active"] == offline["id"]                 # who plays did not change
    assert next(a for a in view["accounts"] if a["id"] == account["id"])["needs_login"] is False


# --- tokens: keychain only ----------------------------------------------------------------------------------------
def test_no_keychain_keeps_the_sign_in_in_memory_only(tmp_path, monkeypatch):
    vault = TokenVault()
    assert vault.kind == "memory"
    assert vault.put("a", {"refresh_token": "x"}) is False
    assert vault.get("a") == {"refresh_token": "x"}
    assert TokenVault().get("a") is None
    assert not list(tmp_path.iterdir())


def test_a_refused_write_stays_in_memory_and_is_reported(ring):
    vault = TokenVault(ring)
    ring.no_write = True
    assert vault.put("a", {"refresh_token": "x"}) is False
    assert vault.get("a") == {"refresh_token": "x"} and vault.unsaved == "refused"
    ring.no_write = False
    assert vault.put("a", {"refresh_token": "y"}) is True
    assert vault.unsaved == "" and TokenVault(ring).get("a") == {"refresh_token": "y"}


def test_write_cut_short_leaves_the_old_token_readable(ring):
    vault = TokenVault(ring, chunk=2)
    vault.put("a", {"refresh_token": "old"})
    real = ring.set_password
    ring.set_password = lambda s, k, v: (_ for _ in ()).throw(OSError()) if k.endswith(".n") else real(s, k, v)
    vault.put("a", {"refresh_token": "new"})
    assert TokenVault(ring, chunk=2).get("a") == {"refresh_token": "old"}


def test_locked_keychain_is_not_signed_out(api, ctx, msa, ring):
    msa.polls = []
    run_login(api, ctx)
    account = api.list_accounts()["data"]["accounts"][0]
    ring.locked = True
    s = api._game.sessions
    with pytest.raises(VaultError):
        s.fresh(account["id"])
    assert api.list_accounts()["data"]["accounts"][0]["needs_login"] is False
    assert s.game_auth(account)["online"] is False
    assert s.horizon_open() is False
    ring.locked = False
    assert s.game_auth(account)["online"] is True


def test_a_token_file_from_an_older_build_moves_in_and_goes(tmp_path, ring):
    path = tmp_path / "tokens.json"
    path.write_text(json.dumps({"a": {"refresh_token": "x"}}))
    vault = TokenVault(ring)
    assert vault.adopt_file(path) == 1
    assert not path.exists() and vault.get("a") == {"refresh_token": "x"}


def test_no_file_holds_a_token(api, ctx, msa):
    msa.polls = []
    run_login(api, ctx)
    for path in ctx.paths.root.rglob("*"):
        if path.is_file():
            raw = path.read_bytes()
            assert b"MCTOKEN" not in raw and b"RT1" not in raw, path


def test_nothing_secret_reaches_the_log_even_at_debug(api, ctx, msa, caplog):
    import logging
    msa.polls = []
    with caplog.at_level(logging.DEBUG):
        run_login(api, ctx)
        account = api.list_accounts()["data"]["accounts"][0]
        api._game.sessions.fresh(account["id"], force=True)
    for secret in ("MCTOKEN", "RT1", "MS1", "DEV"):
        assert secret not in caplog.text


# --- hosts --------------------------------------------------------------------------------------------------------
@pytest.mark.parametrize("url", ["https://login.microsoftonline.com.evil.io/x", "http://api.minecraftservices.com/x",
                                 "https://evil.io/x", "https://api.minecraftservices.com:8443/x",
                                 "https://u:p@api.minecraftservices.com/x", "https://textures.minecraft.net/x"])
def test_tokens_go_to_the_four_hosts_only(url, monkeypatch):
    monkeypatch.setattr(download_hosts, "ALLOW_LOOPBACK_FOR_TESTS", False)
    with pytest.raises(NetworkError):
        download_hosts.auth_url(url)


def test_the_real_endpoints_pass(monkeypatch):
    monkeypatch.setattr(download_hosts, "ALLOW_LOOPBACK_FOR_TESTS", False)
    ep = Endpoints()
    for url in (ep.microsoft, ep.xbox, ep.xsts, ep.minecraft):
        assert download_hosts.auth_url(url) == url


def test_a_foreign_endpoint_is_refused_before_anything_is_sent(monkeypatch):
    monkeypatch.setattr(download_hosts, "ALLOW_LOOPBACK_FOR_TESTS", False)
    sent = []
    monkeypatch.setattr("vortexmc.services.msa.api_call", lambda *a, **k: sent.append(a))
    auth = MicrosoftAuth(lambda: MsApp("c", "https://localhost/cb", "XboxLive.signin offline_access"), Endpoints(microsoft="https://evil.io/oauth2"))
    with pytest.raises(NetworkError):
        auth.refresh("REFRESH")
    assert not sent


# --- the switch ---------------------------------------------------------------------------------------------------
def test_defaults_sign_in_on_and_the_lock_wall_off(monkeypatch, ctx):
    from vortexmc.core.config import microsoft_login_enabled, owner_gate_enabled
    monkeypatch.delenv("VORTEX_MS_LOGIN")
    monkeypatch.delenv("VORTEX_OWNER_GATE")
    assert microsoft_login_enabled() is True and owner_gate_enabled() is False


def test_built_in_client_id_is_empty_in_the_tree():
    from vortexmc import release_info
    assert release_info.MS_CLIENT_ID == "" and release_info.MS_REDIRECT_URI == "" and release_info.MS_SCOPE == ""
