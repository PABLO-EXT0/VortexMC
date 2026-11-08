"""A finished Horizon build re-checks the instance, so \"The modded game needs preparing\" clears without opening the page."""

def test_a_finished_horizon_build_rechecks_the_instance():
    from vortexmc.services.horizon_native import HorizonNative
    native = HorizonNative.__new__(HorizonNative)
    seen = []
    native.on_changed = seen.append
    native._announce_change("abc")
    assert seen == ["abc"]
    native.on_changed = lambda iid: (_ for _ in ()).throw(RuntimeError("boom"))
    native._announce_change("abc")   # never fails the build
    native.on_changed = None
    native._announce_change("abc")


def test_game_services_wire_the_build_hook():
    from pathlib import Path
    text = (Path(__file__).parent.parent / "vortexmc" / "services" / "game.py").read_text(encoding="utf-8")
    assert "self.horizon_native.on_changed = self.health.check" in text
