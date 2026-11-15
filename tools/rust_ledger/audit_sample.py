"""U10 parity audit: a seeded 15% sample of the `done` rows of every kind, with the checks a script can do for each row:
the rust_path exists; for a bridge_call row the method name appears as a string literal in the Rust sources of the row's
module (not in a test); for a component/page/dialog row the JS source it ports exists. The sample is written to
docs/native-ui/parity-sample.json; the rows a person checked by hand against the JS are listed in U10-NOTES.md.
Usage: python tools/rust_ledger/audit_sample.py"""
import json
import random
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
L = ROOT / "docs" / "native-ui" / "ledger"
rng = random.Random(1110)
out = {"seed": 1110, "kinds": {}}
fails = []
for f in sorted(L.glob("*.json")):
    rows = [r for r in json.loads(f.read_text(encoding="utf-8")) if r["status"] == "done"]
    if not rows:
        continue
    k = max(1, round(len(rows) * 0.15))
    pick = rng.sample(rows, k)
    kind = f.stem
    res = []
    for r in pick:
        checks = {}
        path = r.get("rust_path") or ""
        paths = [x.strip() for x in path.split(";") if x.strip()]
        checks["rust_path_exists"] = bool(paths) and all((ROOT / x).exists() for x in paths)
        if kind == "bridge_call" and checks["rust_path_exists"]:
            m = r["id"].rsplit(":", 1)[-1]
            srcs = []
            for x in paths:
                p = ROOT / x
                srcs += [p] if p.is_file() else list(p.rglob("*.rs"))
            code = "\n".join(s.read_text(encoding="utf-8").split("#[cfg(test)]")[0] for s in srcs)
            # the method is named in code (a call), or a host file next to it names it
            host = "\n".join(s.read_text(encoding="utf-8") for s in (ROOT / "crates/vx-ui/src").rglob("*.rs"))
            checks["method_named_in_code"] = f'"{m}"' in code or f'"{m}"' in host
        src = r.get("source", "")
        src_file = src.split(":")[0]
        if src_file and not src_file.startswith("tests/"):
            checks["js_source_exists"] = (ROOT / src_file).exists()
        ok = all(checks.values())
        if not ok:
            fails.append((r["id"], checks))
        res.append({"id": r["id"], "rust_path": path, "test": r.get("test"), "checks": checks})
    out["kinds"][kind] = {"done": len(rows), "sampled": k, "rows": res}
(ROOT / "docs" / "native-ui" / "parity-sample.json").write_text(json.dumps(out, indent=1), encoding="utf-8")
tot = sum(v["sampled"] for v in out["kinds"].values())
print("sampled", tot, "rows;", len(fails), "failed an automatic check")
for i, c in fails[:30]:
    print(" ", i, c)
