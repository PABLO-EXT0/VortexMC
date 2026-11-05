"""Parallel, resumable, hash-verified downloads with one combined progress report.

Runs on the shared asyncio loop; callers block in a worker thread. `run` is serialized, so two
launches sharing libraries never write the same .part file at once.
"""
from __future__ import annotations

import asyncio
import hashlib
import logging
import threading
import time
from collections import deque
from contextlib import asynccontextmanager
from dataclasses import dataclass, replace
from pathlib import Path
from typing import Callable
from urllib.parse import urljoin

import httpx

from ..core.aioloop import BackgroundLoop
from ..core.errors import FileSystemError, NetworkError, TaskCancelled, VortexError
from ..core.fsutil import replace_file
from ..core.tasks import Task
from .download_hosts import MAX_REDIRECTS, trusted_url
from .download_queue import DownloadQueue
from .net import async_client, describe

log = logging.getLogger(__name__)

RETRIES = 4
BACKOFF = 0.5  # seconds, doubled per attempt
MAX_RETRY_AFTER = 30.0
CHUNK = 64 * 1024
PERMANENT = {400, 401, 403, 404, 410}
SAVE_EVERY = 1.0              # seconds between queue writes for one file
STAGING_KEEP = 7 * 86400      # an unclaimed partial file is deleted after this long


@dataclass(frozen=True)
class Item:
    url: str
    dest: Path
    size: int | None = None
    sha1: str | None = None
    sha256: str | None = None
    sha512: str | None = None   # the strongest hash given is the one checked


def new_hash(item: Item):
    if item.sha512:
        return hashlib.sha512()
    if item.sha256:
        return hashlib.sha256()
    return hashlib.sha1() if item.sha1 else None


def hash_ok(item: Item, digest) -> bool:
    return digest is None or digest.hexdigest() == (item.sha512 or item.sha256 or item.sha1 or "").lower()


def hash_file(path: Path, digest) -> None:
    with open(path, "rb") as f:
        while chunk := f.read(1024 * 1024):
            digest.update(chunk)


def is_valid(item: Item, thorough: bool = False) -> bool:
    """Size is enough for a routine launch; a full hash runs when asked or size is unknown."""
    try:
        size = item.dest.stat().st_size
        if item.size is not None and size != item.size:
            return False
        if item.size is not None and not thorough:
            return True
        digest = new_hash(item)
        if digest is None:
            return True
        hash_file(item.dest, digest)
        return hash_ok(item, digest)
    except OSError:
        return False


def human_size(n: float) -> str:
    for unit in ("B", "KB", "MB"):
        if n < 1024:
            return f"{n:.0f} {unit}" if unit == "B" else f"{n:.1f} {unit}"
        n /= 1024
    return f"{n:.2f} GB"


class Progress:
    """Maps bytes (or files when sizes are unknown) to a task's progress span, with speed and ETA."""
    WINDOW = 4.0

    def __init__(self, items: list[Item], task: Task | None, label: str, span: tuple[float, float]):
        self.task, self.label, self.span = task, label, span
        self.count = len(items)
        self.finished = 0
        self.total = sum(i.size or 0 for i in items)
        self.exact = all(i.size for i in items)
        self.bytes = 0
        self.samples: deque[tuple[float, int]] = deque()

    def add(self, n: int) -> None:
        self.bytes += n

    def speed(self) -> float:
        now = time.monotonic()
        self.samples.append((now, self.bytes))
        while len(self.samples) > 2 and now - self.samples[0][0] > self.WINDOW:
            self.samples.popleft()
        t0, b0 = self.samples[0]
        return max(0.0, (self.bytes - b0) / (now - t0)) if now > t0 else 0.0

    def report(self) -> None:
        if not self.task:
            return
        frac = self.bytes / self.total if self.exact and self.total else self.finished / max(1, self.count)
        frac = min(frac, 1.0)
        speed = self.speed()
        msg = f"{self.label}: {self.finished}/{self.count} files"
        if speed > 0:
            msg += f" · {human_size(speed)}/s"
            if self.exact:
                msg += f" · {int(max(0, self.total - self.bytes) / speed) + 1}s left"
        lo, hi = self.span
        self.task.update(lo + (hi - lo) * frac, msg)


