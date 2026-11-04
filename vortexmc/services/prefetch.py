"""Prefetch: warm the caches for what the person is about to open. Metadata only, never a file.

The UI asks after ~120 ms of hover or focus and cancels when the pointer leaves. Rules: at most MAX_CONCURRENT
requests at once; at most BUDGET per minute; nothing while a site has asked us to slow down; only the API clients that
already exist (fixed, allowlisted hosts); answers go through the normal API cache (ETag revalidation included), so
the real page later finds them there. Off with `launcher.prefetch` false or Lite mode.
"""
from __future__ import annotations

import logging
import threading
import time
from collections import deque
from concurrent.futures import ThreadPoolExecutor
from typing import Callable

from ..core.errors import ValidationError, VortexError
from ..core.security import host_in
from .content_types import SOURCES, SLUG, check_kind, check_ref
from .download_hosts import ALLOWED_HOSTS

log = logging.getLogger(__name__)

MAX_CONCURRENT = 2
BUDGET = 40                 # prefetches per minute, all kinds together
KINDS = ("discover", "instance")


class Prefetcher:
    def __init__(self, content, mod_updates, instances, settings: Callable[[], dict],
                 host_ok: Callable[[str], bool] | None = None):
        self.content, self.updates, self.instances, self._settings = content, mod_updates, instances, settings
        self._host_ok = host_ok or (lambda url: host_in(url, ALLOWED_HOSTS))
        self._pool = ThreadPoolExecutor(MAX_CONCURRENT, thread_name_prefix="prefetch")
        self._jobs: dict[str, dict] = {}
        self._lock = threading.Lock()
        self._times: deque[float] = deque()
        self.stats = {"started": 0, "cancelled": 0, "skipped": 0, "done": 0}

    # --- keys and checks ---
    def _key(self, kind: str, ref: dict) -> str:
        if kind == "discover":
            return f"discover:{ref['source']}:{ref['project_id']}:{ref['kind']}:{ref['mc_version']}:{ref['loader']}"
        return f"instance:{ref['id']}"

    def _clean(self, kind: str, ref: object) -> dict:
        if kind not in KINDS or not isinstance(ref, dict):
            raise ValidationError("Nothing to prefetch")
        if kind == "instance":
            return {"id": check_ref(ref.get("id"), "instance id")}
        source = ref.get("source")
        if source not in SOURCES:
            raise ValidationError("Unknown source")
        mc, loader = ref.get("mc_version") or "", ref.get("loader") or ""
        if not all(isinstance(x, str) and (x == "" or SLUG.match(x) or x.replace(".", "").replace("-", "").isalnum()) for x in (mc, loader)):
            raise ValidationError("Bad version or loader")
        return {"source": source, "project_id": check_ref(ref.get("project_id"), "project id"),
                "kind": check_kind(ref.get("kind", "mod")), "mc_version": mc[:32], "loader": loader[:16]}

    def _allowed(self) -> str | None:
        cfg = self._settings()
        if not cfg.get("prefetch", True):
            return "off"
        if cfg.get("lite"):
            return "lite"
        now = time.monotonic()
        while self._times and now - self._times[0] > 60:
            self._times.popleft()
        if len(self._times) >= BUDGET:
            return "budget"
        return None

    # --- requests ---
    def request(self, kind: str, ref: object) -> dict:
        ref = self._clean(kind, ref)
        key = self._key(kind, ref)
        with self._lock:
            reason = self._allowed()
            if reason is None and key in self._jobs:
                return {"state": "pending"}
            if reason is None and any(getattr(c.http, "is_backing_off", lambda: False)() for c in self.content.clients.values()):
                reason = "backoff"
            if reason:
                self.stats["skipped"] += 1
                return {"state": "skipped", "reason": reason}
            job = {"cancelled": False}
            self._jobs[key] = job
            self._times.append(time.monotonic())
        self._pool.submit(self._run, key, kind, ref, job)
        return {"state": "queued"}

    def cancel(self, kind: str, ref: object) -> bool:
        try:
            key = self._key(kind, self._clean(kind, ref))
        except VortexError:
            return False
        with self._lock:
            job = self._jobs.get(key)
            if job is None or job["cancelled"]:
                return False
            job["cancelled"] = True
            self.stats["cancelled"] += 1
        return True

    def _run(self, key: str, kind: str, ref: dict, job: dict) -> None:
        try:
            if job["cancelled"]:      # the pointer left before a worker was free
                return
            self.stats["started"] += 1
            if kind == "discover":
                self._discover(ref)
            else:
                self._instance(ref["id"])
            self.stats["done"] += 1
        except VortexError as e:
            log.debug("Prefetch %s: %s", key, e.message)
        except Exception:
            log.debug("Prefetch %s failed", key, exc_info=True)
        finally:
            with self._lock:
                self._jobs.pop(key, None)

    def _discover(self, ref: dict) -> None:
        client = self.content.clients.get(ref["source"])
        if client is None or not self._host_ok(getattr(client.http, "base", "")):
            return
        if ref["source"] == "curseforge" and not getattr(self.content, "_cf_key", lambda: None)():
            return
        self.content.versions(ref["source"], ref["project_id"], ref["kind"], ref["mc_version"], ref["loader"], False)

    def _instance(self, instance_id: str) -> None:
        inst = self.instances.get(instance_id)
        if inst.get("type") != "horizon" and inst.get("loader"):
            self.updates.check(instance_id)
