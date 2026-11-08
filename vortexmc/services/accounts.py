"""The account list on disk. Holds no secrets: Microsoft and Ely.by tokens live in tokenvault, sign-in in sessions and ely_sessions."""
from __future__ import annotations

import hashlib
import re
import threading
import uuid
from pathlib import Path

from ..core.errors import NotFoundError, ValidationError
from ..core.fsutil import read_json_backup, write_json

NAME = re.compile(r"^[A-Za-z0-9_]{3,16}\Z")


def offline_uuid(name: str) -> str:
    """The id the game itself derives for an offline player, so saves line up across launchers."""
    digest = hashlib.md5(f"OfflinePlayer:{name}".encode("utf-8")).digest()
    return uuid.UUID(bytes=digest, version=3).hex


class Accounts:
    def __init__(self, path: Path):
        self.path = path
        self._lock = threading.RLock()

    def _load(self) -> dict:
        data = read_json_backup(self.path)
        if not isinstance(data, dict) or not isinstance(data.get("accounts"), list):
            return {"accounts": [], "active": None}
        return data

    def list(self) -> dict:
        with self._lock:
            return self._load()

    def add_offline(self, name: str) -> dict:
        if not NAME.match(name):
            raise ValidationError("Player names are 3 to 16 letters, digits or underscores")
        with self._lock:
            data = self._load()
            if any(a["name"].lower() == name.lower() and a["type"] == "offline" for a in data["accounts"]):
                raise ValidationError(f"{name} already exists")
            account = {"id": uuid.uuid4().hex[:12], "type": "offline", "name": name, "uuid": offline_uuid(name)}
            data["accounts"].append(account)
            data["active"] = data["active"] or account["id"]
            write_json(self.path, data, backup=True)
            return data

    def remove(self, account_id: str) -> dict:
        with self._lock:
            data = self._load()
            rest = [a for a in data["accounts"] if a["id"] != account_id]
            if len(rest) == len(data["accounts"]):
                raise NotFoundError("That account no longer exists")
            data["accounts"] = rest
            if data["active"] == account_id:
                data["active"] = rest[0]["id"] if rest else None
            write_json(self.path, data, backup=True)
            return data

    def set_active(self, account_id: str) -> dict:
        with self._lock:
            data = self._load()
            if not any(a["id"] == account_id for a in data["accounts"]):
                raise NotFoundError("That account no longer exists")
            data["active"] = account_id
            write_json(self.path, data, backup=True)
            return data

    def save_microsoft(self, fields: dict, activate: bool = True) -> dict:
        """Add a signed-in profile, or update the one with the same uuid, and make it active unless told not to."""
        return self.save_signed_in("microsoft", fields, activate)

    def save_signed_in(self, kind: str, fields: dict, activate: bool = True) -> dict:
        """The same for any account whose sign-in is kept elsewhere (microsoft, elyby): matched by type and uuid."""
        with self._lock:
            data = self._load()
            account = next((a for a in data["accounts"] if a["type"] == kind and a["uuid"] == fields["uuid"]), None)
            if account is None:
                account = {"id": uuid.uuid4().hex[:12], "type": kind}
                data["accounts"].append(account)
            account.update(fields)
            if activate:
                data["active"] = account["id"]
            write_json(self.path, data, backup=True)
            return account

    def update(self, account_id: str, fields: dict) -> None:
        with self._lock:
            data = self._load()
            for account in data["accounts"]:
                if account["id"] == account_id:
                    account.update(fields)
                    write_json(self.path, data, backup=True)
                    return

    def get(self, account_id: str) -> dict:
        found = next((a for a in self.list()["accounts"] if a["id"] == account_id), None)
        if found is None:
            raise NotFoundError("That account no longer exists")
        return found

    def active(self) -> dict | None:
        data = self.list()
        return next((a for a in data["accounts"] if a["id"] == data["active"]), None)
