"""Microsoft tokens, per account: the system keychain when there is one, else a file only this user can read."""
from __future__ import annotations

import json
import logging
import os
import threading
from pathlib import Path

from ..core.fsutil import read_json, write_private

log = logging.getLogger(__name__)

SERVICE = "VortexMC"
CHUNK = 1000  # Windows Credential Manager holds about 1280 characters per item; refresh tokens can be longer


def system_keyring():
    """The keyring module if a real backend is present, else None. VORTEXMC_TOKEN_STORE=file skips it."""
    if os.environ.get("VORTEXMC_TOKEN_STORE") == "file":
        return None
    try:
        import keyring
        return keyring if keyring.get_keyring().priority > 0 else None
    except Exception as e:  # any backend can fail on import on a minimal desktop
        log.info("No system keychain: %s", e)
        return None


class TokenVault:
    def __init__(self, path: Path, ring=None):
        self.path = path
        self._ring = ring if ring is not None else system_keyring()
        self._lock = threading.RLock()

    @property
    def kind(self) -> str:
        return "keychain" if self._ring else "file"

    def _ring_get(self, account_id: str) -> str | None:
        count = self._ring.get_password(SERVICE, f"{account_id}.n")
        if not count:
            return None
        parts = [self._ring.get_password(SERVICE, f"{account_id}.{i}") for i in range(int(count))]
        return None if None in parts else "".join(parts)

    def _ring_put(self, account_id: str, text: str) -> None:
        old = self._ring.get_password(SERVICE, f"{account_id}.n")
        parts = [text[i:i + CHUNK] for i in range(0, len(text), CHUNK)]
        for i, part in enumerate(parts):
            self._ring.set_password(SERVICE, f"{account_id}.{i}", part)
        self._ring.set_password(SERVICE, f"{account_id}.n", str(len(parts)))
        for i in range(len(parts), int(old or 0)):
            self._ring_forget(f"{account_id}.{i}")

    def _ring_forget(self, key: str) -> None:
        try:
            self._ring.delete_password(SERVICE, key)
        except Exception as e:
            log.debug("Keychain delete: %s", e)

    def _file(self) -> dict:
        data = read_json(self.path)
        return data if isinstance(data, dict) else {}

    def get(self, account_id: str) -> dict | None:
        with self._lock:
            if self._ring:
                try:
                    text = self._ring_get(account_id)
                    if text:
                        return json.loads(text)
                except Exception as e:  # locked keychain, cancelled prompt, damaged item
                    log.warning("Keychain read failed: %s", type(e).__name__)
            found = self._file().get(account_id)
            return found if isinstance(found, dict) else None

    def put(self, account_id: str, secrets: dict) -> None:
        with self._lock:
            if self._ring:
                try:
                    self._ring_put(account_id, json.dumps(secrets))
                    self._drop_from_file(account_id)
                    return
                except Exception as e:
                    log.warning("Keychain write failed, using the private file: %s", type(e).__name__)
            data = self._file()
            data[account_id] = secrets
            write_private(self.path, json.dumps(data).encode("utf-8"))

    def _drop_from_file(self, account_id: str) -> None:
        data = self._file()
        if account_id in data:
            del data[account_id]
            write_private(self.path, json.dumps(data).encode("utf-8"))

    def delete(self, account_id: str) -> None:
        with self._lock:
            if self._ring:
                try:
                    count = int(self._ring.get_password(SERVICE, f"{account_id}.n") or 0)
                    for i in range(count):
                        self._ring_forget(f"{account_id}.{i}")
                    self._ring_forget(f"{account_id}.n")
                except Exception as e:
                    log.warning("Keychain delete failed: %s", type(e).__name__)
            self._drop_from_file(account_id)
