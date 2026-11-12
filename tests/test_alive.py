"""P3 alive layer and motion engine: static rules, pure helpers in node (spring, easing, flags, sounds), settings keys
and the config upgrade. The ambient canvas and auto-degrade are gone (one static backdrop now: test_backdrop_glass.py).
Behavior in Chromium: test_alive_browser.py."""
import json
import re
import shutil
import subprocess

import pytest

from vortexmc.core.appearance_schema import PRESET_RULES
from vortexmc.core.config import DEFAULTS, ConfigStore
from vortexmc.core.paths import ui_dir
from vortexmc.main import boot_query

UI = ui_dir()
JS = UI / "js"
CSS = UI / "css"
HAS_NODE = shutil.which("node") is not None
ALIVE = sorted((JS / "alive").glob("*.js"))


def node(script: str):
    res = subprocess.run(["node", "--input-type=module", "-e", script], capture_output=True, text=True, timeout=60)
    assert res.returncode == 0, res.stderr
    return json.loads(res.stdout.strip().splitlines()[-1])


def m(rel: str) -> str:
    return (JS / rel).as_uri()


# ---------- static rules ----------

def test_alive_files_exist_and_stay_small():
    names = {f.name for f in ALIVE}
    assert names == {"flags.js", "index.js"}
    for f in [*ALIVE, JS / "sound.js", JS / "motion" / "spring.js", JS / "motion" / "animate.js", JS / "motion" / "pointer.js"]:
        assert len(f.read_text(encoding="utf-8").splitlines()) < 400, f.name


def test_the_css_spring_is_the_spring_in_code():
    text = ((CSS / "tokens.css").read_text(encoding="utf-8") + (CSS / "motion.css").read_text(encoding="utf-8"))
    printed = re.search(r"--ease-spring:\s*(linear\([^)]*\))", text).group(1)
    assert "@supports (transition-timing-function: linear(0, 1))" in text
    assert re.search(r"--ease-spring:\s*cubic-bezier\(", text), "engines without linear() keep a cubic-bezier"
    if HAS_NODE:
        assert node(f"import {{ springCurve }} from '{m('motion/spring.js')}'; console.log(JSON.stringify(springCurve()));") == printed


def test_emphasized_tokens_exist_so_the_named_transitions_run():
    text = ((CSS / "tokens.css").read_text(encoding="utf-8") + (CSS / "motion.css").read_text(encoding="utf-8"))
    assert "--ease-emphasized-out: var(--ease-out);" in text and "--ease-emphasized-in: var(--ease-in);" in text


def test_pointer_effects_move_only_transforms():
    for rel in ("motion/pointer.js", "motion/animate.js"):
        text = (JS / rel).read_text(encoding="utf-8")
        for prop in re.findall(r"\.style\.([a-zA-Z]+)\s*=", text):
            assert prop in {"translate", "transform", "willChange", "viewTransitionName", "cssText", "color"}, f"{rel}: style.{prop}"
        assert "backdropFilter" not in text and "backdrop-filter" not in text, f"{rel}: never animate blur"




def test_alive_layer_is_wired_and_styled():
    app = (JS / "app.js").read_text(encoding="utf-8")
    assert "initAlive()" in app and "initPointerEffects()" in app and "initSounds()" in app
    html = (UI / "index.html").read_text(encoding="utf-8")
    assert "css/alive.css" in html
    css = (CSS / "alive.css").read_text(encoding="utf-8")
    assert ".ambient" not in css
    for cls in (".btn-sheen", ".tilt-glare", ".live-glow", ".reveal-armed", 'html[data-fx="off"]'):
        assert cls in css, cls


# ---------- settings ----------

def test_ambient_and_auto_degrade_settings_are_retired():
    ui = DEFAULTS["ui"]
    gone = {"ambient", "ambient_particles", "ambient_spotlight", "auto_degrade", "degrade"}
    assert not gone & set(ui) and not gone & set(PRESET_RULES)
    assert "degrade" not in boot_query(ui)
    pre = (JS / "preboot.js").read_text(encoding="utf-8")
    assert "degrade" not in pre


def _load(tmp_path, data):
    path = tmp_path / "config.json"
    path.write_text(json.dumps(data))
    c = ConfigStore(path)
    c.load()
    return c


def test_upgrading_through_v3_ends_without_the_retired_keys(tmp_path):
    out = _load(tmp_path, {"version": 2, "ui": {"hero_particles": False}}).get()
    assert out["version"] == 7 and "ambient_particles" not in out["ui"] and "hero_particles" not in out["ui"]


