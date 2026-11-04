"""First-run state: it survives a restart, resumes where it stopped, and never traps an existing player."""
import pytest

from vortexmc.api import Api
from vortexmc.core.context import AppContext
from vortexmc.core.errors import ValidationError
from vortexmc.services.onboarding import Onboarding


def make(ctx, has_data=False):
    return Onboarding(ctx.config, lambda: has_data)


def test_a_new_install_shows_the_welcome(ctx):
    view = make(ctx).view()
    assert view["state"] == "new" and view["step"] == "welcome" and view["show"] is True
    assert view["steps"][0] == "welcome" and view["steps"][-1] == "done"


def test_progress_survives_a_restart_and_resumes_at_the_same_step(tmp_path):
    first = AppContext.create(tmp_path / "home")
    make(first).set_step("folder")
    second = AppContext.create(tmp_path / "home")             # the launcher was closed and opened again
    view = make(second).view()
    assert (view["state"], view["step"], view["show"]) == ("running", "folder", True)


def test_finishing_is_remembered_and_never_shows_again(tmp_path):
    first = AppContext.create(tmp_path / "home")
    make(first).set_step("profile")
    assert make(first).finish()["show"] is False
    again = make(AppContext.create(tmp_path / "home")).view()
    assert (again["state"], again["show"], again["skipped"]) == ("done", False, False)


def test_skipping_counts_as_finished_but_is_marked(ctx):
    view = make(ctx).finish(skipped=True)
    assert view["show"] is False and view["skipped"] is True


def test_it_can_be_run_again_from_settings(ctx):
    ob = make(ctx)
    ob.finish()
    view = ob.restart()
    assert (view["state"], view["step"], view["show"]) == ("running", "welcome", True)


def test_unknown_steps_are_refused(ctx):
    with pytest.raises(ValidationError):
        make(ctx).set_step("../../etc")
    assert make(ctx).view()["state"] == "new"


def test_someone_with_instances_or_accounts_is_never_welcomed(ctx):
    view = make(ctx, has_data=True).view()
    assert (view["state"], view["show"], view["skipped"]) == ("done", False, True)
    assert make(ctx).view()["show"] is False                  # and it stays that way once has_data is false again


def test_a_failing_data_check_does_not_trap_anyone_in_the_wizard(ctx):
    def boom():
        raise OSError("unreadable")
    assert Onboarding(ctx.config, boom).view()["show"] is False


def test_a_hand_edited_config_falls_back_to_a_safe_state(tmp_path):
    home = tmp_path / "home"
    home.mkdir()
    (home / "config.json").write_text('{"onboarding": {"state": "<b>", "step": 7, "skipped": "x"}}')
    cfg = AppContext.create(home).config
    view = make_view(cfg)
    assert view["state"] in ("new", "running", "done") and view["step"] in view["steps"]


def make_view(cfg):
    return Onboarding(cfg, lambda: False).view()


def test_the_bridge_walks_the_whole_flow(ctx):
    api = Api(ctx)
    assert api.get_onboarding()["data"]["show"] is True
    assert api.set_onboarding_step("look")["data"]["step"] == "look"
    assert api.set_onboarding_step("nope")["ok"] is False
    assert api.finish_onboarding(True)["data"]["skipped"] is True
    assert api.restart_onboarding()["data"]["step"] == "welcome"
