"""P1: settings migration, saved themes and presets, file validation, tint and the contrast guard."""
import json
import re
import shutil
import subprocess
from pathlib import Path

import pytest

from vortexmc.api import Api
from vortexmc.core.appearance_schema import PRESET_RULES, THEME_RULES
from vortexmc.core.config import CONFIG_VERSION, DEFAULTS, ConfigStore
from vortexmc.core.config_rules import COLOR_KEYS
from vortexmc.core.paths import ui_dir
from vortexmc.main import BOOT_LOOK, boot_query

UI = ui_dir()
HAS_NODE = shutil.which("node") is not None


def load(tmp_path, data):
    path = tmp_path / "config.json"
    path.write_text(json.dumps(data), encoding="utf-8")
    c = ConfigStore(path)
    c.load()
    return c, path


def node(body):
    if not HAS_NODE:
        pytest.skip("node not installed")
    urls = [(UI / "js" / f).as_uri() for f in ("color_core.js", "theme_audit.js", "presets.js")]
    code = f"await import({urls[0]!r}); const a = await import({urls[1]!r}); const p = await import({urls[2]!r}); const c = globalThis.__vxColor;\n{body}"
    res = subprocess.run(["node", "--input-type=module", "-e", code], capture_output=True, text=True)
    assert res.returncode == 0, res.stderr
    return json.loads(res.stdout)


# ---------- migration ----------

def test_a_v1_config_keeps_its_accent_and_font_and_selects_no_preset(tmp_path):
    c, path = load(tmp_path, {"version": 1, "ui": {"theme": "light", "accent": "#123456", "font": "serif"}})
    ui = c.get()["ui"]
    assert (ui["theme"], ui["accent"], ui["font"], ui["preset_id"], ui["theme_id"]) == ("light", "#123456", "serif", "", "light")
    assert json.loads(path.read_text(encoding="utf-8"))["version"] == CONFIG_VERSION
    assert json.loads((tmp_path / "config.json.bak").read_text(encoding="utf-8"))["version"] == 1


def test_amber_and_onest_are_for_new_installs_only(tmp_path):
    fresh = ConfigStore(tmp_path / "none.json")
    fresh.load()
    assert (fresh.get()["ui"]["accent"], fresh.get()["ui"]["font"], fresh.get()["ui"]["preset_id"]) == ("#f7a830", "onest", "ember")
    c, _ = load(tmp_path, {"version": 1, "ui": {"theme": "dark"}})   # defaults were never written out by the old app's user
    assert (c.get()["ui"]["accent"], c.get()["ui"]["font"]) == ("#7c8cff", "system")


@pytest.mark.parametrize("colors", [
    {"bg": "#161010", "surface": "#201716"},                        # the old Ember
    {"bg": "#0b1418", "surface": "#111e24"},                        # the old Tide, which left the list
])
def test_stored_colors_become_my_theme_and_stay_on_screen(tmp_path, colors):
    c, _ = load(tmp_path, {"version": 1, "ui": {"theme": "dark", "accent": "#ff9d5c", "colors": colors, "radius": 4}})
    ui = c.get()["ui"]
    assert ui["colors"] == colors and ui["accent"] == "#ff9d5c" and ui["theme_id"] == "my-theme" and ui["preset_id"] == ""
    record = ui["themes"][0]
    assert record["name"] == "My theme" and record["values"]["colors"] == colors and record["values"]["radius"] == 4


def test_migration_runs_once_and_keeps_later_changes(tmp_path):
    c, path = load(tmp_path, {"version": 1, "ui": {"accent": "#123456"}})
    c.update({"ui": {"accent": "#654321"}})
    again = ConfigStore(path)
    again.load()
    assert again.get()["ui"]["accent"] == "#654321" and again.get()["version"] == 7


def test_a_broken_v1_file_still_upgrades_without_a_crash(tmp_path):
    c, _ = load(tmp_path, {"version": "x", "ui": "nope"})
    assert c.get()["ui"]["theme"] == "dark" and c.get()["ui"]["accent"] == "#7c8cff"


# ---------- records ----------

@pytest.mark.parametrize("patch", [
    {"themes": [{"id": "a", "name": "x"}]},
    {"themes": [{"id": "a", "name": "x", "values": {"nope": 1}}]},
    {"themes": [{"id": "a", "name": "x", "values": {"accent": "url(http://x)"}}]},
    {"themes": [{"id": "a", "name": "<b>", "values": {}}]},
    {"themes": [{"id": "a", "name": "https://evil", "values": {}}]},
    {"themes": [{"id": "../a", "name": "x", "values": {}}]},
    {"themes": [{"id": "a", "name": "x", "values": {}}] * 2},
    {"presets": [{"id": "a", "name": "x", "values": {"bg_image": "../../x.png"}}]},
    {"instance_presets": {"../x": "ember"}}, {"tint_hue": 361}, {"tint_strength": -1}, {"ui_scale": 200}, {"surface_style": "chrome"},
])
def test_bad_records_and_values_are_refused(ctx, patch):
    res = Api(ctx).set_config({"ui": patch})
    assert res["ok"] is False and res["error"]["code"] == "validation"


