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
_INSTANCE_ID = re.compile(r"^[A-Za-z0-9_.-]{1,96}\Z")   # an instance id, or "<layout>_<instance id>" for a layout other than VortexMC's own
URL_MAX = 200
_COMMUNITY_URL = re.compile(r"^https://[A-Za-z0-9.-]+(:\d{1,5})?(/[A-Za-z0-9._~%/?#=&+-]*)?\Z")
_BAD_NAME = re.compile(r"[\x00-\x1f\x7f<>{}]|://|url\(", re.IGNORECASE)
# Direction and zero-width marks can make a name read as something else ("\u202eevil"). Removed, not refused, so a
# saved list that already holds one keeps loading.
_INVISIBLE = re.compile("[\u200b-\u200f\u202a-\u202e\u2066-\u2069\ufeff]")

SURFACES = ("auto", "solid", "frosted", "glass")
SKIN_SOURCES = ("account", "custom", "flat")
TINT_SOURCES = ("off", "skin", "backdrop", "instance")

# Settings that no longer exist: the animated Home panorama, parallax, particles, the ambient canvas and auto-degrade
# (the backdrop is one static layer now). An old config file, a saved theme or preset, or an exported preset that still
# has them keeps loading: they are dropped without a word (core/config_migrate.py v6 -> v7 does it once on disk).
RETIRED = frozenset({
    "backdrop", "ambient", "ambient_particles", "ambient_spotlight", "panoramas", "pano_id", "pano_game", "pano_time",
    "pano_blur", "pano_dim", "pano_saturation", "pano_tint", "pano_speed", "pano_parallax", "pano_vignette", "pano_scrim",
    "hero_particles", "hero_parallax", "hero_cycle", "hero_tint", "hero_accent_app", "auto_degrade", "degrade",
})

# What a theme decides. tests/test_theme_system.py keeps this equal to THEME_KEYS in ui/js/presets.js.
THEME_RULES: dict[str, Any] = {
    "theme": _enum(*THEMES), "accent": _hex, "colors": _colors,
    "density": _enum("comfortable", "compact"), "radius": _int(0, 24), "font": _enum(*FONTS),
    "glass_intensity": _int(0, 100), "tint_hue": _int(0, 360), "tint_strength": _int(0, 100),
    "warmth": _int(-100, 100), "surface_style": _enum(*SURFACES),
    "glass_blur": _int(-1, 40), "glass_opacity": _int(-1, 100), "glass_sat": _int(100, 240),
    "border_strength": _int(0, 100), "shadow_strength": _int(0, 200), "ui_scale": _int(80, 130),
}
# What a preset adds on top. bg_image names a stored file, so it never leaves this machine in an export.
PRESET_RULES: dict[str, Any] = {
    **THEME_RULES, "theme_id": lambda x: _record_id(x, empty=False), "tint_auto": _enum(*TINT_SOURCES),
    "bg_image": _background, "bg_blur": _int(0, 30), "bg_dim": _int(0, 90),
    "hero": _bool, "hero_skin": _bool, "sound": _bool, "sound_volume": _int(0, 100),
    "skin_source": _enum(*SKIN_SOURCES), "skin_file": _background, "skin_variant": _enum("classic", "slim"),
    "cape_file": _background, "flat_file": _background,
}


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
    """Unknown keys are refused, not dropped: a file with extra keys was not made by this app. Retired keys (settings an
    older version had) are the exception: they are dropped, so old saved themes and exported presets still load."""
    if not isinstance(values, dict):
        raise ValueError("must be an object of values")
    values = {k: v for k, v in values.items() if k not in RETIRED}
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


_PAGE_ID = re.compile(r"^[a-z][a-z-]{0,29}\Z")


