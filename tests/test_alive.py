"""P3 alive layer and motion engine: static rules, pure helpers in node (spring, easing, fps guard, budget, flags,
colors, sounds), settings keys and the config upgrade. Behavior in Chromium: test_alive_browser.py."""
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
    assert {"flags.js", "budget.js", "fps.js", "color.js", "scene.js", "power.js", "ambient.js", "index.js"} <= names
    for f in [*ALIVE, JS / "sound.js", JS / "motion" / "spring.js", JS / "motion" / "animate.js", JS / "motion" / "pointer.js"]:
        assert len(f.read_text(encoding="utf-8").splitlines()) < 400, f.name


def test_the_css_spring_is_the_spring_in_code():
    text = (CSS / "motion.css").read_text(encoding="utf-8")
    printed = re.search(r"--ease-spring:\s*(linear\([^)]*\))", text).group(1)
    assert "@supports (transition-timing-function: linear(0, 1))" in text
    assert re.search(r"--ease-spring:\s*cubic-bezier\(", text), "engines without linear() keep a cubic-bezier"
    if HAS_NODE:
        assert node(f"import {{ springCurve }} from '{m('motion/spring.js')}'; console.log(JSON.stringify(springCurve()));") == printed


def test_emphasized_tokens_exist_so_the_named_transitions_run():
    text = (CSS / "motion.css").read_text(encoding="utf-8")
    assert "--ease-emphasized-out: var(--ease-out);" in text and "--ease-emphasized-in: var(--ease-in);" in text


def test_pointer_effects_and_canvas_move_only_transforms():
    for rel in ("motion/pointer.js", "alive/ambient.js", "motion/animate.js"):
        text = (JS / rel).read_text(encoding="utf-8")
        for prop in re.findall(r"\.style\.([a-zA-Z]+)\s*=", text):
            assert prop in {"translate", "transform", "willChange", "viewTransitionName", "cssText", "color"}, f"{rel}: style.{prop}"
        assert "backdropFilter" not in text and "backdrop-filter" not in text, f"{rel}: never animate blur"


def test_canvas_colors_come_from_tokens():
    text = (JS / "alive" / "ambient.js").read_text(encoding="utf-8") + (JS / "alive" / "scene.js").read_text(encoding="utf-8")
    assert not re.search(r"#[0-9a-fA-F]{3,8}\b|['\"]rgba?\(", text), "colors are read from css tokens"
    tokens = (CSS / "tokens.css").read_text(encoding="utf-8")
    for name in re.findall(r"'(--(?:ambient|particle)-[a-z-]+)'", text):
        assert f"{name}:" in tokens, name


def test_alive_layer_is_wired_and_styled():
    app = (JS / "app.js").read_text(encoding="utf-8")
    assert "initAlive()" in app and "initPointerEffects()" in app and "initSounds()" in app
    html = (UI / "index.html").read_text(encoding="utf-8")
    assert "css/alive.css" in html
    css = (CSS / "alive.css").read_text(encoding="utf-8")
    for cls in (".ambient", ".btn-sheen", ".tilt-glare", ".live-glow", ".reveal-armed", 'html[data-fx="off"]'):
        assert cls in css, cls


# ---------- settings ----------

def test_new_settings_have_defaults_rules_and_reach_first_paint():
    ui = DEFAULTS["ui"]
    assert ui["ambient"] is True and ui["ambient_particles"] == "embers" and ui["ambient_spotlight"] is True
    assert ui["auto_degrade"] is True and ui["degrade"] == 0
    assert {"ambient", "ambient_particles", "ambient_spotlight"} <= set(PRESET_RULES)
    assert "degrade=" not in boot_query(ui) and "degrade=2" in boot_query({**ui, "degrade": 2})
    pre = (JS / "preboot.js").read_text(encoding="utf-8")
    assert "q.get('degrade')" in pre and "root.dataset.degrade === '3'" in pre


def _load(tmp_path, data):
    path = tmp_path / "config.json"
    path.write_text(json.dumps(data))
    c = ConfigStore(path)
    c.load()
    return c


def test_upgrade_to_v3_keeps_particles_off_for_someone_who_had_them_off(tmp_path):
    off = _load(tmp_path, {"version": 2, "ui": {"hero_particles": False}}).get()
    assert off["version"] == 6 and off["ui"]["ambient_particles"] == "off"
    (tmp_path / "config.json").unlink()
    on = _load(tmp_path, {"version": 2, "ui": {}}).get()
    assert on["ui"]["ambient_particles"] == "embers" and on["ui"]["degrade"] == 0


@pytest.mark.parametrize("bad", [{"degrade": 9}, {"degrade": "2"}, {"ambient_particles": "fireworks"}, {"auto_degrade": "yes"}])
def test_bad_values_fall_back(tmp_path, bad):
    ui = _load(tmp_path, {"version": 3, "ui": bad}).get()["ui"]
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
def test_fps_guard_steps_down_only_after_sustained_slow_frames():
    out = node(f"""
import {{ createFpsGuard }} from '{m('alive/fps.js')}';
const run = (g, fps, ms, t0 = 0) => {{ let hits = 0, t = t0; for (; t < t0 + ms; t += 1000 / fps) if (g.tick(t)) hits++; return [hits, t]; }};
let g = createFpsGuard(); g.reset(0);
const fast = run(g, 60, 10000)[0];
g = createFpsGuard(); g.reset(0);
const [slow, t1] = run(g, 30, 6000);
g = createFpsGuard(); g.reset(0);
let a = run(g, 60, 3000); let b = run(g, 20, 1200, a[1]); let c = run(g, 60, 3000, b[1]);   // one bad second
g = createFpsGuard(); g.reset(0);
let hits = 0; for (let t = 0; t < 8000; t += 1500) if (g.tick(t)) hits++;                // the window sleeping
g = createFpsGuard(); g.reset(0);
const long = run(g, 30, 30000)[0];
console.log(JSON.stringify({{ fast, slow, blip: b[0] + c[0], asleep: hits, long, fps: Math.round(g.fps) }}));
""")
    assert out["fast"] == 0 and out["slow"] == 1, "three slow seconds after a grace period: one step"
    assert out["blip"] == 0 and out["asleep"] == 0
    assert 4 <= out["long"] <= 7 and out["fps"] == 30, "cooldown between steps"