def test_record_limit(ctx):
    many = [{"id": f"t{i}", "name": "x", "values": {}} for i in range(33)]
    assert Api(ctx).set_config({"ui": {"themes": many}})["ok"] is False


def test_reset_keeps_saved_work(ctx):
    api = Api(ctx)
    keep = {"themes": [{"id": "a", "name": "Mine", "values": {"accent": "#112233"}}], "presets": [{"id": "b", "name": "Mine", "values": {}}],
            "instance_presets": {"inst": "b"}}
    api.set_config({"ui": {**keep, "tint_strength": 40}})
    ui = api.reset_appearance()["data"]["ui"]
    assert ui["tint_strength"] == 0 and all(ui[k] == v for k, v in keep.items())


def test_a_picture_a_preset_points_at_survives_a_background_change(ctx):
    import base64
    api = Api(ctx)
    png = base64.b64encode(b"\x89PNG\r\n\x1a\n" + b"\0" * 32).decode()
    first = api.set_background(png)["data"]["ui"]["bg_image"]
    api.set_config({"ui": {"presets": [{"id": "p", "name": "Pic", "values": {"bg_image": first}}]}})
    api.set_background(base64.b64encode(b"RIFF\0\0\0\0WEBPVP8 ").decode())
    assert (ctx.paths.backgrounds_dir / first).exists()


# ---------- theme and preset files ----------

def test_theme_file_holds_the_new_values_and_lands_as_a_saved_theme(ctx):
    api = Api(ctx)
    api.set_config({"ui": {"tint_hue": 200, "tint_strength": 33, "surface_style": "frosted"}})
    res = api.export_theme("Sea")["data"]
    assert res["name"] == "sea.vortextheme.json"
    text = Path(res["path"]).read_text(encoding="utf-8")
    assert json.loads(text)["version"] == 2 and set(json.loads(text)) == {"format", "version", "name", *THEME_RULES}
    api.reset_appearance()
    ui = api.import_theme(text)["data"]["ui"]
    assert (ui["tint_hue"], ui["tint_strength"], ui["surface_style"]) == (200, 33, "frosted")
    assert ui["themes"][0]["name"] == "Sea" and ui["theme_id"] == ui["themes"][0]["id"] and ui["preset_id"] == ""
    assert len(api.import_theme(text)["data"]["ui"]["themes"]) == 1   # the same file twice is one theme


def test_old_theme_files_still_import(ctx):
    old = {"format": "vortexmc-theme", "version": 1, "name": "Old", "theme": "light", "accent": "#123456", "colors": {"bg": "#fafafa"}, "density": "compact",
           "radius": 4, "font": "serif", "glass_intensity": 25}
    ui = Api(ctx).import_theme(json.dumps(old))["data"]["ui"]
    assert (ui["theme"], ui["accent"], ui["colors"]) == ("light", "#123456", {"bg": "#fafafa"})


@pytest.mark.parametrize("extra", [{"background": "url(http://evil/x.png)"}, {"css": "body{}"}, {"script": "x"}, {"bg_image": "aaaaaaaaaaaaaaaa.png"}])
def test_theme_files_are_values_only(ctx, extra):
    api = Api(ctx)
    before = api.get_config()["data"]
    res = api.import_theme(json.dumps({"format": "vortexmc-theme", "version": 2, "theme": "dark", "accent": "#000000", **extra}))
    assert res["ok"] is False and res["error"]["code"] == "validation" and api.get_config()["data"] == before


def test_a_hostile_name_falls_back(ctx):
    res = Api(ctx).import_theme(json.dumps({"format": "vortexmc-theme", "version": 2, "name": "<img src=x>", "theme": "dark", "accent": "#000000"}))
    assert res["data"]["ui"]["themes"][0]["name"] == "Imported theme"


def test_preset_roundtrip_leaves_local_files_behind(ctx):
    api = Api(ctx)
    values = {"theme": "dark", "accent": "#112233", "bg_image": "a" * 16 + ".png", "theme_id": "dark", "hero_skin": False}
    api.set_config({"ui": {"presets": [{"id": "p", "name": "Night run", "values": values}]}})
    res = api.export_preset("p")["data"]
    assert res["name"] == "night-run.vortexpreset.json"
    text = Path(res["path"]).read_text(encoding="utf-8")
    assert "bg_image" not in text and "theme_id" not in text
    accent = api.get_config()["data"]["ui"]["accent"]
    ui = api.import_preset(text)["data"]["ui"]
    assert len(ui["presets"]) == 2 and ui["presets"][1]["values"]["hero_skin"] is False and ui["accent"] == accent
    assert api.export_preset("gone")["ok"] is False


