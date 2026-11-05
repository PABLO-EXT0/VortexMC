"""JSON web API client for the content sites: one User-Agent, readable errors, caching, polite rate limiting."""
from __future__ import annotations

import json
import logging
import threading
import time
from typing import Any, Callable

import httpx

from ..core.errors import NetworkError, NotFoundError
from .apicache import ApiCache
from .net import TIMEOUT, USER_AGENT, describe

log = logging.getLogger(__name__)

MAX_WAIT = 5.0  # longest pause we accept for a 429 retry or rate-limit reset, in seconds
RETRY_PAUSE = 0.4   # a dropped connection gets one more try (GET only: repeating it changes nothing)
NOT_MODIFIED = object()


def _seconds(value: str | None) -> float | None:
    try:
        return float(value) if value is not None else None
    except ValueError:
        return None


class WebApi:
    """GETs are cached per URL+params; a stale copy is served when the site cannot be reached.

    Redirects are not followed, so an API key only ever goes to the host it was meant for.
    """

    def __init__(self, name: str, base: str, cache: ApiCache, headers: Callable[[], dict[str, str]] | None = None):
        self.name, self.base, self.cache = name, base.rstrip("/"), cache
        self._headers = headers or (lambda: {})
        self._client: httpx.Client | None = None
        self._lock = threading.Lock()
        self._pause_until = 0.0
        self._etags: dict[str, str] = {}

    def _http(self) -> httpx.Client:
        with self._lock:
            if self._client is None:
                self._client = httpx.Client(timeout=TIMEOUT)
            return self._client

    def get(self, path: str, params: dict[str, Any] | None = None, ttl: float = 0) -> tuple[Any, bool]:
        """(parsed JSON, stale). ttl 0 never reads the cache."""
        params = {k: v for k, v in (params or {}).items() if v not in (None, "")}
        key = f"{self.name}|{path}|{json.dumps(params, sort_keys=True)}"
        cached = self.cache.get(key, ttl) if ttl else None
        if cached and cached[1]:
            return cached[0], False
        try:
            data = self._request("GET", path, params, None, etag=self.cache.etag(key) if cached else None, key=key)
            if data is NOT_MODIFIED:   # still current: no body was sent
                self.cache.touch(key)
                return cached[0], False
        except NotFoundError:
            raise
        except NetworkError:
            if cached:  # offline or rate limited: an old answer beats an error
                log.info("%s: serving a stale cached answer for %s", self.name, path)
                return cached[0], True
            raise
        if ttl:
            self.cache.put(key, data, self._etags.pop(key, None))
        return data, False

    def close(self) -> None:
        with self._lock:
            client, self._client = self._client, None
        if client is not None:
            client.close()

    def is_backing_off(self) -> bool:
        """True while the site has asked us to slow down (prefetching stays quiet then)."""
        return self._pause_until > time.monotonic()

    def post(self, path: str, body: Any) -> Any:
        return self._request("POST", path, None, body)

    def _wait_turn(self) -> None:
        delay = self._pause_until - time.monotonic()
        if 0 < delay <= MAX_WAIT:
            time.sleep(delay)

    def _request(self, method: str, path: str, params: dict | None, body: Any, etag: str | None = None,
                 key: str | None = None) -> Any:
        url = f"{self.base}/{path.lstrip('/')}"
        headers = {"User-Agent": USER_AGENT, "Accept": "application/json", **self._headers()}
        if etag:
            headers["If-None-Match"] = etag
        res = None
        for attempt in range(2):
            self._wait_turn()
            try:
                res = self._http().request(method, url, params=params, json=body, headers=headers)
            except (httpx.ConnectError, httpx.ReadError, httpx.RemoteProtocolError) as e:
                if method == "GET" and attempt == 0:
                    time.sleep(RETRY_PAUSE)
                    continue
                raise NetworkError(f"Could not reach {self.name}: {describe(e)}") from e
            except (httpx.HTTPError, httpx.InvalidURL) as e:
                raise NetworkError(f"Could not reach {self.name}: {describe(e)}") from e
            remaining = _seconds(res.headers.get("x-ratelimit-remaining"))
            if remaining is not None and remaining <= 1:  # Modrinth: slow down before we are refused
                self._pause_until = time.monotonic() + (_seconds(res.headers.get("x-ratelimit-reset")) or 1.0)
            wait = _seconds(res.headers.get("retry-after"))
            if res.status_code == 429 and attempt == 0 and wait is not None and wait <= MAX_WAIT:
                time.sleep(wait)
                continue
            break
        if res is None:
            raise NetworkError(f"Could not reach {self.name}")
        status = res.status_code
        if status == 304 and etag:
            return NOT_MODIFIED
        if key and res.headers.get("etag") and status == 200:
            self._etags[key] = res.headers["etag"][:200]
            if len(self._etags) > 200:
                self._etags.pop(next(iter(self._etags)))
        if status == 429:
            raise NetworkError(f"{self.name} is rate limiting requests. Wait a minute and try again.")
        if status >= 500:
            raise NetworkError(f"{self.name} is having problems (error {status}). Try again later.")
        if status == 404:
            raise NotFoundError(f"{self.name} has no such item")
        if status in (401, 403):
            raise NetworkError(f"{self.name} refused the request (error {status}). Check the API key.")
        if status >= 300:      # redirects are not followed, so the key stays with its host; an empty body is not an answer
            raise NetworkError(f"{self.name} rejected the request (error {status})")
        try:
            return res.json() if res.content else {}
        except ValueError as e:
            raise NetworkError(f"{self.name} sent invalid data") from e
