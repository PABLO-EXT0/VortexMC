"""The CPU-drawn player model (hero/soft_raster.js): geometry and frames, run in node with a fake 2D buffer."""
import json
import shutil
import subprocess

import pytest

from vortexmc.core.paths import ui_dir

pytestmark = pytest.mark.skipif(shutil.which("node") is None, reason="node not installed")
JS = ui_dir() / "js"


def run(body: str):
    script = f"""
const R = await import({json.dumps((JS / 'hero' / 'soft_raster.js').as_uri())});
const M = await import({json.dumps((JS / 'hero' / 'skin_model.js').as_uri())});
const tex = (w, h, alpha = 255) => {{ const data = new Uint8ClampedArray(w * h * 4);
  for (let i = 0; i < data.length; i += 4) {{ data[i] = 200; data[i + 1] = 120; data[i + 2] = 60; data[i + 3] = alpha; }}
  return {{ data, w, h, k: Math.max(1, Math.round(w / 64)) }}; }};
const ctx = {{ createImageData: (w, h) => ({{ data: new Uint8ClampedArray(w * h * 4), width: w, height: h }}) }};
const lit = (B) => B.u32.reduce((n, p) => n + (p >>> 24 ? 1 : 0), 0);
{body}
"""
    res = subprocess.run(["node", "--input-type=module", "-e", script], capture_output=True, text=True)
    assert res.returncode == 0, res.stderr
    return json.loads(res.stdout.strip().splitlines()[-1])


def test_face_counts_for_modern_legacy_and_cape():
    out = run("""const solidHat = tex(64, 32);
      console.log(JSON.stringify([R.buildFaces(tex(64, 64)).length, R.buildFaces(solidHat).length,
        R.buildFaces(tex(64, 64), false, tex(64, 32)).length, R.buildFaces(tex(128, 128)).length]))""")
    modern, legacy, cape, hd = out
    assert modern == 12 * 6           # 6 parts + hat + 5 second-layer parts, 6 faces each
    assert legacy == 6 * 6            # an all-opaque legacy hat is ignored, like the game does
    assert cape == modern + 6
    assert hd == modern               # 128x128 skins use the same layout, scaled


def test_frame_draws_the_figure_inside_the_buffer_and_turning_changes_it():
    out = run("""const faces = R.buildFaces(tex(64, 64)); const B = R.newBuffer(ctx); B.size(120, 200);
      const draw = (yaw, bones = {}) => { R.drawFrame(B, faces, false, { yaw, pitch: -0.14, bones, fit: 0.8, lift: 0 }); return [lit(B), Array.from(B.u32.slice(0, 120)).some((p) => p)]; };
      const front = draw(0); const side = draw(Math.PI / 2); const back = draw(Math.PI);
      const arm = draw(0, { armR: R.matrix.rz(2.7) });
      console.log(JSON.stringify({ front, side, back, arm, total: 120 * 200 }))""")
    assert out["front"][0] > out["total"] * 0.15
    assert out["side"][0] < out["front"][0]            # a side view is narrower
    assert out["back"][0] > out["total"] * 0.15
    assert not out["front"][1]                         # nothing touches the top row: the figure is in frame
    assert out["arm"][0] != out["front"][0]            # a raised arm changes the picture


def test_transparent_skin_draws_nothing_and_render_scale_tiers():
    out = run("""const B = R.newBuffer(ctx); B.size(60, 100);
      R.drawFrame(B, R.buildFaces(tex(64, 64, 0)), false, { yaw: 0, pitch: 0, bones: {}, fit: 0.8 });
      console.log(JSON.stringify([lit(B), M.renderScale(1, 'high'), M.renderScale(3, 'high'), M.renderScale(3, 'normal'), M.renderScale(3, 'low'), M.TIERS]))""")
    assert out[0] == 0
    assert out[1] == 1.25 and out[2] == 2 and out[3] == 1.5 and out[4] == 1
    assert out[5] == ["high", "normal", "low"]