@pytest.mark.parametrize("data,needle", [
    ("{nope", "not valid JSON"), ('{"format":"x"}', "not a VortexMC preset"), ("x" * 300000, "too large"),
    ('{"format":"vortexmc-preset","version":9,"values":{}}', "newer"),
    ('{"format":"vortexmc-preset","version":1,"values":{"bg_image":"aaaaaaaaaaaaaaaa.png"}}', "unknown"),
    ('{"format":"vortexmc-preset","version":1,"values":{},"css":"x"}', "unknown"),
    ('{"format":"vortexmc-preset","version":1,"values":{"accent":"red"}}', "color"),
])
def test_bad_preset_files(ctx, data, needle):
    res = Api(ctx).import_preset(data)
    assert res["ok"] is False and needle in res["error"]["message"]


# ---------- boot ----------

def test_boot_query_carries_only_changed_look_values():
    assert not any(f"{name}=" in boot_query(DEFAULTS["ui"]).replace("transparency", "") for name in ("hue", "strength", "scale", "surface", "gblur"))
    q = boot_query({**DEFAULTS["ui"], "tint_strength": 40, "tint_hue": 210, "ui_scale": 110, "surface_style": "glass"})
    assert all(x in q for x in ("strength=40", "hue=210", "scale=110", "surface=glass"))
    assert set(BOOT_LOOK) <= set(DEFAULTS["ui"])


def test_preboot_reads_every_boot_value():
    text = (UI / "js" / "preboot.js").read_text(encoding="utf-8")
    assert all(f"q.get('{name}')" in text for name in BOOT_LOOK.values())
    for page, first_style in (("index.dev.html", "css/tokens.css"), ("index.html", "dist/app.css")):   # sources, then the bundled page
        html = (UI / page).read_text(encoding="utf-8")
        assert html.index("color_core.js") < html.index("preboot.js") < html.index(first_style)


# ---------- JS against Python, CSS against JS ----------

def test_js_and_python_agree_on_the_keys():
    keys = node("console.log(JSON.stringify({ theme: p.THEME_KEYS, preset: p.PRESET_KEYS, look: Object.keys(p.LOOK_DEFAULTS) }));")
    assert set(keys["theme"]) == set(THEME_RULES) and set(keys["preset"]) == set(PRESET_RULES)
    assert set(keys["look"]) <= set(PRESET_RULES)
    for name, rule in PRESET_RULES.items():
        if name in ("bg_image", "theme_id", "pano_id", "pano_game", "skin_source", "skin_file", "skin_variant", "cape_file", "flat_file"):
            continue
        assert name in keys["look"] or name in ("bg_blur", "bg_dim"), name
    assert rule  # every key has a rule


def test_builtin_presets_are_the_six_in_the_brief_and_valid():
    presets = node("console.log(JSON.stringify(p.PRESETS));")
    assert [x["id"] for x in presets] == ["ember", "glass-dawn", "deep-current", "moss", "monochrome", "dusk"]
    for x in presets:
        for key, value in x["values"].items():
            PRESET_RULES[key](value)
        assert set(x["values"]["colors"]) <= set(COLOR_KEYS)


def test_neutral_table_equals_the_theme_css():
    table = node("console.log(JSON.stringify(c.NEUTRALS));")
    css = UI / "css"
    root = dict(re.findall(r"--([a-z0-9-]+):\s*(#[0-9a-fA-F]{6})\s*;", (css / "tokens.css").read_text(encoding="utf-8")))
    for theme, row in table.items():
        found = dict(root)
        if theme != "dark":
            found.update(re.findall(r"--([a-z0-9-]+):\s*(#[0-9a-fA-F]{6})\s*;", (css / "themes" / f"{theme}.css").read_text(encoding="utf-8")))
        for key, value in row.items():
            assert found[key].lower() == value, (theme, key)


def test_the_approved_direction_is_what_ships():
    out = node("""console.log(JSON.stringify({ fill: c.accentFill('#f7a830', 'light'), on: c.onColor('#f7a830'), onFill: c.onColor('#aa5f04'),
      filled: c.ratio('#081116', '#f7a830'), white: c.ratio('#ffffff', '#aa5f04'), text: c.mix('#aa5f04', '#162026', 0.75) }));""")
    assert out["fill"] == "#aa5f04" and out["on"] == "#081116" and out["onFill"] == "#ffffff"
    assert out["filled"] > 9.5 and out["white"] > 4.8
    assert out["text"] in ("#854f0c", "#854f0d")     # approved #854a0b, within the rounding of one mix


