"""A folder that does not name its loader: the importer reads it from the mods, offers a choice, and leaves the instance ready to play."""
import io
import json
import zipfile

import pytest

from importfx import FakeMojang, rig, write  # noqa: F401
from vortexmc.core.errors import NetworkError, NotFoundError, ValidationError
from vortexmc.services import import_detect as det
from vortexmc.services.import_tree import scan


def jar(kind: str, mod_id: str = "m", minecraft: str = "*") -> bytes:
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w") as z:
        if kind in ("fabric", "quilt"):
            if kind == "fabric":
                z.writestr("fabric.mod.json", json.dumps({"schemaVersion": 1, "id": mod_id, "version": "1", "depends": {"minecraft": minecraft}}))
            else:
                z.writestr("quilt.mod.json", json.dumps({"schema_version": 1, "quilt_loader": {"id": mod_id, "version": "1", "depends": [{"id": "minecraft", "versions": minecraft}]}}))
        elif kind == "neoforge":
            z.writestr("META-INF/neoforge.mods.toml", f'modLoader="javafml"\nloaderVersion="[1,)"\nlicense="MIT"\n[[mods]]\nmodId="{mod_id}"\nversion="1"\n[[dependencies.{mod_id}]]\nmodId="minecraft"\ntype="required"\nversionRange="[{minecraft}]"\n')
        elif kind == "forge":
            z.writestr("META-INF/mods.toml", f'modLoader="javafml"\nloaderVersion="[1,)"\nlicense="MIT"\n[[mods]]\nmodId="{mod_id}"\nversion="1"\n')
    return buf.getvalue()


def folder(tmp, **mods):
    game = tmp / "old-game"
    for n, (kind, mc) in enumerate(mods.values()):
        write(game / "mods" / f"{list(mods)[n]}.jar", jar(kind, list(mods)[n], mc))
    write(game / "options.txt", "fov:70")
    return game


class FakeLoaders:
    """Stands in for `Loaders`: which builds exist for which Minecraft."""
    def __init__(self, have=None, offline=False):
        self.have, self.offline = have or {"fabric": {"1.20.1": ["0.16.9", "0.15.0"]}}, offline
        self.meta = self

    def resolve(self, loader, mc, version=""):
        if self.offline:
            raise NetworkError("offline")
        rows = self.have.get(loader, {}).get(mc, [])
        if not rows:
            raise NotFoundError(f"{loader} has no version for Minecraft {mc}")
        if not version:
            return {"version": rows[0]}
        if version not in rows:
            raise NotFoundError(f"{loader} {version} is not available for Minecraft {mc}")
        return {"version": version}


def releases_rig(rig, loaders=None, prepare=None, releases=("1.21.1", "1.20.4", "1.20.1", "1.19.2")):
    class Mojang(FakeMojang):
        def list_versions(self):
            return {"latest": {"release": releases[0]}, "versions": [{"id": r, "type": "release"} for r in releases]}
    rig.imp.mojang = Mojang()
    rig.imp.loaders = loaders if loaders is not None else FakeLoaders()
    rig.imp.prepare = prepare
    return rig


def review(rig, game):
    sid = rig.imp.add_folder(game)["sources"][0]["id"]
    return sid, rig.imp.review(sid)


# --- pure detection ---
def test_the_loader_most_mods_were_built_for_wins(tmp_path):
    game = folder(tmp_path, a=("fabric", "*"), b=("fabric", "*"), c=("forge", "*"))
    found = det.detect(game, scan(game)["files"], {"loader": "", "mc_version": "x"}, [])
    assert found["loader"] == "fabric" and found["loader_from"] == "mods" and found["counts"] == {"fabric": 2, "forge": 1} and found["mods_read"] == 3


def test_a_stated_loader_is_never_replaced(tmp_path):
    game = folder(tmp_path, a=("fabric", "*"))
    assert det.detect(game, scan(game)["files"], {"loader": "quilt", "mc_version": "1.20.1"}, [])["loader_from"] == "stated"


def test_a_loader_folder_is_the_last_clue(tmp_path):
    game = tmp_path / "g"
    write(game / "options.txt", "x")
    (game / ".fabric").mkdir()
    assert det.detect(game, scan(game)["files"], {"loader": "", "mc_version": ""}, [])["loader"] == "fabric"
    assert det.detect(tmp_path / "none", [], {"loader": "", "mc_version": ""}, [])["loader"] == ""


def test_minecraft_is_guessed_only_when_the_mods_agree_on_one_release(tmp_path):
    game = folder(tmp_path, a=("fabric", "~1.20.1"), b=("fabric", "1.20.1"), c=("fabric", ">=1.20"))
    found = det.detect(game, scan(game)["files"], {"loader": "", "mc_version": ""}, ["1.21.1", "1.20.4", "1.20.1"])
    assert found["mc_version"] == "1.20.1" and found["mc_from"] == "mods"
    loose = folder(tmp_path / "x", a=("fabric", ">=1.20"))
    assert det.detect(loose, scan(loose)["files"], {"loader": "", "mc_version": ""}, ["1.21.1", "1.20.4", "1.20.1"])["mc_version"] == ""
    clash = folder(tmp_path / "y", a=("fabric", "1.20.1"), b=("fabric", "1.21.1"))
    assert det.detect(clash, scan(clash)["files"], {"loader": "", "mc_version": ""}, ["1.21.1", "1.20.1"])["mc_version"] == ""


