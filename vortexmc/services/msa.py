"""Microsoft sign-in for Minecraft: device code, Xbox Live, XSTS, Minecraft services. Plain HTTP, no state.

Follows the Microsoft identity platform device-code docs and the community-documented Minecraft
flow, cross-checked against Horizon's launcher (launcher/src/account.rs).
"""
from __future__ import annotations

import base64
import json
import time
from dataclasses import dataclass
from typing import Callable

from ..core.errors import NetworkError, TaskCancelled, VortexError
from .net import api_call

SCOPE = "XboxLive.signin offline_access"
DEVICE_GRANT = "urn:ietf:params:oauth:grant-type:device_code"
DEFAULT_LINK = "https://www.microsoft.com/link"
OWNED = {"game_minecraft", "product_minecraft"}
EXPIRED_GRANT = {"invalid_grant", "interaction_required", "consent_required", "login_required"}
XSTS_ERRORS = {
    2148916227: "This account is banned from Xbox Live.",
    2148916233: "This Microsoft account has no Xbox profile yet. Sign in once at xbox.com to create one, then try again.",
    2148916235: "Xbox Live is not available in this account's country or region.",
    2148916236: "This account needs adult verification on xbox.com before it can play.",
    2148916237: "This account needs adult verification on xbox.com before it can play.",
    2148916238: "This is a child account: an adult has to add it to a Microsoft family first.",
}


class AuthError(VortexError):
    code = "auth"


class SignInExpired(VortexError):
    code = "sign_in_expired"


@dataclass(frozen=True)
class Endpoints:
    microsoft: str = "https://login.microsoftonline.com/consumers/oauth2/v2.0"  # 'common' fails for this flow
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
    except (IndexError, ValueError):
        return None


def oauth_message(body: dict) -> str:
    error = str(body.get("error", ""))
    text = str(body.get("error_description", ""))
    if error == "authorization_declined":
        return "Sign-in was declined in the browser."
    if error == "expired_token":
        return "The sign-in code expired. Start again."
    if error == "bad_verification_code":
        return "The sign-in code was not recognised. Start again."
    if "AADSTS70002" in text or "AADSTS7000218" in text:
        return "The Azure app does not allow this sign-in. Turn on 'Allow public client flows' in its Authentication settings."
    if "AADSTS700016" in text or error in ("unauthorized_client", "invalid_client"):
        return "Microsoft does not recognise this client ID. Check VORTEX_MS_CLIENT_ID and that the app accepts personal accounts."
    return f"Microsoft refused the sign-in ({error or 'unknown error'})."


