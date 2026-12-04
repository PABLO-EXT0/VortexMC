"""JSON config: schema-validated, atomic writes, recovers from corrupt files."""
from __future__ import annotations

import copy
import json
import logging
import os
import re
import sys
import threading
import time
from pathlib import Path
from typing import Any

from .appearance_schema import APPEARANCE_DEFAULTS, APPEARANCE_SCHEMA
from .config_migrate import CONFIG_VERSION, migrate
from .config_rules import (BACKGROUND_NAME, COLOR_KEYS, FONTS, LOCKED_TABS, NO_POSITION, ONBOARDING_STEPS,  # noqa: F401
                           THEMES, _background, _bool, _colors, _enum, _hex, _hidden_tabs, _int, _tab_ids)
from .errors import FileSystemError, ValidationError
from .fsutil import write_json

log = logging.getLogger(__name__)

_ROUTE = re.compile(r"^/[a-z0-9/_-]{0,40}\Z")
_SESSION_ID = re.compile(r"^[A-Za-z0-9_.-]{0,64}\Z")
SESSION_MAX_BYTES = 3000
_PALETTE_ID = re.compile(r"^[a-z]{2,8}:[A-Za-z0-9_.-]{1,64}\Z")
PALETTE_RECENT_MAX = 6
SESSION_FILTER_KEYS = 12


def _session(x: Any) -> dict:
    """Where the person was: page, scroll, the chosen instance/tab, search text and filters. Never anything secret.

    Small on purpose (SESSION_MAX_BYTES of JSON): it is rewritten as the person moves around.
    """
    if not isinstance(x, dict):
        raise ValueError("must be an object")
    out: dict[str, Any] = {}
    route = x.get("route", "")
    if route != "" and not (isinstance(route, str) and _ROUTE.match(route)):
        raise ValueError("route must be a page path")
    out["route"] = route
    scroll = x.get("scroll", 0)
    if isinstance(scroll, bool) or not isinstance(scroll, (int, float)) or not 0 <= scroll <= 10_000_000:
        raise ValueError("scroll must be a number")
    out["scroll"] = int(scroll)
    for key in ("instance", "tab"):
        v = x.get(key, "")
        if not isinstance(v, str) or not _SESSION_ID.match(v):
            raise ValueError(f"{key} must be a short id")
        out[key] = v
    q = x.get("query", "")
    if not isinstance(q, str) or len(q) > 100:
        raise ValueError("query must be text of up to 100 characters")
    out["query"] = q
    filters = x.get("filters", {})
    if not isinstance(filters, dict) or len(filters) > SESSION_FILTER_KEYS:
        raise ValueError("filters must be a small object")
    clean = {}
    for k, v in filters.items():
        if not isinstance(k, str) or not _SESSION_ID.match(k) or not (isinstance(v, (bool, int)) or (isinstance(v, str) and len(v) <= 64)):
            raise ValueError("filters hold short text, numbers or true/false")
        clean[k] = v
    out["filters"] = clean
    if len(json.dumps(out)) > SESSION_MAX_BYTES:
        raise ValueError("too large")
    return out


def _palette_recent(value: Any) -> list[str]:
    """Palette item ids, newest first. They name things the palette already lists, so they never run anything alone."""
    if not isinstance(value, list) or len(value) > PALETTE_RECENT_MAX:
        raise ValueError(f"up to {PALETTE_RECENT_MAX} ids")
    if not all(isinstance(v, str) and _PALETTE_ID.match(v) for v in value):
        raise ValueError("unexpected palette id")
    return list(dict.fromkeys(value))


# App layouts (ui/js/layouts.js): how the shell, Home and the shared components are arranged. vortex is VortexMC's own;
# the others follow launchers players may know, credited in README.md. Colours stay with the theme.
LAYOUTS = ("vortex", "prismlayout", "xmcllayout", "critlayout", "leatherlayout")

DEFAULTS: dict[str, Any] = {
    "ui": {"theme": "dark", "accent": "#f7a830", "colors": {}, "nav": "sidebar",
           "tabs_order": [], "tabs_hidden": [], "density": "comfortable", "radius": 12,
           "font": "onest", "bg_image": "", "bg_blur": 8, "bg_dim": 45,
           "glass_intensity": 60, "reduced_transparency": False,
           "reduced_motion": False, "motion_mode": "animated", "language": "en",
           "splash": True, "lite": False, "hero": True, "hero_skin": True,
           "sound": False, "sound_volume": 40, "pointer_effects": True, "follow_system_motion": True, "layout": "vortex",
           "nav_compact": False, "title_bar": sys.platform == "win32", "palette_recent": [],
           "instances_view": "grid", "instances_sort": "recent", **APPEARANCE_DEFAULTS},
    "launcher": {"minimize_on_launch": False, "check_updates": True, "tray": False, "close_to_tray": False,
                 "discord_rpc": False, "discord_detail": "minimal", "start_on": "last", "prefetch": True},
    "downloads": {"max_parallel": 8, "resume": "ask"},
    "trash": {"keep_days": 7, "max_mb": 2048},
    "world_trash": {"keep_days": 7, "max_gb": 50},
    "session": {"route": "", "scroll": 0, "instance": "", "tab": "", "query": "", "filters": {}},
    "window": {"width": 1180, "height": 760, "x": NO_POSITION, "y": NO_POSITION, "maximized": False},
    "onboarding": {"state": "new", "step": "welcome", "skipped": False},
}