def test_an_unreadable_jar_is_skipped(tmp_path):
    game = folder(tmp_path, a=("fabric", "*"))
    write(game / "mods" / "broken.jar", b"not a zip")
    assert det.detect(game, scan(game)["files"], {"loader": "", "mc_version": ""}, [])["mods_read"] == 1


# --- the review and the import ---
def test_review_fills_loader_version_and_minecraft(rig, tmp_path):
    releases_rig(rig)
    game = folder(tmp_path, a=("fabric", "1.20.1"), b=("fabric", "~1.20.1"))
    sid, r = review(rig, game)
    assert (r["loader"], r["loader_version"], r["loader_from"], r["mc_version"], r["mc_from"]) == ("fabric", "0.16.9", "mods", "1.20.1", "mods")
    assert r["can_choose"] and not r["needs_version"] and r["detected"]["counts"] == {"fabric": 2}


def test_install_uses_the_detected_loader_and_downloads_the_game(rig, tmp_path):
    seen = []
    releases_rig(rig, prepare=lambda iid, task: seen.append(iid) or {"checked": 1})
    game = folder(tmp_path, a=("fabric", "1.20.1"))
    sid, _ = review(rig, game)
    instance, run = rig.imp.prepare_install(sid, {"name": "", "mc_version": "", "categories": None, "confirmed": True, "prepare": True})
    assert (instance["loader"], instance["loader_version"], instance["mc_version"]) == ("fabric", "0.16.9", "1.20.1")
    from vortexmc.core.events import EventBus
    from vortexmc.core.tasks import Task
    task = Task("import", EventBus())
    run(task)
    assert seen == [instance["id"]] and task.public["prepared"] is True and task.public["prepare_error"] == ""


def test_a_failed_download_keeps_the_imported_instance(rig, tmp_path):
    from vortexmc.core.errors import VortexError

    def down(iid, task):
        raise VortexError("Could not reach piston-meta.mojang.com")
    releases_rig(rig, prepare=down)
    game = folder(tmp_path, a=("fabric", "1.20.1"))
    sid, _ = review(rig, game)
    instance, run = rig.imp.prepare_install(sid, {"name": "", "mc_version": "", "categories": None, "confirmed": True, "prepare": True})
    from vortexmc.core.events import EventBus
    from vortexmc.core.tasks import Task
    task = Task("import", EventBus())
    run(task)
    assert task.public["prepared"] is False and "piston-meta" in task.public["prepare_error"]
    assert rig.instances.get(instance["id"])["loader"] == "fabric" and (rig.instances.game_dir(instance["id"]) / "mods" / "a.jar").is_file()


def test_the_person_can_change_loader_version_and_minecraft(rig, tmp_path):
    releases_rig(rig, loaders=FakeLoaders({"fabric": {"1.20.1": ["0.16.9", "0.15.0"], "1.19.2": ["0.14.0"]}, "quilt": {"1.20.1": ["0.26.0"]}}))
    game = folder(tmp_path, a=("fabric", "1.20.1"))
    sid, _ = review(rig, game)
    inst, _ = rig.imp.prepare_install(sid, {"name": "", "mc_version": "", "categories": None, "confirmed": True, "loader": "quilt", "loader_version": ""})
    assert (inst["loader"], inst["loader_version"]) == ("quilt", "0.26.0")
    sid2, _ = review(rig, game)
    inst, _ = rig.imp.prepare_install(sid2, {"name": "n2", "mc_version": "1.19.2", "categories": None, "confirmed": True})
    assert (inst["mc_version"], inst["loader"], inst["loader_version"]) == ("1.19.2", "fabric", "0.14.0")
    sid3, _ = review(rig, game)
    inst, _ = rig.imp.prepare_install(sid3, {"name": "n3", "mc_version": "", "categories": None, "confirmed": True, "loader": "", "loader_version": ""})
    assert inst["loader"] == ""     # vanilla is a real answer


def test_bad_choices_are_refused_readably(rig, tmp_path):
    releases_rig(rig)
    game = folder(tmp_path, a=("fabric", "1.20.1"))
    sid, _ = review(rig, game)
    base = {"name": "", "mc_version": "", "categories": None, "confirmed": True}
    with pytest.raises(ValidationError, match="not one VortexMC supports"):
        rig.imp.prepare_install(sid, {**base, "loader": "liteloader"})
    with pytest.raises(ValidationError, match="not available"):
        rig.imp.prepare_install(sid, {**base, "loader": "fabric", "loader_version": "9.9.9"})
    with pytest.raises(ValidationError, match="not a usable"):
        rig.imp.prepare_install(sid, {**base, "loader": "fabric", "loader_version": "../evil"})
    with pytest.raises(ValidationError, match="no version for Minecraft"):
        rig.imp.prepare_install(sid, {**base, "loader": "forge"})
    assert not rig.instances.list()[0]


def test_offline_review_still_works_and_says_so(rig, tmp_path):
    releases_rig(rig, loaders=FakeLoaders(offline=True))
    game = folder(tmp_path, a=("fabric", "1.20.1"))
    sid, r = review(rig, game)
    assert r["loader"] == "fabric" and r["loader_version"] == "" and any("could not be reached" in p["message"] for p in r["problems"])
    with pytest.raises(ValidationError, match="could not be reached"):
        rig.imp.prepare_install(sid, {"name": "", "mc_version": "", "categories": None, "confirmed": True})
