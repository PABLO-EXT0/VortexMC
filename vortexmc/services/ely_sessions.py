"""Ely.by sessions: signing in, keeping the token valid, and what a game launch needs from an Ely.by account.

The password is used once, in `sign_in`, and then goes out of scope: only the two tokens Ely.by returns are kept, in the
same keychain-only vault as Microsoft's. A failed sign-in changes nothing on disk. Like Microsoft's, an outage never
signs anyone out and never stops a launch: the game starts without the sign-in and says so.
"""
from __future__ import annotations

import logging
import threading
import uuid
from typing import Callable

from ..core.errors import NetworkError, NotFoundError, ValidationError
from .accounts import Accounts
from .elyby import ElyAuth, ElyAuthError, ElySignInExpired, clean_code
from .sessions_offline import OFFLINE_TOKEN

log = logging.getLogger(__name__)
KIND = "elyby"
SIGN_IN_AGAIN = "Sign in to this Ely.by account again on the Accounts page."


class ElySessions:
    def __init__(self, accounts: Accounts, auth: ElyAuth, vault: Callable[[], object], publish: Callable[[], object],
                 audit=None, skins=None):
        """vault: a function that returns the shared TokenVault, built on first use so that nothing touches a keychain before then."""
        self.accounts, self.auth, self._vault, self._publish, self._audit, self.skins = accounts, auth, vault, publish, audit, skins
        self._lock = threading.RLock()

    @property
    def vault(self):
        return self._vault()

    def _record(self, action: str, account: dict) -> None:
        if self._audit is not None:
            self._audit.record(action, label=account.get("name", ""), provider="ely.by")   # names only, never a token

    def _ely(self, account_id: str) -> dict:
        account = self.accounts.get(account_id)
        if account["type"] != KIND:
            raise ValidationError("That is not an Ely.by account")
        return account

    def accounts_of_kind(self) -> list[dict]:
        return [a for a in self.accounts.list()["accounts"] if a["type"] == KIND]

    # --- signing in ---
    def sign_in(self, username: str, password: str, code: object = None, target: str | None = None) -> dict:
        """target: the account a 'Sign in again' is for. Another account's sign-in is refused and nothing is kept."""
        username = username.strip()
        if not username or not password:
            raise ValidationError("Enter your Ely.by username or email and your password")
        expected = self._ely(target) if target else None
        client_token = uuid.uuid4().hex
        got = self.auth.authenticate(username, password, client_token, clean_code(code))
        if expected and got["uuid"] != expected["uuid"]:
            self._forget_on_server(got["token"], got["client_token"])   # a sign-in nobody asked for: end it again
            raise ElyAuthError(f"That is a different account. Sign in as {expected['name']}, or add it as a new account.", "other_account")
        account = self.accounts.save_signed_in(KIND, {"name": got["name"], "uuid": got["uuid"], "needs_login": False}, activate=expected is None)
        self.vault.put(account["id"], {"token": got["token"], "client_token": got["client_token"]})
        self._record("sign_in", account)
        self._skin(account["id"])
        self._publish()
        return self.accounts.get(account["id"])

    def _skin(self, account_id: str) -> None:
        """The account's skin copy, fetched now so Home shows it at once. A failure here never fails a sign-in."""
        if self.skins is not None:
            try:
                self.skins.refresh(account_id)
            except Exception as e:   # outage, odd image, full disk: the copy is a convenience
                log.info("Ely.by skin: %s", type(e).__name__)

    def _forget_on_server(self, token: str, client_token: str) -> None:
        try:
            self.auth.invalidate(token, client_token)
        except NetworkError:
            log.info("Could not end an Ely.by sign-in on the server; it is forgotten here anyway")

    def sign_out(self, account_id: str) -> dict:
        """Ends the sign-in on Ely.by (best effort) and forgets the tokens. The row stays and asks for a new sign-in."""
        account = self._ely(account_id)
        held = self.vault.get(account_id)
        if held and held.get("token"):
            self._forget_on_server(held["token"], held.get("client_token", ""))
        self.vault.delete(account_id)
        self.accounts.update(account_id, {"needs_login": True})
        self._record("sign_out", account)
        return self._publish()

    def remove(self, account_id: str) -> dict:
        account = self._ely(account_id)
        held = self.vault.get(account_id)
        if held and held.get("token"):
            self._forget_on_server(held["token"], held.get("client_token", ""))
        self.vault.delete(account_id)   # first: if the keychain refuses, the account stays listed and can be retried
        self._record("sign_out", account)
        self.accounts.remove(account_id)
        if self.skins is not None:
            self.skins.forget(account_id)
        return self._publish()

    # --- tokens ---
    def _expired(self, account_id: str) -> None:
        self.accounts.update(account_id, {"needs_login": True})
        self._publish()

    def fresh(self, account_id: str) -> dict:
        """The account's secrets with a token Ely.by accepts, renewed when it no longer does."""
        with self._lock:
            account = self._ely(account_id)
            secrets = self.vault.get(account_id)   # VaultError passes through: locked is not signed out
            token, client = (secrets or {}).get("token"), (secrets or {}).get("client_token")
            if not token or not client:
                self._expired(account_id)
                raise ElySignInExpired(SIGN_IN_AGAIN)
            if self.auth.validate(token):
                return secrets
            try:
                renewed = self.auth.refresh(token, client)
            except ElySignInExpired:
                self._expired(account_id)
                raise
            if renewed["uuid"] != account["uuid"]:
                self._expired(account_id)
                raise ElyAuthError(f"The sign-in for {account['name']} now belongs to another profile. Sign in again.", "other_account")
            secrets = {**secrets, "token": renewed["token"], "client_token": renewed["client_token"]}
            self.vault.put(account_id, secrets)
            if renewed["name"] != account["name"]:   # Ely.by lets people rename; the new name is the one the game must use
                self.accounts.update(account_id, {"name": renewed["name"]})
                self._publish()
            return secrets

    def renew_due(self) -> None:
        """Quietly, after start: a token Ely.by stopped accepting is renewed, and the skin copy is brought up to date."""
        for account in self.accounts_of_kind():
            if account.get("needs_login"):
                continue
            try:
                self.fresh(account["id"])
                self._skin(account["id"])
            except Exception as e:   # an outage changes nothing; a revoked sign-in has already flagged the row
                log.info("Renewing %s: %s", account["name"], type(e).__name__)

    # --- launching ---
    def game_auth(self, account: dict) -> dict:
        """What a game command line needs. Never fails for lack of a network: the game then starts without the sign-in."""
        offline = {**account, "token": OFFLINE_TOKEN, "xuid": "0", "user_type": "legacy", "online": False}
        try:
            secrets = self.fresh(account["id"])
        except NotFoundError:
            raise
        except Exception as e:   # outage, locked keychain, revoked or refused sign-in: all start the game offline
            log.warning("Could not renew %s: %s", account["name"], type(e).__name__)
            return offline
        # "mojang" is the user type authlib-injector's Yggdrasil flow expects; `injector` tells the launcher which API to point at.
        return {**account, "token": secrets["token"], "xuid": "0", "user_type": "mojang", "online": True, "injector": True}
