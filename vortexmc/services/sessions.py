"""Microsoft sessions: signing in, keeping tokens fresh, and who may play what."""
from __future__ import annotations

import logging
import threading
import time
from typing import NamedTuple

from ..core.config import microsoft_login_enabled, owner_gate_enabled
from ..core.errors import NetworkError, NotConfiguredError, RateLimited, TaskCancelled, VortexError
from ..core.events import EventBus
from ..core.tasks import Task, TaskManager
from .accounts import Accounts
from .sessions_offline import OFFLINE_TOKEN
from .msa import AuthError, MicrosoftAuth, SignInExpired, TokenRejected, active_skin
from .tokenvault import TokenVault, VaultError

log = logging.getLogger(__name__)

MARGIN = 3600  # seconds of life a Minecraft token must have left to be used: a game can run for hours on it
UNREACHABLE = (NetworkError, NotConfiguredError, AuthError, VaultError)  # the last answer stands; see owner_launch
NEEDS_OWNER = "Sign in with a Microsoft account that owns Minecraft: Java Edition to use Horizon."
DOES_NOT_OWN = "This account does not own Minecraft: Java Edition."


class OwnerRequired(VortexError):
    code = "owner_required"


class OwnerPass(NamedTuple):
    """The gate's answer for one launch. `session` belongs to the selected account only; `offline` says why it has none."""
    owner: dict | None = None
    session: dict | None = None
    offline: str = ""


