"""Microsoft tokens, per account, in the system keychain and nowhere else on disk.

No keychain, or one that refuses a write: the tokens stay in this process's memory, so the player is signed in until
the launcher closes and is told so. There is no file fallback. A keychain that cannot be read raises VaultError
instead of looking empty, so a locked keychain never reads as "signed out" and nothing overwrites what it holds.
"""
from __future__ import annotations

import json
import logging
import os
import secrets as random
import sys
import threading
from pathlib import Path

from ..core.errors import VortexError
from ..core.fsutil import read_json
from ..core.security import register_secret

log = logging.getLogger(__name__)

SERVICE = "VortexMC"
# Windows Credential Manager holds about 1280 characters per item. Elsewhere one item: each is a consent prompt on macOS.
CHUNK = 1000 if sys.platform == "win32" else 1_000_000
TOKEN_FIELDS = ("refresh_token", "token")
CREDENTIALS_FULL = 8   # ERROR_NOT_ENOUGH_MEMORY: the Credential Manager store is full, whatever the computer's memory


class VaultError(VortexError):
    code = "keychain"


def system_keyring():
    """The keyring module if a real backend is present, else None. VORTEXMC_TOKEN_STORE=memory skips it."""
    if os.environ.get("VORTEXMC_TOKEN_STORE") == "memory":
        return None
    try:
        import keyring
        return keyring if keyring.get_keyring().priority > 0 else None
    except Exception as e:  # any backend can fail on import on a minimal desktop
        log.info("No system keychain: %s", type(e).__name__)
        return None


def _hide(secrets: dict) -> None:
    for name in TOKEN_FIELDS:
        register_secret(secrets.get(name))


class TokenVault:
    def __init__(self, ring=None, *, chunk: int = CHUNK):
        self._ring = ring if ring is not None else system_keyring()
        self._chunk = chunk
        self._memory: dict[str, dict] = {}    # no keychain, or newer than what the keychain refused
        self._lock = threading.RLock()
        self.unsaved = ""                     # "" | "refused" | "full": the last write that stayed in memory

    @property
    def kind(self) -> str:
        return "keychain" if self._ring else "memory"

    # The pointer item `<id>.n` is written last and names the generation, so a write cut short leaves the old one whole.
    def _pointer(self, account_id: str) -> tuple[str, int] | None:
        raw = self._ring.get_password(SERVICE, f"{account_id}.n")
        if not raw:
            return None
        generation, _, count = raw.rpartition(":")
        return generation, int(count)

    @staticmethod
    def _key(account_id: str, generation: str, index: int) -> str:
        return f"{account_id}.{generation}.{index}" if generation else f"{account_id}.{index}"

    def _ring_get(self, account_id: str) -> dict | None:
        pointer = self._pointer(account_id)
        if pointer is None:
            return None
        parts = [self._ring.get_password(SERVICE, self._key(account_id, pointer[0], i)) for i in range(pointer[1])]
        if None in parts:
            raise ValueError("missing piece")
        data = json.loads("".join(parts))
        if not isinstance(data, dict):
            raise ValueError("not an object")
        return data

    def _ring_put(self, account_id: str, text: str) -> None:
        old = self._pointer(account_id)
        generation = random.token_hex(3)
        parts = [text[i:i + self._chunk] for i in range(0, len(text), self._chunk)]
        for i, part in enumerate(parts):
            self._ring.set_password(SERVICE, self._key(account_id, generation, i), part)
        self._ring.set_password(SERVICE, f"{account_id}.n", f"{generation}:{len(parts)}")
        if old:
            self._ring_forget(account_id, old)

    def _ring_forget(self, account_id: str, pointer: tuple[str, int]) -> None:
        for i in range(pointer[1]):
            try:
                self._ring.delete_password(SERVICE, self._key(account_id, pointer[0], i))
            except Exception as e:   # leftovers are checked by the caller of delete, never logged by value
                log.debug("Keychain delete: %s", type(e).__name__)

    def get(self, account_id: str) -> dict | None:
        with self._lock:
            if account_id in self._memory:
                return dict(self._memory[account_id])
            if not self._ring:
                return None
            try:
                found = self._ring_get(account_id)
            except Exception as e:  # locked keychain, cancelled prompt, damaged item
                log.warning("Keychain read failed: %s", type(e).__name__)
                raise VaultError("The system keychain could not be read. Unlock it and try again.") from None
            if found:
                _hide(found)
            return found

    def put(self, account_id: str, secrets: dict) -> bool:
        """True when the keychain took it. False: it lives in memory until the launcher closes."""
        with self._lock:
            _hide(secrets)
            self.unsaved = ""
            if self._ring:
                try:
                    self._ring_put(account_id, json.dumps(secrets))
                    self._memory.pop(account_id, None)
                    return True
                except Exception as e:
                    full = sys.platform == "win32" and getattr(e, "winerror", None) == CREDENTIALS_FULL
                    self.unsaved = "full" if full else "refused"
                    log.warning("Keychain write failed, keeping the sign-in in memory: %s", type(e).__name__)
            self._memory[account_id] = dict(secrets)
            return False

    def delete(self, account_id: str) -> None:
        """Gone from memory and the keychain, or VaultError: a sign-out that failed must not look done."""
        with self._lock:
            self._memory.pop(account_id, None)
            if not self._ring:
                return
            try:
                pointer = self._pointer(account_id)
                if pointer is None:
                    return
                self._ring_forget(account_id, pointer)
                self._ring.delete_password(SERVICE, f"{account_id}.n")
                gone = self._ring.get_password(SERVICE, f"{account_id}.n") is None
            except Exception as e:
                log.warning("Keychain delete failed: %s", type(e).__name__)
                gone = False
            if not gone:
                raise VaultError("The system keychain refused to remove this sign-in. Unlock it and try again.")

    def adopt_file(self, path: Path) -> int:
        """Moves a tokens.json left by a build from before M20 into the vault, then removes the file."""
        if not path.is_file():
            return 0
        data = read_json(path)
        found = {k: v for k, v in data.items() if isinstance(v, dict)} if isinstance(data, dict) else {}
        for account_id, secrets in found.items():
            self.put(account_id, secrets)
        path.unlink(missing_ok=True)
        return len(found)
