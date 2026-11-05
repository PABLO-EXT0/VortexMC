"""Settings that run code or change how the game starts need a yes first: a custom Java program, raw JVM arguments.

`assess` looks at an instance patch and says what is risky about it; `require_confirmed` raises `ConfirmRequired` (with the
reasons) unless the caller has already asked the person. The backend enforces this, so no page can skip the question.
Clearing a value, or keeping the same one, never asks.
"""
from __future__ import annotations

from pathlib import Path

from ..core.errors import ConfirmRequired
from ..core.security import risky_jvm_args
from .instances import split_args


def assess(patch: dict, current: dict) -> list[dict]:
    """[{field, level, title, detail, args?}] for the parts of `patch` that need confirming. level: amber | red."""
    risks = []
    java = patch.get("java_path")
    if isinstance(java, str) and java.strip() and java.strip() != (current.get("java_path") or ""):
        name = Path(java.strip()).name[:60]
        risks.append({"field": "java_path", "level": "amber", "title": "Use a custom Java program",
                      "detail": f"Every start of this instance will run {name or 'that file'} with your user rights. Only choose a Java you installed yourself.",
                      "value": java.strip()[:300]})
    args = patch.get("jvm_args")
    if isinstance(args, str) and args.strip() and args.strip() != (current.get("jvm_args") or ""):
        try:
            found = risky_jvm_args(split_args(args))
        except Exception:   # unparsable text is rejected by the normal validation, not here
            found = []
        worst = "red" if any(f["level"] == "red" for f in found) else "amber"
        risks.append({"field": "jvm_args", "level": worst, "title": "Replace the JVM arguments",
                      "detail": "These replace the tuning flags the game version asks for and are passed to Java as written. A wrong flag can stop the game from starting; some flags run code.",
                      "value": args.strip()[:300], "args": found})
    return risks


def require_confirmed(patch: dict, current: dict, confirmed: bool) -> list[dict]:
    risks = assess(patch, current)
    if risks and not confirmed:
        raise ConfirmRequired("This change needs your confirmation first.", details={"risks": risks})
    return risks
