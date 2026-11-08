"""The trust gate: nothing compiles until a person has seen exactly what will run and said yes.

Three steps, each single-use and held only in this process, so a restart forgets them:
  review   the launcher lists the mods (names, versions, sha256, signature, source) under a fingerprint of all of it
  confirm  the dialog's button, with the fingerprint it was showing, turns that review into a confirmation token
  consume  starting the build spends the token, after the fingerprint is worked out again from the files on disk
A token cannot be reused, moved to another instance, or survive any change to a mod, the commit or the toolchain.
The bridge has no method that sets trust, and nothing about it is ever saved.
"""
from __future__ import annotations

import hashlib
import hmac
import json
import secrets
import threading
import time
from dataclasses import dataclass
from typing import Callable

from ..core.errors import VortexError

TTL = 600.0
MAX_OPEN = 16


class TrustRequired(VortexError):
    code = "trust_required"


def fingerprint(rows: list[dict], commit: str, mixins: str, rust: str, how: str = "") -> str:
    """Covers everything the dialog promises: any change here needs a new yes. `how` is the profile and the try-anyway choices."""
    lines = sorted(json.dumps([r["id"], r["version"], r["sha256"], r["signature"], r["source"]]) for r in rows)
    parts = [commit, mixins, rust, *lines] if not how else [commit, mixins, rust, how, *lines]
    return hashlib.sha256("\n".join(parts).encode("utf-8")).hexdigest()


@dataclass
class _Pass:
    instance_id: str
    fingerprint: str
    expires: float


class TrustGate:
    def __init__(self, clock: Callable[[], float] = time.monotonic):
        self._clock = clock
        self._reviews: dict[str, _Pass] = {}
        self._tokens: dict[str, _Pass] = {}
        self._lock = threading.Lock()

    def _sweep(self) -> None:
        now = self._clock()
        for table in (self._reviews, self._tokens):
            for key in [k for k, v in table.items() if v.expires <= now]:
                del table[key]
            while len(table) >= MAX_OPEN:
                del table[next(iter(table))]

    def review(self, instance_id: str, print_: str) -> str:
        with self._lock:
            self._sweep()
            review_id = secrets.token_urlsafe(24)
            self._reviews[review_id] = _Pass(instance_id, print_, self._clock() + TTL)
            return review_id

    def confirm(self, review_id: str, shown: str, accepted: object) -> str:
        """`accepted` must be exactly True and `shown` the fingerprint that was on screen. Spends the review."""
        with self._lock:
            self._sweep()
            entry = self._reviews.pop(review_id, None)
            if entry is None or accepted is not True or not hmac.compare_digest(entry.fingerprint, shown):
                raise TrustRequired("Review the mods again before building.")
            token = secrets.token_urlsafe(32)
            self._tokens[token] = _Pass(entry.instance_id, entry.fingerprint, self._clock() + TTL)
            return token

    def consume(self, token: object, instance_id: str, print_: str) -> None:
        """Spends the token whatever happens next, so a refused start cannot be retried with it."""
        with self._lock:
            self._sweep()
            entry = self._tokens.pop(token, None) if isinstance(token, str) else None
            if entry is None or entry.instance_id != instance_id or not hmac.compare_digest(entry.fingerprint, print_):
                raise TrustRequired("The mods changed or this confirmation expired. Review them again before building.")
