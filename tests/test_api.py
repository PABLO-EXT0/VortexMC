import inspect
import time

from vortexmc.api import Api


def public_methods(api):
    return [n for n in dir(api) if not n.startswith("_")]


def test_only_callables_are_public(ctx):
    api = Api(ctx)
    assert public_methods(api)
    assert all(callable(getattr(api, n)) for n in public_methods(api))


def test_signatures_survive_decoration(ctx):
    api = Api(ctx)
    assert inspect.getfullargspec(api.set_config).args == ["self", "patch"]
    assert inspect.signature(api.get_log_tail).parameters["limit"].default == 200


def test_every_method_returns_envelope(ctx):
    api = Api(ctx)
    for name, args in [("app_info", ()), ("get_config", ()), ("get_paths", ()), ("list_tasks", ()),
                       ("get_log_tail", (5,)), ("report_ui_error", ("x", "y"))]:
        res = getattr(api, name)(*args)
        assert res["ok"] is True, (name, res)


def test_app_info_has_no_secret_values(ctx, monkeypatch):
    monkeypatch.setenv("VORTEX_CF_API_KEY", "super-secret-value")
    info = Api(ctx).app_info()["data"]
    assert info["configured"]["curseforge_api_key"] is True
    assert "super-secret-value" not in repr(info)


def test_set_config_roundtrip_and_errors(ctx):
    api = Api(ctx)
    assert api.set_config({"ui": {"theme": "light"}})["data"]["ui"]["theme"] == "light"
    bad = api.set_config({"ui": {"theme": "nope"}})
    assert bad["ok"] is False and bad["error"]["code"] == "validation"
    assert api.set_config("notadict")["error"]["code"] == "validation"


def test_open_folder_validates_key(ctx):
    res = Api(ctx).open_folder("../../etc")
    assert res["ok"] is False and res["error"]["code"] == "validation"
    assert Api(ctx).open_folder(123)["error"]["code"] == "validation"


def test_unexpected_exception_becomes_internal_error(ctx, monkeypatch):
    api = Api(ctx)
    monkeypatch.setattr(ctx.config, "get", lambda: 1 / 0)
    res = api.get_config()
    assert res["ok"] is False and res["error"]["code"] == "internal"


def test_demo_task_lifecycle(ctx):
    api = Api(ctx)
    task = api.start_demo_task(1)["data"]
    assert task["state"] == "running"
    assert api.cancel_task(task["id"])["data"] is True
    deadline = time.time() + 3
    while time.time() < deadline:
        state = {t["id"]: t["state"] for t in api.list_tasks()["data"]}[task["id"]]
        if state != "running":
            break
        time.sleep(0.02)
    assert state == "cancelled"
    assert api.start_demo_task(0)["error"]["code"] == "validation"
    assert api.cancel_task("nope")["error"]["code"] == "not_found"


def test_log_tail_captures_ui_errors(ctx):
    api = Api(ctx)
    api.report_ui_error("boom from js", "stack")
    assert any("boom from js" in line for line in api.get_log_tail(50)["data"])
