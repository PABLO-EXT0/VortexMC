"""Bridge methods for accounts, Microsoft and Ely.by sign-in and skins. Mixed into Api."""
from __future__ import annotations

from .api_util import bridge, require_str
from .core.errors import VortexError
from .core.osutil import open_url
from .services.download_hosts import sign_in_page
from .services.game import GameServices

_id = lambda value: require_str(value, "account_id", max_len=64)


class AccountsApi:
    _game: GameServices = None  # provided by Api

    @bridge
    def list_accounts(self):
        return self._game.sessions.view()

    @bridge
    def add_offline_account(self, name):
        self._game.accounts.add_offline(require_str(name, "name", max_len=32).strip())
        return self._game.sessions.publish()

    @bridge
    def remove_account(self, account_id):
        view = self._game.sessions.remove(_id(account_id))
        self._game.skins.forget(account_id)
        return view

    @bridge
    def set_active_account(self, account_id):
        self._game.accounts.set_active(_id(account_id))
        return self._game.sessions.publish()

    @bridge
    def sign_out_account(self, account_id):
        return self._game.sessions.sign_out(_id(account_id))

    @bridge
    def start_microsoft_login(self, account_id=None):
        return self._game.sessions.start_login(None if account_id is None else _id(account_id))

    @bridge
    def sign_in_elyby(self, username, password, code=None, account_id=None):
        """Signs in to Ely.by with a username or email and the password (and the authenticator code when it asks).
        The password is used for this one call and not kept. account_id: the account a 'Sign in again' is for."""
        self._game.sessions.ely.sign_in(
            require_str(username, "username", max_len=254), require_str(password, "password", max_len=1024),
            code if isinstance(code, str) else None, None if account_id is None else _id(account_id))
        return self._game.sessions.publish()

    @bridge
    def open_microsoft_login(self):
        url = self._game.sessions.login_page()
        if not sign_in_page(url):
            raise VortexError(f"Open {url} in your browser")
        open_url(url)
        return True

    @bridge
    def get_account_skin(self, account_id):
        return self._game.skins.head(_id(account_id))

    @bridge
    def get_skin_profile(self, account_id):
        return self._game.skins.profile(_id(account_id))

    @bridge
    def upload_skin(self, account_id, data, variant):
        return self._game.skins.upload(_id(account_id), require_str(data, "data", max_len=2 ** 22),
                                       require_str(variant, "variant", max_len=16))

    @bridge
    def set_skin_variant(self, account_id, variant):
        return self._game.skins.set_variant(_id(account_id), require_str(variant, "variant", max_len=16))

    @bridge
    def reset_skin(self, account_id):
        return self._game.skins.reset(_id(account_id))

    @bridge
    def set_cape(self, account_id, cape_id=None):
        return self._game.skins.set_cape(_id(account_id), None if cape_id is None else require_str(cape_id, "cape_id", max_len=64))
