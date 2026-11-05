"""What is in an instance's resourcepacks/ and shaderpacks/ folders. Reads only: every change is in packs.py.

A pack's id is its path inside the game folder (`resourcepacks/x.zip`). Ids from the UI are only ever compared with what a
listing of the folder finds, so a made-up id reaches nothing.
"""
from __future__ import annotations

import base64
import logging
from pathlib import Path

from ..core.errors import NotFoundError, ValidationError
from ..core.imagecheck import parse_head
from ..core.security import hash_file, safe_join
from .content_store import ContentStore
from .horizon_store import ModStore
from .instances import Instances
from .pack_formats import PackFormats, fit
from .pack_meta import HORIZON_MANIFEST, MANIFEST, Facts, clean_text, read_folder, read_icon, read_zip
from .trash import tree_size

log = logging.getLogger(__name__)
RESOURCE_DIR, SHADER_DIR = "resourcepacks", "shaderpacks"
MAX_PACKS = 1000
MAX_CACHE = 4000
HSHADER = ".hshader"
REGISTRY_NAME = "Horizon registry"
MANUAL = {"state": "manual", "source": "", "source_name": "", "reason": "Not installed by VortexMC, so it was never checked against a site's hash."}


class PackScan:
    def __init__(self, instances: Instances, store: ContentStore, formats: PackFormats):
        self.instances, self.store, self.formats = instances, store, formats
        self.provenance = None   # set by GameServices
        self.horizon_rows = None  # set by GameServices: fn(instance) -> the Mods tab's rows
        self.registry = None      # set by GameServices: Horizon's registry
        self._facts: dict[tuple, Facts] = {}
        self._sha256: dict[tuple, str] = {}
        self._sizes: dict[tuple, int] = {}

    @staticmethod
    def horizon(instance: dict) -> bool:
        return instance.get("type") == "horizon"

    def game(self, instance_id: str) -> Path:
        return self.instances.game_dir(instance_id)

    # --- reading one pack ---
    def facts(self, path: Path) -> Facts:
        st = path.stat()
        key = (str(path), st.st_size, st.st_mtime_ns)
        if key not in self._facts:
            if len(self._facts) > MAX_CACHE:
                self._facts.clear()
            self._facts[key] = read_folder(path) if path.is_dir() else read_zip(path)
        return self._facts[key]

    def _size(self, path: Path) -> int:
        st = path.stat()
        if not path.is_dir():
            return st.st_size
        key = (str(path), st.st_mtime_ns)
        if key not in self._sizes:
            if len(self._sizes) > MAX_CACHE:
                self._sizes.clear()
            self._sizes[key] = tree_size(path)
        return self._sizes[key]

    def _hash(self, path: Path) -> str:
        st = path.stat()
        key = (str(path), st.st_size, st.st_mtime_ns)
        if key not in self._sha256:
            if len(self._sha256) > MAX_CACHE:
                self._sha256.clear()
            self._sha256[key] = hash_file(path, "sha256")
        return self._sha256[key]

    def entries(self, game: Path, folder: str, wanted) -> list[Path]:
        root = game / folder
        if not root.is_dir():
            return []
        found = [p for p in root.iterdir() if not p.name.startswith(".") and not p.is_symlink() and wanted(p)]
        return sorted(found, key=lambda p: p.name.lower())[:MAX_PACKS]

    def path_of(self, instance_id: str, pack_id: object, folder: str) -> Path:
        """The pack with this id, found by listing. Refuses anything a listing would not show."""
        if not isinstance(pack_id, str) or not pack_id.startswith(f"{folder}/") or pack_id.count("/") != 1:
            raise ValidationError("Bad pack id")
        game = self.game(instance_id)
        name = pack_id.split("/", 1)[1]
        path = safe_join(game, f"{folder}/{name}") if name else None
        if path is None or not (path.is_file() or path.is_dir()) or path.is_symlink() or name.startswith("."):
            raise NotFoundError("That pack is no longer in this instance")
        return path

    def thumbnail(self, instance_id: str, pack_id: str) -> str | None:
        """pack.png as a data: URL, only when its bytes really are a PNG of a sane size. The webview draws it; Python decodes nothing."""
        path = self.path_of(instance_id, pack_id, pack_id.split("/", 1)[0] if pack_id.startswith(SHADER_DIR) else RESOURCE_DIR)
        data = read_icon(path)
        head = parse_head(data[:4096]) if data else None
        if not head or head[0] != "png":
            return None
        return "data:image/png;base64," + base64.b64encode(data).decode("ascii")

    # --- where a file came from ---
    def _java_origin(self, instance_id: str, rel: str, tracked: dict) -> dict:
        entry = tracked.get(rel)
        prov = None
        if self.provenance is not None:
            prov = self.provenance.state(self.game(instance_id), rel, entry)
        if not entry:
            return {"tracked": False, "source": "manual", "project_id": "", "version_id": "", "version": "", "title": "", "prov": prov}
        return {"tracked": True, "source": str(entry.get("source", "")), "project_id": str(entry.get("project_id", "")),
                "version_id": str(entry.get("version_id", "")), "version": clean_text(entry.get("version"), 64),
                "title": clean_text(entry.get("title"), 120), "prov": prov}

    def _horizon_origin(self, game: Path, rel: str, path: Path, notes: dict) -> dict:
        """Status comes from the file and the index, never from the note alone: an imported instance cannot claim anything."""
        note = notes.get(rel)
        base = {"tracked": False, "source": "manual", "project_id": "", "version_id": "", "version": "", "title": "", "prov": dict(MANUAL)}
        project = note.get("project") if isinstance(note, dict) else None
        if not isinstance(project, str) or path.is_dir():
            return base
        base.update(tracked=True, source="registry", project_id=project, version=clean_text(note.get("version"), 64))
        reference = {"source": "registry", "source_name": REGISTRY_NAME}
        sha = self._hash(path)
        if note.get("sha256") != sha:
            base["prov"] = {**reference, "state": "modified", "reason": "The file's hash differs from the one checked when it was installed."}
        elif self.registry is not None and self.registry.find_file(project, sha):
            base["prov"] = {**reference, "state": "verified", "reason": "The registry lists exactly this file."}
        else:
            base["prov"] = {**reference, "state": "unverified", "reason": "The registry no longer lists this file, so it could not be checked."}
        return base

    # --- listings ---
    def _row(self, game: Path, path: Path, folder: str, origin: dict, current) -> dict:
        facts = self.facts(path)
        rel = f"{folder}/{path.name}"
        title = origin.pop("title", "") or (path.stem if path.is_file() else path.name)
        return {"id": rel, "file": path.name, "folder": path.is_dir(), "title": clean_text(title, 120), "description": facts.description,
                "size": self._size(path), "problem": facts.problem, "icon": facts.has_icon, "compat": fit(facts.declared, current),
                "formats": facts.declared.text() if facts.declared else "", **origin}

    def resource(self, instance: dict) -> list[dict]:
        game, current = self.game(instance["id"]), self.formats.of(instance["mc_version"])
        wanted = lambda p: (p.is_file() and p.suffix.lower() == ".zip") or (p.is_dir() and (p / MANIFEST).is_file())   # noqa: E731
        return self._listing(instance, game, RESOURCE_DIR, wanted, current)

    def _listing(self, instance: dict, game: Path, folder: str, wanted, current) -> list[dict]:
        tracked = self.store.read(instance["id"]) if not self.horizon(instance) else {}
        notes = ModStore(game)._sources() if self.horizon(instance) else {}
        rows = []
        for path in self.entries(game, folder, wanted):
            rel = f"{folder}/{path.name}"
            try:
                origin = self._horizon_origin(game, rel, path, notes) if self.horizon(instance) else self._java_origin(instance["id"], rel, tracked)
                rows.append(self._row(game, path, folder, origin, current))
            except OSError:      # it went away while being listed
                continue
        return rows

    def shaders(self, instance: dict) -> list[dict]:
        game = self.game(instance["id"])
        if self.horizon(instance):
            return self._horizon_shaders(instance, game)
        wanted = lambda p: (p.is_file() and p.suffix.lower() == ".zip") or (p.is_dir() and (p / "shaders").is_dir())   # noqa: E731
        rows = self._listing(instance, game, SHADER_DIR, wanted, None)
        for r in rows:
            r.pop("compat", None), r.pop("formats", None)
        return rows

    def _horizon_shaders(self, instance: dict, game: Path) -> list[dict]:
        """Horizon's own packs: .hshader files with what the Mods tab knows about them, and unpacked pack folders."""
        rows = []
        for m in self.horizon_rows(instance) if self.horizon_rows else []:
            if m["kind"] != "shader":
                continue
            signed = m.get("signature") in ("minisign", "registry")
            prov = {"state": "verified", "source": "registry", "source_name": REGISTRY_NAME, "reason": "The registry lists exactly this file."} if signed else dict(MANUAL)
            problem = m.get("error") or (f"Taken down: {m['revoked']}" if m.get("revoked") else "")
            rows.append({"id": m["file"], "file": m["file"].split("/", 1)[1], "folder": False, "title": clean_text(m["name"], 120), "description": clean_text(m.get("description")),
                         "size": m["size"], "problem": clean_text(problem), "icon": False, "tracked": signed, "source": "registry" if m.get("source") == "registry" else "manual",
                         "project_id": m.get("id", ""), "version_id": "", "version": clean_text(m.get("version"), 64), "prov": prov, "update": m.get("update")})
        for path in self.entries(game, SHADER_DIR, lambda p: p.is_dir() and (p / HORIZON_MANIFEST).is_file()):
            rows.append({"id": f"{SHADER_DIR}/{path.name}", "file": path.name, "folder": True, "title": clean_text(path.name, 120), "description": "", "size": self._size(path),
                         "problem": "", "icon": False, "tracked": False, "source": "manual", "project_id": "", "version_id": "", "version": "", "prov": dict(MANUAL)})
        return rows
