"""JSON config: schema-validated, atomic writes, recovers from corrupt files."""
from __future__ import annotations

import copy
import json
import logging
import os
import re
import threading
import time
from pathlib import Path
from typing import Any, Callable

from .errors import FileSystemError, ValidationError

log = logging.getLogger(__name__)

CONFIG_VERSION = 1


def _enum(*opts: str) -> Callable[[Any], Any]:
    def check(x: Any) -> Any:
        if x not in opts:
            raise ValueError("must be one of: " + ", ".join(opts))
        return x
    return check


def _bool(x: Any) -> bool:
    if not isinstance(x, bool):
        raise ValueError("must be true or false")
    return x


def _int(lo: int, hi: int) -> Callable[[Any], int]:
    def check(x: Any) -> int:
        if isinstance(x, bool) or not isinstance(x, int) or not lo <= x <= hi:
            raise ValueError(f"must be an integer from {lo} to {hi}")
        return x
    return check


_HEX = re.compile(r"^#[0-9a-fA-F]{6}$")


def _hex(x: Any) -> str:
    if not isinstance(x, str) or not _HEX.match(x):
        raise ValueError("must be a color like #7c8cff")
    return x.lower()


DEFAULTS: dict[str, Any] = {
    "ui": {"theme": "dark", "accent": "#7c8cff", "nav": "sidebar",
           "density": "comfortable", "reduced_motion": False, "language": "en"},
    "launcher": {"minimize_on_launch": False, "check_updates": True},
    "downloads": {"max_parallel": 8},
    "window": {"width": 1180, "height": 760},
}

SCHEMA: dict[str, Any] = {
    "ui": {"theme": _enum("dark", "light", "amoled"), "accent": _hex,
           "nav": _enum("sidebar", "top"), "density": _enum("comfortable", "compact"),
           "reduced_motion": _bool, "language": _enum("en")},
    "launcher": {"minimize_on_launch": _bool, "check_updates": _bool},
    "downloads": {"max_parallel": _int(1, 32)},
    "window": {"width": _int(900, 10000), "height": _int(600, 10000)},
}


def _sanitize(raw: Any, defaults: dict, schema: dict, path: str, warnings: list[str]) -> dict:
    """Keep known keys only; replace invalid values with defaults."""
    src = raw if isinstance(raw, dict) else {}
    out: dict[str, Any] = {}
    for key, rule in schema.items():
        dflt = defaults[key]
        if isinstance(rule, dict):
            out[key] = _sanitize(src.get(key), dflt, rule, f"{path}{key}.", warnings)
            continue
        if key not in src:
            out[key] = dflt
            continue
        try:
            out[key] = rule(src[key])
        except ValueError as e:
            warnings.append(f"Ignored invalid setting {path}{key}: {e}")
            out[key] = dflt
    return out


def _merge(cur: dict, patch: Any, schema: dict, path: str = "") -> dict:
    if not isinstance(patch, dict):
        raise ValidationError(f"{path or 'settings'} must be an object")
    out = copy.deepcopy(cur)
    errors: list[str] = []
    for key, val in patch.items():
        if key not in schema:
            errors.append(f"Unknown setting: {path}{key}")
            continue
        rule = schema[key]
        try:
            if isinstance(rule, dict):
                out[key] = _merge(out[key], val, rule, f"{path}{key}.")
            else:
                out[key] = rule(val)
        except ValidationError as e:
            errors.append(e.message)
        except ValueError as e:
            errors.append(f"{path}{key}: {e}")
    if errors:
        raise ValidationError("; ".join(errors))
    return out


class ConfigStore:
    def __init__(self, path: Path):
        self.path = Path(path)
        self.warnings: list[str] = []
        self._lock = threading.RLock()
        self._data: dict[str, Any] = copy.deepcopy(DEFAULTS)

    def load(self) -> None:
        with self._lock:
            self.warnings = []
            raw: Any = None
            if self.path.exists():
                try:
                    raw = json.loads(self.path.read_text(encoding="utf-8"))
                    if not isinstance(raw, dict):
                        raise ValueError("top level must be an object")
                except (OSError, ValueError) as e:
                    self._quarantine(e)
                    raw = None
            self._data = _sanitize(raw, DEFAULTS, SCHEMA, "", self.warnings)

    def _quarantine(self, err: Exception) -> None:
        bad = self.path.with_name(f"{self.path.name}.bad-{int(time.time())}")
        try:
            os.replace(self.path, bad)
            where = f" A copy was kept as {bad.name}."
        except OSError:
            where = ""
        log.warning("Config unreadable (%s); reset to defaults", err)
        self.warnings.append(f"The settings file could not be read and was reset to defaults.{where}")

    def get(self) -> dict[str, Any]:
        with self._lock:
            return {"version": CONFIG_VERSION, **copy.deepcopy(self._data)}

    def update(self, patch: Any) -> dict[str, Any]:
        """Validate, persist, then commit. Raises ValidationError / FileSystemError."""
        with self._lock:
            merged = _merge(self._data, patch, SCHEMA)
            self._save(merged)
            self._data = merged
            return self.get()

    def _save(self, data: dict[str, Any]) -> None:
        tmp = self.path.with_name(self.path.name + ".tmp")
        try:
            tmp.write_text(json.dumps({"version": CONFIG_VERSION, **data}, indent=2), encoding="utf-8")
            os.replace(tmp, self.path)
        except OSError as e:
            raise FileSystemError(f"Could not save settings: {e}") from e
