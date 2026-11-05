"""Which files of a game folder an import takes. An allow list: what is not named here is never walked or copied, so
libraries, assets, versions, launcher files and anything a launcher adds in the future stay behind."""
from __future__ import annotations

import os
from pathlib import Path

from ..core.security import is_executable_name
from ..core.sourcetree import is_credential_name, walk_source

# (id, top-level entries, on by default)
CATEGORIES = (("mods", ("mods",), True), ("config", ("config", "defaultconfigs", "kubejs"), True), ("saves", ("saves",), True),
              ("resourcepacks", ("resourcepacks",), True), ("shaderpacks", ("shaderpacks",), True),
              ("options", ("options.txt", "optionsof.txt", "optionsshaders.txt"), True), ("servers", ("servers.dat", "servers.dat_old"), True),
              ("screenshots", ("screenshots",), False))
CATEGORY_OF = {top: cid for cid, tops, _ in CATEGORIES for top in tops}
DEFAULTS = {cid: on for cid, _, on in CATEGORIES}
REBUILT = {"assets", "libraries", "versions", "bin", "runtime", "webcache", "webcache2", "logs", "crash-reports", ".mixin.out", ".fabric", "natives"}
MAX_LEFT_OUT = 30


def _skip(rel: str) -> bool:
    """Launcher bookkeeping inside folders that are otherwise taken: Prism's mod index and a world's lock."""
    return rel == "mods/.index" or rel.startswith("mods/.index/") or rel.endswith("/session.lock")


def is_program(path: str) -> bool:
    return is_executable_name(path) or (path.lower().endswith(".jar") and not path.startswith("mods/"))


def is_mod_jar(path: str) -> bool:
    low = path.lower()
    return path.startswith("mods/") and path.count("/") == 1 and low.endswith((".jar", ".jar.disabled"))


def left_out(root: Path) -> list[str]:
    """Other top-level names, shown so nothing vanishes silently. Launcher files and sign-in files are not named."""
    try:
        names = sorted(e.name for e in os.scandir(root))
    except OSError:
        return []
    return [n[:80] for n in names if n not in CATEGORY_OF and n.lower() not in REBUILT and not n.lower().startswith(("launcher_", "."))
            and not is_credential_name(n) and not n.endswith((".log", ".lock"))][:MAX_LEFT_OUT]


def scan(root: Path) -> dict:
    """{files: [{path, size, mtime, category}], categories, links, odd, secrets, left_out}"""
    walk = walk_source(root, list(CATEGORY_OF), skip=_skip)
    categories = {cid: {"id": cid, "files": 0, "bytes": 0, "on": DEFAULTS[cid]} for cid in DEFAULTS}
    for f in walk.files:
        cat = categories[CATEGORY_OF[f["path"].split("/")[0]]]
        f["category"] = cat["id"]
        cat["files"] += 1
        cat["bytes"] += f["size"]
    return {"files": walk.files, "categories": [c for c in categories.values() if c["files"]], "links": walk.links, "odd": walk.odd,
            "secrets": walk.secrets, "left_out": left_out(root)}
