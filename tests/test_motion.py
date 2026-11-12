"""Motion system: tokens only, transform/opacity only, pure helpers (node). Behavior in Chromium: test_motion_browser.py."""
import json
import re
import shutil
import subprocess

import pytest

from vortexmc.core.paths import ui_dir

UI = ui_dir()
JS = UI / "js"
CSS = UI / "css"
HAS_NODE = shutil.which("node") is not None
MOTION_FILES = [JS / "motion.js", *sorted((JS / "motion").glob("*.js"))]


def run_node(script: str) -> dict:
    res = subprocess.run(["node", "--input-type=module", "-e", script], capture_output=True, text=True, timeout=60)
    assert res.returncode == 0, res.stderr
    return json.loads(res.stdout.strip().splitlines()[-1])


# ---------- static rules ----------

def test_motion_module_files_exist_and_stay_small():
    assert len(MOTION_FILES) >= 6
    for f in MOTION_FILES:
        assert len(f.read_text(encoding="utf-8").splitlines()) < 400, f.name


def test_scripted_animation_lives_in_the_motion_module_and_moves_only_transform():
    for f in sorted(JS.rglob("*.js")):
        text = f.read_text(encoding="utf-8")
        if f.name == "mock.js" or "mock_" in f.name:
            continue
        rel = f.relative_to(JS).as_posix()
        for m in re.finditer(r"\.animate\(\s*\[(.*?)\]\s*,", text, flags=re.S):
            assert rel == "motion/flip.js", f"{rel}: .animate() belongs in the motion module"
            keys = set(re.findall(r"([A-Za-z]+)\s*:", m.group(1)))
            assert keys <= {"transform", "opacity", "offset", "easing"}, f"{rel}: animates {keys}"
        if not rel.startswith("pages/design/") and rel != "motion/tokens.js":  # tokens.js only reads the resolved values
            assert not re.search(r"style\.(transition|animation)|transitionDuration|animationDuration", text), f"{rel}: set timings in css tokens, not in script"


def test_scripted_timings_come_from_tokens():
    flip = (JS / "motion" / "flip.js").read_text(encoding="utf-8")
    assert "duration: t.d3" in flip and "easing: t.ease.standard" in flip
    tween = (JS / "motion" / "tween.js").read_text(encoding="utf-8")
    assert "t.d4" in tween and "t.fn.standard" in tween
    for f in MOTION_FILES:
        text = re.sub(r"//.*", "", f.read_text(encoding="utf-8"))
        assert not re.search(r"duration:\s*\d|\b\d+\s*\*\s*scale", text), f"{f.name}: raw duration"


CLASSES = ("page-enter", "page-leave", "page-sk", "is-forward", "is-back", "is-entering", "is-leaving", "is-swapped", "is-closing", "nudge", "is-stale")


@pytest.mark.parametrize("cls", CLASSES)
def test_every_motion_class_used_by_script_is_styled(cls):
    css = "\n".join(f.read_text(encoding="utf-8") for f in CSS.glob("*.css"))
    assert f".{cls}" in css, cls
    used = "\n".join(f.read_text(encoding="utf-8") for f in JS.rglob("*.js"))
    assert cls in used or cls in ("is-forward", "is-back"), f"{cls} is styled but never used"


def test_stagger_token_and_reduced_motion_coverage():
    text = ((CSS / "tokens.css").read_text(encoding="utf-8") + (CSS / "motion.css").read_text(encoding="utf-8"))
    assert re.search(r"--stagger:\s*calc\(30ms \* var\(--motion-scale\)\)", text)
    for loop in ('.btn[data-phase="preparing"]::after', ".skeleton::after", ".progress.indeterminate > i"):
        assert text.count(loop) >= 2, f"reduced motion must stop {loop} (setting and OS preference)"


