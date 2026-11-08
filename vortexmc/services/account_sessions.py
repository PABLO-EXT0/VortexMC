"""The one sessions object the rest of the app talks to: Microsoft (or its offline stand-in) plus Ely.by.

Anything it does not handle itself goes to the base unchanged (Microsoft sign-in, the Horizon owner gate, `vault`,
`accounts`, ...), so the base stays exactly what it was. Calls that name an account are sent by that account's type.
"""
from __future__ import annotations

from ..core.events import EventBus
from .ely_sessions import ElySessions, KIND


class AccountSessions:
    def __init__(self, base, ely: ElySessions, bus: EventBus):
        self.base, self.ely, self._bus = base, ely, bus
        ely._publish = self.publish        # Ely.by changes go out through the same view as everything else

    def __getattr__(self, name):
        if name in ("base", "ely", "_bus"):   # not set yet (or being copied): never look them up on the base
            raise AttributeError(name)
        return getattr(self.base, name)

    def __setattr__(self, name, value):
        # Anything but the wrapper's own parts is the base's to keep: `sessions.vault = ...` has always meant the Microsoft vault.
        if name in ("base", "ely", "_bus"):
            object.__setattr__(self, name, value)
        else:
            setattr(self.base, name, value)

    @property
    def vault(self):
        """The keychain vault in use: Microsoft's, or Ely.by's own when Microsoft is off and an Ely.by account exists."""
        shared = getattr(self.base, "vault", None)
        if shared is not None:
            return shared
        if self.ely.accounts_of_kind():
            return self.ely.vault
        raise AttributeError("vault")

    def _is_ely(self, account_id: str) -> bool:
        return self.base.accounts.get(account_id)["type"] == KIND

    def view(self) -> dict:
        view = self.base.view()
        if view.get("token_store") == "none" and self.ely.accounts_of_kind():   # Microsoft is off: Ely.by's vault is the one in use
            vault = self.ely.vault
            return {**view, "token_store": vault.kind, "token_unsaved": vault.unsaved}
        return view

    def publish(self) -> dict:
        view = self.view()
        self._bus.emit("accounts", view)
        return view

    def remove(self, account_id: str) -> dict:
        return self.ely.remove(account_id) if self._is_ely(account_id) else self.base.remove(account_id)

    def sign_out(self, account_id: str) -> dict:
        return self.ely.sign_out(account_id) if self._is_ely(account_id) else self.base.sign_out(account_id)

    def game_auth(self, account: dict) -> dict:
        return self.ely.game_auth(account) if account["type"] == KIND else self.base.game_auth(account)

    def renew_due(self) -> None:
        self.base.renew_due()
        self.ely.renew_due()
