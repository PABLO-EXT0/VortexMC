"""Custom skins for offline profiles, kept on this computer only.

Minecraft itself shows skins only for Microsoft accounts, so these appear in VortexMC (Home, Accounts, the skin page).
Files are checked like any untrusted image: PNG signature, IHDR 64x64 or 64x32, size cap. Stored by account id
under `skins_local/`, with the path built through core.security.safe_join. Microsoft accounts keep using `skins.py`
(behind the sign-in flag) and Ely.by accounts `ely_skins.py`; `SkinRouter` sends each call to the right one by account type.
"""
from __future__ import annotations

import base64
import binascii
import hashlib
import logging
import re
import struct
from pathlib import Path

from ..core.errors import FileSystemError, ValidationError
from ..core.fsutil import write_bytes
from ..core.security import safe_join

log = logging.getLogger(__name__)
PNG = b"\x89PNG\r\n\x1a\n"
MAX_SKIN = 256 * 1024          # real skins are a few KB
VARIANTS = ("classic", "slim")
ACCOUNT_ID = re.compile(r"^[A-Za-z0-9_-]{1,64}\Z")


def check_png_skin(data: str) -> bytes:
    """data = the file as base64 text (the UI reads the file the player picked)."""
    try:
        png = base64.b64decode(data, validate=True)
    except (binascii.Error, ValueError, TypeError):
        raise ValidationError("That file could not be read") from None
    if len(png) > MAX_SKIN:
        raise ValidationError("That image is too large for a skin (256 KB at most)")
    if len(png) < 33 or not png.startswith(PNG) or png[12:16] != b"IHDR":
        raise ValidationError("A skin must be a PNG image")
    size = struct.unpack(">II", png[16:24])
    if size not in ((64, 64), (64, 32)):
        raise ValidationError(f"A skin must be 64x64 or 64x32 pixels; this one is {size[0]}x{size[1]}")
    return png


def check_variant(variant: object) -> str:
    if variant not in VARIANTS:
        raise ValidationError("The arm style must be classic or slim")
    return variant


class LocalSkins:
    def __init__(self, folder: Path, accounts, publish=lambda: None):
        self.folder, self.accounts, self.publish = folder, accounts, publish

    def _offline(self, account_id: str) -> dict:
        account = self.accounts.get(account_id)
        if account.get("type") != "offline":
            raise ValidationError("This profile's skin is managed by its Microsoft account")
        return account

    def _file(self, account_id: str) -> Path:
        if not ACCOUNT_ID.match(account_id):
            raise ValidationError("That profile id is not valid")
        return safe_join(self.folder, f"{account_id}.png")

    def _read(self, account_id: str) -> bytes | None:
        path = self._file(account_id)
        try:
            data = path.read_bytes() if path.is_file() else None
        except OSError:
            return None
        if data is None:
            return None
        try:
            return check_png_skin(base64.b64encode(data).decode())   # re-checked on every read: the file could be swapped
        except ValidationError:
            log.warning("Ignoring a custom skin that is no longer a valid skin file")
            return None

    def path_for(self, account_id: str) -> tuple[Path, str] | None:
        """(file, arms) of the custom skin, for a game that draws it itself. None when there is no valid one."""
        account = self._offline(account_id)
        return (self._file(account_id), account.get("variant", "classic")) if self._read(account_id) else None

    def head(self, account_id: str) -> dict | None:
        account = self._offline(account_id)
        data = self._read(account_id)
        return {"data": base64.b64encode(data).decode(), "variant": account.get("variant", "classic")} if data else None

    def profile(self, account_id: str) -> dict:
        account = self._offline(account_id)
        data = self._read(account_id)
        return {"name": account["name"], "skin": base64.b64encode(data).decode() if data else None,
                "variant": account.get("variant", "classic") if data else "classic", "capes": [], "stale": False, "local": True}

    def upload(self, account_id: str, data: str, variant: str) -> dict:
        self._offline(account_id)
        png, variant = check_png_skin(data), check_variant(variant)
        try:
            self.folder.mkdir(parents=True, exist_ok=True)
            write_bytes(self._file(account_id), png)
        except OSError as e:
            raise FileSystemError(f"Could not save the skin: {e}") from e
        # skin_url changes with the picture, so every cached face and model redraws.
        self.accounts.update(account_id, {"skin_url": f"local:{hashlib.sha1(png).hexdigest()[:12]}", "variant": variant})
        self.publish()
        return self.profile(account_id)

    def set_variant(self, account_id: str, variant: str) -> dict:
        self._offline(account_id)
        if self._read(account_id) is None:
            raise ValidationError("Choose a skin first")
        self.accounts.update(account_id, {"variant": check_variant(variant)})
        self.publish()
        return self.profile(account_id)

    def reset(self, account_id: str) -> dict:
        self._offline(account_id)
        self.forget(account_id)
        self.accounts.update(account_id, {"skin_url": None, "variant": "classic"})
        self.publish()
        return self.profile(account_id)

    def forget(self, account_id: str) -> None:
        try:
            self._file(account_id).unlink(missing_ok=True)
        except (OSError, ValidationError):
            log.debug("Could not remove a custom skin", exc_info=True)

    def set_cape(self, *_a, **_k):
        raise ValidationError("Capes need a Microsoft account")


class SkinRouter:
    """Offline profiles -> LocalSkins, Ely.by profiles -> ElySkins, Microsoft profiles -> the Microsoft skins service
    (or its 'not yet' stand-in)."""

    def __init__(self, accounts, local: LocalSkins, remote, ely=None):
        self.accounts, self.local, self.remote, self.ely = accounts, local, remote, ely

    def _for(self, account_id: str):
        kind = self.accounts.get(account_id).get("type")   # NotFoundError for a removed profile
        return self.local if kind == "offline" else self.ely if kind == "elyby" and self.ely else self.remote

    def head(self, account_id):
        return self._for(account_id).head(account_id)

    def profile(self, account_id):
        return self._for(account_id).profile(account_id)

    def upload(self, account_id, data, variant):
        return self._for(account_id).upload(account_id, data, variant)

    def set_variant(self, account_id, variant):
        return self._for(account_id).set_variant(account_id, variant)

    def reset(self, account_id):
        return self._for(account_id).reset(account_id)

    def set_cape(self, account_id, cape_id=None):
        return self._for(account_id).set_cape(account_id, cape_id)

    def forget(self, account_id):
        self.local.forget(account_id)
        if self.ely:
            self.ely.forget(account_id)

    def look(self, account: dict, refresh: bool = False) -> dict:
        """What a game that draws offline skins itself needs for this account: {"skin": path, "model": "classic"|"slim"},
        or {} when it has none (Microsoft accounts play with their own session). `refresh` asks Ely.by again first when its copy is old."""
        kind = account.get("type")
        try:
            if kind == "elyby" and self.ely:
                if refresh and self.ely.is_stale(account["id"]):
                    try:
                        self.ely.refresh(account["id"])
                    except Exception as e:   # outage or an odd image: the copy already here is used
                        log.info("Ely.by skin refresh: %s", type(e).__name__)
                found = self.ely.path_for(account["id"])
            elif kind == "offline":
                found = self.local.path_for(account["id"])
            else:
                found = None
        except (ValidationError, OSError):
            found = None
        return {"skin": str(found[0]), "model": found[1]} if found else {}
