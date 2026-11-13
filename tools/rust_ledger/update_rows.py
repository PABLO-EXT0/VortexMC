"""Set ledger fields on rows by id or id prefix: python tools/rust_ledger/update_rows.py updates.json

updates.json: [{"match": "config/" | "api/get_config", "prefix": true|false, "status": ..., "rust_path": ..., "test": ...,
"notes": ..., "phase": ...}]. A phase given here is locked so regeneration keeps it.
"""
import json
import sys
from pathlib import Path

LEDGER = Path(__file__).resolve().parents[2] / "docs" / "rust-rewrite" / "ledger"


def main(path: str) -> None:
    updates = json.loads(Path(path).read_text(encoding="utf-8"))
    hits = [0] * len(updates)
    for f in sorted(LEDGER.glob("*.json")):
        rows = json.loads(f.read_text(encoding="utf-8"))
        for r in rows:
            for i, u in enumerate(updates):
                if (r["id"].startswith(u["match"]) if u.get("prefix") else r["id"] == u["match"]) and \
                        (not u.get("only_phase") or r["phase"] == u["only_phase"]):
                    for k in ("status", "rust_path", "test", "notes"):
                        if k in u:
                            r[k] = u[k]
                    if "phase" in u:
                        r["phase"], r["phase_locked"] = u["phase"], True
                    hits[i] += 1
        f.write_text(json.dumps(rows, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
    for u, n in zip(updates, hits):
        print(f"{n:5} {u['match']}")
        if n == 0:
            raise SystemExit(f"no row matched {u['match']}")


if __name__ == "__main__":
    main(sys.argv[1])
