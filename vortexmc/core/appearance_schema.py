"""Settings for the theme system: look values, saved themes, saved presets, per-instance bindings.

A theme or preset record is {id, name, values}: plain values, each checked by the same rule as the live setting, so a
record can never hold a URL, a CSS string or a key the app does not know. The live ui.* values stay flat: applying a
record copies its values there, so first paint and every older reader keep working without knowing records exist.
"""
from __future__ import annotations

import re
from typing import Any

from .config_rules import FONTS, THEMES, _background, _bool, _colors, _enum, _hex, _int

MAX_RECORDS = 32
MAX_BINDINGS = 256
NAME_MAX = 60
_RECORD_ID = re.compile(r"^[a-z0-9][a-z0-9-]{0,39}\Z")
_INSTANCE_ID = re.compile(r"^[A-Za-z0-9_.-]{1,64}\Z")
MAX_PANORAMAS = 24
URL_MAX = 200
PANO_KINDS = ("image", "equirect", "cube")
_COMMUNITY_URL = re.compile(r"^https://[A-Za-z0-9.-]+(:\d{1,5})?(/[A-Za-z0-9._~%/?#=&+-]*)?\Z")
_GAME_VERSION = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._ -]{0,63}\Z")
_BAD_NAME = re.compile(r"[\x00-\x1f\x7f<>{}]|://|url\(", re.IGNORECASE)
# Direction and zero-width marks can make a name read as something else ("\u202eevil"). Removed, not refused, so a
# saved list that already holds one keeps loading.
_INVISIBLE = re.compile("[\u200b-\u200f\u202a-\u202e\u2066-\u2069\ufeff]")

SURFACES = ("auto", "solid", "frosted", "glass")
BACKDROPS = ("auto", "scene", "image", "screenshot", "panorama", "game")
PANO_TIMES = ("auto", "dawn", "day", "dusk", "night")
SKIN_SOURCES = ("account", "custom", "flat")
TINT_SOURCES = ("off", "skin", "backdrop", "instance")
PARTICLES = ("off", "embers", "dust", "snow")  # ui/js/alive/flags.js PARTICLE_KINDS

# What a theme decides. tests/test_theme_system.py keeps this equal to THEME_KEYS in ui/js/presets.js.
THEME_RULES: dict[str, Any] = {
    "theme": _enum(*THEMES), "accent": _hex, "colors": _colors,
    "density": _enum("comfortable", "compact"), "radius": _int(0, 24), "font": _enum(*FONTS),
    "glass_intensity": _int(0, 100), "tint_hue": _int(0, 360), "tint_strength": _int(0, 100),
    "warmth": _int(-100, 100), "surface_style": _enum(*SURFACES),
    "glass_blur": _int(-1, 40), "glass_opacity": _int(-1, 100), "glass_sat": _int(100, 240),
    "border_strength": _int(0, 100), "shadow_strength": _int(0, 200), "ui_scale": _int(80, 130),
    "backdrop": _enum(*BACKDROPS),
}
# What a preset adds on top. bg_image names a stored file, so it never leaves this machine in an export.
PRESET_RULES: dict[str, Any] = {
    **THEME_RULES, "theme_id": lambda x: _record_id(x, empty=False), "tint_auto": _enum(*TINT_SOURCES),
    "bg_image": _background, "bg_blur": _int(0, 30), "bg_dim": _int(0, 90),
    "hero": _bool, "hero_particles": _bool, "hero_parallax": _bool, "hero_skin": _bool, "hero_cycle": _bool,
    "sound": _bool, "sound_volume": _int(0, 100),
    "ambient": _bool, "ambient_particles": _enum(*PARTICLES), "ambient_spotlight": _bool,
    "pano_id": lambda x: _record_id(x), "pano_game": lambda x: _game_version(x), "pano_time": _enum(*PANO_TIMES),
    "pano_blur": _int(0, 30), "pano_dim": _int(0, 90), "pano_saturation": _int(0, 200), "pano_tint": _int(0, 100),
    "pano_speed": _int(0, 100), "pano_parallax": _int(0, 100), "pano_vignette": _int(0, 100), "pano_scrim": _int(0, 100),
    "skin_source": _enum(*SKIN_SOURCES), "skin_file": _background, "skin_variant": _enum("classic", "slim"),
    "cape_file": _background, "flat_file": _background,
}


def _game_version(x: Any) -> str:
    """A Minecraft version folder name, or empty for none. It becomes a path later, through Mojang.client_jar and safe_join."""
    if x == "":
        return x
    if not isinstance(x, str) or not _GAME_VERSION.match(x):
        raise ValueError("must be a version name")
    return x


