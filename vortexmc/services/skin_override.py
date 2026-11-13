"""A skin-loading mod in an instance wins over the launcher's skin: launcher skin only when no such mod is on."""
from __future__ import annotations

from pathlib import Path

from .modmeta import read_mod

# Mod ids (from fabric.mod.json / quilt.mod.json / mods.toml, never file names) of mods that load the player's skin themselves.
SKIN_MOD_IDS = frozenset({"customskinloader", "skinport", "offlineskins"})


def skin_mod_in(game_dir: Path) -> str | None:
    """The name of an enabled skin-loading mod in `game_dir/mods`, else None. A `.jar.disabled` file is off, so it does not count."""
    try:
        jars = sorted(p for p in (game_dir / "mods").iterdir() if p.name.lower().endswith(".jar") and p.is_file())
    except OSError:
        return None
    for jar in jars:
        for meta in read_mod(jar)["variants"].values():
            if SKIN_MOD_IDS & {i.lower() for i in meta.get("ids", [])}:
                return meta.get("name") or meta["id"]
    return None
