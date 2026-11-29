"""Hand the Horizon test fixtures (tests/fakehorizon.py, tests/nativefx.py, tests/horizonmodsfx.py) to Rust tests, so
they build exactly the files the Python tests build: fake Horizon programs, signed releases, .hnmod bundles, minisign
signatures and registry entries.

One JSON request per line, one JSON answer per line:
  {"op": "call", "mod": "nativefx", "fn": "hnmod", "args": [{"path": "/x/a.hnmod"}], "kwargs": {"mod_id": "zoom"}}
  {"op": "attr", "mod": "fakehorizon", "name": "PUBLIC"}       {"op": "set", "mod": "fakehorizon", "name": "PIN", "value": "..."}
Arguments {"path": p} become Paths and {"b64": s} bytes; answers turn bytes into {"b64": s} and Paths into text.
Exceptions come back as {"raised": "<type>: <message>"}.
"""
import base64
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tests"))
sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
import fakehorizon  # noqa: E402
import nativefx  # noqa: E402
import packsfx  # noqa: E402
import worldfx  # noqa: E402
import fakeely  # noqa: E402

MODULES = {"fakehorizon": fakehorizon, "nativefx": nativefx, "packsfx": packsfx, "worldfx": worldfx, "fakeely": fakeely}


def into(v):
    if isinstance(v, dict) and set(v) == {"path"}:
        return Path(v["path"])
    if isinstance(v, dict) and set(v) == {"b64"}:
        return base64.b64decode(v["b64"])
    if isinstance(v, dict):
        return {k: into(x) for k, x in v.items()}
    if isinstance(v, list):
        return [into(x) for x in v]
    return v


def out(v):
    if isinstance(v, (bytes, bytearray)):
        return {"b64": base64.b64encode(v).decode()}
    if isinstance(v, Path):
        return str(v)
    if isinstance(v, tuple):
        return [out(x) for x in v]
    if isinstance(v, list):
        return [out(x) for x in v]
    if isinstance(v, dict):
        return {k: out(x) for k, x in v.items()}
    return v


for line in sys.stdin:
    req = json.loads(line)
    try:
        module = MODULES[req["mod"]]
        if req["op"] == "attr":
            r = getattr(module, req["name"])
        elif req["op"] == "set":
            setattr(module, req["name"], into(req["value"]))
            r = None
        else:
            r = getattr(module, req["fn"])(*into(req.get("args", [])), **into(req.get("kwargs", {})))
        print(json.dumps({"r": out(r)}), flush=True)
    except Exception as e:  # noqa: BLE001
        print(json.dumps({"raised": f"{type(e).__name__}: {e}"}), flush=True)
