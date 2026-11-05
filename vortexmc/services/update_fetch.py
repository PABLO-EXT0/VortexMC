"""Downloads for the updater: HTTPS only, a short host allowlist, every redirect hop checked, size capped.

GitHub serves release files by redirecting from github.com to its asset host, so redirects are followed by hand and
each hop must still be on the list. Nothing is sent but the User-Agent (no tokens, no cookies).
"""
from __future__ import annotations

from pathlib import Path
from typing import Callable
from urllib.parse import urljoin

import httpx

from ..core.security import host_in
from .net import TIMEOUT, USER_AGENT, describe
from .update_manifest import UpdateError

HOSTS = ("github.com", "objects.githubusercontent.com", "release-assets.githubusercontent.com")
MAX_HOPS = 5
Progress = Callable[[int, int], None]


class Fetcher:
    def __init__(self, transport: httpx.BaseTransport | None = None):
        self._transport = transport

    def get(self, url: str, limit: int, dest: Path | None = None, progress: Progress | None = None) -> bytes:
        """The body (or, with `dest`, a file written there and b""). Never more than `limit` bytes."""
        try:
            with httpx.Client(timeout=TIMEOUT, headers={"User-Agent": USER_AGENT}, follow_redirects=False,
                              transport=self._transport) as client:
                for _ in range(MAX_HOPS):
                    if not host_in(url, HOSTS):
                        raise UpdateError("The update points somewhere that is not allowed, so it was refused")
                    with client.stream("GET", url) as res:
                        if res.is_redirect:
                            url = urljoin(url, res.headers.get("location", ""))
                            continue
                        if res.status_code == 404:
                            raise UpdateError("No update has been published yet")
                        if res.status_code != 200:
                            raise UpdateError(f"The update server replied {res.status_code}")
                        return self._read(res, limit, dest, progress)
                raise UpdateError("The update server redirected too many times")
        except (httpx.HTTPError, httpx.InvalidURL) as e:
            raise UpdateError(f"Could not reach the update server: {describe(e)}") from e

    @staticmethod
    def _read(res: httpx.Response, limit: int, dest: Path | None, progress: Progress | None) -> bytes:
        length = res.headers.get("content-length") or ""
        declared = int(length) if length.isascii() and length.isdigit() else 0
        if declared > limit:
            raise UpdateError("The download is larger than expected, so it was refused")
        chunks, total = [], 0
        out = open(dest, "wb") if dest else None
        try:
            for chunk in res.iter_bytes(1024 * 256):
                total += len(chunk)
                if total > limit:
                    raise UpdateError("The download is larger than expected, so it was refused")
                (out.write(chunk) if out else chunks.append(chunk))
                if progress:
                    progress(total, declared or limit)
        except BaseException:
            if out:
                out.close()
                out = None
                dest.unlink(missing_ok=True)
            raise
        finally:
            if out:
                out.close()
        return b"".join(chunks)
