"""A tiny local Yggdrasil server so an offline player shows the launcher's skin in a vanilla or loader game.

authlib-injector points the game at it; the game asks for the profile of the player's offline UUID and gets a
`textures` property that links to the skin PNG served here. Bound to 127.0.0.1 only; nothing but the profiles
registered for the running games can be read.
"""
from __future__ import annotations

import base64
import hashlib
import json
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path


class _Handler(BaseHTTPRequestHandler):
    server: "_Server"

    def log_message(self, *_a):
        return

    def _send(self, code: int, body: bytes, kind: str) -> None:
        self.send_response(code)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):  # noqa: N802
        path = self.path.split("?")[0].rstrip("/")
        base = f"http://{self.headers.get('Host') or '127.0.0.1'}"
        if path == "":
            meta = {"meta": {"serverName": "VortexMC", "implementationName": "vortexmc-offline-skin"}, "skinDomains": ["127.0.0.1", "localhost"]}
            return self._send(200, json.dumps(meta).encode(), "application/json")
        profiles = self.server.profiles
        if path.startswith("/sessionserver/session/minecraft/profile/"):
            uuid = path.rsplit("/", 1)[1].replace("-", "").lower()
            found = profiles.get(uuid)
            if not found:
                return self._send(204, b"", "application/json")
            skin, model, name, cape = found     # skin and cape are file names under /tex/, see register()
            textures = {}
            if skin:
                textures["SKIN"] = {"url": f"{base}/tex/{skin}.png", **({"metadata": {"model": "slim"}} if model == "slim" else {})}
            if cape:
                textures["CAPE"] = {"url": f"{base}/tex/{cape}.png"}
            value = {"timestamp": 0, "profileId": uuid, "profileName": name, "textures": textures}
            body = {"id": uuid, "name": name, "properties": [{"name": "textures", "value": base64.b64encode(json.dumps(value).encode()).decode()}]}
            return self._send(200, json.dumps(body).encode(), "application/json")
        if path.startswith("/tex/") and path.endswith(".png"):
            file = self.server.files.get(path[5:-4])
            try:
                return self._send(200, Path(file).read_bytes(), "image/png") if file else self._send(404, b"", "text/plain")
            except OSError:
                return self._send(404, b"", "text/plain")
        self._send(404, b"", "text/plain")


class _Server(ThreadingHTTPServer):
    daemon_threads = True

    def __init__(self):
        super().__init__(("127.0.0.1", 0), _Handler)
        self.profiles: dict[str, tuple[str, str, str, str]] = {}   # uuid -> (skin token, arms, name, cape token); a token may be ''
        self.files: dict[str, str] = {}                            # token -> picture path


class OfflineSkinServer:
    """One server for the app's lifetime, started on first use; each launch registers its player."""

    def __init__(self):
        self._server: _Server | None = None
        self._lock = threading.Lock()

    def register(self, uuid: str, name: str, skin: str, model: str, cape: str = "") -> str:
        """Makes `name` show `skin` and `cape` in a game that asks this server. Returns the API root for authlib-injector."""
        with self._lock:
            if self._server is None:
                self._server = _Server()
                threading.Thread(target=self._server.serve_forever, name="offline-skin", daemon=True).start()
            # The game caches a texture under the last part of its address, so each picture gets its own name that changes with its
            # content: a skin and a cape never share a cache file, and a new skin is not served from the old one's.
            tokens = []
            for kind, path in (("s", skin), ("c", cape)):
                try:
                    token = kind + hashlib.sha1(Path(path).read_bytes()).hexdigest()[:32] if path else ""
                except OSError:
                    token = ""
                if token:
                    self._server.files[token] = path
                tokens.append(token)
            self._server.profiles[uuid.replace("-", "").lower()] = (tokens[0], model, name, tokens[1])
            return f"http://127.0.0.1:{self._server.server_address[1]}"
