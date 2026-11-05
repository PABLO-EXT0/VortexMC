"""The Horizon mods of one game folder: where each kind lives and what is turned on.

Layout and `horizon-mods.txt` are Horizon's own (docs/mods.md, mod-browser.md), so the game and the official
launcher read the same state: `mod.<id>:true` lines, anything else in the file left as it is. What VortexMC adds
is only `.vortex/horizon-sources.json`, a note of where a file came from. It is shown, never trusted: an imported
instance can carry any note, so signature status is always worked out again from the file (`horizon_registry`).
"""
from __future__ import annotations

import logging
import shutil
import tempfile
from pathlib import Path

from ..core.errors import NotFoundError, ValidationError
from ..core.fsutil import read_json, replace_file, write_json
from ..core.security import safe_join
from .horizon_bundle import CONTENT, ID, BadBundle, Info, Native, pack_folder, read_file

log = logging.getLogger(__name__)

NATIVE_DIR = "horizon-native-mods"
CONTENT_DIR = "horizon-mods"
SHADER_DIR = "shaderpacks"
PACK_DIR = "horizon-packs"
MODS_LIST = "horizon-mods.txt"
SOURCES = ".vortex/horizon-sources.json"
MAX_LIST_BYTES = 1024 ** 2
FOLDERS = {"native": (NATIVE_DIR, ".hnmod"), "content": (CONTENT_DIR, ".hmod"), "shader": (SHADER_DIR, ".hshader"), "pack": (PACK_DIR, ".hpack")}
TOGGLES = ("native", "content")
JAVA_SUFFIXES = (".jar", ".jar.disabled")


def _manifest_facts(data: dict) -> dict:
    """What a mod says about itself, for display only. Cut to size: this is text from the file."""
    authors = data.get("authors")
    caps = data.get("capabilities")
    text = lambda key, n: data[key][:n] if isinstance(data.get(key), str) else ""   # noqa: E731
    return {"author": ", ".join(a for a in authors[:8] if isinstance(a, str))[:120] if isinstance(authors, list) else "", "description": text("description", 600),
            "capabilities": [c[:40] for c in caps[:16] if isinstance(c, str)] if isinstance(caps, list) else [], "side": text("side", 16), "api": text("api", 16), "game": text("game", 16)}


def read_enabled(game_dir: Path) -> set[str]:
    try:
        path = game_dir / MODS_LIST
        if path.stat().st_size > MAX_LIST_BYTES:
            return set()
        text = path.read_text(encoding="utf-8", errors="replace")
    except OSError:
        return set()
    on = set()
    for line in text.splitlines():
        key, sep, value = line.partition(":")
        if sep and key.strip().startswith("mod.") and value.strip() == "true":
            on.add(key.strip()[4:])
    return on


def set_enabled(game_dir: Path, mod_id: str, on: bool) -> None:
    if not ID.match(mod_id):
        raise ValidationError("Bad mod id")
    path = game_dir / MODS_LIST
    try:
        lines = path.read_text(encoding="utf-8", errors="replace").splitlines()
    except OSError:
        lines = []
    key = f"mod.{mod_id}"
    kept = [ln for ln in lines if ln.partition(":")[0].strip() != key]
    if on:
        kept.append(f"{key}:true")
    tmp = path.with_name(f".{MODS_LIST}.tmp")
    tmp.write_text("\n".join(kept) + ("\n" if kept else ""), encoding="utf-8")
    replace_file(tmp, path)


def set_many(game_dir: Path, wanted: dict[str, bool]) -> None:
    """Several switches in one write. Every line that is not one of these mods stays exactly as it was."""
    if not all(ID.match(m) for m in wanted):
        raise ValidationError("Bad mod id")
    path = game_dir / MODS_LIST
    try:
        lines = path.read_text(encoding="utf-8", errors="replace").splitlines()
    except OSError:
        lines = []
    keys = {f"mod.{m}" for m in wanted}
    kept = [ln for ln in lines if ln.partition(":")[0].strip() not in keys] + [f"mod.{m}:true" for m, on in sorted(wanted.items()) if on]
    tmp = path.with_name(f".{MODS_LIST}.tmp")
    tmp.write_text("\n".join(kept) + ("\n" if kept else ""), encoding="utf-8")
    replace_file(tmp, path)