def _page_accents(x: Any) -> dict[str, str]:
    """route id -> accent colour. A page with an entry wears that accent instead of the theme's; unknown routes are ignored."""
    if not isinstance(x, dict) or len(x) > MAX_RECORDS:
        raise ValueError(f"must be an object of up to {MAX_RECORDS} entries")
    for k, v in x.items():
        if not isinstance(k, str) or not _PAGE_ID.match(k):
            raise ValueError("contains an invalid page id")
        _hex(v)
    return {k: _hex(v) for k, v in x.items()}


PRISM_GROUPS_MAX = 64
PRISM_NOTE_MAX = 8000
_PRISM_FLAGS = ("menubar", "statusbar_hidden", "edit_on_double_click")


def _prismlayout(x: Any) -> dict[str, Any]:
    """What only Prism Layout keeps (docs/layouts/prism/SPEC.md D3): instance groups, the collapsed ones, notes per
    instance and three view switches. Stale instance ids are harmless: the UI ignores ids it cannot find."""
    if not isinstance(x, dict) or set(x) - {"groups", "collapsed", "notes", *_PRISM_FLAGS}:
        raise ValueError("has an unknown key")
    groups, collapsed, notes = x.get("groups", {}), x.get("collapsed", []), x.get("notes", {})
    if not isinstance(groups, dict) or len(groups) > PRISM_GROUPS_MAX:
        raise ValueError(f"up to {PRISM_GROUPS_MAX} groups")
    if not isinstance(collapsed, list) or len(collapsed) > PRISM_GROUPS_MAX:
        raise ValueError(f"up to {PRISM_GROUPS_MAX} collapsed groups")
    if not isinstance(notes, dict) or len(notes) > MAX_BINDINGS:
        raise ValueError(f"up to {MAX_BINDINGS} notes")
    out: dict[str, Any] = {"groups": {}, "collapsed": [n if n == "" else clean_name(n) for n in collapsed], "notes": {}}   # "" is the ungrouped section
    for name, ids in groups.items():
        if not isinstance(ids, list) or len(ids) > MAX_BINDINGS or not all(isinstance(i, str) and _INSTANCE_ID.match(i) for i in ids):
            raise ValueError("a group holds an invalid instance id")
        out["groups"][clean_name(name)] = list(dict.fromkeys(ids))
    for iid, text in notes.items():
        if not isinstance(iid, str) or not _INSTANCE_ID.match(iid) or not isinstance(text, str) or len(text) > PRISM_NOTE_MAX:
            raise ValueError("contains an invalid note")
        out["notes"][iid] = text
    for flag in _PRISM_FLAGS:
        if flag in x:
            out[flag] = _bool(x[flag])
    return out


def _community_url(value: Any) -> str:
    """The player's own community link. https only, no credentials, nothing that could be read as markup."""
    if value == "":
        return value
    if not isinstance(value, str) or len(value) > URL_MAX or not _COMMUNITY_URL.match(value):
        raise ValueError("must be an https link")
    return value


APPEARANCE_DEFAULTS: dict[str, Any] = {
    "theme_id": "dark", "preset_id": "ember", "themes": [], "presets": [], "instance_presets": {}, "page_accents": {}, "prismlayout": {},
    "tint_hue": 72, "tint_strength": 0, "tint_auto": "off", "warmth": 0, "surface_style": "auto",
    "glass_blur": -1, "glass_opacity": -1, "glass_sat": 180, "border_strength": 50, "shadow_strength": 100,
    "ui_scale": 100,
    "skin_source": "account", "skin_file": "", "skin_variant": "classic", "cape_file": "", "flat_file": "",
    "track_outside": False, "community_url": "",
}
APPEARANCE_SCHEMA: dict[str, Any] = {
    "theme_id": _record_id, "preset_id": _record_id, "themes": _records(THEME_RULES), "presets": _records(PRESET_RULES),
    "instance_presets": _bindings, "page_accents": _page_accents, "prismlayout": _prismlayout, "track_outside": _bool, "community_url": _community_url,
    **{k: v for k, v in PRESET_RULES.items() if k in APPEARANCE_DEFAULTS and k != "theme_id"},
}
