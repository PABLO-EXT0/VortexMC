"""Design system: tokens only, motion rules, contrast in every theme, icons, fonts, licenses."""
import json
import re
import shutil
import subprocess
from pathlib import Path

import pytest

from vortexmc.core.paths import ui_dir

UI = ui_dir()
CSS = UI / "css"
ROOT = UI.parent.parent
HAS_NODE = shutil.which("node") is not None
THEMES = ("dark", "light", "amoled", "glass-dark", "glass-light", "high-contrast")
RAW_OK = {"tokens.css", "motion.css"}  # raw values live here and in themes/


def css_files(skip_raw=True):
    out = []
    for f in sorted(CSS.rglob("*.css")):
        if skip_raw and (f.name in RAW_OK or f.parent.name == "themes"):
            continue
        out.append(f)
    return out


def strip_comments(text):
    return re.sub(r"/\*.*?\*/", "", text, flags=re.S)


def declarations(text):
    """(property, value) for every declaration, ignoring selectors and at-rule preludes."""
    for m in re.finditer(r"([a-z-]+)\s*:\s*([^;{}]+);?", strip_comments(text)):
        yield m.group(1).strip(), m.group(2).strip()


# ---------- tokens only ----------

@pytest.mark.parametrize("f", css_files(), ids=lambda f: f.name)
def test_no_raw_colors(f):
    text = strip_comments(f.read_text(encoding="utf-8"))
    assert not re.search(r"#[0-9a-fA-F]{3,8}\b|\brgba?\(|\bhsla?\(", text), f"{f.name}: raw color, use a token"


@pytest.mark.parametrize("f", css_files(), ids=lambda f: f.name)
def test_no_raw_timings_or_easings(f):
    for prop, value in declarations(f.read_text(encoding="utf-8")):
        if prop.startswith(("transition", "animation")):
            assert not re.search(r"\d(ms|s)\b", value) or "var(--dur" in value or "calc(var(--dur" in value, f"{f.name}: {prop}: {value}"
            assert "cubic-bezier" not in value, f"{f.name}: {prop}: use an --ease token"


@pytest.mark.parametrize("f", css_files(), ids=lambda f: f.name)
def test_spacing_and_radius_use_the_scale(f):
    for prop, value in declarations(f.read_text(encoding="utf-8")):
        if re.fullmatch(r"(padding|margin|gap|row-gap|column-gap)(-[a-z]+)?", prop):
            assert not any(int(n) >= 4 for n in re.findall(r"(?<![\w.-])(\d+)px", value)), f"{f.name}: {prop}: {value}"
        if prop.startswith("border") and prop.endswith("radius"):
            assert not any(int(n) >= 4 for n in re.findall(r"(?<![\w.-])(\d+)px", value)), f"{f.name}: {prop}: {value}"


def test_only_transform_and_opacity_animate():
    for f in css_files(skip_raw=False):
        text = strip_comments(f.read_text(encoding="utf-8"))
        for prop, value in declarations(text):
            if prop == "transition-property":
                names = [v.strip() for v in value.split(",")]
            elif prop == "transition" and value != "none":
                names = [part.strip().split()[0] for part in re.split(r",\s*(?![^()]*\))", value)]
            else:
                continue
            assert set(names) <= {"transform", "opacity"}, f"{f.name}: transition on {names}"
        for body in re.findall(r"@keyframes\s+[\w-]+\s*\{((?:[^{}]*\{[^}]*\})+)\s*\}", text):
            props = {p for p, _ in declarations(re.sub(r"[a-z0-9% ]+\{", "", body, flags=re.I))}
            assert props <= {"transform", "opacity"}, f"{f.name}: keyframes animate {props}"


def test_motion_tokens_follow_the_spec():
    text = ((CSS / "tokens.css").read_text(encoding="utf-8") + (CSS / "motion.css").read_text(encoding="utf-8"))
    for name, ms in (("dur-1", 90), ("dur-2", 150), ("dur-3", 220), ("dur-4", 360)):
        assert re.search(rf"--{name}:\s*calc\({ms}ms \* var\(--motion-scale\)\)", text), name
    for name in ("ease-standard", "ease-out", "ease-in", "ease-spring"):
        assert f"--{name}:" in text
    assert 'html[data-motion="reduced"] { --motion-scale: 0; }' in text and "prefers-reduced-motion" in text


def test_spec_scales_exist():
    text = re.search(r"^:root \{(.*?)^\}", (CSS / "tokens.css").read_text(encoding="utf-8"), re.S | re.M).group(1)
    assert [int(v) for v in re.findall(r"--space-\d:\s*(\d+)px", text)] == [4, 8, 12, 16, 24, 32, 48]
    assert [int(v) for v in re.findall(r"--fs-(?:xs|sm|md|lg|xl|2xl|3xl):\s*(\d+)px", text)] == [12, 13, 14, 16, 20, 28, 40]
    assert all(f"--shadow-{n}:" in text for n in (1, 2, 3, 4)) and "--radius-pill" in text
    whole = (CSS / "tokens.css").read_text(encoding="utf-8")   # the ramp is shared with .accent-scope, so it has its own rule
    assert all(f"--accent-{n}:" in whole for n in (50, 100, 200, 300, 400, 500, 600, 700, 800, 900))


