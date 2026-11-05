"""Where Horizon builds come from: the signed `nightly` GitHub release (docs/api/launch-guide.md)."""
from __future__ import annotations

import base64
import binascii
import platform
import re
import sys
from dataclasses import dataclass
from typing import Callable

from ..core.errors import NetworkError, VortexError
from .ed25519 import verify

RELEASE_URL = "https://api.github.com/repos/horizon-rust/horizon/releases/tags/nightly"
# crates/horizon-release-sign/release-keys.txt; public by nature. Rotation adds a line there first.
RELEASE_KEYS = ("MU4oiIQcCxkZvbwSjjXs7SySCuM6ywRQ3nGaJYZG0gw=",)
SUMS = "SHA256SUMS"
SIGNATURE = "SHA256SUMS.sig"
NIGHTLY_MESSAGE = b"horizon release nightly\n"
TITLE = re.compile(r"^Nightly (\d{4}-\d{2}-\d{2}) · ([0-9a-f]{1,40})\Z")


@dataclass(frozen=True)
class Release:
    id: str
    title: str
    asset: str
    url: str
    size: int
    sha256: str


def asset_name(system: str | None = None, machine: str | None = None) -> str | None:
    """The archive for this computer, or None where Horizon publishes no build."""
    system = system or sys.platform
    machine = (machine or platform.machine()).lower()
    if system == "win32":
        return "horizon-windows-x64.zip" if machine in ("amd64", "x86_64") else None
    if system == "darwin":
        return {"arm64": "horizon-macos-arm64.zip", "x86_64": "horizon-macos-x64.zip"}.get(machine)
    if system.startswith("linux"):
        return "horizon-linux-x86_64.tar.gz" if machine in ("x86_64", "amd64") else None
    return None


def release_id(title: str, sha256: str) -> str:
    """A Nightly's lasting name: the `nightly` tag moves, so the tag cannot identify a build."""
    found = TITLE.match(title)
    return f"nightly-{found[1]}-{found[2]}" if found else f"nightly-{sha256[:12]}"


def signed_digest(sums: bytes, signature: bytes, asset: str, keys: tuple[str, ...] = RELEASE_KEYS) -> str:
    """The asset's SHA-256 from SHA256SUMS, once a Horizon release key is shown to have signed it."""
    message = NIGHTLY_MESSAGE + sums
    wanted = [base64.b64decode(k) for k in keys]
    lines = signature.decode("ascii", "replace").split()
    for line in lines:
        try:
            raw = base64.b64decode(line, validate=True)
        except (binascii.Error, ValueError):
            continue
        if any(verify(key, message, raw) for key in wanted):
            break
    else:
        raise VortexError("This Horizon build is not signed by Horizon's release key, so it was not installed.")
    for line in sums.decode("utf-8", "replace").splitlines():
        parts = line.split()
        if len(parts) == 2 and parts[1].lstrip("*") == asset and re.fullmatch(r"[0-9a-f]{64}", parts[0]):
            return parts[0]
    raise VortexError(f"Horizon's signed checksums do not list {asset}.")


def read_release(data: object, asset: str, fetch: Callable[[str], bytes]) -> Release:
    """A release as GitHub describes it, checked against its signed checksums."""
    if not isinstance(data, dict) or not isinstance(data.get("assets"), list):
        raise NetworkError("GitHub sent an unexpected release description")
    files = {a.get("name"): a for a in data["assets"] if isinstance(a, dict)}
    if asset not in files:
        raise VortexError(f"The current Horizon build has no {asset}.")
    if SUMS not in files or SIGNATURE not in files:
        raise VortexError("The current Horizon build has no signed checksums, so it was not installed.")
    try:
        url, size = str(files[asset]["browser_download_url"]), int(files[asset]["size"])
        sums_url, signature_url = (str(files[n]["browser_download_url"]) for n in (SUMS, SIGNATURE))
    except (KeyError, TypeError, ValueError) as e:
        raise NetworkError("GitHub sent an unexpected release description") from e
    sha256 = signed_digest(fetch(sums_url), fetch(signature_url), asset)
    title = str(data.get("name") or "Horizon Nightly")
    return Release(release_id(title, sha256), title, asset, url, size, sha256)
