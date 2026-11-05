"""Credentials the maintainer/user registers themselves. Never committed, never sent to the UI."""
from __future__ import annotations

import json
import os
from pathlib import Path
from typing import Mapping

from .. import release_info
from .errors import NotConfiguredError

# secret name -> (environment variable, human label)
SECRETS: dict[str, tuple[str, str]] = {
    "microsoft_client_id": ("VORTEX_MS_CLIENT_ID", "Microsoft/Azure app client ID"),
    "curseforge_api_key": ("VORTEX_CF_API_KEY", "CurseForge API key"),
    "discord_client_id": ("VORTEX_DISCORD_CLIENT_ID", "Discord application ID"),
}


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
        built_in = release_info.MS_CLIENT_ID if name == "microsoft_client_id" else ""   # public, see release_info
        return env_val or self._from_files().get(name) or built_in or None

    def require(self, name: str) -> str:
        value = self.get(name)
        if not value:
            var, label = SECRETS[name]
            raise NotConfiguredError(
                f"{label} is not configured. Set {var} in the environment, a .env file, "
                f"or config.local.json (name: {name}).", details={"secret": name, "env": var})
        return value

    def status(self) -> dict[str, bool]:
        """Booleans only: values never leave the backend."""
        return {name: self.get(name) is not None for name in SECRETS}
