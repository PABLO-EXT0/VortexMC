"""A tiny local Yggdrasil server so an offline player shows the launcher's skin in a vanilla or loader game.

authlib-injector points the game at it; the game asks for the profile of the player's offline UUID and gets a
`textures` property that links to the skin PNG served here. Bound to 127.0.0.1 only; nothing but the profiles
registered for the running games can be read.
"""
from __future__ import annotations

import base64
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
            skin, model, name, cape = found
            textures = {}
            if skin:
                textures["SKIN"] = {"url": f"{base}/skin/{uuid}.png", **({"metadata": {"model": "slim"}} if model == "slim" else {})}
            if cape:
                textures["CAPE"] = {"url": f"{base}/cape/{uuid}.png"}
            value = {"timestamp": 0, "profileId": uuid, "profileName": name, "textures": textures}
            body = {"id": uuid, "name": name, "properties": [{"name": "textures", "value": base64.b64encode(json.dumps(value).encode()).decode()}]}
            return self._send(200, json.dumps(body).encode(), "application/json")
        for prefix, slot in (("/skin/", 0), ("/cape/", 3)):
            if path.startswith(prefix) and path.endswith(".png"):
                found = profiles.get(path[len(prefix):-4])
                try:
                    return self._send(200, Path(found[slot]).read_bytes(), "image/png") if found and found[slot] else self._send(404, b"", "text/plain")
                except OSError:
                    return self._send(404, b"", "text/plain")
        self._send(404, b"", "text/plain")


class _Server(ThreadingHTTPServer):
    daemon_threads = True

    def __init__(self):
        super().__init__(("127.0.0.1", 0), _Handler)
        self.profiles: dict[str, tuple[str, str, str, str]] = {}   # uuid -> (skin path, arms, name, cape path); a path may be ''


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
            self._server.profiles[uuid.replace("-", "").lower()] = (skin, model, name, cape)
            return f"http://127.0.0.1:{self._server.server_address[1]}"
