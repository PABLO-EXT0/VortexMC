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
from .fsutil import write_json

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


_HEX = re.compile(r"^#[0-9a-fA-F]{6}\Z")


def _hex(x: Any) -> str:
    if not isinstance(x, str) or not _HEX.match(x):
        raise ValueError("must be a color like #7c8cff")
    return x.lower()


# Tokens a theme may override. Each key maps to the CSS variable --<key> (see preboot.js).
COLOR_KEYS = ("bg", "surface", "surface-2", "surface-hover", "border", "text", "text-dim",
              "danger", "success", "warning")
ONBOARDING_STEPS = ("welcome", "look", "folder", "profile", "import", "instance", "done")
THEMES = ("dark", "light", "amoled", "glass-dark", "glass-light", "high-contrast")
NO_POSITION = -32768  # window x/y before the window has ever been moved
FONTS = ("system", "native", "humanist", "geometric", "rounded", "serif", "mono")
LOCKED_TABS = ("settings",)  # always reachable, or a user could hide the way back
BACKGROUND_NAME = re.compile(r"^[a-f0-9]{16}\.(png|jpg|webp|gif)\Z")
_TAB_ID = re.compile(r"^[a-z][a-z0-9_-]{0,31}\Z")


def _colors(x: Any) -> dict[str, str]:
    if not isinstance(x, dict):
        raise ValueError("must be an object of color tokens")
    unknown = sorted(str(k) for k in x if k not in COLOR_KEYS)
    if unknown:
        raise ValueError("unknown color tokens: " + ", ".join(unknown))
    return {k: _hex(v) for k, v in x.items()}


def _tab_ids(x: Any) -> list[str]:
    # Ids are not checked against the route list, so adding a page never invalidates a config.
    if not isinstance(x, list) or len(x) > 32 or len(set(map(str, x))) != len(x):
        raise ValueError("must be a list of unique tab ids")
    if not all(isinstance(t, str) and _TAB_ID.match(t) for t in x):
        raise ValueError("contains an invalid tab id")
    return list(x)


def _hidden_tabs(x: Any) -> list[str]:
    ids = _tab_ids(x)
    locked = [t for t in ids if t in LOCKED_TABS]
    if locked:
        raise ValueError("cannot hide: " + ", ".join(locked))
    return ids


def _background(x: Any) -> str:
    if x != "" and not (isinstance(x, str) and BACKGROUND_NAME.match(x)):
        raise ValueError("must be a stored background file name")
    return x


_ROUTE = re.compile(r"^/[a-z0-9/_-]{0,40}\Z")
_SESSION_ID = re.compile(r"^[A-Za-z0-9_.-]{0,64}\Z")
SESSION_MAX_BYTES = 3000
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


DEFAULTS: dict[str, Any] = {
    "ui": {"theme": "dark", "accent": "#7c8cff", "colors": {}, "nav": "sidebar",
           "tabs_order": [], "tabs_hidden": [], "density": "comfortable", "radius": 12,
           "font": "system", "bg_image": "", "bg_blur": 8, "bg_dim": 45,
           "glass_intensity": 60, "reduced_transparency": False,
           "reduced_motion": False, "language": "en",
           "splash": True, "lite": False, "hero": True, "hero_particles": True, "hero_parallax": True,
           "hero_skin": True, "hero_cycle": False, "hero_tint": False, "hero_accent_app": False,
           "sound": False, "sound_volume": 40},
    "launcher": {"minimize_on_launch": False, "check_updates": True, "tray": False, "close_to_tray": False,
                 "discord_rpc": False, "discord_detail": "minimal", "start_on": "last", "prefetch": True},
    "downloads": {"max_parallel": 8, "resume": "ask"},
    "trash": {"keep_days": 7, "max_mb": 2048},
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
           "reduced_transparency": _bool, "reduced_motion": _bool, "language": _enum("en"),
           "splash": _bool, "lite": _bool, "hero": _bool, "hero_particles": _bool, "hero_parallax": _bool,
           "hero_skin": _bool, "hero_cycle": _bool, "hero_tint": _bool, "hero_accent_app": _bool,
           "sound": _bool, "sound_volume": _int(0, 100)},
    "launcher": {"minimize_on_launch": _bool, "check_updates": _bool, "tray": _bool, "close_to_tray": _bool,
                 "discord_rpc": _bool, "discord_detail": _enum("minimal", "full"),
                 "start_on": _enum("last", "home"), "prefetch": _bool},
    "downloads": {"max_parallel": _int(1, 32), "resume": _enum("ask", "auto", "off")},
    "trash": {"keep_days": _int(1, 90), "max_mb": _int(256, 102400)},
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
            self._data = _sanitize(raw, DEFAULTS, SCHEMA, "", self.warnings)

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
