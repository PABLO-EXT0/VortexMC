"""Crash history and the crash analyzer.

When a game exits badly, the newest crash report (or the end of the console) is read for a one-line summary, the mods
it blames and a signature that stays the same when the same thing crashes again. History lives in
`instances/<id>/crashes.json` (newest 20). Everything read from a report is untrusted text: lengths are capped and
home folders are replaced before anything is stored or shown.
"""
from __future__ import annotations

import hashlib
import logging
import re
import threading
import time
from pathlib import Path

from ..core.fsutil import read_json, write_json
from .instances import Instances

log = logging.getLogger(__name__)

KEEP = 20
GOOD_RUN_SECONDS = 60          # a run this long that ends cleanly clears the crash streak
MAX_REPORT = 512 * 1024
MODID = r"[A-Za-z0-9_.\-]{1,100}"
SUSPECT = re.compile(rf"^\s*(?P<name>[^\n(]{{1,80}}?) \((?P<id>{MODID})\)(?:, Version: [^\n]{{0,60}})?\s*\Z")
QUOTED = re.compile(rf"Mod '[^']{{1,80}}' \((?P<id>{MODID})\)")
MIXIN = re.compile(rf"(?:for mod|from mod) (?P<id>{MODID})\b")
CLASS_VERSION = re.compile(r"class file version (\d+)\.")
EXCEPTION = re.compile(r"^(?:Caused by: )?((?:[a-zA-Z_$][\w$]*\.)+[A-Z][\w$]*(?:Error|Exception))(?::\s*(.{0,200}))?\Z")
HOME = re.compile(r"(?:[A-Za-z]:\\Users\\|/home/|/Users/)[^\\/\s]+")
NUMBERS = re.compile(r"0x[0-9a-fA-F]+|\d+")


def clean(text: str, limit: int = 200) -> str:
    return HOME.sub("<home>", text).strip()[:limit]


def java_for_class_version(version: int) -> int:
    return version - 44


def parse_text(text: str, exit_code: int | None = None) -> dict:
    """{summary, signature, culprits [mod id], hint} from a crash report or console text."""
    text = text[:MAX_REPORT]
    lines = text.splitlines()
    culprits: list[str] = []
    suspects = False
    for line in lines:
        if "Suspected Mod" in line:
            suspects = True
            rest = line.split(":", 1)[1] if ":" in line else ""
            m = SUSPECT.match(rest)
            if m:
                culprits.append(m.group("id"))
            continue
        if suspects:
            m = SUSPECT.match(line)
            if m:
                culprits.append(m.group("id"))
            elif not line.strip() or not line.startswith((" ", "\t")):
                suspects = False
        for rx in (QUOTED, MIXIN):
            for m in rx.finditer(line):
                culprits.append(m.group("id"))
    culprits = [c for c in dict.fromkeys(culprits) if c not in ("minecraft", "java", "fabricloader", "forge", "neoforge", "quilt_loader")][:6]
    description = next((l.split(":", 1)[1].strip() for l in lines if l.startswith("Description:")), "")
    exception = next(((m.group(1), m.group(2) or "") for l in lines if (m := EXCEPTION.match(l.strip()))), None)
    hint = ""
    ver = CLASS_VERSION.search(text)
    if ver:
        hint = f"Something was built for Java {java_for_class_version(int(ver.group(1)))}; this instance runs an older Java."
    elif "OutOfMemoryError" in text:
        hint = "The game ran out of memory. Give it more in the instance settings."
    elif "Could not reserve enough space" in text or "Invalid maximum heap size" in text:
        hint = "Java could not reserve that much memory. Lower the Memory setting."
    elif "Incompatible mods found" in text or "requires version" in text and "of mod" in text:
        hint = "The loader reports mods that need other mods or versions."
    summary = clean(description or (f"{exception[0].rsplit('.', 1)[1]}: {exception[1]}" if exception else "")
                    or (f"exit code {exit_code}" if exit_code is not None else "unknown error"))
    basis = exception[0] + ":" + NUMBERS.sub("#", exception[1]) if exception else NUMBERS.sub("#", description or hint or f"exit {exit_code}")
    return {"summary": summary, "signature": hashlib.sha1(basis.encode()).hexdigest()[:12], "culprits": culprits, "hint": hint}


class Crashes:
    def __init__(self, instances: Instances):
        self.instances = instances
        self.on_crash = None   # (instance_id, name, parsed) -> None; the notification center
        self._lock = threading.Lock()

    def _file(self, instance_id: str) -> Path:
        return self.instances.game_dir(instance_id).parent / "crashes.json"

    def history(self, instance_id: str) -> list[dict]:
        data = read_json(self._file(instance_id))
        rows = data.get("entries") if isinstance(data, dict) else None
        return [r for r in rows if isinstance(r, dict)] if isinstance(rows, list) else []

    def _save(self, instance_id: str, rows: list[dict]) -> None:
        write_json(self._file(instance_id), {"version": 1, "entries": rows[-KEEP:]})

    def _report(self, instance_id: str, since: float) -> tuple[str, str | None]:
        folder = self.instances.game_dir(instance_id) / "crash-reports"
        try:
            reports = sorted((p for p in folder.glob("crash-*.txt") if p.is_file() and p.stat().st_mtime >= since - 5),
                             key=lambda p: p.stat().st_mtime) if folder.is_dir() else []
            if reports:
                with open(reports[-1], "rb") as f:
                    return f.read(MAX_REPORT).decode("utf-8", "replace"), reports[-1].name
        except OSError as e:
            log.debug("Could not read crash reports: %s", e)
        return "", None

    def record_exit(self, instance_id: str, started: float, exit_code: int, crashed: bool, console: list[str]) -> None:
        """Called when a game ends. Never raises: a failure here must not hide the real exit."""
        try:
            with self._lock:
                rows = self.history(instance_id)
                if not crashed:
                    if time.time() - started >= GOOD_RUN_SECONDS:
                        rows.append({"time": time.time(), "ok": True})
                        self._save(instance_id, rows)
                    return
                text, name = self._report(instance_id, started)
                parsed = parse_text(text or "\n".join(console[-300:]), exit_code)
                rows.append({"time": time.time(), "exit_code": exit_code, "report": name, **parsed})
                self._save(instance_id, rows)
            self._announce(instance_id, parsed)
        except Exception:
            log.exception("Could not record the crash")

    def _announce(self, instance_id: str, parsed: dict) -> None:
        if self.on_crash is None:
            return
        try:
            self.on_crash(instance_id, self.instances.get(instance_id).get("name", ""), parsed)
        except Exception:
            log.exception("Could not announce the crash")

    def last(self, instance_id: str) -> dict | None:
        """The newest crash since the last good run, for the Issues panel."""
        streak: list[dict] = []
        for e in self.history(instance_id):
            streak = [] if e.get("ok") else [*streak, e]
        return streak[-1] if streak else None
