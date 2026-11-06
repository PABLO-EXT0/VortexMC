"""Credentials the maintainer/user registers themselves. Never committed, never sent to the UI."""
from __future__ import annotations

import json
import os
import re
from dataclasses import dataclass
from pathlib import Path
from typing import Mapping
from urllib.parse import urlsplit

from .. import release_info
from .errors import NotConfiguredError

# secret name -> (environment variable, human label)
SECRETS: dict[str, tuple[str, str]] = {
    "microsoft_client_id": ("VORTEX_MS_CLIENT_ID", "Microsoft/Azure app client ID"),
    "microsoft_redirect_uri": ("VORTEX_MS_REDIRECT_URI", "Microsoft/Azure app redirect URI"),
    "microsoft_scope": ("VORTEX_MS_SCOPE", "Microsoft sign-in scope"),
    "curseforge_api_key": ("VORTEX_CF_API_KEY", "CurseForge API key"),
    "discord_client_id": ("VORTEX_DISCORD_CLIENT_ID", "Discord application ID"),
}


LIVE_SCOPE = "service::user.auth.xboxlive.com::mbi_ssl"   # the other accepted scope, see MsApp.live
MS_REQUIRED_SCOPES = ("xboxlive.signin", "offline_access")   # without these the Xbox/Minecraft chain or silent refresh cannot work
_SCOPE_TOKEN = re.compile(r"^[A-Za-z0-9_.:/\-]{1,120}$")
_BAD_SCHEMES = {"javascript", "data", "file", "vbscript", "blob", "about"}
_LOOPBACK = {"localhost", "127.0.0.1", "[::1]"}


@dataclass(frozen=True)
class MsApp:
    """The three values that identify the Azure app. Only ever built by `Secrets.microsoft()`, which has checked them."""
    client_id: str
    redirect_uri: str
    scope: str

    @property
    def live(self) -> bool:
        """True for the older Microsoft account scope (service::...::MBI_SSL): login.live.com endpoints and a `t=` ticket."""
        return LIVE_SCOPE in self.scope.lower().split()


def check_redirect_uri(value: str) -> str | None:
    """None when fine, else a short reason. https, http only on loopback, or an app scheme; never a script/data/file URI."""
    if len(value) > 300 or any(c.isspace() for c in value):
        return "must be one URI without spaces"
    parts = urlsplit(value)
    if not parts.scheme or (parts.scheme in ("http", "https") and not parts.netloc):
        return "must be a full URI such as https://login.microsoftonline.com/common/oauth2/nativeclient"
    if parts.scheme.lower() in _BAD_SCHEMES:
        return f"scheme {parts.scheme}: is not allowed"
    if parts.scheme == "http" and (parts.hostname or "").lower() not in {h.strip("[]") for h in _LOOPBACK}:
        return "http is only allowed for localhost; use https"
    return None


def check_scope(value: str) -> str | None:
    tokens = value.split()
    if not tokens or len(value) > 400 or not all(_SCOPE_TOKEN.match(t) for t in tokens):
        return "must be space-separated scope names"
    have = {t.lower() for t in tokens}
    if LIVE_SCOPE in have:
        return None
    missing = [s for s in MS_REQUIRED_SCOPES if s not in have]
    return f"must be {LIVE_SCOPE.replace('mbi_ssl', 'MBI_SSL')} or include {' and '.join(missing)}" if missing else None


def parse_dotenv(text: str) -> dict[str, str]:
    out: dict[str, str] = {}
    for line in text.splitlines():
        line = line.strip()
        if not line or line.startswith("#") or "=" not in line:
            continue
        key, value = line.split("=", 1)
        key = key.strip().removeprefix("export ").strip()
        value = value.strip()
        if len(value) >= 2 and value[0] == value[-1] and value[0] in "\"'":
            value = value[1:-1]
        elif " #" in value:
            value = value.split(" #", 1)[0].strip()
        if key:
            out[key] = value
    return out


