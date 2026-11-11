"""Release notes for the Home "Latest changelog" card, read from the project's GitHub Releases feed.

The card always has bundled text to show (ui/js/whatsnew.js), so it works offline, with update checks switched off and in
a build with no repository set. When "check for updates" is on, the notes the maintainer published with this very release
replace it, so a release needs no second copy of its notes inside the app.

What leaves the machine is one GET of https://github.com/<repo>/releases.atom through the same Fetcher the updater uses
(HTTPS, a short host allowlist, every redirect hop checked, size capped, nothing sent but the User-Agent). It is made at
most every 6 hours (an hour after a failure) and only when a Home page asks for it. The feed is text, never run: it is
cut down to headings and list items as plain strings, and the page draws them as text nodes. Nothing here is installed
or trusted for anything but being shown, which is why the notes need no signature (the update itself does: updater.py).
"""
from __future__ import annotations

import json
import logging
import os
import re
import threading
import time
from html.parser import HTMLParser
from pathlib import Path
from typing import Callable
from urllib.parse import unquote
from xml.etree import ElementTree

from .update_fetch import Fetcher
from .update_manifest import UpdateError, parse_version
from .updater import release_identity

log = logging.getLogger(__name__)

FEED = "https://github.com/{repo}/releases.atom"
MAX_FEED = 512 * 1024
FRESH = 6 * 3600          # a good answer is reused this long
RETRY = 3600              # after a failed attempt, try again no sooner than this
MAX_SECTIONS, MAX_ITEMS, MAX_TOTAL, MAX_ITEM_CHARS, MAX_TITLE_CHARS = 8, 20, 40, 700, 60
_REPO = re.compile(r"^[A-Za-z0-9_.-]{1,39}/[A-Za-z0-9_.-]{1,100}\Z")
_DATE = re.compile(r"^\d{4}-\d{2}-\d{2}\Z")
_UNSAFE_XML = re.compile(rb"<!\s*(DOCTYPE|ENTITY)", re.I)
_ATOM = "{http://www.w3.org/2005/Atom}"


class _Notes(HTMLParser):
    """A release body (HTML, as GitHub renders it) as [{"title", "items"}]: headings start a section, list items fill it."""

    HEADINGS = {"h1", "h2", "h3", "h4", "h5", "h6"}
    SKIP = {"script", "style"}

    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.sections: list[dict] = []
        self.paragraphs: list[str] = []
        self._heading: list[str] | None = None
        self._items: list[list[str]] = []      # open <li> buffers, innermost last (lists can nest)
        self._para: list[str] | None = None
        self._skip = 0

    @staticmethod
    def _clean(parts: list[str], limit: int) -> str:
        text = " ".join("".join(parts).split())
        return text if len(text) <= limit else text[: limit - 1].rstrip() + "\u2026"

    def _section(self, title: str = "") -> dict:
        if not self.sections:
            self.sections.append({"title": title, "items": []})
        return self.sections[-1]

    def handle_starttag(self, tag, attrs):
        if tag in self.SKIP:
            self._skip += 1
        elif tag in self.HEADINGS:
            self._heading = []
        elif tag == "li":
            self._items.append([])
        elif tag == "p" and not self._items and self._heading is None:
            self._para = []

    def handle_endtag(self, tag):
        if tag in self.SKIP:
            self._skip = max(0, self._skip - 1)
        elif tag in self.HEADINGS and self._heading is not None:
            self.sections.append({"title": self._clean(self._heading, MAX_TITLE_CHARS), "items": []})
            self._heading = None
        elif tag == "li" and self._items:
            text = self._clean(self._items.pop(), MAX_ITEM_CHARS)
            if text:
                self._section()["items"].append(text)
        elif tag == "p" and self._para is not None:
            text = self._clean(self._para, MAX_ITEM_CHARS)
            if text:
                self.paragraphs.append(text)
            self._para = None

    def handle_data(self, data):
        if self._skip:
            return
        if self._heading is not None:
            self._heading.append(data)
        elif self._items:
            self._items[-1].append(data)
        elif self._para is not None:
            self._para.append(data)


