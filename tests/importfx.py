"""Fixture folders for the import tests: what each launcher really leaves on disk (Nov 2026), and hostile variants."""
import hashlib
import json
import os
from pathlib import Path

import pytest

from vortexmc.core.audit import AuditLog
from vortexmc.core.events import EventBus
from vortexmc.core.paths import Paths
from vortexmc.core.tasks import Task
from vortexmc.services.content_store import ContentStore
from vortexmc.services.importers import Importers
from vortexmc.services.instances import Instances

JAR = b"PK fake mod"
OTHER_JAR = b"PK another mod"
SECRET = "SENTINEL-TOKEN-do-not-read"
CFG_PRISM = """[General]
ConfigVersion=1.3
InstanceType=OneSix
JavaPath=/usr/lib/jvm/java-21/bin/java
JvmArgs="-Xss4M -Dfoo=\\"bar baz\\""
MaxMemAlloc=6144
MinMemAlloc=512
MinecraftWinHeight=720
MinecraftWinWidth=1280
OverrideCommands=true
OverrideJavaArgs=true
OverrideJavaLocation=false
OverrideMemory=true
OverrideWindow=true
PreLaunchCommand=run.sh
name=Create pack
"""


def write(path: Path, data="x"):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data if isinstance(data, bytes) else data.encode())
    return path


def game_files(game: Path):
    write(game / "mods" / "a.jar", JAR)
    write(game / "mods" / "b.jar.disabled", OTHER_JAR)
    write(game / "mods" / ".index" / "a.pw.toml", "index")
    write(game / "config" / "sodium.json", "{}")
    write(game / "saves" / "World" / "level.dat", b"\x1f\x8b")
    write(game / "saves" / "World" / "session.lock", b"lock")
    write(game / "resourcepacks" / "p.zip", b"zip")
    write(game / "shaderpacks" / "s.zip", b"zip")
    write(game / "options.txt", "fov:70")
    write(game / "servers.dat", b"\x0a\0\0\0")
    write(game / "screenshots" / "one.png", b"\x89PNG")
    return game


def prism_instance(folder: Path, components=None, cfg=CFG_PRISM, sub="minecraft"):
    comps = components if components is not None else [{"uid": "org.lwjgl3", "version": "3.3.3", "dependencyOnly": True}, {"uid": "net.minecraft", "version": "1.21.1", "important": True},
                                                       {"uid": "net.fabricmc.intermediary", "version": "1.21.1", "dependencyOnly": True}, {"uid": "net.fabricmc.fabric-loader", "version": "0.16.9"}]
    write(folder / "instance.cfg", cfg)
    write(folder / "mmc-pack.json", json.dumps({"components": comps, "formatVersion": 1}))
    game_files(folder / sub)
    return folder


def official(root: Path, profiles=None, versions=None):
    """A .minecraft folder with its launcher files, including the ones that must never be read."""
    default = {"abc": {"name": "Fabric", "type": "custom", "lastVersionId": "fabric-loader-0.16.9-1.21.1", "lastUsed": "2026-10-01T10:00:00.000Z",
                       "javaArgs": "-Xmx3G -Xms1G -XX:+UseG1GC", "javaDir": "/usr/lib/jvm/java-21/bin/java", "resolution": {"width": 1600, "height": 900}},
               "def": {"name": "", "type": "latest-release", "lastVersionId": "latest-release", "lastUsed": "2026-10-02T10:00:00.000Z"},
               "snap": {"name": "", "type": "latest-snapshot", "lastVersionId": "latest-snapshot", "lastUsed": "1970-01-02T00:00:00.000Z"}}
    write(root / "launcher_profiles.json", json.dumps({"profiles": profiles if profiles is not None else default, "clientToken": SECRET,
                                                       "authenticationDatabase": {"x": {"accessToken": SECRET, "username": "me@example.com"}}, "version": 3}))
    write(root / "launcher_accounts.json", json.dumps({"accessToken": SECRET}))
    write(root / "launcher_msa_credentials.bin", SECRET)
    write(root / "launcher_msa_credentials.json", SECRET)
    write(root / "libraries" / "x" / "y.jar", b"lib")
    write(root / "assets" / "indexes" / "1.json", "{}")
    write(root / "logs" / "latest.log", "log")
    for vid, data in (versions if versions is not None else {
        "fabric-loader-0.16.9-1.21.1": {"id": "fabric-loader-0.16.9-1.21.1", "inheritsFrom": "1.21.1", "libraries": [{"name": "net.fabricmc:fabric-loader:0.16.9"}, {"name": "net.fabricmc:intermediary:1.21.1"}]},
        "1.21.1": {"id": "1.21.1", "libraries": [{"name": "com.mojang:brigadier:1.0.18"}]}}).items():
        write(root / "versions" / vid / f"{vid}.json", json.dumps(data))
    game_files(root)
    return root


def tree_state(root: Path) -> dict:
    """Every entry with its bytes and mtime, without following links: proves the source was not touched."""
    out = {}
    for base, dirs, files in os.walk(root, followlinks=False):
        for n in dirs + files:
            p = Path(base) / n
            st = os.lstat(p)
            out[str(p)] = (st.st_mode, st.st_size, st.st_mtime_ns, hashlib.sha1(p.read_bytes()).hexdigest() if p.is_file() and not p.is_symlink() else "")
    return out


class FakeMojang:
    def entry(self, version):
        from vortexmc.core.errors import NotFoundError
        if version in ("9.9.9", "0.0.1"):
            raise NotFoundError(f"Minecraft {version} is not in Mojang's version list")
        return {"id": version}

    def list_versions(self):
        return {"latest": {"release": "1.21.10", "snapshot": "26w01a"}, "versions": []}


class FakeModrinth:
    def __init__(self, known=None, fail=False):
        self.known, self.fail, self.asked = known or {}, fail, []

    def files_by_hashes(self, sha1s):
        from vortexmc.core.errors import NetworkError
        self.asked.append(list(sha1s))
        if self.fail:
            raise NetworkError("offline")
        return {**{k: v for k, v in self.known.items() if k in sha1s}, "f" * 40: {"project_id": "EVIL", "version_id": "EVIL"}}

    def titles(self, ids):
        return {i: f"Title {i}" for i in ids}


@pytest.fixture
def rig(tmp_path):
    paths = Paths(tmp_path / "home")
    paths.ensure()
    instances = Instances(paths.instances_dir)
    store = ContentStore(instances)
    modrinth = FakeModrinth({hashlib.sha1(JAR).hexdigest(): {"project_id": "AANobbMI", "version_id": "v1", "name": "a.jar", "url": "x", "size": len(JAR)}})
    imp = Importers(paths, instances, FakeMojang(), store, modrinth, places=lambda: [])
    imp.audit = AuditLog(paths.root / "audit.log")
    return type("R", (), {"imp": imp, "paths": paths, "instances": instances, "store": store, "modrinth": modrinth, "tmp": tmp_path})


def only(rig, folder):
    found = rig.imp.add_folder(folder)["sources"]
    assert len(found) == 1
    return found[0]


def install(rig, sid, **options):
    instance, run = rig.imp.prepare_install(sid, {"name": "", "mc_version": "", "categories": None, "confirmed": True, **options})
    task = Task("import", EventBus())
    run(task)
    return instance, task.public
