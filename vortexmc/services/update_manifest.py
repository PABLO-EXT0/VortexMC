"""The signed update manifest: parsing, validation, signature and version checks. Pure functions, no network.

update.json is signed with an Ed25519 key whose public half ships inside the launcher. A hash that comes from the
same place as the file only proves the download was not corrupted; the signature proves the maintainer published it.
"""
from __future__ import annotations

import base64
import binascii
import json
import re
import sys

from ..core.errors import VortexError

FORMAT = "vortexmc-update"
PLATFORMS = {"windows-x64": ("installer", ".exe"), "linux-x64": ("appimage", ".appimage")}
MAX_MANIFEST = 64 * 1024
MAX_ASSET_BYTES = 600 * 1024 ** 2
_VERSION = re.compile(r"^(\d{1,4})\.(\d{1,4})\.(\d{1,4})(?:-([0-9A-Za-z.]{1,32}))?\Z")
_NAME = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._-]{0,100}\Z")
_SHA256 = re.compile(r"^[0-9a-f]{64}\Z")


class UpdateError(VortexError):
    code = "update"


def parse_version(text: object) -> tuple | None:
    """(major, minor, patch, release?, prerelease) so a plain release sorts above its own pre-releases."""
    m = _VERSION.match(text) if isinstance(text, str) else None
    if not m:
        return None
    major, minor, patch, pre = m.groups()
    return (int(major), int(minor), int(patch), 0 if pre else 1, pre or "")


def is_newer(candidate: str, current: str) -> bool:
    a, b = parse_version(candidate), parse_version(current)
    return a is not None and b is not None and a > b


def platform_key(platform: str | None = None, machine: str | None = None) -> str | None:
    import platform as _platform
    plat, arch = platform or sys.platform, (machine or _platform.machine()).lower()
    if plat == "win32" and arch in ("amd64", "x86_64"):
        return "windows-x64"
    if plat.startswith("linux") and arch in ("x86_64", "amd64"):
        return "linux-x64"
    return None


def verify_signature(public_key: str, data: bytes, signature_b64: bytes) -> None:
    """Raises UpdateError unless `signature_b64` (base64 of 64 bytes) is a valid Ed25519 signature of `data`."""
    try:
        key = base64.b64decode(public_key, validate=True)
        sig = base64.b64decode(signature_b64.strip(), validate=True)
        if len(key) != 32 or len(sig) != 64:
            raise ValueError("wrong length")
    except (binascii.Error, ValueError) as e:
        raise UpdateError("The update signature is malformed, so the update was refused") from e
    from cryptography.exceptions import InvalidSignature
    from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey
    try:
        Ed25519PublicKey.from_public_bytes(key).verify(sig, data)
    except InvalidSignature as e:
        raise UpdateError("The update is not signed by the VortexMC maintainer, so it was refused") from e


def _text(value: object, limit: int) -> str:
    return "".join(c for c in str(value or "") if c.isprintable() or c in "\n\t")[:limit].strip()


def parse_manifest(data: bytes, public_key: str, signature: bytes) -> dict:
    """The verified manifest as {version, released, notes, assets}. Signature first, then every field is checked."""
    if len(data) > MAX_MANIFEST:
        raise UpdateError("The update information is too large, so it was refused")
    verify_signature(public_key, data, signature)
    try:
        raw = json.loads(data.decode("utf-8"))
    except (ValueError, UnicodeDecodeError) as e:
        raise UpdateError("The update information is unreadable") from e
    if not isinstance(raw, dict) or raw.get("format") != FORMAT:
        raise UpdateError("The update information has an unknown format")
    version = raw.get("version")
    if parse_version(version) is None:
        raise UpdateError("The update has an invalid version number")
    assets_raw = raw.get("assets")
    if not isinstance(assets_raw, dict) or len(assets_raw) > 8:
        raise UpdateError("The update lists no downloads")
    assets: dict[str, dict] = {}
    for key, a in assets_raw.items():
        if key not in PLATFORMS or not isinstance(a, dict):
            continue                      # a platform this launcher does not know is simply not for it
        kind, ext = PLATFORMS[key]
        name, size, sha = a.get("name"), a.get("size"), a.get("sha256")
        ok = (isinstance(name, str) and _NAME.match(name) and name.lower().endswith(ext)
              and a.get("kind") == kind and isinstance(size, int) and not isinstance(size, bool)
              and 0 < size <= MAX_ASSET_BYTES and isinstance(sha, str) and _SHA256.match(sha))
        if not ok:
            raise UpdateError(f"The download listed for {key} is invalid")
        assets[key] = {"name": name, "size": size, "sha256": sha, "kind": kind}
    return {"version": version, "released": _text(raw.get("released"), 32), "notes": _text(raw.get("notes"), 4000),
            "assets": assets}
