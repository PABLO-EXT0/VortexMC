"""Shared builders for the Horizon mod tests: a registry index on local files, and installed mods."""
import nativefx as fx
from vortexmc.services.horizon_store import ModStore

URL = "https://github.com/horizon-rust/horizon-mods/releases/download/{0}-{1}/{0}-{1}.hnmod"


def store_of(hz, iid):
    return ModStore(hz.game.instances.game_dir(iid))


def index(hz, projects, revoked=()):
    data = {"schema": 1, "projects": projects, "revoked": list(revoked)}
    reg = hz.native.registry
    reg.index = lambda refresh=True: data
    return data


def fake_fetch(hz, files):
    """The registry's download step, from local files; every check after it is the real one."""
    def fetch(project, version, task, span):
        return files[version["file"]["sha256"]]
    hz.native.registry._fetch = fetch


def project(hz, mod_id, versions):
    """versions newest first: [(version, path)]."""
    out, files = None, {}
    for version, path in versions:
        entry = fx.registry_entry(path, mod_id, URL.format(mod_id, version), version=version)
        files[entry["versions"][0]["file"]["sha256"]] = path
        out = {**entry, "versions": [*(out["versions"] if out else []), entry["versions"][0]]}
    return out, files


def published(hz, iid, mod_id="zoom"):
    """zoom 1.0.0 installed from the registry, 2.0.0 listed."""
    old = fx.hnmod(hz.tmp / f"{mod_id}-1.hnmod", mod_id=mod_id, version="1.0.0")
    new = fx.hnmod(hz.tmp / f"{mod_id}-2.hnmod", mod_id=mod_id, version="2.0.0")
    entry, files = project(hz, mod_id, [("2.0.0", new), ("1.0.0", old)])
    index(hz, [entry])
    fake_fetch(hz, files)
    store_of(hz, iid).add(old, {"source": "registry", "project": mod_id, "version": "1.0.0"})
    return entry


def fx_versions(hz):
    folder = hz.native.builder.at.versions
    return folder.iterdir() if folder.is_dir() else ()
