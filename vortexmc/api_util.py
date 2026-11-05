"""Bridge helpers: the @bridge envelope and argument validators."""
from __future__ import annotations

import functools
import inspect
import logging
from typing import Any

from .core.errors import ValidationError, VortexError
from .core.security import redact_text

log = logging.getLogger("vortexmc.api")


def bridge(fn):
    """Wrap an Api method so it always returns {"ok": True, "data"} or {"ok": False, "error"}.

    Nothing raised inside a method can reach pywebview as an exception, so the UI never sees a
    bare stack trace. The original signature is preserved for pywebview's introspection.
    """
    @functools.wraps(fn)
    def wrapper(*args, **kwargs):
        try:
            return {"ok": True, "data": fn(*args, **kwargs)}
        except VortexError as e:
            log.warning("%s failed: %s", fn.__name__, e.message)
            return {"ok": False, "error": e.to_dict()}
        except Exception as e:
            log.exception("%s crashed", fn.__name__)
            return {"ok": False, "error": {"code": "internal",
                                           "message": redact_text(f"Unexpected error in {fn.__name__}: {e}"),
                                           "details": {}}}
    wrapper.__signature__ = inspect.signature(fn)  # type: ignore[attr-defined]
    return wrapper


def require_str(value: Any, name: str, *, max_len: int = 4096, allow_empty: bool = False) -> str:
    if not isinstance(value, str) or (not value and not allow_empty):
        raise ValidationError(f"{name} must be a non-empty string")
    return value[:max_len]


def require_dict(value: Any, name: str) -> dict:
    if not isinstance(value, dict):
        raise ValidationError(f"{name} must be an object")
    return value


def require_int(value: Any, name: str, lo: int, hi: int) -> int:
    if isinstance(value, bool) or not isinstance(value, (int, float)) or int(value) != value:
        raise ValidationError(f"{name} must be a whole number")
    if not lo <= value <= hi:
        raise ValidationError(f"{name} must be between {lo} and {hi}")
    return int(value)
