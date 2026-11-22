"""Project pictures (Discover, mod lists) fetched by the launcher and served from its own address, kept on disk.

The page used to load them straight from the content CDNs, so one blocked or slow CDN, proxy or web view left every card with its
placeholder, and nothing was kept between runs. Now the page asks its own server (core/uiserver.py `/icon?u=`), which comes here:
only the two content CDNs, https only, no redirects, pictures only (no SVG), at most 1 MiB, kept for a week.
"""
from __future__ import annotations

import hashlib
import time
from pathlib import Path
from urllib.parse import urlsplit

import httpx

from ..core.security import host_in
from .net import USER_AGENT

HOSTS = ("cdn.modrinth.com", "forgecdn.net", "horizon-rust.github.io")      # forgecdn.net covers media.forgecdn.net and its subdomains
TYPES = {"image/png": ".png", "image/jpeg": ".jpg", "image/webp": ".webp", "image/gif": ".gif"}
MAX_BYTES = 1024 ** 2
KEEP_SECONDS = 7 * 24 * 3600
TIMEOUT = httpx.Timeout(8.0, connect=5.0)


class IconCache:
    def __init__(self, folder: Path, client: httpx.Client | None = None):
        self.folder = Path(folder)
        self._client = client

    def allowed(self, url: object) -> bool:
        return host_in(url, HOSTS) and not urlsplit(str(url)).username

    def _path(self, url: str) -> Path | None:
        stem = hashlib.sha256(url.encode()).hexdigest()[:32]
        return next((p for ext in TYPES.values() if (p := self.folder / f"{stem}{ext}").is_file()), None)

    def get(self, url: object) -> tuple[Path, str] | None:
        """(file, content type) for an allowed picture URL, fetched once and kept; None for anything else or on any failure."""
        if not isinstance(url, str) or not self.allowed(url):
            return None
        cached = self._path(url)
        if cached and time.time() - cached.stat().st_mtime < KEEP_SECONDS:
            return cached, next(t for t, e in TYPES.items() if e == cached.suffix)
        try:
            return self._fetch(url)
        except (httpx.HTTPError, OSError):
            return (cached, next(t for t, e in TYPES.items() if e == cached.suffix)) if cached else None      # an old copy beats none

    def _fetch(self, url: str) -> tuple[Path, str] | None:
        client = self._client or httpx.Client(timeout=TIMEOUT, follow_redirects=False, headers={"User-Agent": USER_AGENT})
        try:
            with client.stream("GET", url) as r:
                kind = r.headers.get("content-type", "").split(";")[0].strip().lower()
                if r.status_code != 200 or kind not in TYPES:
                    return None
                body = bytearray()
                for chunk in r.iter_bytes():
                    body += chunk
                    if len(body) > MAX_BYTES:
                        return None
        finally:
            if self._client is None:
                client.close()
        self.folder.mkdir(parents=True, exist_ok=True)
        path = self.folder / f"{hashlib.sha256(url.encode()).hexdigest()[:32]}{TYPES[kind]}"
        tmp = path.with_suffix(path.suffix + ".part")
        tmp.write_bytes(bytes(body))
        tmp.replace(path)
        return path, kind
