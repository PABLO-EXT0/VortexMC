"""Microsoft sign-in for Minecraft: device code, Xbox Live, XSTS, Minecraft services. Plain HTTP, no state.

Follows the Microsoft identity platform device-code docs and the community-documented Minecraft
flow, cross-checked against Horizon's launcher (launcher/src/account.rs, read 2026-11-05).
Every request passes `auth_url`, so a token only ever goes to the four hosts in AUTH_HOSTS.
"""
from __future__ import annotations

import base64
import json
import re
import time
from dataclasses import dataclass
from typing import Callable

from ..core.secrets import MsApp
from ..core.errors import NetworkError, RateLimited, TaskCancelled, VortexError
from .download_hosts import auth_url, sign_in_page
from .net import api_call

DEVICE_GRANT = "urn:ietf:params:oauth:grant-type:device_code"
DEFAULT_LINK = "https://www.microsoft.com/link"
USER_CODE = re.compile(r"[A-Za-z0-9-]{4,32}\Z")
MC = "the Minecraft services"
OWNED = {"game_minecraft", "product_minecraft"}   # Game Pass included, per Horizon's docs
EXPIRED_GRANT = {"invalid_grant", "interaction_required", "consent_required", "login_required"}
TOKEN_LIFE = 86400
XSTS_ERRORS = {   # code: (kind, message)
    2148916227: ("banned", "This account is banned from Xbox Live."),
    2148916233: ("no_xbox", "This Microsoft account has no Xbox profile yet. Sign in once at xbox.com to create one, then try again."),
    2148916235: ("region", "Xbox Live is not available in this account's country or region."),
    2148916236: ("adult", "This account needs adult verification on xbox.com before it can play."),
    2148916237: ("adult", "This account needs adult verification on xbox.com before it can play."),
    2148916238: ("child", "This is a child account: an adult has to add it to a Microsoft family first."),
}


class AuthError(VortexError):
    """A refusal, not an outage. `kind` picks the designed error state in the sign-in dialog."""
    code = "auth"

    def __init__(self, message: str, kind: str = "refused"):
        super().__init__(message, details={"kind": kind})
        self.kind = kind


class SignInExpired(VortexError):
    code = "sign_in_expired"


class TokenRejected(NetworkError):
    """The Minecraft services refused a token that was not due to expire yet: renew once and ask again."""


@dataclass(frozen=True)
class Endpoints:
    microsoft: str = "https://login.microsoftonline.com/consumers/oauth2/v2.0"  # 'common' fails for this flow
    live: str = "https://login.live.com"       # used instead when the scope is the MBI_SSL one
    xbox: str = "https://user.auth.xboxlive.com/user/authenticate"
    xsts: str = "https://xsts.auth.xboxlive.com/xsts/authorize"
    minecraft: str = "https://api.minecraftservices.com"


def jwt_claim(token: str, name: str) -> str | None:
    """Reads one display claim. Nothing here trusts it: the token is only ever sent back to Mojang."""
    try:
        payload = token.split(".")[1]
        data = json.loads(base64.urlsafe_b64decode(payload + "=" * (-len(payload) % 4)))
        value = data.get(name)
        return str(value) if value else None
    except (IndexError, ValueError, AttributeError):
        return None


def oauth_error(body: dict) -> AuthError:
    error = str(body.get("error", ""))
    text = str(body.get("error_description", ""))
    if error == "authorization_declined":
        return AuthError("Sign-in was declined in the browser.", "denied")
    if error == "expired_token":
        return AuthError("The sign-in code expired. Start again.", "code_expired")
    if error == "bad_verification_code":
        return AuthError("The sign-in code was not recognised. Start again.", "code_expired")
    if "AADSTS70002" in text or "AADSTS7000218" in text:
        return AuthError("The Azure app does not allow this sign-in. Turn on 'Allow public client flows' in its Authentication settings.", "app_config")
    if "AADSTS700016" in text or "AADSTS700038" in text or error in ("unauthorized_client", "invalid_client"):
        return AuthError("Microsoft does not recognise this client ID. Check VORTEX_MS_CLIENT_ID and that the app accepts personal accounts.", "app_config")
    return AuthError(f"Microsoft refused the sign-in ({error[:64] or 'unknown error'}).")