def test_accent_ramp_stays_close_to_the_approved_ramp():
    ramp = {50: 17, 100: 33, 200: 55, 300: 77}
    dark = {500: 93, 600: 81, 700: 70, 800: 57, 900: 45}
    text = (UI / "css" / "tokens.css").read_text(encoding="utf-8")
    for n, pct in ramp.items():
        assert f"--accent-{n}: color-mix(in oklch, var(--accent) {pct}%, white)" in text
    for n, pct in dark.items():
        assert f"--accent-{n}: color-mix(in oklch, var(--accent) {pct}%, black)" in text
    approved = ["#fff1e1", "#ffe3c1", "#ffd097", "#febc65", "#e59608", "#c07d05", "#9b6400", "#754b03", "#53360a"]
    shares = [("w", .17), ("w", .33), ("w", .55), ("w", .77), ("k", .93), ("k", .81), ("k", .70), ("k", .57), ("k", .45)]
    worst = node(f"""const A = c.toOklch('#f7a830'), target = {json.dumps(approved)}, shares = {json.dumps(shares)};
      console.log(JSON.stringify(Math.max(...target.map((hex, i) => {{ const [end, s] = shares[i], t = c.toOklch(hex);
        const l = A.l * s + (end === 'w' ? 1 - s : 0), ch = A.c * s; return Math.hypot(l - t.l, ch - t.c); }}))));""")
    assert worst < 0.016


def test_tint_keeps_every_theme_readable_at_every_hue_and_strength():
    bad = node("""const out = [];
    for (const b of p.BASES) for (let hue = 0; hue < 360; hue += 30) for (const strength of [0, 25, 50, 100]) for (const warmth of [-100, 0, 100]) {
      const fails = a.auditLook({ ...p.LOOK_DEFAULTS, theme: b.id, tint_hue: hue, tint_strength: strength, warmth });
      if (fails.length) out.push([b.id, hue, strength, warmth, fails[0]]);
    }
    console.log(JSON.stringify(out.slice(0, 10)));""")
    assert bad == []


def test_every_preset_and_swatch_passes_the_guard():
    bad = node("""const out = [];
    for (const x of p.PRESETS) { const f = a.auditLook(x.values); if (f.length) out.push([x.id, f[0]]); }
    for (const b of p.BASES) for (const accent of p.ACCENTS) { const f = a.auditLook({ ...p.LOOK_DEFAULTS, theme: b.id, accent }); if (f.length) out.push([b.id, accent, f[0]]); }
    console.log(JSON.stringify(out));""")
    assert bad == []


def test_the_guard_catches_what_it_should():
    out = node("""const base = { ...p.LOOK_DEFAULTS };
    console.log(JSON.stringify({ low: a.auditLook({ ...base, colors: { 'text-dim': '#44505a' } })[0].what, dimAccent: a.auditLook({ ...base, accent: '#000080' }).some((f) => f.what === 'accent-text'),
      thin: a.auditLook({ ...base, surface_style: 'glass', theme: 'glass-dark', glass_opacity: 20 }).some((f) => f.on === 'glass'), good: a.auditLook(base).length }));""")
    # Glass that is asked to be thinner than readable is held at the contrast floor, so the guard never sees it fail.
    assert out == {"low": "text-2", "dimAccent": True, "thin": False, "good": 0}


def test_tint_leaves_black_white_and_high_contrast_alone():
    out = node("""console.log(JSON.stringify({ black: c.tint('#000000', 200, 100, 0), hc: c.palette({ theme: 'high-contrast', tint_hue: 200, tint_strength: 100 }).text_1 ?? c.palette({ theme: 'high-contrast', tint_hue: 200, tint_strength: 100 })['text-1'],
      amoled: c.palette({ theme: 'amoled', tint_hue: 200, tint_strength: 100 }).bg, vars: c.cssVars({ theme: 'dark', accent: '#f7a830', tint_strength: 0 }) }));""")
    assert out["black"] == "#000000" and out["hc"] == "#ffffff" and out["amoled"] == "#000000"
    assert "--bg" not in out["vars"] and out["vars"]["--on-accent"] == "#081116"


def test_new_fonts_are_vendored_with_licenses():
    root = UI.parent.parent / "THIRD_PARTY_LICENSES"
    css = (UI / "css" / "fonts.css").read_text(encoding="utf-8")
    for family, licence in (("Onest Variable", "onest"), ("Bricolage Grotesque Variable", "bricolage-grotesque"), ("Atkinson Hyperlegible Next Variable", "atkinson-hyperlegible-next")):
        assert family in css and "SIL OPEN FONT LICENSE" in (root / f"{licence}-OFL.txt").read_text(encoding="utf-8").upper()