class MicrosoftAuth:
    def __init__(self, client_id: Callable[[], str], endpoints: Endpoints = Endpoints()):
        self._client_id, self.ep = client_id, endpoints
        self.tick = 0.2          # how often a waiting poll looks for cancellation
        self.min_interval = 1.0

    def device_code(self) -> dict:
        status, body = api_call("POST", f"{self.ep.microsoft}/devicecode", label="Microsoft",
                                data={"client_id": self._client_id(), "scope": SCOPE})
        if status != 200 or not body.get("device_code") or not body.get("user_code"):
            raise AuthError(oauth_message(body))
        return {"device_code": body["device_code"], "user_code": body["user_code"],
                "verification_uri": body.get("verification_uri") or DEFAULT_LINK,
                "interval": max(self.min_interval, float(body.get("interval") or 5)),
                "expires_in": int(body.get("expires_in") or 900)}

    def poll(self, device: dict, task) -> dict:
        """Waits until the player finishes in the browser. A dropped connection does not end the wait."""
        deadline = time.monotonic() + device["expires_in"]
        interval = device["interval"]
        form = {"grant_type": DEVICE_GRANT, "client_id": self._client_id(), "device_code": device["device_code"]}
        while True:
            self._wait(interval, task)
            if time.monotonic() >= deadline:
                raise AuthError("The sign-in code expired. Start again.")
            try:
                status, body = api_call("POST", f"{self.ep.microsoft}/token", label="Microsoft", data=form)
            except NetworkError:
                continue
            if status == 200 and body.get("access_token"):
                return body
            error = body.get("error")
            if error == "slow_down":
                interval += 5
            elif error != "authorization_pending":
                raise AuthError(oauth_message(body))

    def _wait(self, seconds: float, task) -> None:
        end = time.monotonic() + seconds
        while (left := end - time.monotonic()) > 0:
            if task.cancelled:
                raise TaskCancelled("Cancelled")
            time.sleep(min(self.tick, left))

    def refresh(self, refresh_token: str) -> dict:
        status, body = api_call("POST", f"{self.ep.microsoft}/token", label="Microsoft", data={
            "grant_type": "refresh_token", "client_id": self._client_id(),
            "refresh_token": refresh_token, "scope": SCOPE})
        if status == 200 and body.get("access_token"):
            return body
        if body.get("error") in EXPIRED_GRANT:
            raise SignInExpired("This Microsoft sign-in has expired. Sign in again on the Accounts page.")
        raise AuthError(oauth_message(body))

    def minecraft_login(self, ms_access: str) -> dict:
        """The Minecraft token from the Microsoft one. Returns token, expires_at, xuid."""
        status, xbl = api_call("POST", self.ep.xbox, label="Xbox Live", json={
            "Properties": {"AuthMethod": "RPS", "SiteName": "user.auth.xboxlive.com", "RpsTicket": f"d={ms_access}"},
            "RelyingParty": "http://auth.xboxlive.com", "TokenType": "JWT"})
        if status != 200 or not xbl.get("Token"):
            raise AuthError("Xbox Live refused the sign-in.")
        status, xsts = api_call("POST", self.ep.xsts, label="Xbox Live", json={
            "Properties": {"SandboxId": "RETAIL", "UserTokens": [xbl["Token"]]},
            "RelyingParty": "rp://api.minecraftservices.com/", "TokenType": "JWT"})
        if xsts.get("XErr"):
            code = int(xsts["XErr"])
            raise AuthError(XSTS_ERRORS.get(code, f"Xbox Live refused the sign-in (error {code})."))
        try:
            claims = xsts["DisplayClaims"]["xui"][0]
            identity = f"XBL3.0 x={claims['uhs']};{xsts['Token']}"
        except (KeyError, IndexError, TypeError):
            raise AuthError("Xbox Live refused the sign-in.") from None
        status, body = api_call("POST", f"{self.ep.minecraft}/authentication/login_with_xbox",
                                label="the Minecraft services", json={"identityToken": identity})
        if status == 403 or "Invalid app registration" in str(body.get("errorMessage", "")):
            raise AuthError("Mojang has not approved this Azure app yet. Submit its client ID at aka.ms/mce-reviewappid; "
                            "reviews take about a week.")
        token = body.get("access_token")
        if status != 200 or not token:
            raise AuthError("The Minecraft services refused the sign-in.")
        return {"token": token, "expires_at": time.time() + float(body.get("expires_in") or 86400),
                "xuid": str(claims.get("xid") or "") or jwt_claim(token, "xuid") or ""}

    def owns_game(self, token: str) -> bool:
        status, body = api_call("GET", f"{self.ep.minecraft}/entitlements/mcstore", label="the Minecraft services", token=token)
        if status != 200:
            raise NetworkError("Could not check which games this account owns")
        items = body.get("items")
        return isinstance(items, list) and any(isinstance(i, dict) and i.get("name") in OWNED for i in items)

    def profile(self, token: str) -> dict | None:
        """The Minecraft profile, or None when the account has none."""
        status, body = api_call("GET", f"{self.ep.minecraft}/minecraft/profile", label="the Minecraft services", token=token)
        if status == 404:
            return None
        if status != 200 or not body.get("id") or not body.get("name"):
            raise NetworkError("Could not read the Minecraft profile")
        return body


def active_skin(profile: dict) -> dict:
    """The display fields of a profile that accounts.json keeps."""
    skins = [s for s in profile.get("skins") or [] if isinstance(s, dict)]
    skin = next((s for s in skins if s.get("state") == "ACTIVE"), skins[0] if skins else {})
    return {"skin_url": str(skin.get("url") or ""), "variant": "slim" if str(skin.get("variant")).upper() == "SLIM" else "classic"}