def clean_name(x: Any) -> str:
    if isinstance(x, str):
        x = _INVISIBLE.sub("", x)
    if not isinstance(x, str) or not 0 < len(x.strip()) <= NAME_MAX or _BAD_NAME.search(x):
        raise ValueError(f"must be a plain name of up to {NAME_MAX} characters")
    return x.strip()


def _record_id(x: Any, empty: bool = True) -> str:
    if x == "" and empty:
        return x
    if not isinstance(x, str) or not _RECORD_ID.match(x):
        raise ValueError("must be a short id")
    return x


def check_values(values: Any, rules: dict[str, Any]) -> dict[str, Any]:
    """Unknown keys are refused, not dropped: a file with extra keys was not made by this app."""
    if not isinstance(values, dict):
        raise ValueError("must be an object of values")
    unknown = sorted(str(k) for k in values if k not in rules)
    if unknown:
        raise ValueError("unknown values: " + ", ".join(unknown)[:200])
    return {k: rules[k](v) for k, v in values.items()}


def _records(rules: dict[str, Any]):
    def check(x: Any) -> list[dict[str, Any]]:
        if not isinstance(x, list) or len(x) > MAX_RECORDS:
            raise ValueError(f"must be a list of up to {MAX_RECORDS}")
        out, seen = [], set()
        for item in x:
            if not isinstance(item, dict) or set(item) != {"id", "name", "values"}:
                raise ValueError("each item needs an id, a name and values")
            rid = _record_id(item["id"], empty=False)
            if rid in seen:
                raise ValueError("ids must be unique")
            seen.add(rid)
            out.append({"id": rid, "name": clean_name(item["name"]), "values": check_values(item["values"], rules)})
        return out
    return check


def _bindings(x: Any) -> dict[str, str]:
    """instance id -> preset id. A stale entry is harmless: the UI ignores ids it cannot find."""
    if not isinstance(x, dict) or len(x) > MAX_BINDINGS:
        raise ValueError(f"must be an object of up to {MAX_BINDINGS} entries")
    for k, v in x.items():
        if not isinstance(k, str) or not _INSTANCE_ID.match(k):
            raise ValueError("contains an invalid instance id")
        _record_id(v, empty=False)
    return dict(x)


def _panoramas(value: Any) -> list[dict[str, Any]]:
    """The panorama library: plain values, and file names of the media folder's generated shape only."""
    if not isinstance(value, list) or len(value) > MAX_PANORAMAS:
        raise ValueError(f"up to {MAX_PANORAMAS} panoramas")
    out = []
    for r in value:
        if not isinstance(r, dict) or set(r) != {"id", "name", "kind", "files", "thumb"}:
            raise ValueError("unexpected panorama record")
        files = r["files"]
        if r["kind"] not in PANO_KINDS or not isinstance(files, list) or len(files) != (6 if r["kind"] == "cube" else 1):
            raise ValueError("unexpected panorama kind")
        out.append({"id": _record_id(r["id"], empty=False), "name": clean_name(r["name"]), "kind": r["kind"],
                    "files": [_background(f) for f in files], "thumb": _background(r["thumb"])})
    return out


def _community_url(value: Any) -> str:
    """The player's own community link. https only, no credentials, nothing that could be read as markup."""
    if value == "":
        return value
    if not isinstance(value, str) or len(value) > URL_MAX or not _COMMUNITY_URL.match(value):
        raise ValueError("must be an https link")
    return value


APPEARANCE_DEFAULTS: dict[str, Any] = {
    "theme_id": "dark", "preset_id": "ember", "themes": [], "presets": [], "instance_presets": {},
    "tint_hue": 72, "tint_strength": 0, "tint_auto": "off", "warmth": 0, "surface_style": "auto",
    "glass_blur": -1, "glass_opacity": -1, "glass_sat": 180, "border_strength": 50, "shadow_strength": 100,
    "ui_scale": 100, "backdrop": "auto", "ambient": True, "ambient_particles": "embers", "ambient_spotlight": True,
    "pano_id": "", "pano_game": "", "pano_time": "auto", "pano_blur": 0, "pano_dim": 0, "pano_saturation": 100, "pano_tint": 0,
    "pano_speed": 30, "pano_parallax": 50, "pano_vignette": 40, "pano_scrim": 50,
    "skin_source": "account", "skin_file": "", "skin_variant": "classic", "cape_file": "", "flat_file": "",
    "panoramas": [], "track_outside": False, "community_url": "",
}
APPEARANCE_SCHEMA: dict[str, Any] = {
    "theme_id": _record_id, "preset_id": _record_id, "themes": _records(THEME_RULES), "presets": _records(PRESET_RULES),
    "instance_presets": _bindings, "panoramas": _panoramas, "track_outside": _bool, "community_url": _community_url,
    **{k: v for k, v in PRESET_RULES.items() if k in APPEARANCE_DEFAULTS and k != "theme_id"},
}
