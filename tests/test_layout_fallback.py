"""Saved settings that name a deleted layout fall back to VortexMC (the only layout), keeping every other saved choice."""
import json

import pytest

from vortexmc.core.config import DEFAULTS, LAYOUTS, ConfigStore

DELETED = ("crit", "fastclient", "lunar", "prism", "modrinth", "curseforge", "official", "sklauncher", "badlion", "pcl",
           "atlauncher", "gdlauncher", "console", "minimal")


def test_vortex_is_the_default_and_no_deleted_layout_came_back():
    assert LAYOUTS[0] == DEFAULTS["ui"]["layout"] == "vortex" and len(DELETED) == 14 and not set(DELETED) & set(LAYOUTS)


@pytest.mark.parametrize("layout", DELETED)
def test_a_saved_deleted_layout_loads_as_vortex_and_keeps_the_rest(tmp_path, layout):
    path = tmp_path / "config.json"
    path.write_text(json.dumps({"version": 7, "ui": {"layout": layout, "nav": "top", "density": "compact", "accent": "#123456", "radius": 4}}))
    store = ConfigStore(path)
    store.load()
    ui = store.get()["ui"]
    assert ui["layout"] == "vortex"
    assert (ui["nav"], ui["density"], ui["accent"], ui["radius"]) == ("top", "compact", "#123456", 4)