def test_no_emoji_or_symbol_glyphs_in_ui():
    bad = re.compile("[\u2190-\u21ff\u2600-\u27bf\u2b00-\u2bff\U0001f000-\U0001faff\u2713\u2714\u2715\u2716]")
    for f in [*(g for g in UI.rglob("*.js") if "vendor" not in g.parts), *UI.rglob("*.css"), UI / "index.html"]:
        for n, line in enumerate(f.read_text(encoding="utf-8").splitlines(), 1):
            assert not bad.search(line), f"{f.name}:{n} uses a symbol glyph; use an icon"


# ---------- contrast ----------

def luminance(hex_color):
    def ch(v):
        v /= 255
        return v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4
    n = int(hex_color[1:], 16)
    return 0.2126 * ch(n >> 16) + 0.7152 * ch((n >> 8) & 255) + 0.0722 * ch(n & 255)


def ratio(a, b):
    hi, lo = sorted((luminance(a), luminance(b)), reverse=True)
    return (hi + 0.05) / (lo + 0.05)


def mix(a, b, share):
    """color-mix(in srgb, a share, b)"""
    x, y = int(a[1:], 16), int(b[1:], 16)
    return "#%02x%02x%02x" % tuple(round(((x >> s) & 255) * share + ((y >> s) & 255) * (1 - share)) for s in (16, 8, 0))


def hexes(path, selector=None):
    text = path.read_text(encoding="utf-8")
    if selector:
        text = re.search(re.escape(selector) + r"\s*\{(.*?)\n\}", text, re.S).group(1)
    return dict(re.findall(r"--([a-z0-9-]+):\s*(#[0-9a-fA-F]{6})\s*;", text))


OLD_NAMES = {"surface": "surface-1", "surface-hover": "surface-3", "text": "text-1", "text-dim": "text-2", "danger": "status-danger",
             "success": "status-success", "warning": "status-warning", "info": "status-info"}


def theme_tokens(theme):
    t = hexes(CSS / "tokens.css", ":root")
    if theme != "dark":
        t.update(hexes(CSS / "themes" / f"{theme}.css"))
    for old, new in OLD_NAMES.items():   # the new names own the values since P1
        t[old] = t[new]
    mix_pct = {"light": 75, "glass-light": 75, "high-contrast": 25}.get(theme, 60)
    declared = re.search(r"--accent-text-mix:\s*(\d+)%", (CSS / "themes" / f"{theme}.css").read_text(encoding="utf-8")) if theme != "dark" else None
    t["accent-text-mix"] = int(declared.group(1)) if declared else 60
    assert t["accent-text-mix"] == mix_pct, theme
    return t


def js_export(name):
    if not HAS_NODE:
        pytest.skip("node not installed")
    code = f"const m = await import({(UI / 'js' / 'presets.js').as_uri()!r}); console.log(JSON.stringify(m.{name}));"
    res = subprocess.run(["node", "--input-type=module", "-e", code], capture_output=True, text=True)
    assert res.returncode == 0, res.stderr
    return json.loads(res.stdout)


def light_fills(accents):
    """What a light theme paints for each accent: color_core.js darkens one that white text cannot sit on."""
    code = (f"await import({(UI / 'js' / 'color_core.js').as_uri()!r}); const c = globalThis.__vxColor;"
            f"console.log(JSON.stringify(Object.fromEntries({json.dumps(accents)}.map((a) => [a, c.accentFill(a, 'light')]))));")
    res = subprocess.run(["node", "--input-type=module", "-e", code], capture_output=True, text=True)
    assert res.returncode == 0, res.stderr
    return json.loads(res.stdout)


def palettes():
    """(label, tokens, accent) for every built-in theme and every preset (a preset layers colors on its theme)."""
    out = []
    for theme in THEMES:
        out.append((theme, theme_tokens(theme)))
    if HAS_NODE:
        for p in js_export("PRESETS"):
            v = p["values"]
            t = dict(theme_tokens(v["theme"]))
            t.update(v["colors"])
            t["accent"] = v["accent"]
            out.append((p["id"], t))
    return out


