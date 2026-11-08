"""Local stand-in for Ely.by's authentication server and skin system, speaking real HTTP (answers as its documentation says)."""
from __future__ import annotations

import json
import re
import struct
import threading
import zlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer


def png(w=64, h=64, rgb=(0x7F, 0x20, 0x20)):
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    raw = b"".join(b"\x00" + bytes((*rgb, 255)) * w for _ in range(h))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))


class FakeEly:
    def __init__(self):
        self.users = {"steve@example.org": {"password": "hunter2", "uuid": "e" * 32, "name": "ElySteve", "totp": None}}
        self.tokens: dict[str, str] = {}      # access token -> client token, while valid
        self.issued = 0
        self.status = {}                      # path -> status to answer with, once
        self.requests: list[tuple[str, str, dict]] = []
        self.skin = {"png": png(), "model": "default"}       # None: the account has no skin
        self.texture_name = None
        outer = self

        class Handler(BaseHTTPRequestHandler):
            protocol_version = "HTTP/1.1"

            def log_message(self, *a):
                pass

            def reply(self, status, body=None, raw=None, kind="application/json"):
                data = raw if raw is not None else (b"" if body is None else json.dumps(body).encode())
                self.send_response(status)
                self.send_header("Content-Type", kind)
                self.send_header("Content-Length", str(len(data)))
                self.end_headers()
                self.wfile.write(data)

            def handle_any(self):
                length = int(self.headers.get("Content-Length") or 0)
                raw = self.rfile.read(length)
                try:
                    body = json.loads(raw) if raw else {}
                except ValueError:
                    body = {}
                outer.requests.append((self.command, self.path, body))
                forced = outer.status.pop(self.path, None)
                if forced:
                    return self.reply(forced, {"error": "Error", "errorMessage": "Forced"} if forced >= 400 else None)
                outer.route(self, body)

            do_GET = do_POST = handle_any

        self.httpd = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.httpd.daemon_threads = True
        self.base = f"http://127.0.0.1:{self.httpd.server_address[1]}"
        threading.Thread(target=self.httpd.serve_forever, daemon=True).start()

    def stop(self):
        self.httpd.shutdown()

    # --- behaviour ---
    def mint(self, user: dict, client: str) -> dict:
        self.issued += 1
        token = f"ELYTOKEN{self.issued:04d}-{user['uuid'][:6]}"
        self.tokens[token] = client
        profile = {"id": user["uuid"], "name": user["name"]}
        return {"accessToken": token, "clientToken": client, "availableProfiles": [profile], "selectedProfile": profile}

    def user_of(self, token: str):
        return next((u for u in self.users.values() if token.endswith(u["uuid"][:6])), None)

    def refuse(self, h, message, status=401, kind="ForbiddenOperationException"):
        h.reply(status, {"error": kind, "errorMessage": message})

    def route(self, h, body):
        path = h.path
        if path == "/auth/authenticate":
            user = self.users.get(str(body.get("username")))
            password, _, code = str(body.get("password", "")).partition(":")
            if user is None or user["password"] != password:
                return self.refuse(h, "Invalid credentials. Invalid email or password.")
            if user["totp"] and not code:
                return self.refuse(h, "Account protected with two factor auth.")
            if user["totp"] and code != user["totp"]:
                return self.refuse(h, "Invalid credentials. Invalid email or password.")
            if user.get("suspended"):
                return self.refuse(h, "This account has been suspended.")
            return h.reply(200, self.mint(user, str(body.get("clientToken") or "client")))
        if path == "/auth/refresh":
            token, client = body.get("accessToken"), body.get("clientToken")
            if self.tokens.get(token) != client:
                return self.refuse(h, "Token expired.")
            self.tokens.pop(token)
            return h.reply(200, self.mint(self.user_of(token), client))
        if path == "/auth/validate":
            return h.reply(200) if body.get("accessToken") in self.tokens else self.refuse(h, "Token expired.")
        if path == "/auth/invalidate":
            self.tokens.pop(body.get("accessToken"), None)
            return h.reply(200)
        match = re.fullmatch(r"/textures/([^/]+)", path)
        if match and self.skin:
            self.texture_name = match.group(1)
            meta = {"model": "slim"} if self.skin["model"] == "slim" else {}
            return h.reply(200, {"SKIN": {"url": f"{self.base}/skin.png", "metadata": meta}})
        if path == "/skin.png" and self.skin:
            return h.reply(200, raw=self.skin["png"], kind="image/png")
        h.reply(204 if match else 404)
