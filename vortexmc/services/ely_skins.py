"""The skin of an Ely.by account, read from Ely.by's skin system and kept as a copy on this computer.

Ely.by owns the skin: it is changed on ely.by, so every change call here says so. VortexMC only reads it, for its own
screens (Home, Accounts, the skin page) and to hand to Horizon, which cannot sign in to Ely.by and plays under the
name. The copy is checked like any untrusted image (PNG, 64x64 or 64x32, size cap) each time it is read.
`SkinRouter` sends the calls of `elyby` accounts here.
"""
from __future__ import annotations

import base64
import hashlib
import logging
import time
from pathlib import Path
from urllib.parse import quote

from ..core.errors import FileSystemError, NetworkError, ValidationError
from ..core.fsutil import write_bytes
from ..core.security import safe_join
from .local_skins import ACCOUNT_ID, MAX_SKIN, check_png_skin
from .net import api_call, fetch_bytes

log = logging.getLogger(__name__)
SKIN_SYSTEM = "https://skinsystem.ely.by"
MANAGE_URL = "https://ely.by/skins"
MANAGED = "Skins of an Ely.by account are changed on ely.by."
FRESH_FOR = 3600      # seconds a copy counts as current when a game is about to start with it


class ElySkins:
    def __init__(self, folder: Path, accounts, publish=lambda: None):
        self.folder, self.accounts, self.publish = folder, accounts, publish

    def _ely(self, account_id: str) -> dict:
        account = self.accounts.get(account_id)
        if account.get("type") != "elyby":
            raise ValidationError("This is not an Ely.by account")
        return account

    def _file(self, account_id: str) -> Path:
        if not ACCOUNT_ID.match(account_id):
            raise ValidationError("That profile id is not valid")
        return safe_join(self.folder, f"{account_id}.png")

    def _read(self, account_id: str) -> bytes | None:
        try:
            path = self._file(account_id)
            data = path.read_bytes() if path.is_file() else None
            return check_png_skin(base64.b64encode(data).decode()) if data else None   # re-checked: the file could be swapped
        except (OSError, ValidationError):
            return None

    def path_for(self, account_id: str) -> tuple[Path, str] | None:
        """(file, arms) of the copy, for a game that draws it itself. None when there is none."""
        account = self._ely(account_id)
        return (self._file(account_id), account.get("variant", "classic")) if self._read(account_id) else None

    def is_stale(self, account_id: str) -> bool:
        """No copy, or one older than an hour: worth asking Ely.by again before a game draws it."""
        try:
            return time.time() - self._file(account_id).stat().st_mtime > FRESH_FOR
        except (OSError, ValidationError):
            return True

    def refresh(self, account_id: str) -> bytes | None:
        """Asks Ely.by for the current skin and keeps a copy. None when the account has none (or an unusable one)."""
        account = self._ely(account_id)
        _, body = api_call("GET", f"{SKIN_SYSTEM}/textures/{quote(account['name'], safe='')}", label="the Ely.by skin system")
        skin = body.get("SKIN") if isinstance(body.get("SKIN"), dict) else {}
        url = skin.get("url")
        if not isinstance(url, str) or not url:
            return self._none(account_id, account)
        arms = "slim" if (skin.get("metadata") or {}).get("model") == "slim" else "classic"
        try:
            png = check_png_skin(base64.b64encode(fetch_bytes(url, limit=MAX_SKIN)).decode())
        except ValidationError as e:
            log.info("Ignoring an Ely.by skin VortexMC cannot show: %s", e.message)
            return self._none(account_id, account)
        try:
            self.folder.mkdir(parents=True, exist_ok=True)
            write_bytes(self._file(account_id), png)
        except OSError as e:
            raise FileSystemError(f"Could not save the skin: {e}") from e
        self._remember(account_id, account, f"ely:{hashlib.sha1(png).hexdigest()[:12]}", arms)
        return png

    def _none(self, account_id: str, account: dict) -> None:
        self.forget(account_id)
        self._remember(account_id, account, None, "classic")

    def _remember(self, account_id: str, account: dict, skin_url: str | None, arms: str) -> None:
        """skin_url changes with the picture, so every cached face and model redraws."""
        if account.get("skin_url") != skin_url or account.get("variant") != arms:
            self.accounts.update(account_id, {"skin_url": skin_url, "variant": arms})
            self.publish()

    def head(self, account_id: str) -> dict | None:
        account = self._ely(account_id)
        data = self._read(account_id)
        if data is None and account.get("skin_url"):   # the copy was cleared: fetch it again, once
            try:
                data = self.refresh(account_id)
            except (NetworkError, FileSystemError):
                return None
        return {"data": base64.b64encode(data).decode(), "variant": self.accounts.get(account_id).get("variant", "classic")} if data else None

    def profile(self, account_id: str) -> dict:
        """The full picture for the skin page. Without a network it shows the saved copy, marked stale."""
        account = self._ely(account_id)
        extra = {"capes": [], "managed": "elyby", "manage_url": MANAGE_URL}
        try:
            data = self.refresh(account_id)
        except NetworkError as e:
            data = self._read(account_id)
            return {"name": account["name"], "skin": base64.b64encode(data).decode() if data else None,
                    "variant": account.get("variant", "classic"), "stale": True, "reason": e.message, **extra}
        arms = self.accounts.get(account_id).get("variant", "classic")
        return {"name": account["name"], "skin": base64.b64encode(data).decode() if data else None,
                "variant": arms if data else "classic", "stale": False, **extra}

    def forget(self, account_id: str) -> None:
        try:
            self._file(account_id).unlink(missing_ok=True)
        except (OSError, ValidationError):
            log.debug("Could not remove an Ely.by skin copy", exc_info=True)

    def _no(self, *_a, **_k):
        raise ValidationError(MANAGED)

    upload = set_variant = reset = set_cape = _no
