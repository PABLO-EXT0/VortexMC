"""Local stand-in for Microsoft, Xbox Live and the Minecraft services, speaking real HTTP."""
from __future__ import annotations

import base64
import json
import struct
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs

from vortexmc.services.msa import Endpoints

SKIN = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR" + struct.pack(">II", 64, 64) + b"rest"


def skin_b64(size=(64, 64)):
    return base64.b64encode(b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR" + struct.pack(">II", *size) + b"rest").decode()


class FakeMsa:
    def __init__(self):
        self.polls = ["authorization_pending"]  # answers before success
        self.owned = True
        self.owner_tokens = None          # a list: only these Minecraft tokens own the game
        self.has_profile = True
        self.xerr = None
        self.app_approved = True
        self.refresh_error = None
        self.launcher_login = True       # /launcher/login answers; False: only login_with_xbox does
        self.status = {}                 # path -> status to answer with, once
        self.drop = []                    # paths whose connection is closed unanswered, once
        self.revoked = set()             # Minecraft tokens the services stopped accepting
        self.requests: list[tuple[str, str, bytes]] = []
        self.refreshes = 0
        self.live_paths: list[str] = []
        self.tickets: list[str] = []
        self.mc_tokens = 0
        self.variant = "CLASSIC"
        self.skin_id = 1
        self.cape_active = False
        self.expires_in = 86400
        outer = self

        class Handler(BaseHTTPRequestHandler):
            protocol_version = "HTTP/1.1"

            def log_message(self, *a):
                pass

            def reply(self, status, body=None, raw=None):
                data = raw if raw is not None else (b"" if body is None else json.dumps(body).encode())
                self.send_response(status)
                self.send_header("Content-Length", str(len(data)))
                self.end_headers()
                self.wfile.write(data)

            def handle_any(self):
                length = int(self.headers.get("Content-Length") or 0)
                body = self.rfile.read(length)
                outer.requests.append((self.command, self.path, body))
                outer.route(self, body)

            do_GET = do_POST = do_PUT = do_DELETE = handle_any

        self.httpd = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.httpd.daemon_threads = True
        self.base = f"http://127.0.0.1:{self.httpd.server_address[1]}"
        self.endpoints = Endpoints(microsoft=f"{self.base}/ms", live=f"{self.base}/live", xbox=f"{self.base}/xbl", xsts=f"{self.base}/xsts", minecraft=f"{self.base}/mc")
        threading.Thread(target=self.httpd.serve_forever, daemon=True).start()

    def stop(self):
        self.httpd.shutdown()
        self.httpd.server_close()

    def profile(self):
        return {"id": "069a79f444e94726a5befca90e38aaf5", "name": "Notch2",
                "skins": [{"id": "s", "state": "ACTIVE", "url": f"{self.base}/tex/{self.skin_id}", "variant": self.variant}],
                "capes": [{"id": "cape1", "state": "ACTIVE" if self.cape_active else "INACTIVE", "url": f"{self.base}/tex/cape", "alias": "Migrator"}]}

    def route(self, h, body):
        path = h.path
        if path.startswith("/live/"):      # the MBI_SSL route: same answers, remembered so a test can tell which route ran
            self.live_paths.append(path)
            path = {"/live/oauth20_connect.srf": "/ms/devicecode", "/live/oauth20_token.srf": "/ms/token"}.get(path, path)
        if path in self.drop:
            self.drop.remove(path)
            h.close_connection = True
            return None
        if path in self.status:
            return h.reply(self.status.pop(path), {})
        if path == "/ms/devicecode":
            form = parse_qs(body.decode())
            assert form["scope"] in (["XboxLive.signin offline_access"], ["service::user.auth.xboxlive.com::MBI_SSL"])
            assert ("response_type" in form) == bool(self.live_paths)
            if form["client_id"] == ["bad"]:
                return h.reply(400, {"error": "invalid_request", "error_description": "AADSTS70002: must be public"})
            return h.reply(200, {"device_code": "DEV", "user_code": "ABCD-1234", "verification_uri": "https://www.microsoft.com/link",
                                 "expires_in": 900, "interval": 0.01})
        if path == "/ms/token":
            form = parse_qs(body.decode())
            if form["grant_type"] == ["refresh_token"]:
                self.refreshes += 1
                if self.refresh_error:
                    return h.reply(400, {"error": self.refresh_error})
                return h.reply(200, {"access_token": "MS2", "refresh_token": f"RT{self.refreshes + 1}"})
            if self.polls:
                return h.reply(400, {"error": self.polls.pop(0)})
            return h.reply(200, {"access_token": "MS1", "refresh_token": "RT1", "expires_in": 3600})
        if path == "/xbl":
            ticket = json.loads(body)["Properties"]["RpsTicket"]
            self.tickets.append(ticket)
            assert ticket.startswith(("t=MS" if self.live_paths else "d=MS"))
            return h.reply(200, {"Token": "XBL", "DisplayClaims": {"xui": [{"uhs": "UHS"}]}})
        if path == "/xsts":
            data = json.loads(body)
            assert data["RelyingParty"] == "rp://api.minecraftservices.com/" and data["Properties"]["UserTokens"] == ["XBL"]
            if self.xerr:
                return h.reply(401, {"XErr": self.xerr, "Message": ""})
            return h.reply(200, {"Token": "XSTS", "DisplayClaims": {"xui": [{"uhs": "UHS", "xid": "2535"}]}})
        if path == "/mc/launcher/login":
            data = json.loads(body)
            assert data["xtoken"] == "XBL3.0 x=UHS;XSTS" and data["platform"] == "PC_LAUNCHER"
            if not self.launcher_login or not self.app_approved:
                return h.reply(401, {"error": "UNAUTHORIZED"})
            self.mc_tokens += 1
            return h.reply(200, {"access_token": f"MCTOKEN{self.mc_tokens}", "expires_in": self.expires_in})
        if path == "/mc/authentication/login_with_xbox":
            assert json.loads(body)["identityToken"] == "XBL3.0 x=UHS;XSTS"
            if not self.app_approved:
                return h.reply(403, {"errorMessage": "Invalid app registration, see https://aka.ms/AppRegInfo"})
            self.mc_tokens += 1
            return h.reply(200, {"access_token": f"MCTOKEN{self.mc_tokens}", "expires_in": self.expires_in})
        if path.startswith("/tex/"):
            return h.reply(200, raw=SKIN)
        bearer = (h.headers.get("Authorization") or "").removeprefix("Bearer ")
        if not bearer.startswith("MCTOKEN") or bearer in self.revoked:
            return h.reply(401, {"errorMessage": "Unauthorized"})
        if path == "/mc/entitlements/mcstore":
            return h.reply(200, {"items": [{"name": "product_minecraft"}, {"name": "game_minecraft"}] if (self.owned if self.owner_tokens is None else bearer in self.owner_tokens) else []})
        if path == "/mc/minecraft/profile":
            return h.reply(200, self.profile()) if self.has_profile else h.reply(404, {"error": "NOT_FOUND"})
        if path == "/mc/minecraft/profile/skins":
            if b"slim" in body:
                self.variant = "SLIM"
            self.skin_id += 1
            return h.reply(200, self.profile())
        if path == "/mc/minecraft/profile/skins/active":
            self.skin_id = 1
            return h.reply(200, self.profile())
        if path == "/mc/minecraft/profile/capes/active":
            self.cape_active = h.command == "PUT"
            return h.reply(200, self.profile())
        return h.reply(404, {})
