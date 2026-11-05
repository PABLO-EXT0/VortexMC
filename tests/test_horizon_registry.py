"""Horizon's registry: index handling and every check before a download is placed. Nothing here runs a mod."""
import dataclasses
import hashlib
import json
import zipfile

import pytest

import nativefx as fx
from vortexmc.api import Api
from vortexmc.core.errors import ValidationError, VortexError
from vortexmc.services import minisign
from vortexmc.services.horizon_bundle import BadBundle
from vortexmc.services.horizon_registry import Registry
from vortexmc.services.horizon_store import ModStore


def downloader(ctx):
    return Api(ctx)._game.downloader


class Quiet:
    cancelled = False

    def update(self, *a, **k):
        pass

    def check_cancelled(self):
        pass


# --- registry ---
@pytest.fixture
def reg(ctx, server, tmp_path):
    def build(projects, revoked=()):
        server.files["/index.json"] = json.dumps({"schema": 1, "projects": projects, "revoked": list(revoked)}).encode()
        return Registry(tmp_path / "registry", downloader(ctx), url=f"{server.base}/index.json")
    return build


def entry(tmp_path, server, *, tamper=None, **kw):
    path = fx.hnmod(tmp_path / "zoom-1.0.0.hnmod")
    url = "https://github.com/horizon-rust/horizon-mods/releases/download/zoom-1.0.0/zoom-1.0.0.hnmod"
    project = fx.registry_entry(path, "zoom", url, **kw)
    server.files["/zoom.hnmod"] = tamper or path.read_bytes()
    return path, project


def serve_from_fake(r, server):
    """Accept the real URL shape, then fetch from the fake server."""
    real = r.dl.run

    def run(items, task=None, **kw):
        return real([dataclasses.replace(i, url=f"{server.base}/zoom.hnmod") for i in items], task, **kw)
    r.dl.run = run


def test_registry_install_checks_and_places(reg, tmp_path, server):
    path, project = entry(tmp_path, server)
    r = reg([project])
    serve_from_fake(r, server)
    store = ModStore(tmp_path / "game")
    info = r.install(store, "zoom", Quiet(), "26.3")
    assert info.id == "zoom" and (tmp_path / "game/horizon-native-mods/zoom.hnmod").is_file()
    assert r.signature_status("zoom", info.sha256, path) == "registry"


def test_registry_refuses_a_changed_file(reg, tmp_path, server):
    _, project = entry(tmp_path, server, tamper=b"different bytes")
    r = reg([project])
    serve_from_fake(r, server)
    with pytest.raises(VortexError):
        r.install(ModStore(tmp_path / "game"), "zoom", Quiet(), "26.3")
    assert not (tmp_path / "game/horizon-native-mods/zoom.hnmod").exists()


def test_a_project_key_makes_the_signature_required(reg, tmp_path, server):
    path, project = entry(tmp_path, server, key=fx.public_key())
    r = reg([project])
    serve_from_fake(r, server)
    with pytest.raises(minisign.BadSignature):
        r.install(ModStore(tmp_path / "game"), "zoom", Quiet(), "26.3")
    project["versions"][0]["file"]["signature"] = fx.minisig(path.read_bytes())
    r = reg([project])
    serve_from_fake(r, server)
    info = r.install(ModStore(tmp_path / "game"), "zoom", Quiet(), "26.3")
    assert r.signature_status("zoom", info.sha256, path) == "minisign"


def test_file_must_match_the_entry(reg, tmp_path, server):
    path, project = entry(tmp_path, server)
    project["versions"][0]["api"] = f"native-1/{fx.B}/{fx.MIX}"
    r = reg([project])
    serve_from_fake(r, server)
    with pytest.raises(BadBundle, match="other commits"):
        r.install(ModStore(tmp_path / "game"), "zoom", Quiet(), "26.3")


@pytest.mark.parametrize("url", ["https://evil.example/zoom-1.0.0.hnmod", "http://github.com/horizon-rust/horizon-mods/releases/download/a/zoom-1.0.0.hnmod",
                                 "https://github.com/horizon-rust/horizon-mods/releases/download/a/other.hnmod", "https://github.com/a/b/raw/main/zoom-1.0.0.hnmod"])
def test_download_urls_must_have_the_documented_shape(reg, tmp_path, server, url):
    _, project = entry(tmp_path, server)
    project["versions"][0]["file"]["url"] = url
    with pytest.raises(ValidationError, match="address"):
        reg([project]).install(ModStore(tmp_path / "game"), "zoom", Quiet(), "26.3")


