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
from urllib.parse import parse_qs, unquote, urlsplit

from .config import BACKGROUND_NAME
from .security import CSP

MEDIA_PREFIX = "/media/"
SHOTS_PREFIX = "/shots/"
Shots = Callable[[str, str], "Path | None"]
Icons = Callable[[str], "tuple[Path, str] | None"]      # picture URL -> (file, content type), or None
ICON_PATH = "/icon"
MODICON_PREFIX = "/modicon/"
ModIcons = Callable[[str, str], "tuple[Path, str] | None"]      # instance id, jar file name -> (file, content type)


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

    def __init__(self, *args, media_dir: Path | None = None, shots: Shots | None = None, token: str = "", icons: Icons | None = None, modicons: ModIcons | None = None, **kwargs):
        self.media_dir = media_dir  # set first: the base __init__ handles the request
        self.shots, self.token, self.icons, self.modicons = shots, token, icons, modicons
        super().__init__(*args, **kwargs)

    def _host_ok(self) -> bool:
        """Only the window's own address: a web page that points its domain at 127.0.0.1 gets nothing."""
        host = (self.headers.get("Host") or "").rsplit(":", 1)[0].lower()
        if host in ("127.0.0.1", "localhost"):
            return True
        self.send_error(403, "Forbidden")
        return False

    def do_GET(self) -> None:
        if not self._host_ok():
            return
        path = urlsplit(self.path).path
        if path == ICON_PATH:
            self._icon()
            return
        if path.startswith(MODICON_PREFIX):
            self._mod_icon(path[len(MODICON_PREFIX):])
            return
        super().do_GET()

    def _icon(self) -> None:
        """/icon?u=<https picture url>: a project picture from the launcher's own disk cache (services/icon_cache.py)."""
        if self.headers.get("Sec-Fetch-Site") == "cross-site":      # a page on another site may not make the launcher fetch for it
            self.send_error(403, "Forbidden")
            return
        url = (parse_qs(urlsplit(self.path).query).get("u") or [""])[0]
        found = self.icons(url) if self.icons else None
        if found is None:
            self.send_error(404, "Not found")
            return
        self._send_picture(*found)

    def _mod_icon(self, rest: str) -> None:
        """/modicon/<token>/<instance id>/<jar file>: the picture inside a mod jar, only under this window's token."""
        parts = unquote(rest).split("/")
        if self.modicons is None or len(parts) != 3 or not hmac.compare_digest(parts[0].encode(), self.token.encode()):
            self.send_error(404, "Not found")
            return
        found = self.modicons(parts[1], parts[2])
        if found is None:
            self.send_error(404, "Not found")
            return
        self._send_picture(*found)

    def _send_picture(self, path: Path, kind: str) -> None:
        data = path.read_bytes()
        self.send_response(200)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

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
        self.send_header("Cache-Control", "max-age=86400" if urlsplit(self.path).path == ICON_PATH or urlsplit(self.path).path.startswith(MODICON_PREFIX) else "no-cache")
        self.send_header("X-Content-Type-Options", "nosniff")
        self.send_header("Content-Security-Policy", CSP)
        self.send_header("Referrer-Policy", "no-referrer")
        self.send_header("X-Frame-Options", "DENY")
        super().end_headers()


class UIServer:
    def __init__(self, root: Path, media_dir: Path | None = None, shots: Shots | None = None, icons: Icons | None = None, modicons: ModIcons | None = None):
        self.root = Path(root)
        self.icons, self.modicons = icons, modicons
        self.media_dir = Path(media_dir) if media_dir else None
        self.shots = shots
        self.token = secrets.token_urlsafe(16)   # screenshots load only under this window's own token
        self._httpd: ThreadingHTTPServer | None = None

    def start(self) -> str:
        handler = partial(_Handler, directory=str(self.root), media_dir=self.media_dir, shots=self.shots, token=self.token, icons=self.icons, modicons=self.modicons)
        self._httpd = ThreadingHTTPServer(("127.0.0.1", 0), handler)
        self._httpd.daemon_threads = True
        threading.Thread(target=self._httpd.serve_forever, name="ui-server", daemon=True).start()
        return f"http://127.0.0.1:{self._httpd.server_address[1]}"

    def stop(self) -> None:
        if self._httpd:
            self._httpd.shutdown()
            self._httpd.server_close()
            self._httpd = None
