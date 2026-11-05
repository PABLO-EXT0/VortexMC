"""Skins and capes of a Microsoft account, through the Minecraft services profile API."""
from __future__ import annotations

import base64
import binascii
import hashlib
import logging
import struct
from pathlib import Path
from urllib.parse import urlsplit, urlunsplit

from ..core.errors import NetworkError, ValidationError, VortexError
from ..core.fsutil import write_bytes
from .msa import active_skin
from .net import fetch_bytes
from .sessions import Sessions

log = logging.getLogger(__name__)

TEXTURE_HOST = "textures.minecraft.net"
PNG_MAGIC = b"\x89PNG\r\n\x1a\n"
MAX_SKIN = 1024 * 1024
VARIANTS = ("classic", "slim")


def check_skin(data: str) -> bytes:
    """data is the file as base64 text (the UI reads the picked file)."""
    try:
        png = base64.b64decode(data, validate=True)
    except (binascii.Error, ValueError):
        raise ValidationError("That file could not be read") from None
    if len(png) > MAX_SKIN:
        raise ValidationError("That image is too large for a skin")
    if len(png) < 24 or not png.startswith(PNG_MAGIC) or png[12:16] != b"IHDR":
        raise ValidationError("A skin must be a PNG image")
    size = struct.unpack(">II", png[16:24])
    if size not in ((64, 64), (64, 32)):
        raise ValidationError(f"A skin must be 64x64 or 64x32 pixels, this one is {size[0]}x{size[1]}")
    return png


def check_variant(variant: str) -> str:
    if variant not in VARIANTS:
        raise ValidationError("The arm style must be classic or slim")
    return variant


class Skins:
    def __init__(self, sessions: Sessions, folder: Path, hosts: tuple[str, ...] = (TEXTURE_HOST,)):
        self.sessions, self.folder, self.hosts = sessions, folder, hosts

    def _call(self, account_id: str, method: str, path: str, **kwargs) -> tuple[int, dict]:
        url = f"{self.sessions.auth.ep.minecraft}{path}"
        token = self.sessions.fresh(account_id)["token"]
        status, body = self.sessions.auth.call(method, url, label="the Minecraft services", token=token, **kwargs)
        if status == 401:  # revoked before its expiry
            token = self.sessions.fresh(account_id, force=True)["token"]
            status, body = self.sessions.auth.call(method, url, label="the Minecraft services", token=token, **kwargs)
        if status >= 400:
            text = body.get("errorMessage") or body.get("error") or f"error {status}"
            raise VortexError(f"The Minecraft services refused that: {text}")
        return status, body

    def _microsoft(self, account_id: str) -> dict:
        account = self.sessions.accounts.get(account_id)
        if account["type"] != "microsoft":
            raise ValidationError("Skins need a Microsoft account")
        return account

    def _texture(self, url: str) -> str | None:
        """A skin or cape as base64, from the cache when seen before. Texture URLs are content addressed."""
        parts = urlsplit(url)
        if parts.hostname not in self.hosts:
            return None
        if parts.hostname == TEXTURE_HOST:  # the profile lists them as http
            url = urlunsplit(("https", *parts[1:]))
        path = self.folder / f"{hashlib.sha1(url.encode()).hexdigest()}.png"
        try:
            raw = path.read_bytes()
        except OSError:
            raw = fetch_bytes(url)
            write_bytes(path, raw)
        return base64.b64encode(raw).decode("ascii")

    def _store(self, account_id: str, profile: dict) -> dict:
        fields = {"name": profile["name"], **active_skin(profile)}
        self.sessions.accounts.update(account_id, fields)
        self.sessions.publish()
        return fields

    def head(self, account_id: str) -> dict | None:
        """The saved skin, for avatars. None for offline accounts or when the image can't be fetched."""
        account = self.sessions.accounts.get(account_id)
        if not account.get("skin_url"):
            return None
        try:
            data = self._texture(account["skin_url"])
        except NetworkError:
            return None
        return {"data": data, "variant": account.get("variant", "classic")} if data else None

    def profile(self, account_id: str) -> dict:
        """The full picture for the skin page. Without a network it shows the saved skin, marked stale."""
        account = self._microsoft(account_id)
        try:
            _, body = self._call(account_id, "GET", "/minecraft/profile")
        except NetworkError as e:
            head = self.head(account_id) or {}
            return {"name": account["name"], "skin": head.get("data"), "variant": account.get("variant", "classic"),
                    "capes": [], "stale": True, "reason": e.message}
        fields = self._store(account_id, body)
        capes = []
        for cape in body.get("capes") or []:
            try:
                image = self._texture(str(cape.get("url") or ""))
            except NetworkError:
                image = None
            capes.append({"id": str(cape.get("id")), "alias": str(cape.get("alias") or "Cape"),
                          "active": cape.get("state") == "ACTIVE", "image": image})
        return {"name": fields["name"], "skin": self._texture(fields["skin_url"]) if fields["skin_url"] else None,
                "variant": fields["variant"], "capes": capes, "stale": False}

    def upload(self, account_id: str, data: str, variant: str) -> dict:
        self._microsoft(account_id)
        png = check_skin(data)
        self._call(account_id, "POST", "/minecraft/profile/skins", data={"variant": check_variant(variant)},
                   files={"file": ("skin.png", png, "image/png")})
        return self.profile(account_id)

    def set_variant(self, account_id: str, variant: str) -> dict:
        """The API has no arm-style switch: it re-applies the current skin by its URL."""
        account = self._microsoft(account_id)
        if not account.get("skin_url"):
            raise ValidationError("This account has no skin to change")
        self._call(account_id, "POST", "/minecraft/profile/skins",
                   json={"variant": check_variant(variant), "url": account["skin_url"]})
        return self.profile(account_id)

    def reset(self, account_id: str) -> dict:
        self._microsoft(account_id)
        self._call(account_id, "DELETE", "/minecraft/profile/skins/active")
        return self.profile(account_id)

    def set_cape(self, account_id: str, cape_id: str | None) -> dict:
        self._microsoft(account_id)
        if cape_id:
            self._call(account_id, "PUT", "/minecraft/profile/capes/active", json={"capeId": cape_id})
        else:
            self._call(account_id, "DELETE", "/minecraft/profile/capes/active")
        return self.profile(account_id)