class Sessions:
    def __init__(self, accounts: Accounts, auth: MicrosoftAuth, vault: TokenVault, tasks: TaskManager, bus: EventBus, audit=None):
        self.accounts, self.auth, self.vault, self._tasks, self._bus, self._audit = accounts, auth, vault, tasks, bus, audit
        self._lock = threading.RLock()
        self._login: dict | None = None

    # --- what the UI sees ---
    def view(self) -> dict:
        return {**self.accounts.list(), "token_store": self.vault.kind, "token_unsaved": self.vault.unsaved}

    def publish(self) -> dict:
        view = self.view()
        self._bus.emit("accounts", view)
        return view

    def _record(self, action: str, account: dict) -> None:
        if self._audit is not None:
            self._audit.record(action, label=account.get("name", ""))   # names only, never a token

    def remove(self, account_id: str) -> dict:
        account = self.accounts.get(account_id)
        if account["type"] == "microsoft":
            self.vault.delete(account_id) # first: if the keychain refuses, the account stays listed and can be retried
            self._record("sign_out", account)
        self.accounts.remove(account_id)
        return self.publish()

    def sign_out(self, account_id: str) -> dict:
        """Forgets the tokens and keeps the row, which then asks for a new sign-in. Microsoft's own consent stays: see docs."""
        account = self.accounts.get(account_id)
        if account["type"] != "microsoft":
            raise VortexError("Only Microsoft accounts sign out")
        self.vault.delete(account_id)
        self.accounts.update(account_id, {"needs_login": True, "owner": False})
        self._record("sign_out", account)
        return self.publish()

    # --- signing in ---
    def start_login(self, target: str | None = None) -> dict:
        """target: the account a 'Sign in again' is for. Another account's sign-in is then refused and nothing changes."""
        if not microsoft_login_enabled():
            raise NotConfiguredError("Microsoft sign-in is not switched on in this version")
        expected = self.accounts.get(target) if target else None
        device = self.auth.device_code()
        with self._lock:
            if self._login:
                self._cancel_login(self._login["task_id"])
            task = self._tasks.start("Microsoft sign-in", lambda t: self._run_login(t, device, expected))
            self._login = {"task_id": task.id, "user_code": device["user_code"],
                           "verification_uri": device["verification_uri"], "expires_in": device["expires_in"]}
            return dict(self._login)

    def _cancel_login(self, task_id: str) -> None:
        try:
            self._tasks.cancel(task_id)
        except VortexError:
            pass

    def login_page(self) -> str:
        if not self._login:
            raise VortexError("Start signing in first")
        return self._login["verification_uri"]

    def _signed_in(self, tokens: dict, task: Task, expected: dict | None) -> dict:
        task.update(0.4, "Signing in to Xbox Live")
        minecraft = self.auth.minecraft_login(tokens["access_token"])
        task.check_cancelled()
        task.update(0.8, "Reading the Minecraft profile")
        owner = self.auth.owns_game(minecraft["token"])
        profile = self.auth.profile(minecraft["token"])
        if profile is None:
            if owner:
                raise AuthError("This account has no Minecraft profile yet. Choose a player name at minecraft.net, then sign in again.", "no_profile")
            raise AuthError("This Microsoft account does not own Minecraft: Java Edition.", "no_license")
        if expected and profile["id"] != expected["uuid"]:
            raise AuthError(f"That is a different account. Sign in as {expected['name']}, or add it as a new account.", "other_account")
        account = self.accounts.save_microsoft({"name": profile["name"], "uuid": profile["id"], "owner": owner, "needs_login": False,
                                                **active_skin(profile)}, activate=expected is None)
        self.vault.put(account["id"], {"refresh_token": tokens.get("refresh_token", ""), **minecraft, "owns": owner})
        self._record("sign_in", account)
        self.publish()
        return account

    def _run_login(self, task: Task, device: dict, expected: dict | None = None) -> None:
        report = lambda state, message="", **more: self._bus.emit("login", {"task_id": task.id, "state": state, "message": message, **more})
        try:
            task.update(None, "Waiting for you to finish in the browser")
            tokens = self.auth.poll(device, task, lambda: report("retrying"))
            account = self._signed_in(tokens, task, expected)
            report("done", account["name"], owner=account["owner"])
        except TaskCancelled:
            report("cancelled")
            raise
        except VortexError as e:
            report("error", e.message, kind=error_kind(e))
            raise
        except Exception:
            report("error", "Something went wrong while signing in. Try again.", kind="refused")
            raise

    # --- tokens ---
    def fresh(self, account_id: str, force: bool = False) -> dict:
        """The account's secrets with a usable Minecraft token, renewing it when due."""
        with self._lock:
            secrets = self.vault.get(account_id)   # VaultError passes through: locked is not signed out
            if not secrets or not secrets.get("refresh_token"):
                self._expired(account_id)
                raise SignInExpired("Sign in to this Microsoft account again on the Accounts page.")
            if not force and secrets.get("token") and float(secrets.get("expires_at") or 0) > time.time() + MARGIN:
                return secrets
            try:
                tokens = self.auth.refresh(secrets["refresh_token"])
            except SignInExpired:
                self._expired(account_id)
                raise
            # Microsoft may rotate the refresh token: keep the new one before anything else can fail.
            secrets["refresh_token"] = tokens.get("refresh_token") or secrets["refresh_token"]
            self.vault.put(account_id, secrets)
            minecraft = self.auth.minecraft_login(tokens["access_token"])
            secrets.update(minecraft)
            self.vault.put(account_id, secrets)
            return secrets

    def renew_due(self) -> None:
        """Quietly, after start: tokens that are due. Fresh ones are left alone. An outage changes nothing; a revoked sign-in shows."""
        for account in self._microsoft_accounts():
            try:
                self.fresh(account["id"])
            except (*UNREACHABLE, SignInExpired) as e:
                log.info("Renewing %s: %s", account["name"], type(e).__name__)

    def _expired(self, account_id: str) -> None:
        self.accounts.update(account_id, {"needs_login": True})
        self.publish()

    def _ask(self, account: dict, secrets: dict) -> tuple[bool, dict | None]:
        owns = self.auth.owns_game(secrets["token"])
        return owns, self.auth.profile(secrets["token"]) if owns else None

    def _check(self, account: dict) -> tuple[bool, dict]:
        """Asks the services now. (owns, secrets). A token they stopped accepting is renewed once."""
        secrets = self.fresh(account["id"])
        try:
            owns, profile = self._ask(account, secrets)
        except TokenRejected:
            secrets = self.fresh(account["id"], force=True)
            owns, profile = self._ask(account, secrets)
        if profile is None:
            owns = False           # owns the game but no profile, or does not own it: neither can play
        elif profile["id"] != account["uuid"]:
            self._expired(account["id"])
            raise AuthError(f"The sign-in for {account['name']} now belongs to another profile. Sign in again.", "other_account")
        fields = {"owner": owns, **({"name": profile["name"], **active_skin(profile)} if profile else {})}
        if owns != secrets.get("owns"):
            secrets = {**secrets, "owns": owns}
            self.vault.put(account["id"], secrets)
        if any(account.get(k) != v for k, v in fields.items()):
            self.accounts.update(account["id"], fields)
            account.update(fields)
            self.publish()
        return owns, secrets

    # --- launching ---
    def game_auth(self, account: dict) -> dict:
        """What a game command line needs. Never fails for lack of a network: the game then starts unauthenticated."""
        if account["type"] != "microsoft":
            return {**account, "token": OFFLINE_TOKEN, "xuid": "0", "user_type": "legacy", "online": False}
        try:
            secrets = self.fresh(account["id"])
        except (*UNREACHABLE, SignInExpired) as e:
            if isinstance(e, SignInExpired) and owner_gate_enabled():
                raise
            log.warning("Could not renew %s: %s", account["name"], type(e).__name__)
            return {**account, "token": OFFLINE_TOKEN, "xuid": "0", "user_type": "msa", "online": False}
        return {**account, "token": secrets["token"], "xuid": secrets.get("xuid") or "0", "user_type": "msa", "online": True}

    def _microsoft_accounts(self, first: str | None = None) -> list[dict]:
        data = self.accounts.list()
        found = [a for a in data["accounts"] if a["type"] == "microsoft"]
        return sorted(found, key=lambda a: a["id"] != (first or data["active"]))

    def _last_answer(self, account: dict) -> bool:
        try:
            return bool((self.vault.get(account["id"]) or {}).get("owns"))
        except VaultError:
            return False

    def has_owner(self) -> bool:
        """The last answers only, no network. They live with the tokens so accounts.json alone can't say yes."""
        return any(self._last_answer(a) for a in self._microsoft_accounts())

    def horizon_open(self) -> bool:
        return not (microsoft_login_enabled() and owner_gate_enabled()) or self.has_owner()

    def require_owner(self) -> None:
        if not self.horizon_open():
            raise OwnerRequired(NEEDS_OWNER)

    def owner_launch(self, selected: str | None = None) -> OwnerPass:
        """Horizon's owner gate: asks again for each account, the selected one first, until one owns the game.

        Without a network or a renewable sign-in the last answer stands, so being offline never blocks a player who
        passed before; the game then starts without a session. A fresh "doesn't own" blocks at once. An account that
        is not the selected one never lends its session: the selected name plays offline behind it. With
        `owner_gate_enabled` off nothing is refused: this only finds the selected account's session, if it has one.
        """
        if not microsoft_login_enabled():
            return OwnerPass()
        selected = selected or self.accounts.list()["active"]
        owner, session, offline = None, None, ""
        for account in self._microsoft_accounts(selected):
            plays = account["id"] == selected
            try:
                owns, secrets = self._check(account)
                said = "" if owns else DOES_NOT_OWN
            except (*UNREACHABLE, SignInExpired) as e:
                log.info("Owner check for %s: %s", account["name"], type(e).__name__)
                owns, secrets, said = self._last_answer(account), None, e.message
            if plays:
                offline = said
                if owns and secrets:
                    session = {"name": account["name"], "uuid": account["uuid"], "access_token": secrets["token"],
                               "user_type": "msa", "xuid": secrets.get("xuid") or ""}
            if owns:
                owner = account
                break
        if owner is None and owner_gate_enabled():
            raise OwnerRequired(NEEDS_OWNER)
        return OwnerPass(owner, session, offline)


def error_kind(e: VortexError) -> str:
    """Which designed error state the sign-in dialog shows."""
    if isinstance(e, RateLimited):
        return "rate_limited"
    if isinstance(e, NetworkError):
        return "offline"
    if isinstance(e, NotConfiguredError):
        return "not_configured"
    if isinstance(e, VaultError):
        return "keychain"
    return str(e.details.get("kind") or "refused")