class ModStore:
    def __init__(self, game_dir: Path):
        self.game_dir = game_dir

    # --- reading ---
    def _sources(self) -> dict:
        data = read_json(self.game_dir / SOURCES)
        return data if isinstance(data, dict) else {}

    def _note_source(self, relative: str, source: dict) -> None:
        data = self._sources()
        data[relative] = source
        path = self.game_dir / SOURCES
        path.parent.mkdir(parents=True, exist_ok=True)
        write_json(path, data)

    def rows(self) -> list[dict]:
        """Every Horizon mod file here. A file that fails its checks is listed with why, never hidden or used."""
        on, sources, out = read_enabled(self.game_dir), self._sources(), []
        for kind, (folder, suffix) in FOLDERS.items():
            directory = self.game_dir / folder
            if not directory.is_dir():
                continue
            for path in sorted(directory.iterdir(), key=lambda p: p.name):
                if path.is_symlink() or not path.is_file() or path.suffix.lower() != suffix:
                    continue
                out.append(self._row(kind, path, f"{folder}/{path.name}", on, sources))
        return out

    def _row(self, kind: str, path: Path, relative: str, on: set[str], sources: dict) -> dict:
        source = sources.get(relative)
        row = {"file": relative, "kind": kind, "name": path.stem, "id": "", "version": "", "sha256": "", "size": 0, "error": None,
               "enabled": False, "toggle": kind in TOGGLES, "source": source.get("source") if isinstance(source, dict) else "local",
               "horizon": "", "mixins": "", "hooks": None, "author": "", "description": "", "capabilities": [], "side": "", "api": "", "game": ""}
        try:
            info = read_file(path)
        except ValidationError as e:
            return {**row, "error": e.message}
        row.update(name=info.name, id=info.id, version=info.version, sha256=info.sha256, size=info.size,
                   enabled=info.id in on and kind in TOGGLES)
        row.update(_manifest_facts(info.manifest))
        if info.native:
            row.update(horizon=info.native.horizon, mixins=info.native.mixins, hooks=info.native.hooks, game=info.native.game)
            if info.native.unsupported:
                row["error"] = f"This mod needs {', '.join(info.native.unsupported)}, which VortexMC cannot build yet."
        return row

    def enabled_native(self) -> list[tuple[Path, Native, str]]:
        """(file, manifest, sha256) of each native mod turned on. Files that fail their checks raise: a build must
        never quietly leave out a mod the player turned on."""
        on, out = read_enabled(self.game_dir), []
        directory = self.game_dir / NATIVE_DIR
        if not directory.is_dir():
            return out
        for path in sorted(directory.iterdir(), key=lambda p: p.name):
            if path.is_symlink() or path.suffix.lower() != ".hnmod":
                continue
            stem_on = path.stem in on
            try:
                info = read_file(path)
            except ValidationError as e:
                if stem_on:
                    raise BadBundle(f"{path.name}: {e.message}") from e
                continue
            if info.native and info.id in on:
                out.append((path, info.native, info.sha256))
        return out

    def all_native(self) -> list[tuple[Path, Native, str]]:
        """Every readable native mod here, on or off."""
        out, directory = [], self.game_dir / NATIVE_DIR
        for path in sorted(directory.iterdir(), key=lambda p: p.name) if directory.is_dir() else ():
            if not path.is_symlink() and path.suffix.lower() == ".hnmod":
                try:
                    info = read_file(path)
                except ValidationError:
                    continue
                if info.native:
                    out.append((path, info.native, info.sha256))
        return out

    def java_mods(self) -> list[str]:
        folder = self.game_dir / "mods"
        return sorted(p.name for p in folder.iterdir() if p.name.endswith(JAVA_SUFFIXES))[:20] if folder.is_dir() else []

    # --- changing ---
    def add(self, source: Path, origin: dict, display_name: str = "") -> Info:
        """Checks `source` and places a copy where Horizon expects it. A mod of the same id is replaced only by a
        newer copy of itself from the same place; a file the player put there by hand is never overwritten silently."""
        info = read_file(source)
        if info.native and info.native.unsupported:
            raise BadBundle(f"{info.id} needs {', '.join(info.native.unsupported)}, which VortexMC cannot build yet.")
        if info.kind == "content":
            caps = info.manifest.get("capabilities", [])
            if not isinstance(caps, list) or set(caps) - {"registries"}:
                raise BadBundle("This .hmod asks for more than the content capability, so it was not installed.")
        folder, suffix = FOLDERS[info.kind]
        relative = f"{folder}/{info.id}{suffix}"
        target = safe_join(self.game_dir, relative)
        if target.exists() and not self._sources().get(relative) and read_file(target).sha256 != info.sha256:
            raise ValidationError(f"{target.name} is already installed. Remove it first to replace it.")
        target.parent.mkdir(parents=True, exist_ok=True)
        tmp = target.with_name(f".{target.name}.part")
        shutil.copyfile(source, tmp)
        replace_file(tmp, target)
        self._note_source(relative, {**origin, "sha256": info.sha256, **({"name": display_name} if display_name else {})})
        if info.kind in TOGGLES:
            set_enabled(self.game_dir, info.id, True)
        return info

    def add_from_pack(self, source: Path, info: Info, on: bool) -> str:
        self.add(source, {"source": "registry", "project": info.id, "version": info.version})
        if info.kind in TOGGLES and not on:
            set_enabled(self.game_dir, info.id, False)
        return info.id

    def add_folder(self, folder: Path, default_mixins: str) -> Info:
        with tempfile.TemporaryDirectory(prefix="vortex-hnmod-") as work:
            if (folder / CONTENT).is_file():
                raise BadBundle("Content mod folders work as they are: put the folder in horizon-mods, or pack it with cargo horizon-mod build.")
            packed = Path(work) / "bundle.hnmod"
            pack_folder(folder, packed, default_mixins)
            return self.add(packed, {"source": "local"})

    def _path(self, relative: str) -> tuple[Path, str]:
        for kind, (folder, suffix) in FOLDERS.items():
            if relative.startswith(f"{folder}/") and relative.endswith(suffix) and relative.count("/") == 1:
                path = safe_join(self.game_dir, relative)
                if path.is_file():
                    return path, kind
                break
        raise NotFoundError("That mod is no longer installed")

    def toggle(self, relative: str, on: bool) -> None:
        path, kind = self._path(relative)
        if kind not in TOGGLES:
            raise ValidationError("Only mods can be turned on and off here")
        info = read_file(path)
        if on and info.native and info.native.unsupported:
            raise BadBundle(f"{info.id} needs {', '.join(info.native.unsupported)}, which VortexMC cannot build yet.")
        set_enabled(self.game_dir, info.id, on)

    def path_of(self, relative: str) -> Path:
        return self._path(relative)[0]

    def forget(self, relative: str, path: Path, mod_id: str = "") -> None:
        """After `path` left (the trash took it): turn it off and drop its note."""
        try:
            set_enabled(self.game_dir, mod_id or path.stem, False)
        except ValidationError:
            pass
        data = self._sources()
        if data.pop(relative, None) is not None:
            write_json(self.game_dir / SOURCES, data)