@pytestmark_node
def test_particle_budget_serves_the_hero_first():
    out = node(f"""
import {{ createBudget }} from '{m('alive/budget.js')}';
const b = createBudget(80); const seen = [];
const amb = b.claim('ambient', 50, {{ priority: 0, onChange: (n) => seen.push(n) }});
const hero = b.claim('hero', 52, {{ priority: 1 }});
const used = b.used; b.release('hero');
console.log(JSON.stringify({{ amb, hero, used, seen, after: b.granted('ambient') }}));
""")
    assert out == {"amb": 50, "hero": 52, "used": 80, "seen": [28, 50], "after": 50}


@pytestmark_node
def test_flags_resolve_lite_reduced_and_every_degrade_step():
    out = node(f"""
import {{ aliveFlags }} from '{m('alive/flags.js')}';
const ui = {{ ambient: true, ambient_particles: 'snow', ambient_spotlight: true, auto_degrade: true, degrade: 0 }};
const f = (patch, env = {{}}) => aliveFlags({{ ...ui, ...patch }}, env);
console.log(JSON.stringify([f({{}}), f({{ lite: true }}), f({{ reduced_motion: true }}), f({{}}, {{ osReducedMotion: true }}),
  f({{ degrade: 1 }}), f({{ degrade: 2 }}), f({{ degrade: 3 }}), f({{ degrade: 99 }}), f({{}}, {{ finePointer: false }}), f({{ ambient_particles: 'x' }}), f({{ auto_degrade: false }})]));
""")
    full, lite, red, osred, d1, d2, d3, d99, touch, odd, manual = out
    assert full["ambient"] and full["particles"] == "snow" and full["spotlight"] and full["fx"] and full["guard"] and not full["still"]
    assert not lite["ambient"] and not lite["fx"] and lite["particles"] == "off"
    for r in (red, osred):
        assert r["ambient"] and r["still"] and r["particles"] == "off" and not r["fx"] and not r["spotlight"] and not r["guard"]
    assert d1["particles"] == "off" and d1["fx"] and d1["parallax"]
    assert not d2["fx"] and not d2["parallax"] and not d2["spotlight"] and not d2["still"]
    assert d3["still"] and not d3["guard"] and d99["degrade"] == 3
    assert not touch["fx"] and not touch["parallax"] and odd["particles"] == "off" and not manual["guard"]


@pytestmark_node
def test_color_parsing_and_sound_prefs():
    out = node(f"""
import {{ parseColor, rgba }} from '{m('alive/color.js')}';
import {{ soundPrefs, soundGain, SOUNDS }} from '{m('sound.js')}';
console.log(JSON.stringify({{ c: ['rgb(1, 2, 3)', 'rgba(1, 2, 3, 0.5)', 'rgb(1 2 3 / 50%)', 'color(srgb 1 0.5 0 / 0.25)', 'oklch(0.7 0.1 70)'].map(parseColor),
  s: rgba([10, 20, 30, 0.5], 0.5), p: [soundPrefs({{ sound: true, sound_volume: 50 }}), soundPrefs({{ sound: true, lite: true }}), soundPrefs({{}})],
  g: soundGain(0), names: Object.keys(SOUNDS) }}));
""")
    assert out["c"] == [[1, 2, 3, 1], [1, 2, 3, 0.5], [1, 2, 3, 0.5], [255, 128, 0, 0.25], None]
    assert out["s"] == "rgba(10, 20, 30, 0.250)"
    assert out["p"] == [{"on": True, "volume": 0.5}, {"on": False, "volume": 0}, {"on": False, "volume": 0}]
    assert out["g"] == 0 and {"click", "toggle-on", "toggle-off", "success", "error", "launch"} <= set(out["names"])


@pytestmark_node
def test_light_paths_stay_on_canvas_and_particles_wrap():
    out = node(f"""
import {{ LIGHTS, lightAt, createField, particleWant }} from '{m('alive/scene.js')}';
let lo = 9, hi = -9;
for (let t = 0; t < 400; t += 0.7) for (const L of LIGHTS) {{ const p = lightAt(L, t, 1, -1); lo = Math.min(lo, p.x, p.y); hi = Math.max(hi, p.x, p.y); }}
let r = 0; const rand = () => (r = (r * 9301 + 49297) % 233280) / 233280;
const f = createField('embers', rand); f.resize(200, 100, 20);
for (let i = 0; i < 2000; i++) f.step(0.05);
console.log(JSON.stringify({{ lo, hi, n: f.count, want: [particleWant('embers', 1280, 800), particleWant('snow', 4000, 3000), particleWant('nope', 1, 1)] }}));
""")
    assert -0.2 < out["lo"] and out["hi"] < 1.2
    assert out["n"] == 20 and out["want"][0] == 30 and out["want"][1] == 64 and out["want"][2] == 0
