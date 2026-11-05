"""Tiny localhost static server for the UI.

Why: ES modules do not load over file:// in Chromium-based webviews, and Windows registry
MIME mappings can serve .js as text/plain. Serving ourselves avoids both.
"""
from __future__ import annotations

import hmac
import secrets
import threading
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from typing import Callable
from urllib.parse import unquote, urlsplit

from .config import BACKGROUND_NAME
from .security import CSP

MEDIA_PREFIX = "/media/"
SHOTS_PREFIX = "/shots/"
Shots = Callable[[str, str], "Path | None"]


class _Handler(SimpleHTTPRequestHandler):
    protocol_version = "HTTP/1.1"   # keep-alive: start-up loads ~100 small files over a few connections
    disable_nagle_algorithm = True  # or every keep-alive response waits for a delayed ACK (~40 ms)
    extensions_map = {
        "": "application/octet-stream",
        ".html": "text/html; charset=utf-8", ".css": "text/css; charset=utf-8",
        ".js": "text/javascript; charset=utf-8", ".mjs": "text/javascript; charset=utf-8",
        ".json": "application/json", ".svg": "image/svg+xml", ".png": "image/png",
        ".jpg": "image/jpeg", ".jpeg": "image/jpeg", ".webp": "image/webp",
        ".gif": "image/gif",
        ".woff2": "font/woff2", ".woff": "font/woff", ".ico": "image/x-icon",
    }

    def __init__(self, *args, media_dir: Path | None = None, shots: Shots | None = None, token: str = "", **kwargs):
        self.media_dir = media_dir  # set first: the base __init__ handles the request
        self.shots, self.token = shots, token
        super().__init__(*args, **kwargs)

    def _host_ok(self) -> bool:
        """Only the window's own address: a web page that points its domain at 127.0.0.1 gets nothing."""
        host = (self.headers.get("Host") or "").rsplit(":", 1)[0].lower()
        if host in ("127.0.0.1", "localhost"):
            return True
        self.send_error(403, "Forbidden")
        return False

    def do_GET(self) -> None:
        if self._host_ok():
            super().do_GET()

    def do_HEAD(self) -> None:
        if self._host_ok():
            super().do_HEAD()

    def translate_path(self, path: str) -> str:
        """/media/<name> maps to the media folder; only generated file names are reachable."""
        clean = urlsplit(path).path
        if clean.startswith(MEDIA_PREFIX):
            name = clean[len(MEDIA_PREFIX):]
            if self.media_dir is not None and BACKGROUND_NAME.match(name):
                return str(self.media_dir / name)
            return str(Path(self.directory) / "__no_such_file__")
        if clean.startswith(SHOTS_PREFIX):
            return self._shot(clean[len(SHOTS_PREFIX):])
        return super().translate_path(path)

    def _shot(self, rest: str) -> str:
        """/shots/<token>/<instance id>/<file>: only with this window's token, only real screenshot files."""
        nothing = str(Path(self.directory) / "__no_such_file__")
        parts = unquote(rest).split("/")
        if self.shots is None or len(parts) != 3 or not hmac.compare_digest(parts[0].encode(), self.token.encode()):
            return nothing
        found = self.shots(parts[1], parts[2])
        if found is None:
            return nothing
        return str(found)

    def log_message(self, *args) -> None:  # keep stderr clean
        pass

    def list_directory(self, path):  # no directory listings
        self.send_error(404, "Not found")
        return None

    def end_headers(self) -> None:
        self.send_header("Cache-Control", "no-cache")
        self.send_header("X-Content-Type-Options", "nosniff")
        self.send_header("Content-Security-Policy", CSP)
        self.send_header("Referrer-Policy", "no-referrer")
        self.send_header("X-Frame-Options", "DENY")
        super().end_headers()


class UIServer:
    def __init__(self, root: Path, media_dir: Path | None = None, shots: Shots | None = None):
        self.root = Path(root)
        self.media_dir = Path(media_dir) if media_dir else None
        self.shots = shots
        self.token = secrets.token_urlsafe(16)   # screenshots load only under this window's own token
        self._httpd: ThreadingHTTPServer | None = None

    def start(self) -> str:
        handler = partial(_Handler, directory=str(self.root), media_dir=self.media_dir, shots=self.shots, token=self.token)
        self._httpd = ThreadingHTTPServer(("127.0.0.1", 0), handler)
        self._httpd.daemon_threads = True
        threading.Thread(target=self._httpd.serve_forever, name="ui-server", daemon=True).start()
        return f"http://127.0.0.1:{self._httpd.server_address[1]}"

    def stop(self) -> None:
        if self._httpd:
            self._httpd.shutdown()
            self._httpd.server_close()
            self._httpd = None
