"""Microsoft accounts: sign-in, renewal, owner gate, tokens at rest, skins. Real HTTP against tests/fakemsa."""
import json
import time

import pytest

from fakemsa import FakeMsa, skin_b64
from vortexmc.api import Api
from vortexmc.services.msa import MicrosoftAuth, jwt_claim, active_skin
from vortexmc.services.skins import Skins
from vortexmc.services.tokenvault import TokenVault


class Ring:
    """A keychain that holds short items only, like Windows Credential Manager."""
    priority = 5

    def __init__(self):
        self.items = {}

    def get_password(self, service, key):
        return self.items.get(key)

    def set_password(self, service, key, value):
        assert len(value) <= 1280
        self.items[key] = value

    def delete_password(self, service, key):
        del self.items[key]


class BrokenRing(Ring):
    def set_password(self, service, key, value):
        raise OSError("locked")


@pytest.fixture(autouse=True)
def login_on(monkeypatch):
    monkeypatch.setenv("VORTEX_MS_LOGIN", "1")
    monkeypatch.setenv("VORTEX_OWNER_GATE", "1")


@pytest.fixture
def msa():
    fake = FakeMsa()
    yield fake
    fake.stop()


@pytest.fixture
def api(ctx, msa, monkeypatch):
    monkeypatch.setenv("VORTEX_MS_CLIENT_ID", "client")
    monkeypatch.setenv("VORTEX_MS_REDIRECT_URI", "https://login.microsoftonline.com/common/oauth2/nativeclient")
    monkeypatch.setenv("VORTEX_MS_SCOPE", "XboxLive.signin offline_access")
    a = Api(ctx)
    s = a._game.sessions
    s.auth = MicrosoftAuth(ctx.secrets.microsoft, msa.endpoints)
    s.auth.min_interval, s.auth.tick = 0.01, 0.01
    a._game.skins = Skins(s, ctx.paths.root / "skins", hosts=("127.0.0.1",))
    return a


def finish(api, task_id):
    for _ in range(400):
        t = api._ctx.tasks.get(task_id)
        if t.finished:
            return t
        time.sleep(0.02)
    raise AssertionError("task never finished")


def login(api):
    res = api.start_microsoft_login()
    assert res["ok"], res
    return finish(api, res["data"]["task_id"])


def signed_in(api):
    assert login(api).state == "done"
    return api.list_accounts()["data"]["accounts"][-1]


def secrets_of(api, account):
    return api._game.sessions.vault.get(account["id"])


def expire(api, account):
    s = api._game.sessions
    s.vault.put(account["id"], {**s.vault.get(account["id"]), "expires_at": 0})


# --- sign-in ---
def test_login_stores_the_account_and_no_token_reaches_the_ui(api, ctx, msa):
    events = []
    ctx.bus.subscribe(lambda name, data: events.append((name, data)))
    account = signed_in(api)
    assert account["name"] == "Notch2" and account["owner"] is True and account["variant"] == "classic"
    view = api.list_accounts()["data"]
    assert view["active"] == account["id"]
    text = json.dumps(view) + (ctx.paths.root / "accounts.json").read_text()
    for secret in ("RT1", "MCTOKEN", "MS1"):
        assert secret not in text
    assert secrets_of(api, account)["refresh_token"] == "RT1" and secrets_of(api, account)["xuid"] == "2535"
    assert ("login", "done") in [(n, d.get("state")) for n, d in events]


def test_signing_in_twice_updates_the_same_account(api, msa):
    first = signed_in(api)
    msa.polls = []
    assert signed_in(api)["id"] == first["id"]
    assert len(api.list_accounts()["data"]["accounts"]) == 1


def test_not_configured_is_a_clear_error(ctx):
    res = Api(ctx).start_microsoft_login()
    assert res["ok"] is False and res["error"]["code"] == "not_configured"


