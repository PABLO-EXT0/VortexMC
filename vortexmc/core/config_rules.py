"""Validators shared by the settings schema. Each returns the clean value or raises ValueError."""
from __future__ import annotations

import re
from typing import Any, Callable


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


# Tokens a theme may override. preboot.js maps each key to its CSS variable (color_core.js COLOR_KEY).
COLOR_KEYS = ("bg", "surface", "surface-2", "surface-hover", "border", "text", "text-dim", "text-3",
              "danger", "success", "warning")
ONBOARDING_STEPS = ("welcome", "look", "folder", "profile", "import", "instance", "done")
THEMES = ("dark", "light", "amoled", "glass-dark", "glass-light", "high-contrast")
NO_POSITION = -32768  # window x/y before the window has ever been moved
FONTS = ("onest", "system", "atkinson", "native", "humanist", "geometric", "rounded", "serif", "mono")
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
