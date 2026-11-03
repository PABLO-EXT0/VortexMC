"""HTTP basics: one User-Agent, readable errors, small JSON fetches."""
from __future__ import annotations

import hashlib
import json
from urllib.parse import urlsplit

import httpx

from .. import APP_NAME, __version__
from ..core.errors import NetworkError

USER_AGENT = f"{APP_NAME}/{__version__}"
TIMEOUT = httpx.Timeout(30.0, connect=15.0)


def describe(e: Exception) -> str:
    if isinstance(e, httpx.TimeoutException):
        return "the connection timed out"
    if isinstance(e, httpx.ConnectError):
        return "could not connect (check your internet connection)"
    if isinstance(e, httpx.HTTPStatusError):
        return f"server replied {e.response.status_code}"
    return str(e) or type(e).__name__


def async_client(max_connections: int) -> httpx.AsyncClient:
    limits = httpx.Limits(max_connections=max_connections, max_keepalive_connections=max_connections)
    return httpx.AsyncClient(follow_redirects=True, timeout=TIMEOUT, limits=limits,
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
        raise NetworkError(f"{label} is rate limiting requests. Wait a minute and try again.")
    if res.status_code >= 500:
        raise NetworkError(f"{label} is having problems (error {res.status_code}). Try again later.")
    try:
        body = res.json() if res.content else {}
    except ValueError as e:
        if res.is_success:
            raise NetworkError(f"{label} sent invalid data") from e
        body = {}
    return res.status_code, body if isinstance(body, dict) else {}


def fetch_bytes(url: str, *, attempts: int = 2) -> bytes:
    host = urlsplit(url).netloc
    error: Exception | None = None
    for _ in range(attempts):
        try:
            with httpx.Client(follow_redirects=True, timeout=TIMEOUT,
                              headers={"User-Agent": USER_AGENT}) as client:
                res = client.get(url)
                res.raise_for_status()
                return res.content
        except httpx.HTTPStatusError as e:
            error = e
            if e.response.status_code < 500:
                break
        except httpx.HTTPError as e:
            error = e
    raise NetworkError(f"Could not reach {host}: {describe(error)}", details={"url": url})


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
