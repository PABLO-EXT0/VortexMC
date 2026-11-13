import base64
import json
import re
import shutil
import subprocess
import urllib.error
import urllib.request

import pytest

from vortexmc.api import Api
from vortexmc.core.config import COLOR_KEYS, DEFAULTS, SCHEMA, ConfigStore
from vortexmc.core.errors import ValidationError
from vortexmc.core.paths import ui_dir
from vortexmc.core.uiserver import UIServer
from vortexmc.main import boot_query, window_bg
from vortexmc.services import appearance as svc

PNG = b"\x89PNG\r\n\x1a\n" + b"\0" * 32
WEBP = b"RIFF\0\0\0\0WEBPVP8 "
HAS_NODE = shutil.which("node") is not None


def b64(data):
    return base64.b64encode(data).decode()


def test_old_config_gains_new_keys(tmp_path):
    path = tmp_path / "config.json"
    path.write_text(json.dumps({"version": 1, "ui": {"theme": "light"}}), encoding="utf-8")
    c = ConfigStore(path)
    c.load()
    ui = c.get()["ui"]
    assert ui["theme"] == "light" and ui["radius"] == 12 and ui["colors"] == {} and not c.warnings
    assert set(SCHEMA["ui"]) == set(DEFAULTS["ui"])


@pytest.mark.parametrize("patch", [
    {"colors": {"bg": "red"}}, {"colors": {"nope": "#000000"}}, {"colors": []},
    {"radius": 25}, {"radius": 2.5}, {"bg_dim": 91}, {"bg_blur": -1}, {"font": "comic"},
    {"tabs_hidden": ["settings"]}, {"tabs_order": ["a", "a"]}, {"tabs_order": ["../x"]},
    {"tabs_order": "home"}, {"bg_image": "../../secret.png"}, {"bg_image": "a.png"},
])
def test_invalid_appearance_rejected(ctx, patch):
    res = Api(ctx).set_config({"ui": patch})
    assert res["ok"] is False and res["error"]["code"] == "validation"


def test_colors_replace_rather_than_merge(ctx):
    api = Api(ctx)
    api.set_config({"ui": {"colors": {"bg": "#111111", "text": "#EEEEEE"}}})
    ui = api.set_config({"ui": {"colors": {"bg": "#222222"}}})["data"]["ui"]
    assert ui["colors"] == {"bg": "#222222"}


def test_defaults_are_not_shared_with_config(tmp_path):
    c = ConfigStore(tmp_path / "config.json")
    c.load()
    c.get()["ui"]["colors"]["bg"] = "#000000"
    assert DEFAULTS["ui"]["colors"] == {} and c.get()["ui"]["colors"] == {}


def test_theme_export_import_roundtrip(ctx):
    api = Api(ctx)
    api.set_config({"ui": {"theme": "light", "accent": "#112233", "colors": {"bg": "#fafafa"}, "radius": 4,
                           "font": "serif", "density": "compact"}})
    first = api.export_theme("Cool Theme!")["data"]
    second = api.export_theme("Cool Theme!")["data"]
    assert first["name"] == "cool-theme.vortextheme.json" and second["name"] == "cool-theme-2.vortextheme.json"
    text = open(first["path"], encoding="utf-8").read()
    api.reset_appearance()
    ui = api.import_theme(text)["data"]["ui"]
    assert (ui["theme"], ui["accent"], ui["colors"], ui["radius"], ui["font"], ui["density"]) == (
        "light", "#112233", {"bg": "#fafafa"}, 4, "serif", "compact")


def test_export_slug_cannot_escape_folder(ctx):
    res = Api(ctx).export_theme("../../evil")["data"]
    assert res["name"] == "evil.vortextheme.json"
    assert Api(ctx).export_theme("   ")["error"]["code"] == "validation"
    assert Api(ctx).export_theme("日本語")["data"]["name"] == "custom.vortextheme.json"


def test_import_without_colors_clears_current_colors(ctx):
    api = Api(ctx)
    api.set_config({"ui": {"colors": {"bg": "#111111"}}})
    theme = {"format": "vortexmc-theme", "version": 1, "theme": "dark", "accent": "#123456"}
    assert api.import_theme(json.dumps(theme))["data"]["ui"]["colors"] == {}