class Secrets:
    """Lookup order: environment, then `.env`, then `config.local.json` (per search dir), then what the build carries."""

    def __init__(self, search_dirs: list[Path], environ: Mapping[str, str] | None = None):
        self._dirs = [Path(d) for d in search_dirs]
        self._env = os.environ if environ is None else environ
        self._file_values: dict[str, str] | None = None

    def reload(self) -> None:
        self._file_values = None

    def _from_files(self) -> dict[str, str]:
        if self._file_values is None:
            values: dict[str, str] = {}
            for d in self._dirs:
                for loader in (self._read_env_file, self._read_json_file):
                    for name, val in loader(d).items():
                        values.setdefault(name, val)
            self._file_values = values
        return self._file_values

    @staticmethod
    def _read_env_file(d: Path) -> dict[str, str]:
        try:
            raw = parse_dotenv((d / ".env").read_text(encoding="utf-8"))
        except (OSError, ValueError):
            return {}
        return {name: raw[var] for name, (var, _) in SECRETS.items() if raw.get(var)}

    @staticmethod
    def _read_json_file(d: Path) -> dict[str, str]:
        try:
            raw = json.loads((d / "config.local.json").read_text(encoding="utf-8"))
        except (OSError, ValueError):
            return {}
        if not isinstance(raw, dict):
            return {}
        return {name: str(raw[name]).strip() for name in SECRETS
                if isinstance(raw.get(name), str) and raw[name].strip()}

    def get(self, name: str) -> str | None:
        if name not in SECRETS:
            raise KeyError(name)
        env_val = (self._env.get(SECRETS[name][0]) or "").strip()
        built_in = {"microsoft_client_id": release_info.MS_CLIENT_ID, "microsoft_redirect_uri": release_info.MS_REDIRECT_URI,
                    "microsoft_scope": release_info.MS_SCOPE,
                    "curseforge_api_key": getattr(release_info, "CURSEFORGE_API_KEY", ""),
                    "discord_client_id": getattr(release_info, "DISCORD_CLIENT_ID", "")}.get(name, "")   # public, see release_info
        return env_val or self._from_files().get(name) or built_in or None

    def require(self, name: str) -> str:
        value = self.get(name)
        if not value:
            var, label = SECRETS[name]
            raise NotConfiguredError(
                f"{label} is not configured. Set {var} in the environment, a .env file, "
                f"or config.local.json (name: {name}).", details={"secret": name, "env": var})
        return value

    def microsoft(self) -> MsApp:
        """All three values or NotConfiguredError naming what is missing or wrong. Nothing is guessed or defaulted."""
        vals = {n: self.get(n) for n in ("microsoft_client_id", "microsoft_redirect_uri", "microsoft_scope")}
        missing = [f"{SECRETS[n][0]} ({SECRETS[n][1]})" for n, v in vals.items() if not v]
        if missing:
            raise NotConfiguredError("Microsoft sign-in needs the client ID, redirect URI and scope. Missing: "
                                     + ", ".join(missing) + ".", details={"secret": "microsoft", "missing": missing})
        problem = check_redirect_uri(vals["microsoft_redirect_uri"]) and ("redirect URI", check_redirect_uri(vals["microsoft_redirect_uri"])) \
            or check_scope(vals["microsoft_scope"]) and ("scope", check_scope(vals["microsoft_scope"]))
        if problem:
            raise NotConfiguredError(f"The Microsoft {problem[0]} {problem[1]}. Check VORTEX_MS_REDIRECT_URI / VORTEX_MS_SCOPE.",
                                     details={"secret": "microsoft", "invalid": problem[0]})
        return MsApp(vals["microsoft_client_id"], vals["microsoft_redirect_uri"], " ".join(vals["microsoft_scope"].split()))

    def microsoft_problem(self) -> str | None:
        """Why sign-in is not configured, in words that never include a value. None when it is configured."""
        for d in self._dirs:
            try:
                raw = json.loads((d / "config.local.json").read_text(encoding="utf-8"))
                if not isinstance(raw, dict):
                    return f"{d / 'config.local.json'} must be a JSON object, so it was ignored."
            except ValueError as err:
                return f"{d / 'config.local.json'} is not valid JSON ({err}), so it was ignored."
            except OSError:
                continue
        try:
            self.microsoft()
        except NotConfiguredError as err:
            return err.message
        return None

    def status(self) -> dict[str, bool]:
        """Booleans only: values never leave the backend. `microsoft_client_id` means all three Microsoft values are set and valid."""
        out = {name: self.get(name) is not None for name in SECRETS}
        try:
            self.microsoft()
            out["microsoft_client_id"] = True
        except NotConfiguredError:
            out["microsoft_client_id"] = False
        return out
