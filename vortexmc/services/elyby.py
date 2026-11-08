"""Ely.by sign-in: the Yggdrasil-style API at authserver.ely.by. Plain HTTP, no state, no Microsoft code.

Follows Ely.by's "Authentication for Minecraft" documentation (docs.ely.by, read 2026-11-08). The password goes to
authserver.ely.by once and is never kept: what comes back is an access token and a client token, and those are all
VortexMC stores (in the keychain, see ely_sessions). Every request passes `ely_auth_url`, so neither a password nor a
token can be sent anywhere else. This module imports nothing from msa, sessions, tokenvault or keyring.
"""
from __future__ import annotations

import re

from ..core.errors import NetworkError, VortexError
from .download_hosts import ely_auth_url
from .net import api_call

API = "https://authserver.ely.by"
LABEL = "Ely.by"
UUID = re.compile(r"[0-9a-f]{32}\Z")
NAME = re.compile(r"[^\x00-\x1f\x7f]{1,32}\Z")   # printable: the name reaches a command line and a one-line file
CODE = re.compile(r"[A-Za-z0-9]{4,16}\Z")
DENIED = (400, 401, 403)                          # what Ely.by answers to a token or password it does not accept


class ElyAuthError(VortexError):
    """A refusal, not an outage. `kind` picks the designed message in the sign-in dialog."""
    code = "auth"

    def __init__(self, message: str, kind: str = "refused"):
        super().__init__(message, details={"kind": kind})
        self.kind = kind


class ElySignInExpired(VortexError):
    code = "sign_in_expired"


def clean_code(value: object) -> str | None:
    """The two-factor code as typed (spaces dropped), or None when none was given. Anything odd is refused."""
    if value is None or value == "":
        return None
    text = re.sub(r"\s+", "", str(value))
    if not CODE.match(text):
        raise ElyAuthError("A two-factor code is letters or digits, 4 to 16 of them.", "bad_totp")
    return text


def failure(status: int, body: dict, used_code: bool) -> VortexError:
    """What a refused sign-in means. Ely.by's `errorMessage` is English and meant for people, but only matched, never shown raw."""
    message = str(body.get("errorMessage") or "")[:200]
    low = message.lower()
    if "two factor" in low or "two-factor" in low:
        return ElyAuthError("This account uses two-factor authentication. Enter the code from your authenticator app.", "two_factor")
    if "invalid credentials" in low or "invalid email" in low or "invalid username" in low:
        return ElyAuthError("The username, password or code was not accepted.", "bad_totp" if used_code else "bad_credentials")
    if any(word in low for word in ("suspend", "banned", "blocked")):
        return ElyAuthError("Ely.by has suspended this account.", "banned")
    if status in DENIED:
        return ElyAuthError("Ely.by did not accept that sign-in.", "refused")
    return NetworkError(f"Ely.by is having problems (error {status}). Try again later.")


def profile_of(body: dict, client_token: str) -> dict:
    """token, client_token, uuid and name out of an authenticate or refresh answer. A malformed answer is refused whole."""
    token, profile = body.get("accessToken"), body.get("selectedProfile")
    uuid = str(profile.get("id") or "").replace("-", "").lower() if isinstance(profile, dict) else ""
    name = str(profile.get("name") or "") if isinstance(profile, dict) else ""
    if not isinstance(token, str) or not token:
        raise ElyAuthError("Ely.by sent an answer VortexMC could not use. Try again.", "refused")
    if not UUID.match(uuid) or not NAME.match(name):
        raise ElyAuthError("This Ely.by account has no player profile yet. Open ely.by, finish the setup, then sign in again.", "no_profile")
    return {"token": token, "client_token": str(body.get("clientToken") or client_token), "uuid": uuid, "name": name}


class ElyAuth:
    def __init__(self, base: str = API):
        self.base = base.rstrip("/")

    def call(self, path: str, body: dict) -> tuple[int, dict]:
        """The one way out: the host is checked before anything is sent."""
        return api_call("POST", ely_auth_url(f"{self.base}{path}"), label=LABEL, json=body)

    def authenticate(self, username: str, password: str, client_token: str, code: str | None = None) -> dict:
        """Signs in with a username or email and the password; `code` is the authenticator code when the account asks."""
        status, body = self.call("/auth/authenticate", {
            "username": username, "password": f"{password}:{code}" if code else password,
            "clientToken": client_token, "requestUser": False})
        if status != 200:
            raise failure(status, body, bool(code))
        return profile_of(body, client_token)

    def refresh(self, token: str, client_token: str) -> dict:
        """A new access token. A refusal means the password is needed again; an outage is passed on as one."""
        status, body = self.call("/auth/refresh", {"accessToken": token, "clientToken": client_token, "requestUser": False})
        if status == 200:
            return profile_of(body, client_token)
        if status in DENIED:
            raise ElySignInExpired("Sign in to this Ely.by account again on the Accounts page.")
        raise NetworkError(f"Ely.by is having problems (error {status}). Try again later.")

    def validate(self, token: str) -> bool:
        status, _ = self.call("/auth/validate", {"accessToken": token})
        if status == 200:
            return True
        if status in DENIED:
            return False
        raise NetworkError(f"Ely.by is having problems (error {status}). Try again later.")

    def invalidate(self, token: str, client_token: str) -> None:
        """Ends this sign-in on Ely.by. Whoever calls this treats a failure as 'already gone': the token is forgotten anyway."""
        self.call("/auth/invalidate", {"accessToken": token, "clientToken": client_token})
