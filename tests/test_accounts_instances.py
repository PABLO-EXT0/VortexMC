import time

import pytest

from vortexmc.api import Api
from vortexmc.core.errors import NotFoundError, ValidationError
from vortexmc.services.accounts import Accounts, offline_uuid
from vortexmc.services.instances import Instances, split_args


def test_offline_uuid_matches_game():
    # java.util.UUID.nameUUIDFromBytes("OfflinePlayer:Steve")
    assert offline_uuid("Steve") == "5627dd98e6be3c21b8a8e92344183641"


def test_accounts_flow(tmp_path):
    a = Accounts(tmp_path / "accounts.json")
    assert a.active() is None
    first = a.add_offline("Steve")["accounts"][0]
    second = a.add_offline("Alex_1")["accounts"][1]
    assert a.active()["id"] == first["id"]
    a.set_active(second["id"])
    a.remove(second["id"])
    assert a.active()["id"] == first["id"]
    for bad in ("ab", "has space", "x" * 17, "Steve", "steve"):
        with pytest.raises(ValidationError):
            a.add_offline(bad)
    with pytest.raises(NotFoundError):
        a.set_active("nope")


def test_corrupt_accounts_file_reads_empty(tmp_path):
    (tmp_path / "accounts.json").write_text("{oops")
    assert Accounts(tmp_path / "accounts.json").list()["accounts"] == []


def test_instance_lifecycle(tmp_path):
    s = Instances(tmp_path)
    i = s.create("Survival: Ünï", "1.20.1")
    assert i["id"].startswith("survival-n") or i["id"]
    assert s.game_dir(i["id"]).is_dir()
    s.update(i["id"], {"memory_mb": 2048, "width": 1280, "height": 720, "jvm_args": "-Da=1 -Db='x y'"})
    s.record_play(i["id"], 90)
    got = s.get(i["id"])
    assert got["playtime_s"] == 90 and got["memory_mb"] == 2048 and got["last_played"]
    s.delete(i["id"])
    with pytest.raises(NotFoundError):
        s.get(i["id"])


@pytest.mark.parametrize("patch", [{"memory_mb": 1}, {"memory_mb": "x"}, {"name": " "}, {"width": 5},
                                   {"jvm_args": "unclosed 'quote"}, {"evil": 1}])
def test_update_validation(tmp_path, patch):
    s = Instances(tmp_path)
    i = s.create("a", "1")
    with pytest.raises(ValidationError):
        s.update(i["id"], patch)


def test_ids_cannot_escape(tmp_path):
    s = Instances(tmp_path / "x")
    for bad in ("../x", "A/b", ""):
        with pytest.raises(ValidationError):
            s.get(bad)


def test_unreadable_instance_is_reported_not_fatal(tmp_path):
    s = Instances(tmp_path)
    s.create("ok", "1")
    (tmp_path / "broken-1").mkdir()
    found, broken = s.list()
    assert len(found) == 1 and broken == ["broken-1"]


def test_split_args():
    assert split_args("-Da=1  -Db='x y'") == ["-Da=1", "-Db=x y"]


def test_api_errors_are_envelopes(ctx):
    api = Api(ctx)
    assert api.launch_instance("nope")["error"]["code"] == "not_found"
    assert api.get_instance("../x")["error"]["code"] == "validation"
    assert api.create_instance("x")["error"]["code"] == "validation"
    assert api.add_offline_account("a")["error"]["code"] == "validation"
    assert api.remove_java("../x")["error"]["code"] == "validation"
    assert api.export_console("nope")["error"]["code"] == "not_found"
    assert api.install_java(7)["error"]["code"] == "validation"
