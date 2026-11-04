"""Version numbers and version ranges, the way mods write them. Every answer is True, False or None.

None means "cannot tell" (a snapshot like 24w14a, a placeholder like ${version}, a range written in a style we do
not read). The checks treat None as "say nothing": a wrong alarm costs more trust than a missed one.

Two range styles are read:
  semver  Fabric and Quilt: ">=0.15.0", "~1.21", "1.20.x", "^2", ">=1.2 <2" (spaces AND), a list means OR.
  maven   Forge and NeoForge: "[47,)", "[1.20.1,1.21)", "[1.2.3]", "(,2.0]", several intervals separated by commas.
"""
from __future__ import annotations

import re
from typing import Any

Version = tuple[tuple[int, ...], tuple[str, ...]]   # (numbers, pre-release parts: empty = a release)
_OPS = (">=", "<=", ">", "<", "=", "^", "~")
_INTERVAL = re.compile(r"([\[(])\s*([^\[\]()]*?)\s*([\])])")
_PRE_SPLIT = re.compile(r"[.\-_]")


def parse(text: Any, *, maven: bool = False) -> Version | None:
    """1.21.1 -> ((1, 21, 1), ()); 1.21-pre1 -> ((1, 21), ('pre1',)). Anything not shaped like a version: None.

    Maven-style mod versions often look like 1.20.1-2.3.4: there the part after the dash is more numbers.
    """
    if not isinstance(text, str):
        return None
    text = text.strip().lstrip("vV").split("+", 1)[0]
    core, _, pre = text.partition("-")
    parts = core.split(".")
    if not core or not all(p.isdigit() and len(p) < 10 for p in parts):
        return None
    nums = [int(p) for p in parts]
    if maven and pre and pre.split(".")[0].isdigit():
        tail = pre.split(".")
        if all(p.isdigit() and len(p) < 10 for p in tail):
            return tuple(nums + [int(p) for p in tail]), ()
    return tuple(nums), tuple(p for p in _PRE_SPLIT.split(pre) if p) if pre else ()


def compare(a: Version, b: Version) -> int:
    """-1, 0 or 1. Missing numbers count as zero; a pre-release sorts before its release."""
    n = max(len(a[0]), len(b[0]))
    x, y = a[0] + (0,) * (n - len(a[0])), b[0] + (0,) * (n - len(b[0]))
    if x != y:
        return -1 if x < y else 1
    if a[1] == b[1]:
        return 0
    if not a[1]:
        return 1
    if not b[1]:
        return -1
    return -1 if a[1] < b[1] else 1


def is_release(text: Any) -> bool:
    """A plain release number (1.21.1, 26.3). Snapshots and pre-releases are not judged against ranges."""
    v = parse(text)
    return v is not None and not v[1]


# --- semver (Fabric, Quilt) ---
def _one(pred: str, version: Version) -> bool | None:
    pred = pred.strip()
    if pred in ("", "*"):
        return True
    op = next((o for o in _OPS if pred.startswith(o)), "")
    body = pred[len(op):].strip().rstrip("-")
    if not op and re.search(r"(^|\.)[xX*](\.|$)", body):  # 1.x, 1.2.x
        head = [p for p in body.split(".") if p not in ("x", "X", "*")]
        low = parse(".".join(head)) if head else ((0,), ())
        if low is None:
            return None
        high = (low[0][:-1] + (low[0][-1] + 1,), ()) if head else None
        return compare(version, low) >= 0 and (high is None or compare(version, high) < 0)
    target = parse(body)
    if target is None:
        return None
    c = compare(version, target)
    if op in ("", "="):
        return c == 0
    if op == ">=":
        return c >= 0
    if op == ">":
        return c > 0
    if op == "<=":
        return c <= 0
    if op == "<":
        return c < 0
    keep = 1 if op == "^" else 2   # ^ stays within the major number, ~ within the minor
    nums = target[0] + (0,) * (keep - len(target[0]))
    high = (nums[:keep - 1] + (nums[keep - 1] + 1,), ())
    return c >= 0 and compare(version, high) < 0


def semver_match(spec: Any, version: Any) -> bool | None:
    """Does `version` satisfy a Fabric/Quilt range (a string, or a list of strings where any may match)?"""
    v = parse(version)
    if v is None:
        return None
    options = spec if isinstance(spec, list) else [spec]
    seen_unknown = False
    for option in options:
        if not isinstance(option, str):
            return None
        answers = [_one(p, v) for p in option.split()] or [True]
        if None in answers:
            seen_unknown = True
        elif all(answers):
            return True
    return None if seen_unknown else False


# --- maven (Forge, NeoForge) ---
def maven_match(spec: Any, version: Any) -> bool | None:
    v = parse(version, maven=True)
    if v is None:
        return None
    text = spec if isinstance(spec, str) else (",".join(spec) if isinstance(spec, list) else "")
    text = text.strip()
    if text in ("", "*"):
        return True
    found = list(_INTERVAL.finditer(text))
    if not found:   # a bare version is a soft "at least this"
        low = parse(text, maven=True)
        return None if low is None else compare(v, low) >= 0
    for m in found:
        open_, body, close = m.groups()
        lo, comma, hi = body.partition(",")
        low = parse(lo, maven=True) if lo.strip() else None
        high = parse(hi, maven=True) if hi.strip() else None
        if (lo.strip() and low is None) or (hi.strip() and high is None):
            return None
        if not comma:   # [1.2.3] is exactly that version
            if low is not None and compare(v, low) == 0:
                return True
            continue
        ok = True
        if low is not None:
            ok &= compare(v, low) > 0 or (open_ == "[" and compare(v, low) == 0)
        if high is not None:
            ok &= compare(v, high) < 0 or (close == "]" and compare(v, high) == 0)
        if ok:
            return True
    return False


def matches(loader: str, spec: Any, version: Any) -> bool | None:
    """Range check in the style of the mod's own loader."""
    if loader in ("forge", "neoforge"):
        return maven_match(spec, version)
    return semver_match(spec, version)


def show(spec: Any) -> str:
    """A range for people: the text as written, a list joined with 'or'."""
    if isinstance(spec, list):
        return " or ".join(str(s) for s in spec)
    return str(spec)