@pytest.mark.parametrize("change,text", [
    ({"xerr": 2148916233}, "no Xbox profile"),
    ({"xerr": 2148916238}, "child account"),
    ({"xerr": 1}, "error 1"),
    ({"app_approved": False}, "aka.ms/mce-reviewappid"),
    ({"owned": False, "has_profile": False}, "does not own"),
    ({"has_profile": False}, "minecraft.net"),
    ({"polls": ["authorization_declined"]}, "declined"),
    ({"polls": ["expired_token"]}, "expired"),
])
def test_refusals_are_readable_and_add_nothing(api, msa, change, text):
    for key, value in change.items():
        setattr(msa, key, value)
    task = login(api)
    assert task.state == "error" and text in task.error
    assert api.list_accounts()["data"]["accounts"] == []


def test_azure_misconfiguration_named(api, monkeypatch):
    monkeypatch.setenv("VORTEX_MS_CLIENT_ID", "bad")
    monkeypatch.setenv("VORTEX_MS_REDIRECT_URI", "https://login.microsoftonline.com/common/oauth2/nativeclient")
    monkeypatch.setenv("VORTEX_MS_SCOPE", "XboxLive.signin offline_access")
    res = api.start_microsoft_login()
    assert "public client flows" in res["error"]["message"]


def test_slow_down_keeps_polling(api, msa):
    msa.polls = ["slow_down"]
    api._game.sessions.auth._wait = lambda seconds, task: None
    assert login(api).state == "done"


def test_cancel_stops_the_wait(api, msa):
    msa.polls = ["authorization_pending"] * 100000
    task_id = api.start_microsoft_login()["data"]["task_id"]
    assert api.cancel_task(task_id)["data"] is True
    assert finish(api, task_id).state == "cancelled"
    assert api.list_accounts()["data"]["accounts"] == []


def test_open_login_only_opens_microsoft(api, msa, monkeypatch):
    opened = []
    monkeypatch.setattr("vortexmc.api_accounts.open_url", opened.append)
    assert api.open_microsoft_login()["ok"] is False  # nothing started
    msa.polls = ["authorization_pending"] * 100000
    data = api.start_microsoft_login()["data"]
    assert api.open_microsoft_login()["ok"] is True and opened == ["https://www.microsoft.com/link"]
    api._game.sessions._login["verification_uri"] = "https://evil.example/link"
    assert api.open_microsoft_login()["ok"] is False and len(opened) == 1
    api.cancel_task(data["task_id"])


# --- tokens ---
def test_token_is_reused_then_renewed_and_rotation_saved(api, msa):
    account = signed_in(api)
    s = api._game.sessions
    assert s.fresh(account["id"])["token"] == "MCTOKEN1" and msa.refreshes == 0
    expire(api, account)
    assert s.fresh(account["id"])["token"] == "MCTOKEN2"
    assert msa.refreshes == 1 and secrets_of(api, account)["refresh_token"] == "RT2"


def test_rotated_token_survives_a_later_failure(api, msa):
    account = signed_in(api)
    expire(api, account)
    msa.xerr = 2148916235
    with pytest.raises(Exception):
        api._game.sessions.fresh(account["id"])
    assert secrets_of(api, account)["refresh_token"] == "RT2"


def test_dead_refresh_token_asks_for_sign_in(api, msa):
    account = signed_in(api)
    expire(api, account)
    msa.refresh_error = "invalid_grant"
    res = api._game.sessions
    with pytest.raises(Exception) as e:
        res.fresh(account["id"])
    assert e.value.code == "sign_in_expired"
    assert api.list_accounts()["data"]["accounts"][0]["needs_login"] is True
    made = api._game.instances.create("x", "1.21")
    assert api.launch_instance(made["id"])["error"]["code"] == "sign_in_expired"
    msa.polls, msa.refresh_error = [], None
    assert signed_in(api)["needs_login"] is False


def test_remove_forgets_the_tokens(api, msa, ctx):
    account = signed_in(api)
    api.remove_account(account["id"])
    assert secrets_of(api, account) is None
    assert not (ctx.paths.root / "tokens.json").exists()