@pytest.mark.parametrize("text,needle", [
    ("{nope", "not valid JSON"), ("[]", "not a VortexMC theme"), ('{"format":"x"}', "not a VortexMC theme"),
    ('{"format":"vortexmc-theme"}', "version"),
    ('{"format":"vortexmc-theme","version":99,"theme":"dark","accent":"#000000"}', "newer"),
    ('{"format":"vortexmc-theme","version":1,"accent":"#000000"}', "missing"),
    ('{"format":"vortexmc-theme","version":1,"theme":"pink","accent":"#000000"}', "theme"),
    ('{"format":"vortexmc-theme","version":1,"theme":"dark","accent":"#000000","colors":{"x":"#000000"}}', "colors"),
    ("x" * 300000, "too large"),
])
def test_bad_theme_files_are_readable_errors(ctx, text, needle):
    api = Api(ctx)
    before = api.get_config()["data"]
    res = api.import_theme(text)
    assert res["ok"] is False and needle in res["error"]["message"]
    assert api.get_config()["data"] == before


def test_background_lifecycle(ctx):
    api = Api(ctx)
    folder = ctx.paths.backgrounds_dir
    one = api.set_background(b64(PNG))["data"]["ui"]["bg_image"]
    assert re.fullmatch(r"[a-f0-9]{16}\.png", one) and (folder / one).read_bytes() == PNG
    two = api.set_background(b64(WEBP))["data"]["ui"]["bg_image"]
    assert two.endswith(".webp") and [p.name for p in folder.iterdir()] == [two]
    assert api.clear_background()["data"]["ui"]["bg_image"] == ""
    assert not list(folder.iterdir())


def test_a_look_has_its_own_background_next_to_the_main_one(ctx):
    api = Api(ctx)
    folder = ctx.paths.backgrounds_dir
    main = api.set_background(b64(PNG))["data"]["ui"]["bg_image"]
    ctx.config.update({"ui": {"presets": [{"id": "i-abc", "name": "Mine", "values": {"theme_id": "dark"}}]}})
    ui = api.set_look_background("i-abc", b64(WEBP))["data"]["ui"]
    own = ui["presets"][0]["values"]["bg_image"]
    assert own.endswith(".webp") and ui["bg_image"] == main and {p.name for p in folder.iterdir()} == {main, own}   # both kept
    assert api.set_look_background("nope", b64(PNG))["ok"] is False and {p.name for p in folder.iterdir()} == {main, own}
    ui = api.clear_look_background("i-abc")["data"]["ui"]
    assert "bg_image" not in ui["presets"][0]["values"] and ui["bg_image"] == main and [p.name for p in folder.iterdir()] == [main]


@pytest.mark.parametrize("data,needle", [
    ("", "No image"), (123, "No image"), ("!!!notbase64", "damaged"),
    (b64(b"<svg onload=alert(1)>"), "PNG, JPEG"), (b64(b"plain text"), "PNG, JPEG"),
    ("A" * (15 * 1024 * 1024), "too large"),
])
def test_bad_backgrounds_rejected(ctx, data, needle):
    res = Api(ctx).set_background(data)
    assert res["ok"] is False and needle in res["error"]["message"]
    assert not list(ctx.paths.backgrounds_dir.iterdir())


def test_reset_clears_appearance_but_keeps_other_settings(ctx):
    api = Api(ctx)
    api.set_config({"ui": {"nav": "top", "tabs_hidden": ["discover"], "radius": 0}, "downloads": {"max_parallel": 3}})
    api.set_background(b64(PNG))
    cfg = api.reset_appearance()["data"]
    assert cfg["ui"] == DEFAULTS["ui"] and cfg["downloads"]["max_parallel"] == 3
    assert not list(ctx.paths.backgrounds_dir.iterdir())


def test_boot_query_carries_appearance():
    ui = {**DEFAULTS["ui"], "colors": {"bg": "#101010"}, "bg_image": "ab.png", "radius": 3}
    q = boot_query(ui)
    assert "radius=3" in q and "bg_image=ab.png" in q and "colors=%7B%22bg%22" in q
    assert "colors" not in boot_query(DEFAULTS["ui"]) and "bg_image" not in boot_query(DEFAULTS["ui"])


