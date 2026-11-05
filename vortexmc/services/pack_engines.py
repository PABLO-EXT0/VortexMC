"""Which program draws shaders in an instance, and where it keeps its choice.

Iris        config/iris.properties: shaderPack=<name>, enableShaders=true|false (java.util.Properties, ISO-8859-1)
OptiFine    optionsshaders.txt: shaderPack=<name>; OFF and (internal) mean none
Horizon     horizon-graphics.txt: pickedShaderPack:<file>, empty for none (the older key shaderPack is ignored by the game)
Each pack's settings are <pack name>.txt beside it in shaderpacks/, for all three.
"""
from __future__ import annotations

import logging
import re
from pathlib import Path

from ..core.errors import ValidationError, VortexError
from ..core.security import safe_join
from ..core.textconfig import LATIN1, get_option, get_prop, read_text, set_option, set_prop, write_text
from .content_types import loaders_for, pick_best
from .instances import Instances
from .mods import Mods
from .pack_formats import version_key

log = logging.getLogger(__name__)
BACKUPS = ".vortex/backups"
IRIS_FILE, OPTIFINE_FILE, HORIZON_FILE = "config/iris.properties", "optionsshaders.txt", "horizon-graphics.txt"
HORIZON_KEY = "pickedShaderPack"
IRIS_SLUG = "iris"
IRIS_LOADERS = ("fabric", "quilt", "neoforge")
IRIS_FIRST = (1, 16, 5)
OPTIFINE_NONE = ("", "OFF", "(internal)")
OPTIFINE_URL = "https://optifine.net/downloads"
_IRIS_JAR = re.compile(r"^iris[-_ ]", re.I)
_OPTIFINE_JAR = re.compile(r"optifine", re.I)
_OPTIFABRIC_JAR = re.compile(r"optifabric|optiforge", re.I)


class Engines:
    def __init__(self, instances: Instances, mods: Mods, clients: dict):
        self.instances, self.mods, self.clients = instances, mods, clients

    def _file(self, game: Path, relative: str) -> Path:
        return safe_join(game, relative)

    def _backups(self, game: Path) -> Path:
        return safe_join(game, BACKUPS)

    def detect(self, instance: dict) -> dict:
        """{engine: iris|optifine|horizon|"", state: ready|off|missing, offer: iris|optifine|loader|none}."""
        if instance.get("type") == "horizon":
            return {"engine": "horizon", "state": "ready", "offer": "none"}
        rows = self.mods.scan(instance["id"], instance.get("loader", ""))
        for engine, jar in (("iris", _IRIS_JAR), ("optifine", _OPTIFINE_JAR)):
            for m in rows:
                if engine == "optifine" and _OPTIFABRIC_JAR.search(m["file"]):
                    continue
                if m["mod_id"] == engine or jar.search(m["file"]):
                    return {"engine": engine, "state": "ready" if m["enabled"] else "off", "offer": "none"}
        return {"engine": "", "state": "missing", "offer": self._offer(instance)}

    @staticmethod
    def _offer(instance: dict) -> str:
        loader, key = instance.get("loader", ""), version_key(instance.get("mc_version", ""))
        if not loader:
            return "loader"
        if loader in IRIS_LOADERS and (key is None or key >= IRIS_FIRST):
            return "iris"
        return "optifine"

    def lookup(self, instance: dict) -> dict:
        """Is there an Iris build for this instance? {available, version, reason}. A network failure does not say no."""
        if self._offer(instance) != "iris":
            return {"available": False, "version": "", "reason": ""}
        mc, loaders = instance["mc_version"], loaders_for("mod", instance["loader"])
        try:
            best = pick_best(self.clients["modrinth"].versions(IRIS_SLUG, mc, loaders), mc, loaders)
        except VortexError as e:
            log.info("No Iris lookup: %s", e)
            return {"available": True, "version": "", "reason": ""}
        if best is None or not best["downloadable"]:
            return {"available": False, "version": "", "reason": f"Iris has no {instance['loader']} build for Minecraft {mc} yet."}
        return {"available": True, "version": best["number"] or best["name"], "reason": ""}

    def active(self, instance: dict, engine: str) -> str:
        """The file or folder name of the active pack, "" for none."""
        game = self.instances.game_dir(instance["id"])
        if engine == "iris":
            text = read_text(self._file(game, IRIS_FILE), LATIN1)
            return "" if get_prop(text, "enableShaders") == "false" else (get_prop(text, "shaderPack") or "")
        if engine == "optifine":
            name = get_prop(read_text(self._file(game, OPTIFINE_FILE), LATIN1), "shaderPack") or ""
            return "" if name in OPTIFINE_NONE else name
        if engine == "horizon":
            return (get_option(read_text(self._file(game, HORIZON_FILE)), HORIZON_KEY) or "").strip()
        return ""

    def set_active(self, instance: dict, engine: str, name: str) -> None:
        game = self.instances.game_dir(instance["id"])
        backups = self._backups(game)
        if engine == "iris":
            path = self._file(game, IRIS_FILE)
            text = read_text(path, LATIN1)
            if name:
                text = set_prop(text, "shaderPack", name)
            write_text(path, set_prop(text, "enableShaders", "true" if name else "false"), backups, LATIN1)
        elif engine == "optifine":
            path = self._file(game, OPTIFINE_FILE)
            write_text(path, set_prop(read_text(path, LATIN1), "shaderPack", name or "OFF"), backups, LATIN1)
        elif engine == "horizon":
            path = self._file(game, HORIZON_FILE)
            write_text(path, set_option(read_text(path), HORIZON_KEY, name), backups)
        else:
            raise ValidationError("This instance has nothing that can run shader packs yet")

    def settings_file(self, game: Path, name: str) -> Path:
        return safe_join(game, f"shaderpacks/{name}.txt")