@pytest.mark.parametrize("bad", [{"sound_volume": 999}, {"sound": "yes"}, {"lite": 2}])
def test_bad_values_fall_back(tmp_path, bad):
    ui = _load(tmp_path, {"version": 7, "ui": bad}).get()["ui"]
    key = next(iter(bad))
    assert ui[key] == DEFAULTS["ui"][key]


# ---------- pure helpers (node) ----------

pytestmark_node = pytest.mark.skipif(not HAS_NODE, reason="node not installed")


@pytestmark_node
def test_spring_math():
    out = node(f"""
import * as S from '{m('motion/spring.js')}';
import {{ parseLinear, linearEase, easeFrom }} from '{m('motion/math.js')}';
const s = {{ x: 0, v: 0 }}; let n = 0; while (!S.atRest(s, 4) && n < 600) {{ S.stepSpring(s, 4, 1 / 60, S.CRITICAL); n++; }}
const big = {{ x: 0, v: 0 }}; S.stepSpring(big, 1, 5);   // a tab that slept: no explosion
const pts = parseLinear('linear(0, 0.5 40%, 1)');
const fn = linearEase(parseLinear(S.springCurve()));
console.log(JSON.stringify({{ over: S.overshoot(), settle: S.settleTime(), crit: S.overshoot(S.CRITICAL), frames: n, x: s.x, big: big.x,
  pts, chrome: parseLinear('linear(0 0%, 0.5 50%, 1 100%)'), bad: parseLinear('ease'), mid: fn(0.5), end: [fn(0), fn(1)],
  ease: [easeFrom('cubic-bezier(0.2, 0, 0, 1)')(1), easeFrom('linear(0, 1)')(0.25), easeFrom('nope')] }}));
""")
    assert 0.03 < out["over"] < 0.04 and 0.38 < out["settle"] < 0.45, "the buoyant spring from P0"
    assert out["crit"] == 0 and out["frames"] < 60 and abs(out["x"] - 4) < 0.01
    assert abs(out["big"] - 1) < 0.2
    assert out["pts"] == [[0, 0], [0.4, 0.5], [1, 1]] and out["chrome"] == [[0, 0], [0.5, 0.5], [1, 1]] and out["bad"] is None
    assert out["mid"] > 1 and out["end"] == [0, 1], "the curve overshoots and lands"
    assert out["ease"] == [1, 0.25, None]






@pytestmark_node
def test_flags_resolve_lite_reduced_and_touch():
    out = node(f"""
import {{ aliveFlags }} from '{m('alive/flags.js')}';
const f = (patch, env = {{}}) => aliveFlags(patch, env);
console.log(JSON.stringify([f({{}}), f({{ lite: true }}), f({{ reduced_motion: true }}), f({{}}, {{ osReducedMotion: true }}), f({{}}, {{ finePointer: false }}),
  f({{ pointer_effects: false }}), f({{ pointer_effects: true }})]));
""")
    full, lite, red, osred, touch, off, on = out
    assert full == {"lite": False, "reduced": False, "fx": True}
    assert not lite["fx"] and not red["fx"] and not osred["fx"] and not touch["fx"]
    assert not off["fx"] and on["fx"]                                       # the player's own switch


def test_pointer_effects_are_on_by_default_and_validated(tmp_path):
    assert DEFAULTS["ui"]["pointer_effects"] is True and DEFAULTS["ui"]["follow_system_motion"] is True
    ui = _load(tmp_path, {"version": 7, "ui": {"pointer_effects": "no"}}).get()["ui"]
    assert ui["pointer_effects"] is True
    (tmp_path / "config.json").unlink()
    assert _load(tmp_path, {"version": 7, "ui": {"pointer_effects": False}}).get()["ui"]["pointer_effects"] is False


@pytestmark_node
def test_sound_prefs():
    out = node(f"""
import {{ soundPrefs, soundGain, SOUNDS }} from '{m('sound.js')}';
console.log(JSON.stringify({{ p: [soundPrefs({{ sound: true, sound_volume: 50 }}), soundPrefs({{ sound: true, lite: true }}), soundPrefs({{}})],
  g: soundGain(0), names: Object.keys(SOUNDS) }}));
""")
    assert out["p"] == [{"on": True, "volume": 0.5}, {"on": False, "volume": 0}, {"on": False, "volume": 0}]
    assert out["g"] == 0 and {"click", "toggle-on", "toggle-off", "success", "error", "launch"} <= set(out["names"])

