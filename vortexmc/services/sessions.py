"""Microsoft sessions: signing in, keeping tokens fresh, and who may play what."""
from __future__ import annotations

import logging
import os
import threading
import time

from ..core.errors import NetworkError, NotConfiguredError, TaskCancelled, VortexError
from ..core.events import EventBus
from ..core.tasks import Task, TaskManager
from .accounts import Accounts
from .msa import AuthError, MicrosoftAuth, SignInExpired, active_skin
from .tokenvault import TokenVault

log = logging.getLogger(__name__)

MARGIN = 300  # seconds of life a Minecraft token must have left to be used
OFFLINE_TOKEN = "0"
UNREACHABLE = (NetworkError, NotConfiguredError, AuthError)  # the last answer stands; see owner_launch


def microsoft_login_enabled() -> bool:
    """Off until M13: the code is built, but nothing asks for an account. Removing this switch is part of M13."""
    return os.environ.get("VORTEX_MICROSOFT_LOGIN") == "1"


class OwnerRequired(VortexError):
    code = "owner_required"


class Sessions:
    def __init__(self, accounts: Accounts, auth: MicrosoftAuth, vault: TokenVault, tasks: TaskManager, bus: EventBus):
        self.accounts, self.auth, self.vault, self._tasks, self._bus = accounts, auth, vault, tasks, bus
        self._lock = threading.RLock()
        self._login: dict | None = None

    # --- what the UI sees ---
    def view(self) -> dict:
        return {**self.accounts.list(), "token_store": self.vault.kind}

    def publish(self) -> dict:
        view = self.view()
        self._bus.emit("accounts", view)
        return view

    def remove(self, account_id: str) -> dict:
        self.accounts.remove(account_id)
        self.vault.delete(account_id)
        return self.publish()

    # --- signing in ---
    def start_login(self) -> dict:
        if not microsoft_login_enabled():
            raise NotConfiguredError("Microsoft sign-in is not switched on in this version")
        device = self.auth.device_code()
        with self._lock:
            if self._login:
                self._cancel_login(self._login["task_id"])
            task = self._tasks.start("Microsoft sign-in", lambda t: self._run_login(t, device))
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

    def _run_login(self, task: Task, device: dict) -> None:
        report = lambda state, message="": self._bus.emit("login", {"task_id": task.id, "state": state, "message": message})
        try:
            task.update(None, "Waiting for you to finish in the browser")
            tokens = self.auth.poll(device, task)
            task.update(0.4, "Signing in to Xbox Live")
            minecraft = self.auth.minecraft_login(tokens["access_token"])
            task.check_cancelled()
            task.update(0.8, "Reading the Minecraft profile")
            owner = self.auth.owns_game(minecraft["token"])
            profile = self.auth.profile(minecraft["token"])
            if profile is None:
                raise AuthError("This account has no Minecraft profile yet. Choose a player name at minecraft.net, then sign in again."
                                if owner else "This Microsoft account does not own Minecraft: Java Edition.")
            account = self.accounts.save_microsoft({
                "name": profile["name"], "uuid": profile["id"], "owner": owner, "needs_login": False, **active_skin(profile)})
            self.vault.put(account["id"], {"refresh_token": tokens.get("refresh_token", ""), **minecraft, "owns": owner})
            self.publish()
            report("done", account["name"])
        except TaskCancelled:
            report("cancelled")
            raise
        except VortexError as e:
            report("error", e.message)
            raise

    # --- tokens ---
    def fresh(self, account_id: str, force: bool = False) -> dict:
        """The account's secrets with a usable Minecraft token, renewing it when due."""
        with self._lock:
            secrets = self.vault.get(account_id)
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

    def _expired(self, account_id: str) -> None:
        self.accounts.update(account_id, {"needs_login": True})
        self.publish()

    def _ask_owner(self, account: dict, secrets: dict) -> bool:
        owns = self.auth.owns_game(secrets["token"])
        if owns != secrets.get("owns"):
            self.vault.put(account["id"], {**secrets, "owns": owns})
            self.accounts.update(account["id"], {"owner": owns})
            self.publish()
        return owns

    # --- launching ---
    def game_auth(self, account: dict) -> dict:
        """What a game command line needs. Never fails for lack of a network: the game then starts unauthenticated."""
        if account["type"] != "microsoft":
            return {**account, "token": OFFLINE_TOKEN, "xuid": "0", "user_type": "legacy", "online": False}
        try:
            secrets = self.fresh(account["id"])
        except UNREACHABLE as e:
            log.warning("Could not renew %s: %s", account["name"], e)
            return {**account, "token": OFFLINE_TOKEN, "xuid": "0", "user_type": "msa", "online": False}
        return {**account, "token": secrets["token"], "xuid": secrets.get("xuid") or "0", "user_type": "msa", "online": True}

    def _microsoft_accounts(self) -> list[dict]:
        data = self.accounts.list()
        found = [a for a in data["accounts"] if a["type"] == "microsoft"]
        return sorted(found, key=lambda a: a["id"] != data["active"])

    def has_owner(self) -> bool:
        """The last answers only, no network. They live with the tokens so accounts.json alone can't say yes."""
        return any((self.vault.get(a["id"]) or {}).get("owns") for a in self._microsoft_accounts())

    def horizon_open(self) -> bool:
        return not microsoft_login_enabled() or self.has_owner()

    def require_owner(self) -> None:
        if not self.horizon_open():
            raise OwnerRequired("Sign in with a Microsoft account that owns Minecraft: Java Edition to use Horizon.")

    def owner_launch(self) -> tuple[dict | None, dict | None]:
        """Horizon's owner gate: asks again for each account, the selected one first, until one owns the game.

        Returns the owner and its session JSON. Without a network or a renewable sign-in the last answer
        stands and the session is None, so being offline never blocks a player who passed before.
        A fresh "doesn't own" blocks at once.
        """
        if not microsoft_login_enabled():
            return None, None
        cached = None
        for account in self._microsoft_accounts():
            try:
                secrets = self.fresh(account["id"])
                if self._ask_owner(account, secrets):
                    return account, {"name": account["name"], "uuid": account["uuid"], "access_token": secrets["token"],
                                     "user_type": "msa", "xuid": secrets.get("xuid") or ""}
            except (*UNREACHABLE, SignInExpired) as e:
                log.info("Owner check for %s: %s", account["name"], e)
                if cached is None and (self.vault.get(account["id"]) or {}).get("owns"):
                    cached = account
        if cached is None:
            raise OwnerRequired("Sign in with a Microsoft account that owns Minecraft: Java Edition to use Horizon.")
        return cached, None
