"""Write docs/rust-rewrite/cases/<python test file>.json: every Python test maps to the Rust fn of the same name minus `test_`
in the given Rust file, unless an override ("py_test": "rust_fn" or {"na": reason} / {"blocked": reason}) says otherwise.
Run: python tools/rust_ledger/make_cases.py test_updater crates/vx-home/tests/updater.rs [override.json]"""
import ast, json, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def main():
    name, rust = sys.argv[1], sys.argv[2]
    over = json.loads(Path(sys.argv[3]).read_text()) if len(sys.argv) > 3 else {}
    tree = ast.parse((ROOT / "tests" / f"{name}.py").read_text(encoding="utf-8"))
    tests = [n.name for n in ast.walk(tree) if isinstance(n, ast.FunctionDef) and n.name.startswith("test_")]
    out = {}
    for t in tests:
        o = over.get(t)
        if isinstance(o, dict):
            out[t] = o
        elif isinstance(o, list):
            out[t] = {"rust": o}
        else:
            out[t] = {"rust": o if o and "::" in o else f"{rust}::{o or t[5:]}"}
    (ROOT / "docs" / "rust-rewrite" / "cases" / f"{name}.json").write_text(json.dumps(out, indent=1) + "\n", encoding="utf-8")
    print(f"{name}: {len(out)} cases")


main()