def test_unsafe_names_are_refused(reg, tmp_path, server):
    _, project = entry(tmp_path, server)
    project["versions"][0]["file"]["name"] = "../../evil.hnmod"
    with pytest.raises(ValidationError, match="unsafe"):
        reg([project]).install(ModStore(tmp_path / "game"), "zoom", Quiet(), "26.3")


def test_revoked_files_are_refused_and_hidden(reg, tmp_path, server):
    path, project = entry(tmp_path, server)
    sha = hashlib.sha256(path.read_bytes()).hexdigest()
    r = reg([project], [{"id": "zoom", "sha256": sha, "reason": "Bad."}])
    assert r.search("", "", "26.3") == []
    with pytest.raises(VortexError):
        r.install(ModStore(tmp_path / "game"), "zoom", Quiet(), "26.3")


def test_newer_schema_is_refused_and_junk_is_ignored(reg, tmp_path, server):
    _, project = entry(tmp_path, server)
    r = reg([project, {"id": "../x"}, "junk", {"id": "ok", "kind": "world", "versions": []}])
    assert [h["id"] for h in r.search("", "", "26.3")] == ["zoom"]
    server.files["/index.json"] = json.dumps({"schema": 2, "projects": []}).encode()
    r2 = Registry(tmp_path / "r2", r.dl, url=r.url)
    with pytest.raises(VortexError, match="newer"):
        r2.index()


def test_the_saved_index_serves_when_offline(reg, tmp_path, server):
    _, project = entry(tmp_path, server)
    r = reg([project])
    r.index()
    del server.files["/index.json"]
    again = Registry(tmp_path / "registry", r.dl, url=r.url)
    assert again.index()["projects"]


def pack_project(tmp_path, mods, extra=None):
    toml = 'format = 1\nid = "cozy"\nversion = "1"\n' + "".join(
        f'[[mods]]\nid = "{i}"\nversion = "{v}"\nsha256 = "{h}"\non = {o}\n' for i, v, h, o in mods)
    path = tmp_path / "cozy-1.hpack"
    with zipfile.ZipFile(path, "w") as z:
        z.writestr("horizon-modpack.toml", toml)
        for name, body in (extra or {}).items():
            z.writestr(name, body)
    url = "https://github.com/horizon-rust/horizon-mods/releases/download/cozy-1/cozy-1.hpack"
    return path, fx.registry_entry(path, "cozy", url, kind="modpack", version="1")


def test_a_pack_installs_its_mods_and_overrides_once(reg, tmp_path, server):
    path, zoom = entry(tmp_path, server)
    sha = hashlib.sha256(path.read_bytes()).hexdigest()
    pack, project = pack_project(tmp_path, [("zoom", "1.0.0", sha, "false")], {"overrides/options.txt": "fov:90"})
    r = reg([zoom, project])
    real = r.dl.run

    def run(items, task=None, **kw):
        out = 0
        for i in items:
            server.files["/f"] = pack.read_bytes() if i.dest.suffix == ".hpack" else path.read_bytes()
            out += real([dataclasses.replace(i, url=f"{server.base}/f")], task, **kw)
        return out
    r.dl.run = run
    game = tmp_path / "game"
    store = ModStore(game)
    assert r.install(store, "cozy", Quiet(), "26.3").kind == "pack"
    assert (game / "horizon-native-mods/zoom.hnmod").is_file() and store.enabled_native() == []
    assert (game / "options.txt").read_text() == "fov:90" and (game / "horizon-packs/cozy.hpack").is_file()
    (game / "options.txt").write_text("mine")
    r.install(store, "cozy", Quiet(), "26.3")
    assert (game / "options.txt").read_text() == "mine"


def test_a_pack_with_a_taken_down_mod_installs_nothing(reg, tmp_path, server):
    path, zoom = entry(tmp_path, server)
    sha = hashlib.sha256(path.read_bytes()).hexdigest()
    pack, project = pack_project(tmp_path, [("zoom", "1.0.0", sha, "true")])
    server.files["/zoom.hnmod"] = pack.read_bytes()
    r = reg([zoom, project], [{"id": "zoom", "reason": "Bad."}])
    serve_from_fake(r, server)
    with pytest.raises(VortexError, match="taken down"):
        r.install(ModStore(tmp_path / "game"), "cozy", Quiet(), "26.3")
    assert not (tmp_path / "game/horizon-native-mods").exists()
