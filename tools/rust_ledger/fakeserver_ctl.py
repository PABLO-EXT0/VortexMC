"""Drive tests/fakeserver.py from another language: Rust tests use the very fake server the Python tests use.

Prints the base URL, then reads one JSON command per line and answers one JSON line:
  {"op": "file", "path": "/f", "b64": "..."}        {"op": "fault", "path": "/f", "faults": [500, "cut", "norange"]}
  {"op": "etag", "path": "/f", "tag": "\"v1\""}     {"op": "redirect", "path": "/r", "to": "https://evil.example/x"}
  {"op": "latency", "seconds": 0.2}                 {"op": "post", "path": "/p", "reply": {...}}
  {"op": "state"} -> {"hits": {...}, "ranges": [...], "seen": [[path, headers]...], "bodies": [[path, json]...]}
"""
import base64
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tests"))
from fakeserver import FakeServer  # noqa: E402

s = FakeServer()
print(json.dumps({"base": s.base}), flush=True)
for line in sys.stdin:
    c = json.loads(line)
    op = c["op"]
    if op == "file":
        s.files[c["path"]] = base64.b64decode(c["b64"])
    elif op == "fault":
        s.faults[c["path"]] = list(c["faults"])
    elif op == "etag":
        s.etags[c["path"]] = c["tag"]
    elif op == "redirect":
        s.redirects[c["path"]] = c["to"]
    elif op == "latency":
        s.latency = c["seconds"]
    elif op == "post":
        reply = c["reply"]
        s.posts[c["path"]] = lambda _body, reply=reply: reply
    elif op == "reset_seen":
        s.seen.clear()
        s.ranges.clear()
        s.hits.clear()
    if op == "state":
        out = {"hits": s.hits, "ranges": s.ranges, "seen": s.seen, "bodies": s.bodies}
    else:
        out = {"ok": True}
    print(json.dumps(out), flush=True)
s.stop()
