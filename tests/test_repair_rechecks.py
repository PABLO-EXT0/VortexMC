"""After a repair the instance is looked at again, so \"Needs repair\" clears on its own (no need to open the instance page)."""
from types import SimpleNamespace


from vortexmc.api_health import HealthApi


class Tasks:
    def start(self, name, fn):
        self.name = name
        try:
            fn(SimpleNamespace())
        except RuntimeError:
            pass
        return SimpleNamespace(to_dict=lambda: {"name": name})


def make(verify):
    calls = []
    api = HealthApi()
    api._ctx = SimpleNamespace(tasks=Tasks())
    api._game = SimpleNamespace(
        instances=SimpleNamespace(get=lambda iid: {"name": "Horizon"}),
        repair=SimpleNamespace(verify=verify, reinstall_loader=verify, reset_config=lambda iid: {"backup": "b", "name": "Horizon"},
                               restore_config=lambda iid, b: {"name": "Horizon"}),
        health=SimpleNamespace(check=lambda iid, **kw: calls.append(iid)))
    return api, calls


def test_repair_and_loader_reinstall_recheck_when_the_task_ends():
    api, calls = make(lambda iid, t: {"repaired": 1})
    api.repair_instance("abc")
    api.reinstall_loader("abc")
    assert calls == ["abc", "abc"]


def test_a_failed_repair_still_rechecks():
    def boom(iid, t):
        raise RuntimeError("stopped")
    api, calls = make(boom)
    api.repair_instance("abc")
    assert calls == ["abc"]


def test_config_reset_and_restore_recheck():
    api, calls = make(lambda iid, t: {})
    api.reset_instance_config("abc")
    api.restore_instance_config("abc", "b")
    assert calls == ["abc", "abc"]
