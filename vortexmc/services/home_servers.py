"""The servers a player adds on Home: name + address only, kept in home_servers.json.

Separate from every instance's servers.dat on purpose: packs can ship a servers.dat, these cannot. Pinging only
ever contacts addresses saved here, which the player typed themselves.
"""
from __future__ import annotations

import json
import logging
import os
import threading
import uuid
from pathlib import Path

from ..core.errors import FileSystemError, ValidationError
from .server_ping import parse_address, ping_many
from .servers import _address, _clean_name

log = logging.getLogger(__name__)
MAX_SERVERS = 12


class HomeServers:
    def __init__(self, path: Path):
        self.path = path
        self._lock = threading.Lock()

    def list(self) -> list[dict]:
        try:
            rows = json.loads(self.path.read_text(encoding="utf-8")) if self.path.is_file() else []
        except (OSError, ValueError):
            log.warning("home_servers.json could not be read; starting with an empty list")
            return []
        out = []
        for r in rows if isinstance(rows, list) else []:
            if isinstance(r, dict) and isinstance(r.get("id"), str) and isinstance(r.get("name"), str) and isinstance(r.get("address"), str):
                try:
                    out.append({"id": r["id"][:16], "name": _clean_name(r["name"]), "address": _address(r["address"])})
                except ValidationError:
                    continue
        return out[:MAX_SERVERS]

    def _save(self, rows: list[dict]) -> list[dict]:
        tmp = self.path.with_suffix(".tmp")
        try:
            tmp.write_text(json.dumps(rows), encoding="utf-8")
            os.replace(tmp, self.path)
        except OSError as e:
            raise FileSystemError(f"Could not save the server list: {e}") from e
        return rows

    def add(self, name: object, address: object) -> list[dict]:
        with self._lock:
            rows = self.list()
            if len(rows) >= MAX_SERVERS:
                raise ValidationError(f"Home keeps up to {MAX_SERVERS} servers. Remove one first.")
            new = {"id": uuid.uuid4().hex[:8], "name": _clean_name(name), "address": _address(address)}
            parse_address(new["address"])
            return self._save([*rows, new])

    def remove(self, server_id: str) -> list[dict]:
        with self._lock:
            rows = self.list()
            if not any(r["id"] == server_id for r in rows):
                raise ValidationError("That server is no longer in the list")
            return self._save([r for r in rows if r["id"] != server_id])

    def get(self, server_id: str) -> dict:
        row = next((r for r in self.list() if r["id"] == server_id), None)
        if row is None:
            raise ValidationError("That server is no longer in the list")
        return row

    def ping(self) -> dict[str, dict]:
        rows = self.list()
        return {r["id"]: res for r, res in zip(rows, ping_many([r["address"] for r in rows]))}
