"""Settings file upgrades. Each step takes the raw dict of one version and returns the next."""
from __future__ import annotations

from typing import Any

CONFIG_VERSION = 7
OLD_DEFAULT_ACCENT = "#7c8cff"
OLD_DEFAULT_FONT = "system"
MY_THEME_ID = "my-theme"
MY_THEME_NAME = "My theme"


def _v1_to_v2(raw: dict[str, Any]) -> dict[str, Any]:
    """Amber and Onest are for new installs: someone upgrading keeps the accent and font they had.

    Old presets were stored as ui.theme + ui.colors, and the ids Dusk, Moss and Ember now mean something else, so any
    stored colors become one saved theme, "My theme", and no preset is selected. The values are kept as they were.
    """
    ui = dict(raw["ui"]) if isinstance(raw.get("ui"), dict) else {}
    ui.setdefault("accent", OLD_DEFAULT_ACCENT)
    ui.setdefault("font", OLD_DEFAULT_FONT)
    ui["preset_id"] = ""
    theme = ui.get("theme", "dark")
    ui["theme_id"] = theme if isinstance(theme, str) else "dark"
    colors = ui.get("colors")
    if isinstance(colors, dict) and colors:
        values = {k: ui[k] for k in ("theme", "accent", "colors", "density", "radius", "font", "glass_intensity") if k in ui}
        ui["themes"] = [{"id": MY_THEME_ID, "name": MY_THEME_NAME, "values": values}]
        ui["theme_id"] = MY_THEME_ID
    return {**raw, "version": 2, "ui": ui}


def _v2_to_v3(raw: dict[str, Any]) -> dict[str, Any]:
    """P3 adds the app-wide ambient layer. Someone who had switched the hero particles off does not get new particles
    across the whole app: their ambient particles start off. Everything else takes the defaults."""
    ui = dict(raw["ui"]) if isinstance(raw.get("ui"), dict) else {}
    if ui.get("hero_particles") is False:
        ui.setdefault("ambient_particles", "off")
    return {**raw, "version": 3, "ui": ui}


def _v3_to_v4(raw: dict[str, Any]) -> dict[str, Any]:
    """P4 adds nav_compact, title_bar and palette_recent. All three start at their defaults, so nothing is rewritten."""
    return {**raw, "version": 4}


def _v4_to_v5(raw: dict[str, Any]) -> dict[str, Any]:
    """P5 adds the panorama, skin source and Home link values. All start at their defaults: the picture someone chose for
    the hero (bg_image, backdrop) keeps working as it did, and the skin stays the account's until they pick another."""
    return {**raw, "version": 5}


def _v5_to_v6(raw: dict[str, Any]) -> dict[str, Any]:
    """P6 adds instances_view and instances_sort. Both start at their defaults, so nothing is rewritten."""
    return {**raw, "version": 6}


def _v6_to_v7(raw: dict[str, Any]) -> dict[str, Any]:
    """The animated Home panorama, parallax, particles, the ambient canvas and auto-degrade are gone: the backdrop is one
    static layer. Their keys leave ui and every saved theme and preset, so nothing that still holds them is refused
    (a saved record with an unknown key would otherwise fail validation and the whole list would be reset). Anything
    that is not the shape this app wrote is left alone for the schema to judge."""
    from .appearance_schema import RETIRED
    ui = dict(raw["ui"]) if isinstance(raw.get("ui"), dict) else {}
    for key in RETIRED:
        ui.pop(key, None)
    for group in ("themes", "presets"):
        records = ui.get(group)
        if isinstance(records, list):
            ui[group] = [{**r, "values": {k: v for k, v in r["values"].items() if k not in RETIRED}}
                         if isinstance(r, dict) and isinstance(r.get("values"), dict) else r for r in records]
    return {**raw, "version": 7, "ui": ui}


STEPS = {1: _v1_to_v2, 2: _v2_to_v3, 3: _v3_to_v4, 4: _v4_to_v5, 5: _v5_to_v6, 6: _v6_to_v7}


def migrate(raw: dict[str, Any]) -> dict[str, Any]:
    """Returns raw itself when nothing changed, so the caller knows whether to save. A newer file is left alone."""
    version = raw.get("version", 1)
    if isinstance(version, bool) or not isinstance(version, int) or version < 1:
        version = 1
    out = raw
    while version in STEPS:
        out = STEPS[version](out)
        version += 1
    return out
