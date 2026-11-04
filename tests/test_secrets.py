import json

import pytest

from vortexmc.core.errors import NotConfiguredError
from vortexmc.core.secrets import Secrets, parse_dotenv


def test_parse_dotenv():
    text = "# c\nA=1\nexport B = 'two'\nC=\"three\"\nD=four # note\n\nbad line\n"
    assert parse_dotenv(text) == {"A": "1", "B": "two", "C": "three", "D": "four"}


def test_unset_state(tmp_path):
    s = Secrets([tmp_path], environ={})
    assert s.status() == {"microsoft_client_id": False, "curseforge_api_key": False, "discord_client_id": False}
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
    assert status == {"microsoft_client_id": True, "curseforge_api_key": False, "discord_client_id": False}


def test_corrupt_json_ignored(tmp_path):
    (tmp_path / "config.local.json").write_text("{oops")
    assert Secrets([tmp_path], environ={}).get("curseforge_api_key") is None