def test_every_infinite_animation_is_stopped_by_reduced_motion():
    reduced = ((CSS / "tokens.css").read_text(encoding="utf-8") + (CSS / "motion.css").read_text(encoding="utf-8")).split("Looping animations", 1)[1]
    for f in CSS.glob("*.css"):
        for m in re.finditer(r"([^{}]+)\{[^{}]*animation:[^;}]*infinite", re.sub(r"/\*.*?\*/", "", f.read_text(encoding="utf-8"), flags=re.S)):
            for sel in (s.strip() for s in m.group(1).split(",")):
                assert sel in reduced, f"{f.name}: {sel} loops forever but reduced motion does not stop it"


def test_dialog_close_goes_through_the_exit_animation():
    src = (JS / "components" / "dialog.js").read_text(encoding="utf-8")
    assert "is-closing" in src and "'cancel'" in src


# ---------- pure helpers (node) ----------

@pytest.mark.skipif(not HAS_NODE, reason="node not installed")
def test_math_helpers():
    url = (JS / "motion" / "math.js").as_uri()
    out = run_node(f"""
import {{ parseBezier, bezier, toMs, tweenAt, flipDeltas, addedKeys }} from '{url}';
const std = bezier(parseBezier('cubic-bezier(0.2, 0, 0, 1)'));
const samples = [0, 0.1, 0.25, 0.5, 0.75, 0.9, 1].map(std);
const rect = (left, top) => ({{ left, top }});
const before = new Map([['a', rect(0, 0)], ['b', rect(0, 40)], ['c', rect(0, 80)]]);
const after = new Map([['b', rect(0, 0)], ['a', rect(0, 40)], ['c', rect(0, 80.2)], ['d', rect(0, 120)]]);
console.log(JSON.stringify({{
  parsed: parseBezier('cubic-bezier(0.34, 1.56, 0.64, 1)'), bad: parseBezier('ease'),
  samples, ms: [toMs('0.15s'), toMs('90ms'), toMs('0s'), toMs('nope')],
  ends: [tweenAt(0, 10, 0, 100, std), tweenAt(0, 10, 100, 100, std), tweenAt(0, 10, 500, 100, std), tweenAt(3, 9, 50, 0, std)],
  mid: tweenAt(0, 100, 50, 100, std),
  deltas: [...flipDeltas(before, after)], added: addedKeys(before, after),
}}));
""")
    assert out["parsed"] == [0.34, 1.56, 0.64, 1] and out["bad"] is None
    assert out["samples"][0] == 0 and out["samples"][-1] == 1
    assert out["samples"] == sorted(out["samples"]), "the standard easing never goes backwards"
    assert out["samples"][2] > 0.25, "ease-out is ahead of linear"
    assert out["ms"] == [150, 90, 0, 0]
    assert out["ends"] == [0, 10, 10, 9] and 50 < out["mid"] < 100
    assert dict(map(tuple, out["deltas"])) == {"a": {"dx": 0, "dy": -40}, "b": {"dx": 0, "dy": 40}}, "sub-pixel moves are ignored"
    assert out["added"] == ["d"]


@pytest.mark.skipif(not HAS_NODE, reason="node not installed")
def test_loading_gate_never_flashes():
    url = (JS / "motion" / "loading.js").as_uri()
    out = run_node(f"""
import {{ loadingGate }} from '{url}';
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const log = [];
// fast: finishes before the delay, show is never called
let g = loadingGate({{ show: () => log.push('fast-show'), delay: 60, min: 120 }});
g.start(); await sleep(10); await g.finish(); await sleep(100);
// slow: shown after the delay, finish waits out the minimum
g = loadingGate({{ show: () => log.push('slow-show'), delay: 30, min: 150 }});
const t0 = Date.now(); g.start(); await sleep(60); const shown = g.shown; await g.finish(); const waited = Date.now() - t0;
// cancelled: nothing shown
g = loadingGate({{ show: () => log.push('cancel-show'), delay: 30, min: 150 }});
g.start(); g.cancel(); await sleep(80);
console.log(JSON.stringify({{ log, shown, waited }}));
""")
    assert out["log"] == ["slow-show"] and out["shown"] is True
    assert out["waited"] >= 140, "a skeleton that appeared stays for the minimum"
