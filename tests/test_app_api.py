"""The launcher-level bridge: integrations view, settings validation, updater wiring through Api."""
from vortexmc.api import Api


def test_integrations_view_has_no_secrets_and_the_expected_shape(ctx, monkeypatch):
    monkeypatch.setenv("VORTEX_DISCORD_CLIENT_ID", "123456789012345678")
    api = Api(ctx)
    d = api.get_integrations()["data"]
    assert d["discord"] == {"configured": True, "enabled": False, "state": "off", "message": ""}
    assert d["tray"]["active"] is False and isinstance(d["tray"]["supported"], bool)
    assert d["update"]["state"] == "unconfigured" and d["update"]["current"]
    assert "123456789012345678" not in str(d)


def test_launcher_settings_are_validated(ctx):
    api = Api(ctx)
    ok = api.set_config({"launcher": {"discord_rpc": True, "discord_detail": "full", "tray": True, "close_to_tray": True}})
    assert ok["ok"] and ok["data"]["launcher"]["discord_detail"] == "full"
    for bad in ({"discord_detail": "everything"}, {"discord_rpc": "yes"}, {"tray": 1}, {"sneaky": True}):
        assert api.set_config({"launcher": bad})["ok"] is False
    assert api.get_config()["data"]["launcher"]["discord_rpc"] is True


def test_discord_defaults_are_private(ctx):
    launcher = Api(ctx).get_config()["data"]["launcher"]
    assert launcher["discord_rpc"] is False and launcher["discord_detail"] == "minimal"
    assert launcher["tray"] is False and launcher["close_to_tray"] is False


def test_update_check_without_a_release_is_a_state_not_an_error(ctx):
    api = Api(ctx)
    res = api.check_for_updates()
    assert res["ok"] and res["data"]["state"] == "unconfigured"
    assert api.install_update()["ok"] is True        # starts a task that fails with a readable message
    for _ in range(100):
        tasks = api.list_tasks()["data"]
        if tasks and tasks[-1]["state"] != "running":
            break
        import time
        time.sleep(0.02)
    assert tasks[-1]["state"] == "error" and tasks[-1]["error"]
