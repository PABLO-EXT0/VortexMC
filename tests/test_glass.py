"""Glass themes: config, boot values, contrast of the real CSS tokens, solid fallbacks."""
import json
import re
import shutil
import subprocess

import pytest

from vortexmc.api import Api
from vortexmc.core.config import DEFAULTS, SCHEMA
from vortexmc.core.paths import ui_dir
from vortexmc.main import WINDOW_BG, boot_query, window_bg

CSS = ui_dir() / "css"
GLASS = ("glass-dark", "glass-light")


def luminance(hex_color):
    def ch(v):
        v /= 255
        return v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4
    n = int(hex_color[1:], 16)
    return 0.2126 * ch(n >> 16) + 0.7152 * ch((n >> 8) & 255) + 0.0722 * ch(n & 255)


def ratio(a, b):
    hi, lo = sorted((luminance(a), luminance(b)), reverse=True)
    return (hi + 0.05) / (lo + 0.05)


def over(tint, backdrop, alpha):
    t, b = int(tint[1:], 16), int(backdrop[1:], 16)
    ch = [round(((t >> s) & 255) * alpha + ((b >> s) & 255) * (1 - alpha)) for s in (16, 8, 0)]
    return "#%02x%02x%02x" % tuple(ch)


def tokens(theme):
    root = (CSS / "tokens.css").read_text(encoding="utf-8")
    text = (CSS / "themes" / f"{theme}.css").read_text(encoding="utf-8")
    found = dict(re.findall(r"--([a-z0-9-]+):\s*(#[0-9a-fA-F]{6})\s*;", root + text))
    return {**found, "surface": found["surface-1"], "surface-hover": found["surface-3"], "text": found["text-1"], "text-dim": found["text-2"],
            "danger": found["status-danger"], "success": found["status-success"], "warning": found["status-warning"]}


def glass_look(theme, intensity=100):
    """The clearest glass this theme allows (color_core.glassLook, worst picture): its level-1 opacity and the scrim."""
    if shutil.which("node") is None:
        pytest.skip("node not installed")
    script = (f"globalThis.window = globalThis; require({json.dumps(str(ui_dir() / 'js' / 'color_core.js'))});"
              f"console.log(JSON.stringify(globalThis.__vxColor.glassLook({{ theme: '{theme}', glass_intensity: {intensity} }}, [])))")
    res = subprocess.run(["node", "-e", script], capture_output=True, text=True)
    assert res.returncode == 0, res.stderr
    return json.loads(res.stdout)


def test_glass_settings_validated():
    ui = SCHEMA["ui"]
    assert {"glass-dark", "glass-light"} <= set(ui["theme"].__closure__[0].cell_contents)
    assert DEFAULTS["ui"]["glass_intensity"] == 60 and DEFAULTS["ui"]["reduced_transparency"] is False
    assert ui["glass_intensity"](0) == 0 and ui["glass_intensity"](100) == 100
    for bad in (-1, 101, 5.5, True, "50"):
        with pytest.raises(ValueError):
            ui["glass_intensity"](bad)
    with pytest.raises(ValueError):
        ui["reduced_transparency"]("yes")


def test_glass_values_roundtrip_through_theme_export(ctx):
    api = Api(ctx)
    api.set_config({"ui": {"theme": "glass-light", "glass_intensity": 25, "reduced_transparency": True}})
    path = api.export_theme("Glassy")["data"]["path"]
    text = open(path, encoding="utf-8").read()
    assert json.loads(text)["glass_intensity"] == 25 and "reduced_transparency" not in text
    api.reset_appearance()
    ui = api.import_theme(text)["data"]["ui"]
    assert (ui["theme"], ui["glass_intensity"]) == ("glass-light", 25)
    assert ui["reduced_transparency"] is False  # accessibility choice is personal, never imported


def test_boot_query_and_window_bg_cover_glass():
    q = boot_query({**DEFAULTS["ui"], "theme": "glass-dark", "glass_intensity": 33, "reduced_transparency": True})
    assert "theme=glass-dark" in q and "glass=33" in q and "transparency=reduced" in q
    assert "transparency=full" in boot_query(DEFAULTS["ui"])
    for theme in GLASS:
        assert window_bg({"theme": theme, "colors": {}}) == WINDOW_BG[theme] == tokens(theme)["bg"]


@pytest.mark.parametrize("theme", GLASS)
def test_glass_text_readable_over_any_backdrop(theme):
    t = tokens(theme)
    look = glass_look(theme)
    for picture in ("#000000", "#ffffff"):
        backdrop = over(t["bg"], picture, look["scrim"])   # the scrim always sits between the picture and the glass
        surface = over(t["surface"], backdrop, look["a1"])
        assert ratio(t["text"], surface) >= 4.5, (theme, backdrop)
        assert ratio(t["text-dim"], surface) >= 4.5, (theme, backdrop)
        for key in ("danger", "success", "warning"):
            assert ratio(t[key], surface) >= 3, (theme, backdrop, key)


@pytest.mark.parametrize("theme", GLASS)
def test_glass_solid_fallback_readable(theme):
    t = tokens(theme)
    for layer in ("surface", "surface-2", "surface-hover"):
        assert ratio(t["text"], t[layer]) >= 7, (theme, layer)
        assert ratio(t["text-dim"], t[layer]) >= 4.5, (theme, layer)
    for key in ("danger", "success", "warning"):
        assert ratio(t[key], t["surface"]) >= 4.5, (theme, key)


def test_glass_css_rules_hold():
    css = (CSS / "glass.css").read_text(encoding="utf-8")
    assert "@supports (backdrop-filter" in css and "prefers-reduced-transparency" in css
    assert 'data-transparency="reduced"' in css
    assert not re.search(r"(transition|animation)\s*:", css)  # backdrop-filter is never animated
    assert ".content-card" in css  # repeated result cards stay solid
    assert not re.search(r"#[0-9a-fA-F]{3,8}\b|rgba?\(", css)  # tokens only; colors live in themes/
    assert "glass.css" in (ui_dir() / "index.html").read_text(encoding="utf-8")
