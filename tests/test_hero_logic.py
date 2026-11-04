"""M16a: splash timing, hero preferences, backdrop order, accent extraction and quick play rules (pure JS run in node)."""
import json
import shutil
import subprocess

import pytest

from vortexmc.core.paths import ui_dir

pytestmark = pytest.mark.skipif(shutil.which("node") is None, reason="node not installed")
JS = ui_dir() / "js"


def run(body: str):
    script = f"""
const m = (p) => import({json.dumps((JS).as_uri())} + '/' + p);
const [T, P, B, A, S, Q, SND] = await Promise.all([m('splash/timing.js'), m('hero/prefs.js'), m('hero/backdrop.js'), m('hero/accent.js'),
  m('hero/scene.js'), m('pages/home/quickplay.js'), m('hero/sound.js')]);
{body}
"""
    res = subprocess.run(["node", "--input-type=module", "-e", script], capture_output=True, text=True)
    assert res.returncode == 0, res.stderr
    return json.loads(res.stdout.strip().splitlines()[-1])


def test_reveal_plan_respects_min_and_cap():
    out = run("""console.log(JSON.stringify([
      T.revealPlan({elapsed: 100, ready: true}), T.revealPlan({elapsed: 900, ready: true}),
      T.revealPlan({elapsed: 100, ready: false}), T.revealPlan({elapsed: 2500, ready: false}), T.revealPlan({elapsed: 2500, ready: true})]))""")
    assert out[0] == {"wait": 600, "reason": "ready"}      # fast start-up still shows the splash for 700 ms in total
    assert out[1] == {"wait": 0, "reason": "ready"}        # never waits longer than needed
    assert out[2] == {"wait": 1900, "reason": "cap"}
    assert out[3]["wait"] == 0 and out[4]["wait"] == 0 and out[4]["reason"] == "cap"


def test_gate_waits_for_min_then_reveals_and_cap_wins_when_never_ready():
    out = run("""
    const sim = (readyAt) => { let t = 0; const q = []; let rev = null;
      const g = T.createGate({now: () => t, setTimer: (fn, ms) => { const e = {at: t + ms, fn, live: true}; q.push(e); return e; },
        clearTimer: (e) => { if (e) e.live = false; }, onReveal: (r) => { rev = r; }});
      const step = () => { const next = q.filter((e) => e.live).sort((a, b) => a.at - b.at)[0]; if (!next) return false; next.live = false; t = next.at; next.fn(); return true; };
      if (readyAt !== null) { t = readyAt; g.ready(); }
      while (!rev && step()); return rev; };
    console.log(JSON.stringify([sim(50), sim(1200), sim(null)]))""")
    fast, slow, never = out
    assert fast["elapsed"] == 700 and fast["reason"] == "ready"
    assert slow["elapsed"] == 1200
    assert never["elapsed"] == 2000 and never["reason"] == "cap"


def test_prefs_lite_and_reduced_motion_turn_things_off():
    ui = dict(lite=False, reduced_motion=False, hero=True, hero_particles=True, hero_parallax=True, hero_skin=True, hero_cycle=True,
              hero_tint=True, hero_accent_app=False, sound=True, sound_volume=40, splash=True)
    out = run(f"""const ui = {json.dumps(ui)};
      console.log(JSON.stringify([P.heroPrefs(ui, {{webgl: true}}), P.heroPrefs({{...ui, lite: true}}, {{webgl: true}}),
        P.heroPrefs({{...ui, reduced_motion: true}}, {{webgl: true}}), P.heroPrefs(ui, {{webgl: false}}), P.heroPrefs({{...ui, hero: false}}, {{}}),
        P.heroPrefs({{...ui, sound_volume: 900}}, {{}})]))""")
    full, lite, reduced, nogl, nohero, loud = out
    assert full["skin"] == "model" and full["particles"] and full["parallax"] and full["splash"] and full["sound"]
    assert not any(lite[k] for k in ("hero", "particles", "parallax", "cycle", "tint", "sound", "splash")) and lite["skin"] == "off"
    assert reduced["skin"] == "flat" and not reduced["particles"] and not reduced["parallax"]
    assert nogl["skin"] == "flat"
    assert nohero["skin"] == "off" and not nohero["particles"]
    assert loud["volume"] == 1


def test_backdrop_order_screenshot_then_image_then_scene():
    out = run("""console.log(JSON.stringify([
      B.pickBackdrop({shots: [{url: 'a'}, {url: 'b'}], userImage: 'u'}), B.pickBackdrop({shots: [{url: 'a'}, {url: 'b'}], cycle: true}),
      B.pickBackdrop({shots: [], userImage: 'u'}), B.pickBackdrop({shots: [{url: ''}, {}]}), B.pickBackdrop(),
      B.pickBackdrop({shots: Array.from({length: 30}, (_, i) => ({url: 'p' + i})), cycle: true}).urls.length]))""")
    assert out[0] == {"kind": "screenshot", "urls": ["a"]}
    assert out[1]["urls"] == ["a", "b"]
    assert out[2] == {"kind": "image", "urls": ["u"]}
    assert out[3] == {"kind": "scene", "urls": []} and out[4]["kind"] == "scene"
    assert out[5] == 8


def test_accent_extraction():
    out = run("""
    const px = (rgb, n) => { const d = new Uint8ClampedArray(n * 4); for (let i = 0; i < n; i++) d.set([...rgb, 255], i * 4); return d; };
    const mix = (a, b) => { const d = new Uint8ClampedArray(a.length + b.length); d.set(a); d.set(b, a.length); return d; };
    const lum = (hex) => { const c = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255); return Math.max(...c); };
    console.log(JSON.stringify({ red: A.accentFromPixels(px([220, 30, 30], 400)), grey: A.accentFromPixels(px([120, 120, 120], 400)),
      mostly: A.accentFromPixels(mix(px([30, 90, 230], 300), px([230, 30, 30], 40))), empty: A.accentFromPixels(new Uint8ClampedArray(0)),
      clear: A.accentFromPixels(new Uint8ClampedArray(400).fill(0)), dark: A.accentFromPixels(px([10, 2, 2], 100)) }))""")
    assert out["red"].startswith("#") and int(out["red"][1:3], 16) > int(out["red"][3:5], 16)
    assert out["grey"] is None and out["empty"] is None and out["clear"] is None and out["dark"] is None
    assert int(out["mostly"][5:7], 16) > int(out["mostly"][1:3], 16)         # the dominant blue wins over the small red patch


def test_scene_particles_and_quick_play_versions():
    out = run("""console.log(JSON.stringify([
      S.particleKind({type: 'horizon'}), S.particleKind({loader: 'neoforge'}), S.particleKind({loader: 'fabric'}), S.particleKind({loader: 'quilt'}), S.particleKind({loader: 'vanilla'}),
      S.sceneFor({id: 'x', loader: 'fabric'}).key, S.sceneFor({id: 'x', loader: 'fabric'}).accent === S.sceneFor({id: 'x', loader: 'fabric'}).accent,
      ['1.19.4', '1.20', '1.21.11', '23w13a', '23w14a', '24w01a', '26.1', '1.8.9'].map((v) => Q.quickPlayOk(v)), Q.quickPlayOk('1.21', 'horizon'),
      SND.soundGain(0), SND.soundGain(1) > SND.soundGain(0.5)]))""")
    assert out[:5] == ["embers", "embers", "dust", "dust", "snow"] and out[5] == "fabric" and out[6] is True
    assert out[7] == [False, True, True, False, True, True, True, False] and out[8] is False
    assert out[9] == 0 and out[10] is True