def test_game_auth(api, msa):
    account = signed_in(api)
    s = api._game.sessions
    auth = s.game_auth(account)
    assert (auth["token"], auth["xuid"], auth["user_type"], auth["online"]) == ("MCTOKEN1", "2535", "msa", True)
    offline = s.game_auth({"type": "offline", "name": "Steve", "uuid": "u"})
    assert offline["token"] == "0" and offline["user_type"] == "legacy"
    expire(api, account)
    msa.stop()
    auth = s.game_auth(account)  # no network: the game still starts, unauthenticated
    assert auth["online"] is False and auth["token"] == "0" and auth["name"] == "Notch2"
    msa.httpd = type("Stopped", (), {"shutdown": lambda s: None, "server_close": lambda s: None})()


# --- owner gate ---
def test_gate_blocks_without_an_owner(api, msa):
    api._game.accounts.add_offline("Steve")
    for call in (api.horizon_install, api.horizon_prepare):
        assert call()["error"]["code"] == "owner_required"
    assert api.horizon_status()["data"]["owner"] is False
    made = api.create_instance({"type": "horizon"})["data"]
    assert api.launch_instance(made["id"])["error"]["code"] == "owner_required"


def test_owner_passes_and_session_has_the_documented_fields(api, msa):
    signed_in(api)
    assert api.horizon_status()["data"]["owner"] is True
    owner, session, offline = api._game.sessions.owner_launch()
    assert offline == "" and session == {"name": "Notch2", "uuid": owner["uuid"], "access_token": "MCTOKEN1", "user_type": "msa", "xuid": "2535"}


def test_lost_ownership_blocks_at_once(api, msa):
    signed_in(api)
    msa.owned = False
    with pytest.raises(Exception) as e:
        api._game.sessions.owner_launch()
    assert e.value.code == "owner_required"
    assert api.horizon_status()["data"]["owner"] is False


def test_being_offline_keeps_the_last_answer(api, msa):
    account = signed_in(api)
    expire(api, account)
    msa.stop()
    passed = api._game.sessions.owner_launch()
    assert passed.owner["id"] == account["id"] and passed.session is None and "reach" in passed.offline
    msa.httpd = type("Stopped", (), {"shutdown": lambda s: None, "server_close": lambda s: None})()


def test_editing_accounts_json_cannot_say_owner(api):
    api._game.accounts.save_microsoft({"name": "Fake", "uuid": "f" * 32, "owner": True})
    assert api._game.sessions.has_owner() is False


# --- tokens at rest ---
def test_vault_chunks_long_values_for_the_keychain(tmp_path):
    ring = Ring()
    vault = TokenVault(ring, chunk=1000)
    assert vault.kind == "keychain"
    vault.put("a", {"refresh_token": "x" * 5000})
    assert vault.get("a")["refresh_token"] == "x" * 5000
    vault.put("a", {"refresh_token": "y"})
    assert vault.get("a") == {"refresh_token": "y"} and len(ring.items) == 2  # shorter value left no leftovers
    vault.delete("a")
    assert vault.get("a") is None and ring.items == {}


# --- skins ---
def test_skin_flow(api, msa):
    account = signed_in(api)
    aid = account["id"]
    profile = api.get_skin_profile(aid)["data"]
    assert profile["skin"] and profile["capes"][0]["alias"] == "Migrator" and profile["stale"] is False
    assert api.get_account_skin(aid)["data"]["data"] == profile["skin"]
    assert api.upload_skin(aid, skin_b64(), "slim")["ok"]
    assert api.list_accounts()["data"]["accounts"][0]["variant"] == "slim"
    upload = [r for r in msa.requests if r[1].endswith("/skins")][-1]
    assert b'name="file"; filename="skin.png"' in upload[2]
    res = api.set_skin_variant(aid, "classic")
    assert res["ok"]
    sent = json.loads([r for r in msa.requests if r[1].endswith("/skins")][-1][2])
    assert sent["variant"] == "classic" and sent["url"].startswith(msa.base)
    assert api.set_cape(aid, "cape1")["data"]["capes"][0]["active"] is True
    assert api.set_cape(aid)["data"]["capes"][0]["active"] is False
    assert api.reset_skin(aid)["ok"]


