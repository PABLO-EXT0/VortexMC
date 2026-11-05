import json

import pytest

from vortexmc.core.errors import NotConfiguredError
from vortexmc.core.secrets import Secrets, parse_dotenv


def test_parse_dotenv():
    text = "# c\nA=1\nexport B = 'two'\nC=\"three\"\nD=four # note\n\nbad line\n"
    assert parse_dotenv(text) == {"A": "1", "B": "two", "C": "three", "D": "four"}


def test_unset_state(tmp_path):
    s = Secrets([tmp_path], environ={})
    assert s.status() == {"microsoft_client_id": False, "microsoft_redirect_uri": False, "microsoft_scope": False,
                          "curseforge_api_key": False, "discord_client_id": False}
    with pytest.raises(NotConfiguredError) as e:
        s.require("curseforge_api_key")
    assert "VORTEX_CF_API_KEY" in e.value.message


def test_precedence_env_then_dotenv_then_json(tmp_path):
    (tmp_path / ".env").write_text("VORTEX_CF_API_KEY=from-dotenv\n")
    (tmp_path / "config.local.json").write_text(json.dumps(
        {"curseforge_api_key": "from-json", "microsoft_client_id": "ms-json"}))
    assert Secrets([tmp_path], environ={"VORTEX_CF_API_KEY": "from-env"}).get("curseforge_api_key") == "from-env"
    s = Secrets([tmp_path], environ={})
    assert s.get("curseforge_api_key") == "from-dotenv"
    assert s.get("microsoft_client_id") == "ms-json"


def test_blank_values_are_unset_and_status_has_no_values(tmp_path):
    (tmp_path / "config.local.json").write_text(json.dumps({"curseforge_api_key": "  ", "microsoft_client_id": "abc"}))
    status = Secrets([tmp_path], environ={}).status()
    assert status["microsoft_client_id"] is False      # a client ID alone is not a configured sign-in
    assert status["curseforge_api_key"] is False and status["discord_client_id"] is False


def test_corrupt_json_ignored(tmp_path):
    (tmp_path / "config.local.json").write_text("{oops")
    assert Secrets([tmp_path], environ={}).get("curseforge_api_key") is None


GOOD = {"VORTEX_MS_CLIENT_ID": "cid", "VORTEX_MS_REDIRECT_URI": "https://login.microsoftonline.com/common/oauth2/nativeclient",
        "VORTEX_MS_SCOPE": "XboxLive.signin offline_access"}


def test_microsoft_needs_all_three(tmp_path):
    ok = Secrets([tmp_path], environ=GOOD)
    app = ok.microsoft()
    assert (app.client_id, app.scope) == ("cid", "XboxLive.signin offline_access") and ok.status()["microsoft_client_id"]
    for gone in GOOD:
        env = {k: v for k, v in GOOD.items() if k != gone}
        with pytest.raises(NotConfiguredError) as e:
            Secrets([tmp_path], environ=env).microsoft()
        assert gone in e.value.message and not Secrets([tmp_path], environ=env).status()["microsoft_client_id"]


@pytest.mark.parametrize("var,value,word", [
    ("VORTEX_MS_REDIRECT_URI", "javascript:alert(1)", "not allowed"),
    ("VORTEX_MS_REDIRECT_URI", "http://evil.example/cb", "localhost"),
    ("VORTEX_MS_REDIRECT_URI", "not a uri", "URI"),
    ("VORTEX_MS_SCOPE", "XboxLive.signin", "offline_access"),
    ("VORTEX_MS_SCOPE", "offline_access", "xboxlive.signin"),
    ("VORTEX_MS_SCOPE", "XboxLive.signin offline_access <x>", "scope"),
])
def test_microsoft_bad_values_refused(tmp_path, var, value, word):
    with pytest.raises(NotConfiguredError) as e:
        Secrets([tmp_path], environ={**GOOD, var: value}).microsoft()
    assert word in e.value.message


def test_microsoft_allows_loopback_http_and_scope_case(tmp_path):
    env = {**GOOD, "VORTEX_MS_REDIRECT_URI": "http://localhost:3000/cb", "VORTEX_MS_SCOPE": "xboxlive.signin  OFFLINE_ACCESS"}
    app = Secrets([tmp_path], environ=env).microsoft()
    assert app.scope == "xboxlive.signin OFFLINE_ACCESS"


def test_problem_names_the_cause_without_values(tmp_path):
    (tmp_path / "config.local.json").write_text('{"microsoft_client_id": "SECRETVALUE",}')
    msg = Secrets([tmp_path], environ={}).microsoft_problem()
    assert "not valid JSON" in msg and "SECRETVALUE" not in msg
    (tmp_path / "config.local.json").write_text('{"microsoft_client_id": "SECRETVALUE"}')
    msg = Secrets([tmp_path], environ={}).microsoft_problem()
    assert "VORTEX_MS_REDIRECT_URI" in msg and "VORTEX_MS_SCOPE" in msg and "SECRETVALUE" not in msg
    assert Secrets([tmp_path], environ=GOOD).microsoft_problem() is None


def test_mbi_ssl_scope_accepted_and_marked_live(tmp_path):
    env = {**GOOD, "VORTEX_MS_SCOPE": "service::user.auth.xboxlive.com::MBI_SSL"}
    assert Secrets([tmp_path], environ=env).microsoft().live
    assert not Secrets([tmp_path], environ=GOOD).microsoft().live
