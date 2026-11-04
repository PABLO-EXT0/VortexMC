"""The server list of an instance: `minecraft/servers.dat` (uncompressed NBT, the format the game itself writes).

Editing happens only while the game is stopped (it rewrites the file on exit). The old file is kept as servers.dat_old,
the same name the game uses, and the new one is moved into place whole. Names and addresses are untrusted text.
"""
from __future__ import annotations

import base64
import os
import shutil
from pathlib import Path
from typing import Callable

from ..core import nbt
from ..core.errors import FileSystemError, ValidationError
from .instances import Instances
from .server_ping import MAX_SERVERS, MAX_FAVICON, parse_address, ping_many

MAX_FILE = 4 * 1024 * 1024


def _clean_name(value: object) -> str:
    name = "".join(c for c in value if c.isprintable()).strip() if isinstance(value, str) else ""
    if not name or len(name) > 64:
        raise ValidationError("Give the server a name of up to 64 characters")
    return name


def _address(value: object) -> str:
    host, port = parse_address(value)
    return f"[{host}]:{port}" if ":" in host and port != 25565 else f"[{host}]" if ":" in host else host if port == 25565 else f"{host}:{port}"


class Servers:
    def __init__(self, instances: Instances, is_active: Callable[[str], bool]):
        self.instances, self.is_active = instances, is_active

    def file(self, instance_id: str) -> Path:
        if self.instances.get(instance_id).get("type") == "horizon":
            raise ValidationError("Horizon has its own server list, so VortexMC does not edit it here.")
        return self.instances.game_dir(instance_id) / "servers.dat"

    def _read(self, instance_id: str) -> tuple[str, dict, list]:
        path = self.file(instance_id)
        if not path.is_file() or path.is_symlink():
            entries = nbt.NbtList([], 10)
            return "", {"servers": entries}, entries
        try:
            if path.stat().st_size > MAX_FILE:
                raise ValidationError("servers.dat is too large")
            name, root = nbt.loads(path.read_bytes())
        except OSError as e:
            raise FileSystemError(f"Could not read the server list: {e}") from e
        entries = root.get("servers")
        if not isinstance(entries, nbt.NbtList):
            entries = nbt.NbtList([], 10)
            root["servers"] = entries
        entries[:] = [e for e in entries if isinstance(e, dict)][:MAX_SERVERS * 4]
        return name, root, entries

    def list(self, instance_id: str) -> list[dict]:
        out = []
        for i, e in enumerate(self._read(instance_id)[2]):
            name, ip = e.get("name"), e.get("ip")
            out.append({"index": i, "name": "".join(c for c in name if c.isprintable())[:64] if isinstance(name, str) else "",
                        "address": ip[:260] if isinstance(ip, str) else "", "hidden": bool(e.get("hidden")), "icon": _icon(e.get("icon"))})
        return out

    def _write(self, instance_id: str, name: str, root: dict) -> None:
        if self.is_active(instance_id):
            raise ValidationError("Stop the game first. It rewrites the server list when it exits.")
        path = self.file(instance_id)
        tmp = path.with_name("servers.dat_new")
        try:
            path.parent.mkdir(parents=True, exist_ok=True)
            tmp.write_bytes(nbt.dumps(name, root))
            if path.is_file():
                shutil.copy2(path, path.with_name("servers.dat_old"))
            os.replace(tmp, path)
        except OSError as e:
            raise FileSystemError(f"Could not save the server list: {e}") from e
        finally:
            tmp.unlink(missing_ok=True)

    def add(self, instance_id: str, name: object, address: object) -> list[dict]:
        root_name, root, entries = self._read(instance_id)
        if len(entries) >= MAX_SERVERS:
            raise ValidationError(f"The list can hold {MAX_SERVERS} servers")
        entries.append({"name": _clean_name(name), "ip": _address(address)})
        self._write(instance_id, root_name, root)
        return self.list(instance_id)

    def update(self, instance_id: str, index: int, name: object, address: object) -> list[dict]:
        root_name, root, entries = self._read(instance_id)
        entry = self._at(entries, index)
        entry["name"], entry["ip"] = _clean_name(name), _address(address)
        self._write(instance_id, root_name, root)
        return self.list(instance_id)

    def remove(self, instance_id: str, index: int) -> list[dict]:
        root_name, root, entries = self._read(instance_id)
        self._at(entries, index)
        del entries[index]
        self._write(instance_id, root_name, root)
        return self.list(instance_id)

    @staticmethod
    def _at(entries: list, index: int) -> dict:
        if not 0 <= index < len(entries):
            raise ValidationError("That server is no longer in the list")
        return entries[index]

    def ping(self, instance_id: str, indices: list[int] | None) -> dict[int, dict]:
        """{index: result} for the chosen servers (all when None). Addresses are read from the file, never from the UI."""
        rows = self.list(instance_id)
        chosen = [r for r in rows if indices is None or r["index"] in indices][:MAX_SERVERS]
        return {r["index"]: res for r, res in zip(chosen, ping_many([r["address"] for r in chosen]))}


def _icon(value: object) -> str:
    if not isinstance(value, str) or len(value) > MAX_FAVICON * 2:
        return ""
    try:
        raw = base64.b64decode(value, validate=True)
    except ValueError:
        return ""
    return f"data:image/png;base64,{value}" if len(raw) <= MAX_FAVICON and raw.startswith(b"\x89PNG\r\n\x1a\n") else ""