class Retry(Exception):
    def __init__(self, reason: str, delay: float | None = None):
        super().__init__(reason)
        self.delay = delay


class Downloader:
    """With a `staging` folder, partial files live only there (named by a hash of the destination) and a verified
    file is moved to its place in one step. With a `queue`, unfinished files are remembered across restarts."""

    def __init__(self, loop: BackgroundLoop, parallel: Callable[[], int], *, queue: DownloadQueue | None = None,
                 staging: Path | None = None):
        self._loop = loop
        self._parallel = parallel
        self._busy = threading.Lock()
        self.queue, self.staging = queue, (Path(staging) if staging else None)

    def part_path(self, item: Item) -> Path:
        if self.staging is None:
            return item.dest.with_name(item.dest.name + ".part")
        key = hashlib.sha1(str(item.dest.resolve()).encode("utf-8")).hexdigest()[:32]
        return self.staging / f"{key}.part"

    def sweep_staging(self) -> int:
        """Delete partial files nobody has touched for a week (a cancelled install, a removed instance)."""
        if self.staging is None or not self.staging.is_dir():
            return 0
        gone = 0
        for f in self.staging.glob("*.part"):
            try:
                if time.time() - f.stat().st_mtime > STAGING_KEEP:
                    f.unlink()
                    gone += 1
            except OSError:
                continue
        return gone

    def run(self, items: list[Item], task: Task | None = None, *, label: str = "Downloading",
            span: tuple[float, float] = (0.0, 1.0), thorough: bool = False, owner: str = "") -> int:
        """Fetch whatever is missing. Returns how many files were downloaded."""
        while not self._busy.acquire(timeout=0.2):
            if task:
                task.update(None, "Waiting for another download to finish")
                task.check_cancelled()
        try:
            unique = list({i.dest: i for i in items}.values())
            pending = []
            for n, item in enumerate(unique):
                if task and n % 256 == 0:
                    task.check_cancelled()
                if not is_valid(item, thorough):
                    pending.append(replace(item, url=trusted_url(item.url)))   # refused before a byte is requested
            if pending:
                group = self.queue.track(pending, owner or (getattr(task, "name", "") if task else "") or label) if self.queue else None
                try:
                    self._loop.run(self._run_all(pending, Progress(pending, task, label, span), task))
                except TaskCancelled:
                    if self.queue and group:   # Pause keeps the rows; a plain Cancel forgets them and their partials
                        paused = getattr(task, "cancel_mode", "") == "pause"
                        self.queue.settle_group(group, "paused" if paused else "gone")
                        if not paused:
                            for item in pending:
                                self.part_path(item).unlink(missing_ok=True)
                    raise
                except BaseException:
                    if self.queue and group:
                        self.queue.settle_group(group, "interrupted")
                    raise
            return len(pending)
        finally:
            self._busy.release()

    async def _run_all(self, items: list[Item], progress: Progress, task: Task | None) -> None:
        workers = max(1, self._parallel())
        gate = asyncio.Semaphore(workers)

        async def one(client: httpx.AsyncClient, item: Item) -> None:
            async with gate:
                await self._fetch(client, item, progress)
                progress.finished += 1

        async with async_client(workers) as client:
            jobs = [asyncio.create_task(one(client, i)) for i in items]
            waiting = set(jobs)
            try:
                while waiting:
                    done, waiting = await asyncio.wait(waiting, timeout=0.1,
                                                       return_when=asyncio.FIRST_EXCEPTION)
                    for job in done:
                        job.result()
                    if task:
                        task.check_cancelled()
                    progress.report()
            finally:
                for job in jobs:
                    job.cancel()
                await asyncio.gather(*jobs, return_exceptions=True)

    async def _fetch(self, client: httpx.AsyncClient, item: Item, progress: Progress) -> None:
        name = item.dest.name
        part = self.part_path(item)
        try:
            item.dest.parent.mkdir(parents=True, exist_ok=True)
            part.parent.mkdir(parents=True, exist_ok=True)
            reason = "unknown error"
            for attempt in range(RETRIES):
                credited = [0]
                try:
                    await self._attempt(client, item, part, progress, credited)
                    await asyncio.to_thread(replace_file, part, item.dest)
                    if self.queue:
                        self.queue.finish(item.dest)
                    return
                except Retry as e:
                    reason = str(e)
                    progress.add(-credited[0])
                    delay = e.delay if e.delay is not None else BACKOFF * 2 ** attempt
                    log.info("Retrying %s (%s)", name, reason)
                except (httpx.HTTPError, httpx.InvalidURL) as e:  # the .part keeps what arrived, so this resumes
                    reason = describe(e)
                    progress.add(-credited[0])
                    delay = BACKOFF * 2 ** attempt
                if attempt < RETRIES - 1:
                    await asyncio.sleep(delay)
            if self.queue:
                self.queue.fail(item.dest, reason)
            raise NetworkError(f"Could not download {name}: {reason}", details={"url": item.url})
        except VortexError as e:    # a refusal (404 and friends) is final: list the file as failed
            if self.queue:
                self.queue.fail(item.dest, e.message)
            raise
        except OSError as e:
            raise FileSystemError(f"Could not write {name}: {e}") from e

    async def _attempt(self, client: httpx.AsyncClient, item: Item, part: Path, progress: Progress,
                       credited: list[int]) -> None:
        def credit(n: int) -> None:
            credited[0] += n
            progress.add(n)

        have = part.stat().st_size if part.exists() else 0
        if item.size is not None and have > item.size:
            part.unlink()
            have = 0
        digest = new_hash(item)
        if have and digest is not None:
            await asyncio.to_thread(hash_file, part, digest)
        if have and have == item.size:
            credit(have)
            return self._verify(item, part, have, digest)

        headers = {"Range": f"bytes={have}-"} if have else {}
        saved = self.queue.etag(item.dest) if (self.queue and have) else None
        if saved:   # the file changed on the server since the partial copy: answer 200 and start over, not 206
            headers["If-Range"] = saved
        async with self._stream(client, item.url, headers) as res:
            status = res.status_code
            if status == 416:
                part.unlink(missing_ok=True)
                raise Retry("server rejected the resume point", 0)
            if status in PERMANENT:
                raise permanent_error(item, status)
            if status == 429 or status >= 500:
                raise Retry(f"server replied {status}", retry_after(res))
            if status not in (200, 206):
                raise Retry(f"server replied {status}")
            resumed = status == 206 and res.headers.get("content-range", "").startswith(f"bytes {have}-")
            if have and not resumed:  # server ignored Range: start over
                have = 0
                digest = new_hash(item)
            credit(have)
            tag = res.headers.get("etag")
            tag = tag if tag and not tag.startswith("W/") and len(tag) < 200 else None   # weak tags cannot guard a resume
            saved_at = 0.0
            with open(part, "ab" if have else "wb") as f:
                async for chunk in res.aiter_bytes(CHUNK):
                    f.write(chunk)
                    if digest is not None:
                        digest.update(chunk)
                    have += len(chunk)
                    credit(len(chunk))
                    if self.queue and time.monotonic() - saved_at >= SAVE_EVERY:
                        saved_at = time.monotonic()
                        f.flush()
                        self.queue.progress(item.dest, have, tag)
        self._verify(item, part, have, digest)

    @staticmethod
    @asynccontextmanager
    async def _stream(client: httpx.AsyncClient, url: str, headers: dict):
        """GET, following redirects by hand: each hop must be HTTPS and on the trusted list, or the download stops."""
        for _ in range(MAX_REDIRECTS + 1):
            async with client.stream("GET", trusted_url(url), headers=headers) as res:
                if not res.is_redirect:
                    yield res
                    return
                url = urljoin(url, res.headers.get("location", ""))
        raise Retry("too many redirects")

    @staticmethod
    def _verify(item: Item, part: Path, size: int, digest) -> None:
        if item.size is not None and size < item.size:
            raise Retry("connection closed early")  # keep the .part and resume
        if (item.size is not None and size != item.size) or not hash_ok(item, digest):
            part.unlink(missing_ok=True)
            raise Retry("checksum mismatch")


def retry_after(res: httpx.Response) -> float | None:
    try:
        return min(float(res.headers["retry-after"]), MAX_RETRY_AFTER)
    except (KeyError, ValueError):
        return None


def permanent_error(item: Item, status: int) -> VortexError:
    return NetworkError(f"Could not download {item.dest.name}: server replied {status}",
                        details={"url": item.url})
