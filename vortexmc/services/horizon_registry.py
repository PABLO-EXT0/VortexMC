"""Horizon's registry (horizon-rust/horizon-mods): reading index.json and installing from it.

Format and checks are docs/api/mod-index.md. The index is untrusted data from an allowed host: every field is
validated on use, a download must have the exact URL shape the docs allow, and a file is placed only after its size,
SHA-256, signature (required when the project has a key) and its own manifest all match the entry.
"""
from __future__ import annotations

import json
import logging
import re
import time
import zipfile
from pathlib import Path

from ..core.errors import NetworkError, NotFoundError, ValidationError, VortexError
from ..core.fsutil import write_bytes
from ..core.security import hash_file
from ..core.tasks import SubTask, Task
from .downloader import Downloader, Item
from .horizon_bundle import ID, PACK, BadBundle, Info, extract_override, read_file
from .horizon_store import ModStore
from .minisign import BadSignature, check, read_key
from .net import fetch_bytes

log = logging.getLogger(__name__)

INDEX_URL = "https://horizon-rust.github.io/horizon-mods/index.json"
PROJECT_URL = "https://github.com/horizon-rust/horizon-mods"
TTL = 600.0
MAX_INDEX = 16 * 1024 ** 2
MAX_DOWNLOAD = 64 * 1024 ** 2
KIND_EXT = {"mod": ".hmod", "native-mod": ".hnmod", "modpack": ".hpack", "shader": ".hshader", "resourcepack": ".zip"}
ASSET = r"[A-Za-z0-9._+-]+"
URLS = (re.compile(rf"^https://github\.com/horizon-rust/horizon-mods/releases/download/{ASSET}/{ASSET}\Z"),
        re.compile(rf"^https://github\.com/{ASSET}/{ASSET}/releases/download/{ASSET}/{ASSET}\Z"))
FILE_NAME = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._+-]{0,127}\Z")
SHA256 = re.compile(r"^[0-9a-f]{64}\Z")
NATIVE_API = re.compile(r"^native-1/([0-9a-f]{40})/([0-9a-f]{40})\Z")
PERMISSION = {"native-mod": "Compiled into the game. It runs with your account's full access to this computer.",
              "mod": "May add blocks, items, mob effects and entity types to your worlds.",
              "modpack": "Installs the registry mods it lists into this instance.",
              "shader": "Changes how the game draws. Shader packs run on your graphics card.",
              "resourcepack": "Changes textures and sounds. Resource packs hold only data."}


