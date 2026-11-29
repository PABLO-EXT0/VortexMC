"""Per-case map check: every test function of a Python test file must be mapped in docs/rust-rewrite/cases/<file>.json to
a Rust test ("rust": "path/to/file.rs::fn_name"), an explicit "na": reason, or "blocked": "phase N: reason".
Run: python tools/rust_ledger/check_cases.py [test_name ...]   (no arguments: every map in the folder)
Exit 1 on: a Python test missing from the map, a mapped name that no longer exists in Python, a Rust path or fn that does not exist."""
import ast, json, re, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CASES = ROOT / "docs" / "rust-rewrite" / "cases"


def py_tests(name):
    tree = ast.parse((ROOT / "tests" / f"{name}.py").read_text(encoding="utf-8"))
    out = []
    for n in ast.walk(tree):
        if isinstance(n, (ast.FunctionDef, ast.AsyncFunctionDef)) and n.name.startswith("test_"):
            out.append(n.name)
    return out


def check(name):
    problems = []
    f = CASES / f"{name}.json"
    if not f.exists():
        return [f"{name}: no case map ({f.relative_to(ROOT)})"]
    mapping = json.loads(f.read_text(encoding="utf-8"))
    have = set(py_tests(name))
    for t in sorted(have - set(mapping)):
        problems.append(f"{name}: {t} is not mapped")
    for t in sorted(set(mapping) - have):
        problems.append(f"{name}: {t} is mapped but not in the Python file")
    for t, m in mapping.items():
        kinds = [k for k in ("rust", "na", "blocked") if k in m]
        if len(kinds) != 1:
            problems.append(f"{name}::{t}: exactly one of rust / na / blocked")
            continue
        if kinds[0] in ("na", "blocked") and len(str(m[kinds[0]]).strip()) < 12:
            problems.append(f"{name}::{t}: {kinds[0]} needs a specific reason")
        if kinds[0] == "rust":
            for ref in m["rust"] if isinstance(m["rust"], list) else [m["rust"]]:
                path, _, fn = ref.partition("::")
                p = ROOT / path
                if not p.exists() or not re.search(rf"\bfn {re.escape(fn)}\b", p.read_text(encoding="utf-8")):
                    problems.append(f"{name}::{t}: {ref} does not exist")
    return problems


if __name__ == "__main__":
    names = sys.argv[1:] or sorted(p.stem for p in CASES.glob("*.json"))
    bad = [p for n in names for p in check(n)]
    print("\n".join(bad) or f"case maps ok: {', '.join(names)}")
    sys.exit(1 if bad else 0)