def test_window_bg_prefers_custom_color():
    assert window_bg({"theme": "light", "colors": {}}) == "#f1f5f8"
    assert window_bg({"theme": "light", "colors": {"bg": "#123456"}}) == "#123456"


def status(url):
    try:
        with urllib.request.urlopen(url, timeout=3) as r:
            return r.status, r.headers.get("Content-Type", ""), r.read()
    except urllib.error.HTTPError as e:
        return e.code, "", b""


def test_media_route_serves_only_generated_names(tmp_path):
    media = tmp_path / "bg"
    media.mkdir()
    name = "0123456789abcdef.png"
    (media / name).write_bytes(PNG)
    (media / "secret.png").write_bytes(b"x")
    (tmp_path / "config.json").write_text("{}")
    server = UIServer(ui_dir(), media_dir=media)
    base = server.start()
    try:
        code, ctype, body = status(f"{base}/media/{name}?x=1")
        assert code == 200 and ctype == "image/png" and body == PNG
        assert status(f"{base}/media/secret.png")[0] == 404
        assert status(f"{base}/media/..%2fconfig.json")[0] == 404
        assert status(f"{base}/media/../config.json")[0] == 404
        assert status(f"{base}/media/ffffffffffffffff.png")[0] == 404
        assert status(f"{base}/index.html")[0] == 200
    finally:
        server.stop()


NODE_SCRIPT = """
const r = await import('%s'); const p = await import('%s');
const routes = ['a', 'b', 'c', 'settings'].map((id) => ({ id }));
const ids = (l) => l.map((x) => x.id).join();
const out = {
  order: ids(r.orderedRoutes(routes, { tabs_order: ['c', 'gone', 'a'], tabs_hidden: [] })),
  visible: ids(r.visibleRoutes(routes, { tabs_order: [], tabs_hidden: ['b'] })),
  base: p.activeThemeId({ theme: 'light', colors: {} }),
  saved: p.activeThemeId({ theme: 'dark', theme_id: 'mine', themes: [{ id: 'mine' }], colors: {} }),
  custom: p.activeThemeId({ theme: 'dark', colors: { bg: '#000000' } }),
  presets: p.PRESETS, bases: p.BASES.map((b) => b.id), fonts: p.FONTS.map((f) => f[0]),
};
console.log(JSON.stringify(out));
"""


def luminance(hex_color):
    def ch(v):
        v /= 255
        return v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4
    n = int(hex_color[1:], 16)
    return 0.2126 * ch(n >> 16) + 0.7152 * ch((n >> 8) & 255) + 0.0722 * ch(n & 255)


def ratio(a, b):
    hi, lo = sorted((luminance(a), luminance(b)), reverse=True)
    return (hi + 0.05) / (lo + 0.05)


@pytest.fixture(scope="module")
def js():
    if not HAS_NODE:
        pytest.skip("node not installed")
    urls = (ui_dir() / "js" / "routes.js").as_uri(), (ui_dir() / "js" / "presets.js").as_uri()
    res = subprocess.run(["node", "--input-type=module", "-e", NODE_SCRIPT % urls], capture_output=True, text=True)
    assert res.returncode == 0, res.stderr
    return json.loads(res.stdout)


def test_tab_ordering_and_theme_matching(js):
    assert js["order"] == "c,a,b,settings" and js["visible"] == "a,c,settings"
    assert js["base"] == "light" and js["saved"] == "mine" and js["custom"] == "custom"


def test_presets_are_valid_and_readable(js):
    ui = SCHEMA["ui"]
    assert set(k for p in js["presets"] for k in p["values"]["colors"]) <= set(COLOR_KEYS)
    assert js["bases"] == ["dark", "light", "amoled", "glass-dark", "glass-light", "high-contrast"]  # matches THEMES in core/config.py
    assert tuple(js["fonts"]) == SCHEMA["ui"]["font"].__closure__[0].cell_contents
    for p in js["presets"]:
        v = p["values"]
        ui["theme"](v["theme"]), ui["accent"](v["accent"]), ui["colors"](v["colors"])
        if v["colors"]:
            c = v["colors"]
            assert ratio(c["text"], c["bg"]) >= 7, p["id"]
            assert ratio(c["text-dim"], c["surface"]) >= 4.5, p["id"]
            assert ratio(v["accent"], c["bg"]) >= 3, p["id"]
