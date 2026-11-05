"""HTTP basics: one User-Agent, readable errors, small JSON fetches."""
from __future__ import annotations

import hashlib
import json
import time
from urllib.parse import urljoin, urlsplit

import httpx

from .. import APP_NAME, __version__, release_info
from ..core.errors import NetworkError, RateLimited
from .download_hosts import MAX_REDIRECTS, trusted_url

_HOME = release_info.project_url()
USER_AGENT = f"{APP_NAME}/{__version__}" + (f" (+{_HOME})" if _HOME else "")   # the sites' API terms ask for an identifiable client
TIMEOUT = httpx.Timeout(30.0, connect=15.0)
BACKOFF = 0.5        # seconds before the first retry, doubled each time
MAX_BYTES = 64 * 1024 ** 2


def describe(e: Exception) -> str:
    if isinstance(e, httpx.TimeoutException):
        return "the connection timed out"
    if isinstance(e, httpx.ConnectError):
        return "could not connect (check your internet connection)"
    if isinstance(e, NetworkError):
        return e.message
    if isinstance(e, httpx.HTTPStatusError):
        return f"server replied {e.response.status_code}"
    return str(e) or type(e).__name__


def async_client(max_connections: int) -> httpx.AsyncClient:
    """Redirects are followed by hand (Downloader) so that every hop is checked against the trusted sites."""
    limits = httpx.Limits(max_connections=max_connections, max_keepalive_connections=max_connections)
    return httpx.AsyncClient(follow_redirects=False, timeout=TIMEOUT, limits=limits,
                             headers={"User-Agent": USER_AGENT})


def api_call(method: str, url: str, *, label: str, token: str | None = None, **kwargs) -> tuple[int, dict]:
    """A JSON web API call. Outages (no connection, 429, 5xx) raise NetworkError; other statuses are the caller's.

    Redirects are not followed, so a bearer token only ever goes to the host it was meant for.
    """
    headers = {"User-Agent": USER_AGENT, "Accept": "application/json"}
    if token:
        headers["Authorization"] = f"Bearer {token}"
    try:
        with httpx.Client(timeout=TIMEOUT, headers=headers) as client:
            res = client.request(method, url, **kwargs)
    except httpx.HTTPError as e:
        raise NetworkError(f"Could not reach {label}: {describe(e)}") from e
    if res.status_code == 429:
        raise RateLimited(f"{label} is rate limiting requests. Wait a minute and try again.")
    if res.status_code >= 500:
        raise NetworkError(f"{label} is having problems (error {res.status_code}). Try again later.")
    try:
        body = res.json() if res.content else {}
    except ValueError as e:
        if res.is_success:
            raise NetworkError(f"{label} sent invalid data") from e
        body = {}
    return res.status_code, body if isinstance(body, dict) else {}


def fetch_bytes(url: str, *, attempts: int = 2, limit: int = MAX_BYTES) -> bytes:
    """A small file from a trusted site. Every redirect hop is checked; outages are retried with a growing pause."""
    host = urlsplit(url).netloc
    error: Exception | None = None
    for attempt in range(attempts):
        if attempt:
            time.sleep(BACKOFF * 2 ** (attempt - 1))
        try:
            return _get(url, limit)
        except httpx.HTTPStatusError as e:
            error = e
            if e.response.status_code < 500 and e.response.status_code != 429:
                break
        except (httpx.HTTPError, httpx.InvalidURL) as e:
            error = e
    raise NetworkError(f"Could not reach {host}: {describe(error)}", details={"url": url})


def _get(url: str, limit: int) -> bytes:
    with httpx.Client(follow_redirects=False, timeout=TIMEOUT, headers={"User-Agent": USER_AGENT}) as client:
        for _ in range(MAX_REDIRECTS + 1):
            url = trusted_url(url)
            with client.stream("GET", url) as res:
                if res.is_redirect:
                    url = urljoin(url, res.headers.get("location", ""))
                    continue
                res.raise_for_status()
                chunks, total = [], 0
                for chunk in res.iter_bytes():
                    total += len(chunk)
                    if total > limit:
                        raise NetworkError(f"{urlsplit(url).netloc} sent more data than expected", details={"url": url})
                    chunks.append(chunk)
                return b"".join(chunks)
    raise NetworkError(f"{urlsplit(url).netloc} redirected too many times", details={"url": url})


def fetch_json(url: str, *, sha1: str | None = None) -> tuple[object, bytes]:
    """Parsed JSON and its raw bytes. Bad JSON or a wrong hash raise NetworkError."""
    raw = fetch_bytes(url)
    host = urlsplit(url).netloc
    if sha1 and hashlib.sha1(raw).hexdigest() != sha1:
        raise NetworkError(f"{host} sent a file with the wrong checksum", details={"url": url})
    try:
        return json.loads(raw), raw
    except ValueError as e:
        raise NetworkError(f"{host} sent invalid data", details={"url": url}) from e