class Registry:
    def __init__(self, folder: Path, downloader: Downloader, *, url: str = INDEX_URL):
        self.cache, self.work = folder / "index.json", folder / "downloads"
        self.dl, self.url = downloader, url
        self._index: dict | None = None
        self._read_at = 0.0

    # --- the index ---
    def _parse(self, raw: bytes) -> dict:
        try:
            data = json.loads(raw)
        except ValueError as e:
            raise NetworkError("Horizon's registry sent a file VortexMC cannot read") from e
        if not isinstance(data, dict) or not isinstance(data.get("projects"), list):
            raise NetworkError("Horizon's registry sent a file VortexMC cannot read")
        if not isinstance(data.get("schema"), int) or data["schema"] > 1:
            raise VortexError("Horizon's registry uses a newer format. Update VortexMC.")
        return data

    def index(self, refresh: bool = True) -> dict:
        """At most every ten minutes from the network; the last copy when offline or when `refresh` is off."""
        now = time.monotonic()
        if self._index is not None and (not refresh or now - self._read_at < TTL):
            return self._index
        if refresh:
            try:
                raw = fetch_bytes(self.url, limit=MAX_INDEX)
                self._index, self._read_at = self._parse(raw), now
                write_bytes(self.cache, raw)
                return self._index
            except (NetworkError, OSError) as e:
                if self._index is None and not self.cache.is_file():
                    raise
                log.info("Using the saved registry index: %s", e)
        if self._index is None and self.cache.is_file():
            try:
                self._index, self._read_at = self._parse(self.cache.read_bytes()), now if refresh else 0.0
            except (OSError, VortexError) as e:
                log.warning("The saved registry index is damaged: %s", e)
        return self._index or {"schema": 1, "projects": [], "revoked": []}

    def _projects(self, refresh: bool = True) -> list[dict]:
        return [p for p in self.index(refresh)["projects"] if isinstance(p, dict) and isinstance(p.get("id"), str) and ID.match(p["id"])]

    def project(self, project_id: str) -> dict:
        for p in self._projects():
            if p["id"] == project_id:
                return p
        raise NotFoundError("Horizon's registry does not list that project")

    def revoked(self, mod_id: str, sha256: str, refresh: bool = False) -> str | None:
        for r in self.index(refresh).get("revoked") or []:
            if isinstance(r, dict) and r.get("id") == mod_id and (not r.get("sha256") or r.get("sha256") == sha256):
                return str(r.get("reason") or "It was taken down.")[:300]
        return None

    @staticmethod
    def _versions(project: dict) -> list[dict]:
        return [v for v in project.get("versions") or [] if isinstance(v, dict) and isinstance(v.get("file"), dict)]

    def find_file(self, mod_id: str, sha256: str) -> tuple[dict, dict] | None:
        """The registry entry of exactly these bytes, from the saved index (no network)."""
        for p in self._projects(False):
            if p["id"] == mod_id:
                for v in self._versions(p):
                    if v["file"].get("sha256") == sha256:
                        return p, v
        return None

    def signature_status(self, mod_id: str, sha256: str, path: Path) -> str:
        """minisign | registry | unsigned, from the file and the index, never from a note in the instance."""
        found = self.find_file(mod_id, sha256)
        if found is None:
            return "unsigned"
        project, version = found
        if project.get("key"):
            try:
                check(path.read_bytes(), version["file"].get("signature"), read_key(project["key"]))
                return "minisign"
            except (BadSignature, OSError):
                return "unsigned"
        return "registry"

    def search(self, query: str, kind: str, game: str) -> list[dict]:
        words = query.lower().split()
        hits = []
        for p in self._projects():
            if p.get("kind") not in KIND_EXT or (kind and p.get("kind") != kind):
                continue
            text = " ".join(str(p.get(k) or "") for k in ("id", "name", "summary")).lower() + " " + " ".join(map(str, p.get("authors") or []))
            version = self._newest(p, game)
            if version is None or not all(w in text for w in words):
                continue
            hits.append(self._hit(p, version))
        hits.sort(key=lambda h: (-int(h["downloads"]), h["title"].lower()))
        return hits[:60]

    def _newest(self, project: dict, game: str) -> dict | None:
        for v in self._versions(project):
            if (not game or v.get("game") in (None, game)) and not self.revoked(project["id"], str(v["file"].get("sha256")), False):
                return v
        return None

    @staticmethod
    def _text(value: object, limit: int) -> str:
        return value[:limit] if isinstance(value, str) else ""

    def _hit(self, p: dict, v: dict) -> dict:
        authors = [a for a in (p.get("authors") or []) if isinstance(a, str)]
        api = NATIVE_API.match(str(v.get("api") or ""))
        downloads, source = p.get("downloads"), self._text(p.get("source"), 300)
        return {"id": p["id"], "kind": p["kind"], "source": "horizon", "title": self._text(p.get("name"), 120) or p["id"],
                "summary": self._text(p.get("summary"), 200), "author": ", ".join(authors)[:80], "version": self._text(v.get("version"), 64),
                "license": self._text(p.get("license"), 60), "downloads": downloads if isinstance(downloads, int) else 0,
                "signed": bool(p.get("key")), "permission": PERMISSION[p["kind"]], "commit": api[1][:7] if api else "",
                "official": authors == ["Horizon"] and source.startswith("https://github.com/horizon-rust/"),
                "page": source if source.startswith("https://") else PROJECT_URL}

    # --- installing ---
    def _fetch(self, project: dict, version: dict, task: Task | SubTask, span: tuple[float, float]) -> Path:
        info = version["file"]
        name, url, size, sha256 = info.get("name"), info.get("url"), info.get("size"), info.get("sha256")
        ext = KIND_EXT.get(str(project.get("kind")))
        if not (ext and isinstance(name, str) and FILE_NAME.match(name) and name.endswith(ext)):
            raise ValidationError("The registry lists a file with an unsafe name, so it was not downloaded")
        if not (isinstance(url, str) and any(u.match(url) for u in URLS) and url.rsplit("/", 1)[1] == name):
            raise ValidationError("The registry lists a download address VortexMC does not accept")
        if not (isinstance(sha256, str) and SHA256.match(sha256) and isinstance(size, int) and 0 < size <= MAX_DOWNLOAD):
            raise ValidationError("The registry lists no valid checksum or size for this file")
        if reason := self.revoked(project["id"], sha256):
            raise ValidationError(f"This file was taken down: {reason}")
        path = self.work / sha256[:16] / name
        self.dl.run([Item(url, path, size=size, sha256=sha256)], task, label=self._text(project.get("name"), 80) or name, span=span, thorough=True)
        return path

    def verify_download(self, path: Path, project: dict, version: dict) -> None:
        """Size, SHA-256 and, when the project has a key, its signature."""
        spec = version["file"]
        if path.stat().st_size != spec.get("size") or hash_file(path, "sha256") != spec.get("sha256"):
            raise BadSignature("The download does not match the registry's checksum")
        if project.get("key"):
            check(path.read_bytes(), spec.get("signature"), read_key(project["key"]))

    def verify(self, path: Path, project: dict, version: dict) -> Info:
        """check_file's list from mod-index.md, on the bytes that are about to be installed."""
        self.verify_download(path, project, version)
        info = read_file(path)
        if info.id != project["id"] or info.version != version.get("version"):
            raise BadBundle("The file says it is a different mod than the registry lists")
        if info.native:
            if version.get("api") != f"native-1/{info.native.horizon}/{info.native.mixins}" or version.get("game") not in (None, info.native.game):
                raise BadBundle("The file pins other commits than the registry lists")
        elif version.get("api") and info.manifest.get("api") not in (None, version["api"]) and info.kind == "content":
            raise BadBundle("The file's API differs from what the registry lists")
        return info

    def install(self, store: ModStore, project_id: str, task: Task | SubTask, game: str) -> Info:
        project = self.project(project_id)
        version = self._newest(project, game)
        if version is None or project.get("kind") not in KIND_EXT:
            raise VortexError("This project has no version VortexMC can install")
        path = self._fetch(project, version, task, (0.0, 0.8))
        info = self.verify(path, project, version)
        if info.kind == "pack":
            self._install_pack(store, path, info, task)
        return store.add(path, {"source": "registry", "project": project_id, "version": info.version})

    def _install_pack(self, store: ModStore, path: Path, info: Info, task: Task | SubTask) -> None:
        """A pack's mods each come from the index, checked like any registry file; a taken-down mod stops all of it.
        Overrides are copied on the first install only, so the player's changes survive updates."""
        wanted = info.manifest.get("mods", [])
        chosen = []
        for m in wanted:   # all checked before anything is installed
            project = self.project(m["id"])
            version = next((v for v in self._versions(project) if v.get("version") == m["version"] and v["file"].get("sha256") == m["sha256"]), None)
            if version is None:
                raise ValidationError(f"The pack needs {m['id']} {m['version']}, which the registry no longer lists")
            if reason := self.revoked(m["id"], m["sha256"]):
                raise ValidationError(f"The pack needs {m['id']}, which was taken down: {reason}")
            chosen.append((m, project, version))
        fresh = not any(r["kind"] == "pack" and r["id"] == info.id for r in store.rows())
        for n, (m, project, version) in enumerate(chosen):
            task.update(0.8 + 0.15 * n / max(1, len(chosen)), f"Installing {m['id']}")
            mod_path = self._fetch(project, version, SubTask(task, 0.8, 0.8), (0.0, 1.0))
            got = store.add_from_pack(mod_path, self.verify(mod_path, project, version), m.get("on", True) is not False)
            log.info("Pack %s installed %s", info.id, got)
        if fresh:
            with zipfile.ZipFile(path) as zf:
                for name in zf.namelist():
                    if name.startswith("overrides/") and not name.endswith("/") and name != PACK:
                        extract_override(zf, name, store.game_dir)
