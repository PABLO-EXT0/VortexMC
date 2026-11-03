"""Tiny localhost static server for the UI.

Why: ES modules do not load over file:// in Chromium-based webviews, and Windows registry
MIME mappings can serve .js as text/plain. Serving ourselves avoids both.
"""
from __future__ import annotations

import threading
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import urlsplit

from .config import BACKGROUND_NAME

MEDIA_PREFIX = "/media/"


class _Handler(SimpleHTTPRequestHandler):
    extensions_map = {
        "": "application/octet-stream",
        ".html": "text/html; charset=utf-8", ".css": "text/css; charset=utf-8",
        ".js": "text/javascript; charset=utf-8", ".mjs": "text/javascript; charset=utf-8",
        ".json": "application/json", ".svg": "image/svg+xml", ".png": "image/png",
        ".jpg": "image/jpeg", ".jpeg": "image/jpeg", ".webp": "image/webp",
        ".gif": "image/gif",
        ".woff2": "font/woff2", ".woff": "font/woff", ".ico": "image/x-icon",
    }

    def __init__(self, *args, media_dir: Path | None = None, **kwargs):
        self.media_dir = media_dir  # set first: the base __init__ handles the request
        super().__init__(*args, **kwargs)

    def translate_path(self, path: str) -> str:
        """/media/<name> maps to the media folder; only generated file names are reachable."""
        clean = urlsplit(path).path
        if clean.startswith(MEDIA_PREFIX):
            name = clean[len(MEDIA_PREFIX):]
            if self.media_dir is not None and BACKGROUND_NAME.match(name):
                return str(self.media_dir / name)
            return str(Path(self.directory) / "__no_such_file__")
        return super().translate_path(path)

    def log_message(self, *args) -> None:  # keep stderr clean
        pass

    def list_directory(self, path):  # no directory listings
        self.send_error(404, "Not found")
        return None

    def end_headers(self) -> None:
        self.send_header("Cache-Control", "no-cache")
        super().end_headers()


class UIServer:
    def __init__(self, root: Path, media_dir: Path | None = None):
        self.root = Path(root)
        self.media_dir = Path(media_dir) if media_dir else None
        self._httpd: ThreadingHTTPServer | None = None

    def start(self) -> str:
        handler = partial(_Handler, directory=str(self.root), media_dir=self.media_dir)
        self._httpd = ThreadingHTTPServer(("127.0.0.1", 0), handler)
        self._httpd.daemon_threads = True
        threading.Thread(target=self._httpd.serve_forever, name="ui-server", daemon=True).start()
        return f"http://127.0.0.1:{self._httpd.server_address[1]}"

    def stop(self) -> None:
        if self._httpd:
            self._httpd.shutdown()
            self._httpd.server_close()
            self._httpd = None
