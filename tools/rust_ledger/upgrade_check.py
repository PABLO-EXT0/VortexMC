"""Upgrade and downgrade check on a synthetic Python-era data folder (CUTOVER.md section 4). Fake accounts, no tokens,
no network. Run the three steps in order:

    python tools/rust_ledger/upgrade_check.py make <dir>
    VX_UPGRADE_HOME=<dir>/home cargo test -p vx-shell --no-default-features --test upgrade -- --ignored
    python tools/rust_ledger/upgrade_check.py verify <dir>

`make` writes the folder with the Python app, the Rust test opens it, reads everything and changes some of it, and
`verify` opens it with the Python app again. <dir> must not exist before `make`.
"""
from __future__ import annotations

import json
import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parent))

MOD_URL = "https://cdn.modrinth.com/data/AAAA/versions/b1/pending.jar"


def boot(home: Path):
    os.environ.update({"VORTEX_MS_LOGIN": "1", "VORTEXMC_TOKEN_STORE": "memory"})
    os.environ.pop("VORTEXMC_HOME", None)
    from record_golden import _no_network
    _no_network()
    from vortexmc.api import Api
    from vortexmc.core.context import AppContext
    ctx = AppContext.create(home)
    return ctx, Api(ctx)


def ok(res):
    assert res["ok"], res
    return res["data"]


def make(base: Path) -> None:
    base.mkdir(parents=True, exist_ok=False)
    home = base / "home"
    ctx, api = boot(home)
    game = api._game
    ok(api.add_offline_account("Steve_Py"))
    game.accounts.save_signed_in("microsoft", {"uuid": "a" * 32, "name": "PyOwner", "owner": True})
    game.accounts.save_signed_in("elyby", {"uuid": "e" * 32, "name": "PyEly"})
    vanilla = game.instances.create("Vanilla", "1.21.1")["id"]
    fabric = game.instances.create("Fabric", "1.21.1", loader="fabric", loader_version="0.16.9")["id"]
    horizon = game.instances.create("Horizon", "26.3", kind="horizon")["id"]
    game.instances.update(vanilla, {"memory_mb": 3072, "jvm_args": "-Dpy=1", "width": 1280, "height": 720})
    game.instances.record_play(vanilla, 120)
    mods = game.instances.game_dir(fabric) / "mods"
    mods.mkdir(parents=True, exist_ok=True)
    (mods / "kept.jar").write_bytes(b"kept")
    (mods / "gone.jar").write_bytes(b"gone")
    game.trash.put(kind="mod", source=mods / "gone.jar", label="Gone mod", instance_id=fabric)
    from vortexmc.services.downloader import Item
    game.queue.track([Item(MOD_URL, mods / "pending.jar", size=1234, sha1="a" * 40)], "Python install")
    game.queue.interrupt_all()
    ok(api.set_config({"ui": {"theme": "light", "accent": "#112233", "layout": "prismlayout"}, "downloads": {"max_parallel": 5}}))
    ctx.tasks.shutdown(1.0)
    # an older config version, as a long-unopened install would have
    cfg = json.loads((home / "config.json").read_text(encoding="utf-8"))
    cfg["version"] = 3
    cfg["ui"]["hero_particles"] = False
    (home / "config.json").write_text(json.dumps(cfg, indent=2), encoding="utf-8")
    expect = {"vanilla": vanilla, "fabric": fabric, "horizon": horizon, "accounts": ok(api.list_accounts())["accounts"]}
    (base / "expect.json").write_text(json.dumps(expect, indent=2), encoding="utf-8")
    print("made", home)


def verify(base: Path) -> None:
    home = base / "home"
    expect = json.loads((base / "expect.json").read_text(encoding="utf-8"))
    ctx, api = boot(home)
    accounts = ok(api.list_accounts())["accounts"]
    names = [a["name"] for a in accounts]
    assert names == ["Steve_Py", "PyOwner", "PyEly", "Steve_Rs"], names
    assert [a["id"] for a in accounts[:3]] == [a["id"] for a in expect["accounts"]]
    listed = ok(api.list_instances())
    assert not listed["broken"], listed["broken"]
    by_id = {i["id"]: i for i in listed["instances"]}
    assert len(by_id) == 4, list(by_id)
    v = by_id[expect["vanilla"]]
    assert (v["name"], v["memory_mb"], v["jvm_args"], v["width"], v["playtime_s"]) == ("Vanilla (Rust)", 3072, "-Dpy=1", 1280, 120), v
    assert by_id[expect["horizon"]]["type"] == "horizon"
    assert any(i["name"] == "Made by Rust" and i["loader"] == "fabric" for i in listed["instances"])
    ui = ok(api.get_config())["ui"]
    assert (ui["theme"], ui["accent"], ui["layout"], ui["density"]) == ("light", "#112233", "prismlayout", "compact"), ui
    trash = ok(api.list_trash())["items"]
    labels = sorted(t["label"] for t in trash)
    assert len(trash) == 2 and "Gone mod" in labels, trash
    for item in trash:                                    # what either app trashed, Python can put back
        ok(api.restore_trash(item["id"]))
    mods = api._game.instances.game_dir(expect["fabric"]) / "mods"
    assert sorted(p.name for p in mods.iterdir()) == ["gone.jar", "kept.jar", "rust.jar"]
    groups = ok(api.list_downloads())["groups"]
    assert len(groups) == 1 and groups[0]["state"] == "interrupted", groups
    damaged = [p.name for p in home.rglob("*") if "corrupt" in p.name or "damaged" in p.name]
    assert not damaged, damaged
    assert ctx.config.warnings == [] if isinstance(getattr(ctx.config, "warnings", []), list) else True
    ctx.tasks.shutdown(1.0)
    print("downgrade ok: Python reads everything the Rust app changed")


if __name__ == "__main__":
    {"make": make, "verify": verify}[sys.argv[1]](Path(sys.argv[2]).resolve())