def notes_from_html(html: str) -> list[dict]:
    """Sections with at least one item, within the size limits. A body with no lists keeps its first paragraphs."""
    parser = _Notes()
    try:
        parser.feed(html)
        parser.close()
    except Exception:   # noqa: BLE001  html.parser is lenient; anything it still chokes on is just "no notes"
        return []
    sections = [s for s in parser.sections if s["items"]]
    if not sections and parser.paragraphs:
        sections = [{"title": "", "items": parser.paragraphs[:3]}]
    out, total = [], 0
    for s in sections[:MAX_SECTIONS]:
        items = s["items"][: min(MAX_ITEMS, MAX_TOTAL - total)]
        if items:
            out.append({"title": s["title"], "items": items})
            total += len(items)
    return out


def parse_feed(data: bytes) -> dict[str, dict]:
    """{version: {version, date, sections, source}} for every release in the Atom feed that has notes. Raises ValueError."""
    if len(data) > MAX_FEED or _UNSAFE_XML.search(data):   # no DTDs and no entities: nothing to expand
        raise ValueError("unexpected feed")
    try:
        root = ElementTree.fromstring(data)
    except ElementTree.ParseError as e:
        raise ValueError("unreadable feed") from e
    found: dict[str, dict] = {}
    for entry in root.iter(f"{_ATOM}entry"):
        hrefs = [link.get("href", "") for link in entry.findall(f"{_ATOM}link")]
        href = next((h for h in hrefs if "/releases/tag/" in h), "")
        tag = unquote(href.rstrip("/").rsplit("/", 1)[-1])
        version = tag[1:] if tag[:1] in ("v", "V") else tag
        if parse_version(version) is None or version in found:
            continue
        sections = notes_from_html(entry.findtext(f"{_ATOM}content") or "")
        if not sections:
            continue
        day = (entry.findtext(f"{_ATOM}updated") or "")[:10]
        found[version] = {"version": version, "date": day if _DATE.match(day) else "", "sections": sections, "source": "github"}
    return found


class ReleaseNotes:
    def __init__(self, directory: Path, *, enabled: Callable[[], bool] = lambda: True,
                 identity: Callable[[], tuple[str, str]] = release_identity, fetcher: Fetcher | None = None,
                 now: Callable[[], float] = time.time):
        self._file = Path(directory) / "release_notes.json"
        self._enabled, self._identity, self._fetch, self._now = enabled, identity, fetcher or Fetcher(), now
        self._lock = threading.Lock()

    def get(self, version: str) -> dict | None:
        """The published notes for exactly this version, or None (the page then shows its bundled text). Never raises."""
        try:
            if parse_version(version) is None or not self._enabled():
                return None
            repo = (self._identity()[0] or "").strip()
            if not _REPO.match(repo):
                return None
            with self._lock:
                data = self._load(repo)
                age = self._now() - data["fetched_at"]
                if not 0 <= age < (FRESH if data["ok"] else RETRY):
                    data = self._refresh(repo, data)
            entry = data["entries"].get(version)
            return entry if isinstance(entry, dict) and entry.get("sections") else None
        except Exception:   # noqa: BLE001  a changelog card must never be the reason a page fails
            log.exception("Could not read the release notes")
            return None

    # --- storage ----------------------------------------------------------
    def _load(self, repo: str) -> dict:
        empty = {"repo": repo, "fetched_at": 0.0, "ok": False, "entries": {}}
        try:
            data = json.loads(self._file.read_text(encoding="utf-8"))
        except (OSError, ValueError):   # a damaged or missing file only means the next read fetches again
            return empty
        if (not isinstance(data, dict) or data.get("repo") != repo or not isinstance(data.get("entries"), dict)
                or not isinstance(data.get("fetched_at"), (int, float)) or isinstance(data.get("fetched_at"), bool)):
            return empty
        return {"repo": repo, "fetched_at": float(data["fetched_at"]), "ok": data.get("ok") is True, "entries": data["entries"]}

    def _refresh(self, repo: str, old: dict) -> dict:
        try:
            entries = parse_feed(self._fetch.get(FEED.format(repo=repo), MAX_FEED))
            data = {"repo": repo, "fetched_at": self._now(), "ok": True, "entries": entries}
        except (UpdateError, ValueError) as e:   # offline, rate limited, no release yet: keep what we had and try again later
            log.info("Release notes not refreshed: %s", e)
            data = {"repo": repo, "fetched_at": self._now(), "ok": False, "entries": old["entries"]}
        try:
            self._file.parent.mkdir(parents=True, exist_ok=True)
            tmp = self._file.with_suffix(".tmp")
            tmp.write_text(json.dumps(data), encoding="utf-8")
            os.replace(tmp, self._file)
        except OSError:
            log.warning("Could not save the release notes")
        return data