@pytest.mark.parametrize("data,text", [
    ("not base64!!", "could not be read"),
    ("aGVsbG8=", "PNG"),
    (skin_b64((128, 128)), "128x128"),
])
def test_bad_skins_never_reach_mojang(api, msa, data, text):
    aid = signed_in(api)["id"]
    res = api.upload_skin(aid, data, "classic")
    assert res["ok"] is False and text in res["error"]["message"]
    assert not [r for r in msa.requests if r[1].endswith("/skins")]


def test_expired_token_retries_once(api, msa):
    account = signed_in(api)
    s = api._game.sessions
    s.vault.put(account["id"], {**s.vault.get(account["id"]), "token": "REVOKED"})
    assert api.get_skin_profile(account["id"])["ok"] and msa.refreshes == 1


def test_skins_are_for_microsoft_accounts(api):
    data = api.add_offline_account("Steve")["data"]
    aid = data["accounts"][0]["id"]
    assert api.get_account_skin(aid)["data"] is None
    assert "Microsoft" in api.get_skin_profile(aid)["error"]["message"]


def test_foreign_texture_hosts_are_refused(api):
    assert api._game.skins._texture("http://evil.example/a.png") is None


def test_offline_skin_page_shows_the_saved_skin(api, msa):
    aid = signed_in(api)["id"]
    api.get_skin_profile(aid)
    expire(api, api.list_accounts()["data"]["accounts"][0])
    msa.stop()
    profile = api.get_skin_profile(aid)["data"]
    assert profile["stale"] is True and profile["skin"]
    msa.httpd = type("Stopped", (), {"shutdown": lambda s: None, "server_close": lambda s: None})()


# --- small pieces ---
def test_jwt_claim_and_active_skin():
    token = "e30.eyJ4dWlkIjoiMjUifQ.sig"
    assert jwt_claim(token, "xuid") == "25" and jwt_claim("nope", "xuid") is None
    assert active_skin({"skins": [{"state": "INACTIVE", "url": "a"}, {"state": "ACTIVE", "url": "b", "variant": "SLIM"}]}) == {"skin_url": "b", "variant": "slim"}
    assert active_skin({}) == {"skin_url": "", "variant": "classic"}


def test_game_exports_mask_tokens(tmp_path):
    from vortexmc.core.events import EventBus
    from vortexmc.services.gameproc import GameSession
    from vortexmc.services.logparse import Line
    session = GameSession("i", EventBus(), lambda s: None)
    session.secrets.append("TOK")
    session._add(Line("INFO", "Setting user: TOK"))
    assert session.lines()[-1]["text"] == "Setting user: ***"


# --- switched off ---
def test_nothing_asks_for_an_account_while_login_is_off(ctx, monkeypatch):
    monkeypatch.setenv("VORTEX_MS_LOGIN", "0")
    api = Api(ctx)
    assert api.app_info()["data"]["features"]["microsoft_login"] is False
    assert api.start_microsoft_login()["error"]["code"] == "not_configured"
    assert api.horizon_status()["data"]["owner"] is True
    api._ctx.tasks.start = lambda *a, **k: type("T", (), {"to_dict": lambda s: {"id": "t"}})()
    assert api.horizon_install()["ok"] and api.horizon_prepare()["ok"]
    assert api._game.sessions.owner_launch() == (None, None, "")
    api.add_offline_account("Steve")
    made = api.create_instance({"type": "horizon"})["data"]
    assert api.launch_instance(made["id"])["error"]["code"] == "horizon_setup"  # past the gate, Horizon just isn't installed


def test_mbi_ssl_scope_uses_the_live_route_and_t_ticket(api, msa, monkeypatch):
    monkeypatch.setenv("VORTEX_MS_SCOPE", "service::user.auth.xboxlive.com::MBI_SSL")
    assert login(api).state == "done"
    assert msa.live_paths[0] == "/live/oauth20_connect.srf" and "/live/oauth20_token.srf" in msa.live_paths
    assert msa.tickets and all(x.startswith("t=") for x in msa.tickets)
    assert not any(p.startswith("/ms/") for _, p, _ in msa.requests)


def test_entra_scope_keeps_the_azure_route(api, msa):
    assert login(api).state == "done"
    assert not msa.live_paths and msa.tickets[0].startswith("d=")
