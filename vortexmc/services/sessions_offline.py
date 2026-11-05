"""Accounts without Microsoft: what the app uses while Microsoft sign-in is switched off (until M21).

Imports nothing from the Microsoft code (msa, tokenvault, keyring, skins), makes no network call and
touches no token store. `GameServices` picks this or `Sessions` once, at startup, from the one flag in
`core.config.microsoft_login_enabled`.
"""
from __future__ import annotations

from typing import NamedTuple

from ..core.errors import NotConfiguredError
from ..core.events import EventBus
from .accounts import Accounts

OFFLINE_TOKEN = "0"
COMING_LATER = "Microsoft sign-in is coming in a later update."


class NoGate(NamedTuple):
    """Same shape as sessions.OwnerPass, which this module must not import."""
    owner: None = None
    session: None = None
    offline: str = ""


class OfflineSessions:
    def __init__(self, accounts: Accounts, bus: EventBus):
        self.accounts, self._bus = accounts, bus

    def view(self) -> dict:
        return {**self.accounts.list(), "token_store": "none"}

    def publish(self) -> dict:
        view = self.view()
        self._bus.emit("accounts", view)
        return view

    def remove(self, account_id: str) -> dict:
        self.accounts.remove(account_id)
        return self.publish()

    def start_login(self, target: str | None = None) -> dict:
        raise NotConfiguredError(COMING_LATER)

    def login_page(self) -> str:
        raise NotConfiguredError(COMING_LATER)

    def sign_out(self, account_id: str) -> dict:
        raise NotConfiguredError(COMING_LATER)

    def game_auth(self, account: dict) -> dict:
        return {**account, "token": OFFLINE_TOKEN, "xuid": "0", "user_type": "legacy", "online": False}

    def has_owner(self) -> bool:
        return False

    def horizon_open(self) -> bool:
        return True

    def require_owner(self) -> None:
        return None

    def owner_launch(self, selected: str | None = None) -> NoGate:
        return NoGate()

    def renew_due(self) -> None:
        return None


class OfflineSkins:
    """Skins need a Microsoft account, so every call says so instead of reaching for the network."""

    def _no(self, *_a, **_k):
        raise NotConfiguredError(COMING_LATER)

    head = profile = upload = set_variant = reset = set_cape = _no