def check_palette(label, t):
    layers = [t["bg"], t["surface"], t["surface-2"], t["surface-hover"]]
    for layer in layers:
        assert ratio(t["text"], layer) >= 4.5, (label, "text", layer)
        assert ratio(t["text-dim"], layer) >= 4.5, (label, "text-dim", layer)
        assert ratio(t["text-3"], layer) >= 4.5, (label, "text-3", layer)
    for name in ("danger", "success", "warning", "info"):
        for layer in layers[1:]:
            assert ratio(t[name], layer) >= 4.5, (label, name, layer)
            assert ratio(t[name], mix(t[name], layer, 0.10)) >= 4.5, (label, name, "on its soft tint", layer)
    assert ratio(t["on-danger"], t["danger"]) >= 4.5, (label, "on-danger")
    for layer in layers:  # control edges are --border-strong: 3:1 on every layer a control can sit on
        edge = mix(t["text-dim"], t["surface"], 0.90)
        assert ratio(edge, layer) >= 3, (label, "border-strong", layer)


@pytest.mark.parametrize("theme", THEMES)
def test_builtin_theme_contrast(theme):
    check_palette(theme, theme_tokens(theme))


@pytest.mark.skipif(not HAS_NODE, reason="node not installed")
def test_preset_contrast():
    for label, tokens in palettes():
        if label not in THEMES:
            check_palette(label, tokens)


@pytest.mark.skipif(not HAS_NODE, reason="node not installed")
def test_accent_text_and_ring_readable_for_every_swatch():
    accents = js_export("ACCENTS")
    fills = light_fills(accents)
    for label, t in palettes():
        for accent in ([t["accent"]] if "accent" in t else accents):
            share = t["accent-text-mix"] / 100
            fill = fills.get(accent, light_fills([accent])[accent]) if t["text"] < "#808080" else accent   # dark ink = a light theme
            ink = mix(fill, t["text"], share)
            for layer in (t["surface"], t["surface-2"]):
                assert ratio(ink, layer) >= 4.5, (label, accent, layer)  # also the focus ring (3:1 needed)


# ---------- icons, fonts, licenses ----------

def sprite_ids():
    text = (UI / "assets" / "icons.svg").read_text(encoding="utf-8")
    return re.findall(r'<symbol id="([a-z0-9-]+)" viewBox="0 0 24 24">', text)


def test_sprite_matches_the_icon_list_and_is_wellformed():
    import xml.dom.minidom
    xml.dom.minidom.parse(str(UI / "assets" / "icons.svg"))
    wanted = [n.strip() for n in (ROOT / "tools" / "icons.txt").read_text(encoding="utf-8").splitlines() if n.strip() and not n.startswith("#")]
    assert sorted(sprite_ids()) == sorted(wanted)


def test_every_icon_the_ui_names_exists_in_the_sprite():
    have, used = set(sprite_ids()), set()
    for f in (g for g in UI.rglob("*.js") if "vendor" not in g.parts):
        text = f.read_text(encoding="utf-8")
        used |= set(re.findall(r"\bicon\('([a-z0-9-]+)'", text))
        used |= set(re.findall(r"\b(?:icon|iconName): '([a-z0-9-]+)'", text))
        for ternary in re.findall(r"icon\([^()]*\?\s*'([a-z0-9-]+)'\s*:\s*'([a-z0-9-]+)'", text):
            used |= set(ternary)
        for line in re.findall(r"^const (?:BANNER_ICON|ICON) = \{(.*?)\};", text, re.S | re.M):
            used |= set(re.findall(r":\s*'([a-z0-9-]+)'", line))
    assert used, "no icons found, the scan is broken"
    assert used <= have, f"icons missing from the sprite: {sorted(used - have)}"


def test_fonts_are_vendored_with_licenses():
    css = (CSS / "fonts.css").read_text(encoding="utf-8")
    for ref in re.findall(r'url\("([^"]+)"\)', css):
        assert (CSS / ref).resolve().is_file(), ref
    assert "font-display: swap" in css
    third = ROOT / "THIRD_PARTY_LICENSES"
    assert "SIL OPEN FONT LICENSE" in (third / "inter-OFL.txt").read_text(encoding="utf-8").upper()
    assert "ISC License" in (third / "lucide.txt").read_text(encoding="utf-8")


def test_no_remote_assets_in_the_ui():
    for f in [*UI.rglob("*.css"), *UI.rglob("*.js"), UI / "index.html"]:
        if f.name in ("mock.js", "mock_content.js") or "vendor" in f.parts:
            continue
        assert not re.search(r"(?:src|href)=\"https?://|url\(\s*[\"']?https?://|@import\s+url\(\s*[\"']?https?://", f.read_text(encoding="utf-8")), f.name


def test_gallery_route_is_hidden_and_linked_from_settings():
    routes = (UI / "js" / "routes.js").read_text(encoding="utf-8")
    assert re.search(r"path: '/design'.*parent: 'settings', nav: false", routes)
    assert "#/design" in (UI / "js" / "pages" / "settings" / "about.js").read_text(encoding="utf-8")