def lifetime(body: dict, default: int = TOKEN_LIFE) -> float:
    try:
        return min(max(float(body.get("expires_in") or default), 0.0), 7 * 86400.0)
    except (TypeError, ValueError):
        return float(default)


class MicrosoftAuth:
    def __init__(self, app: Callable[[], MsApp], endpoints: Endpoints = Endpoints()):
        self._app, self.ep = app, endpoints
        self.tick = 0.2          # how often a waiting poll looks for cancellation
        self.min_interval = 1.0

    def call(self, method: str, url: str, **kwargs) -> tuple[int, dict]:
        """The one way out: the host is checked before anything is sent."""
        return api_call(method, auth_url(url), **kwargs)

    def _urls(self, app: MsApp) -> tuple[str, str]:
        """(device-code URL, token URL): Entra v2 for XboxLive.signin, login.live.com for the MBI_SSL scope."""
        if app.live:
            return f"{self.ep.live}/oauth20_connect.srf", f"{self.ep.live}/oauth20_token.srf"
        return f"{self.ep.microsoft}/devicecode", f"{self.ep.microsoft}/token"

    def device_code(self) -> dict:
        app = self._app()
        data = {"client_id": app.client_id, "scope": app.scope}
        if app.live:
            data["response_type"] = "device_code"
        status, body = self.call("POST", self._urls(app)[0], label="Microsoft", data=data)
        code = str(body.get("user_code") or "")
        if status != 200 or not body.get("device_code") or not USER_CODE.match(code):
            raise oauth_error(body)
        link = body.get("verification_uri")
        return {"device_code": str(body["device_code"]), "user_code": code,
                "verification_uri": link if sign_in_page(link) else DEFAULT_LINK,
                "interval": min(max(self.min_interval, _number(body.get("interval"), 5)), 60.0),
                "expires_in": int(min(max(_number(body.get("expires_in"), 900), 60), 1800))}

    def poll(self, device: dict, task, on_trouble: Callable[[], None] = lambda: None) -> dict:
        """Waits until the player finishes in the browser. A dropped connection does not end the wait."""
        deadline = time.monotonic() + device["expires_in"]
        interval = device["interval"]
        app = self._app()
        form = {"grant_type": DEVICE_GRANT, "client_id": app.client_id, "device_code": device["device_code"]}
        while True:
            self._wait(interval, task)
            if time.monotonic() >= deadline:
                raise AuthError("The sign-in code expired. Start again.", "code_expired")
            try:
                status, body = self.call("POST", self._urls(app)[1], label="Microsoft", data=form)
            except RateLimited:
                interval += 5
                continue
            except NetworkError:
                on_trouble()
                continue
            if status == 200 and body.get("access_token"):
                return body
            error = body.get("error")
            if error == "slow_down":
                interval += 5
            elif error != "authorization_pending":
                raise oauth_error(body)

    def _wait(self, seconds: float, task) -> None:
        end = time.monotonic() + seconds
        while (left := end - time.monotonic()) > 0:
            if task.cancelled:
                raise TaskCancelled("Cancelled")
            time.sleep(min(self.tick, left))

    def refresh(self, refresh_token: str) -> dict:
        app = self._app()
        status, body = self.call("POST", self._urls(app)[1], label="Microsoft", data={
            "grant_type": "refresh_token", "client_id": app.client_id,
            "refresh_token": refresh_token, "scope": app.scope})
        if status == 200 and body.get("access_token"):
            return body
        if body.get("error") in EXPIRED_GRANT:
            raise SignInExpired("This Microsoft sign-in has expired. Sign in again on the Accounts page.")
        raise oauth_error(body)

    def minecraft_login(self, ms_access: str) -> dict:
        """The Minecraft token from the Microsoft one. Returns token, expires_at, xuid."""
        status, xbl = self.call("POST", self.ep.xbox, label="Xbox Live", json={
            "Properties": {"AuthMethod": "RPS", "SiteName": "user.auth.xboxlive.com", "RpsTicket": f"{'t' if self._app().live else 'd'}={ms_access}"},
            "RelyingParty": "http://auth.xboxlive.com", "TokenType": "JWT"})
        if status != 200 or not xbl.get("Token"):
            raise AuthError("Xbox Live refused the sign-in.")
        status, xsts = self.call("POST", self.ep.xsts, label="Xbox Live", json={
            "Properties": {"SandboxId": "RETAIL", "UserTokens": [xbl["Token"]]},
            "RelyingParty": "rp://api.minecraftservices.com/", "TokenType": "JWT"})
        if xsts.get("XErr"):
            code = int(_number(xsts["XErr"], 0))
            kind, text = XSTS_ERRORS.get(code, ("refused", f"Xbox Live refused the sign-in (error {code})."))
            raise AuthError(text, kind)
        try:
            claims = xsts["DisplayClaims"]["xui"][0]
            identity = f"XBL3.0 x={claims['uhs']};{xsts['Token']}"
        except (KeyError, IndexError, TypeError):
            raise AuthError("Xbox Live refused the sign-in.") from None
        body = self._minecraft_token(identity)
        token = str(body["access_token"])
        return {"token": token, "expires_at": time.time() + lifetime(body),
                "xuid": str(claims.get("xid") or "") or jwt_claim(token, "xuid") or ""}

    def _minecraft_token(self, identity: str) -> dict:
        """`launcher/login` first: Horizon found a new account's `login_with_xbox` token names no profile, so online-mode
        servers answer "Profile not found". It is undocumented, so `login_with_xbox` stays the fallback for any refusal."""
        try:
            status, body = self.call("POST", f"{self.ep.minecraft}/launcher/login", label=MC,
                                     json={"xtoken": identity, "platform": "PC_LAUNCHER"})
            if status == 200 and body.get("access_token"):
                return body
        except NetworkError:
            pass
        status, body = self.call("POST", f"{self.ep.minecraft}/authentication/login_with_xbox", label=MC, json={"identityToken": identity})
        if status == 403 or "Invalid app registration" in str(body.get("errorMessage", "")):
            raise AuthError("Mojang has not approved this Azure app yet. Submit its client ID at aka.ms/mce-reviewappid; "
                            "reviews take days to weeks.", "not_approved")
        if status != 200 or not body.get("access_token"):
            raise AuthError("The Minecraft services refused the sign-in.")
        return body

    def _get(self, path: str, token: str) -> tuple[int, dict]:
        status, body = self.call("GET", f"{self.ep.minecraft}{path}", label=MC, token=token)
        if status == 401:
            raise TokenRejected("The Minecraft services no longer accept this sign-in")
        return status, body

    def owns_game(self, token: str) -> bool:
        status, body = self._get("/entitlements/mcstore", token)
        if status != 200:
            raise NetworkError("Could not check which games this account owns")
        items = body.get("items")
        return isinstance(items, list) and any(isinstance(i, dict) and i.get("name") in OWNED for i in items)

    def profile(self, token: str) -> dict | None:
        """The Minecraft profile, or None when the account has none."""
        status, body = self._get("/minecraft/profile", token)
        if status == 404:
            return None
        if status != 200 or not body.get("id") or not body.get("name"):
            raise NetworkError("Could not read the Minecraft profile")
        return body


def _number(value: object, default: float) -> float:
    try:
        return float(value)
    except (TypeError, ValueError):
        return float(default)


def active_skin(profile: dict) -> dict:
    """The display fields of a profile that accounts.json keeps."""
    skins = [s for s in profile.get("skins") or [] if isinstance(s, dict)]
    skin = next((s for s in skins if s.get("state") == "ACTIVE"), skins[0] if skins else {})
    return {"skin_url": str(skin.get("url") or ""), "variant": "slim" if str(skin.get("variant")).upper() == "SLIM" else "classic"}