SCHEMA: dict[str, Any] = {
    "ui": {"theme": _enum(*THEMES), "accent": _hex, "colors": _colors,
           "nav": _enum("sidebar", "top"), "tabs_order": _tab_ids, "tabs_hidden": _hidden_tabs,
           "density": _enum("comfortable", "compact"), "radius": _int(0, 24),
           "font": _enum(*FONTS), "bg_image": _background, "bg_blur": _int(0, 30),
           "bg_dim": _int(0, 90), "glass_intensity": _int(0, 100),
           "reduced_transparency": _bool, "reduced_motion": _bool, "motion_mode": _enum("animated", "motionless"),
           "language": _enum("en"),
           "splash": _bool, "lite": _bool, "hero": _bool, "hero_skin": _bool,
           "sound": _bool, "sound_volume": _int(0, 100), "pointer_effects": _bool, "follow_system_motion": _bool, "layout": _enum(*LAYOUTS),
           "nav_compact": _bool, "title_bar": _bool, "palette_recent": _palette_recent,
           "instances_view": _enum("grid", "list"), "instances_sort": _enum("recent", "name", "played"), **APPEARANCE_SCHEMA},
    "launcher": {"minimize_on_launch": _bool, "check_updates": _bool, "tray": _bool, "close_to_tray": _bool,
                 "discord_rpc": _bool, "discord_detail": _enum("minimal", "full"),
                 "start_on": _enum("last", "home"), "prefetch": _bool},
    "downloads": {"max_parallel": _int(1, 32), "resume": _enum("ask", "auto", "off")},
    "trash": {"keep_days": _int(1, 90), "max_mb": _int(256, 102400)},
    "world_trash": {"keep_days": _int(1, 30), "max_gb": _int(1, 2000)},
    "session": _session,
    "window": {"width": _int(900, 10000), "height": _int(600, 10000), "x": _int(NO_POSITION, 32767),
               "y": _int(NO_POSITION, 32767), "maximized": _bool},
    "onboarding": {"state": _enum("new", "running", "done"), "step": _enum(*ONBOARDING_STEPS),
                   "skipped": _bool},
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
            out[key] = copy.deepcopy(dflt)
            continue
        try:
            out[key] = rule(src[key])
        except ValueError as e:
            warnings.append(f"Ignored invalid setting {path}{key}: {e}")
            out[key] = copy.deepcopy(dflt)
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
                    raw = self._last_good()
            upgraded = raw if raw is None else migrate(raw)
            self._data = _sanitize(upgraded, DEFAULTS, SCHEMA, "", self.warnings)
            if raw is not None and upgraded is not raw:
                try:
                    self._save(self._data)   # the old file stays as config.json.bak
                except FileSystemError as e:
                    log.warning("Could not save upgraded settings: %s", e.message)

    def _last_good(self) -> Any:
        """The copy kept before the last save, if it is readable."""
        try:
            raw = json.loads(self.path.with_name(self.path.name + ".bak").read_text(encoding="utf-8"))
        except (OSError, ValueError):
            return None
        if not isinstance(raw, dict):
            return None
        self.warnings.append("The settings file was damaged. The previous version was restored.")
        return raw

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
        try:
            write_json(self.path, {"version": CONFIG_VERSION, **data}, backup=True)
        except FileSystemError as e:
            raise FileSystemError(f"Could not save settings: {e.message}") from e


# --- feature flags: read from the environment and config.local.json, not from the user-facing settings file ---
_FLAG_DIRS: list[Path] = []
_TRUE = ("1", "true", "yes", "on")


def set_flag_dirs(dirs: list[Path]) -> None:
    """Folders searched for .env / config.local.json (set once by AppContext)."""
    _FLAG_DIRS[:] = [Path(d) for d in dirs]


def _flag_from_files(env_name: str, json_name: str, default: bool = False) -> bool:
    from .secrets import parse_dotenv  # local: secrets imports errors only, this keeps config light
    for d in _FLAG_DIRS:
        try:
            value = parse_dotenv((d / ".env").read_text(encoding="utf-8")).get(env_name)
        except (OSError, ValueError):
            value = None
        if value is not None:
            return value.strip().lower() in _TRUE
        try:
            raw = json.loads((d / "config.local.json").read_text(encoding="utf-8"))
        except (OSError, ValueError):
            continue
        if isinstance(raw, dict) and json_name in raw:
            v = raw[json_name]
            return v is True or (isinstance(v, str) and v.strip().lower() in _TRUE)
    return default


def microsoft_login_enabled() -> bool:
    """The switch for Microsoft sign-in. Default on, and it locks nothing: that is `owner_gate_enabled`.

    Environment VORTEX_MS_LOGIN first, then `.env`, then `microsoft_login_enabled` in config.local.json.
    Off: no Microsoft module is imported, no network call is made and no keychain is touched.
    """
    env = os.environ.get("VORTEX_MS_LOGIN")
    if env is not None:
        return env.strip().lower() in _TRUE
    return _flag_from_files("VORTEX_MS_LOGIN", "microsoft_login_enabled", default=True)


def owner_gate_enabled() -> bool:
    """The lock wall: Horizon needs an owning account, and an expired sign-in stops a launch. Default off; M21 flips it.

    Environment VORTEX_OWNER_GATE first, then `.env`, then `owner_gate_enabled` in config.local.json. It only takes
    effect with sign-in on. Off: a failed, expired or missing sign-in never locks anything, the game just plays offline.
    """
    env = os.environ.get("VORTEX_OWNER_GATE")
    if env is not None:
        return env.strip().lower() in _TRUE
    return _flag_from_files("VORTEX_OWNER_GATE", "owner_gate_enabled")
