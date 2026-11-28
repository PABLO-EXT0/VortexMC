"""Drive tests/fakemsa.py or tests/fakeely.py from another language (Rust tests use the Python fakes as they are).

    python fake_ctl.py msa|ely
Prints {"base": ..., "endpoints": {...}} then answers JSON commands line by line:
  {"op": "set", "attr": "owned", "value": false}   {"op": "get", "attr": "refreshes"}
  {"op": "add", "attr": "revoked", "value": "MCTOKEN1"}  (set.add / list.append)
  {"op": "setitem", "attr": "status", "key": "/mc/x", "value": 500}   {"op": "stop"}
"""
import dataclasses
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tests"))


def jsonable(v):
    if isinstance(v, (set, tuple)):
        return list(v)
    if isinstance(v, bytes):
        return v.decode("latin-1")
    return v


if sys.argv[1] == "msa":
    from fakemsa import FakeMsa
    fake = FakeMsa()
    first = {"base": fake.base, "endpoints": dataclasses.asdict(fake.endpoints)}
else:
    from fakeely import FakeEly
    fake = FakeEly()
    first = {"base": fake.base}
print(json.dumps(first), flush=True)
for line in sys.stdin:
    c = json.loads(line)
    op, out = c["op"], {"ok": True}
    if op == "set":
        setattr(fake, c["attr"], c["value"])
    elif op == "get":
        out = {"value": json.loads(json.dumps(getattr(fake, c["attr"]), default=jsonable))}
    elif op == "add":
        target = getattr(fake, c["attr"])
        (target.add if isinstance(target, set) else target.append)(c["value"])
    elif op == "setitem":
        getattr(fake, c["attr"])[c["key"]] = c["value"]
    elif op == "users":
        fake.users.update(c["value"])
    elif op == "png":   # an Ely.by skin of a given size (bytes do not travel through JSON)
        from fakeely import png
        fake.skin = {"png": png(c["w"], c["h"]), "model": "default"}
    elif op == "stop":   # the network goes away; the fake's own exit-time stop() then has nothing left to close
        fake.stop()
        fake.httpd = type("Stopped", (), {"shutdown": lambda s: None, "server_close": lambda s: None})()
    print(json.dumps(out, default=jsonable), flush=True)
fake.stop()
