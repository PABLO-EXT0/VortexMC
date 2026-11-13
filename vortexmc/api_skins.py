"""Bridge methods for the skins and capes page: the online catalogs and the player's saved skins. Mixed into Api.
Applying a skin is upload_skin (any account type); nothing here needs a sign-in."""
from __future__ import annotations

from .api_util import bridge, require_str
from .core.errors import ValidationError
from .services.game import GameServices

_SOURCES = ("laby", "critical")


class SkinsApi:
    _game: GameServices = None  # provided by Api

    @bridge
    def skin_catalog(self, source, offset=0, search="", order="most_used", model="all"):
        """One page of a catalog: source 'laby' or 'critical'. Skins carry a url for skin_texture."""
        cat = self._game.skin_catalog
        if source not in _SOURCES:
            raise ValidationError("source must be laby or critical")
        search = require_str(search, "search", max_len=80, allow_empty=True)
        offset = offset if isinstance(offset, int) and not isinstance(offset, bool) else 0
        if source == "critical":
            return cat.critical(offset, search)
        return cat.laby(offset, require_str(order, "order", max_len=24), search, require_str(model, "model", max_len=8))

    @bridge
    def skin_capes(self):
        return self._game.skin_catalog.capes()

    @bridge
    def skin_texture(self, url, kind="skin"):
        """A catalog picture (skin or cape) as base64 PNG."""
        return self._game.skin_catalog.texture(require_str(url, "url", max_len=500), require_str(kind, "kind", max_len=8))

    @bridge
    def list_saved_skins(self):
        return self._game.saved_skins.list()

    @bridge
    def save_skin(self, name, data, variant="classic"):
        return self._game.saved_skins.save(require_str(name, "name", max_len=80), require_str(data, "data", max_len=2 ** 22),
                                           require_str(variant, "variant", max_len=16))

    @bridge
    def delete_saved_skin(self, skin_id):
        self._game.saved_skins.delete(require_str(skin_id, "skin_id", max_len=32))
        return True

    @bridge
    def set_offline_cape(self, account_id, cape_id=None):
        """Wear a catalog cape (None takes it off) with an offline profile: every instance type draws it. Returns the skin profile."""
        account_id = require_str(account_id, "account_id", max_len=64)
        png = None if cape_id is None else self._game.skin_catalog.cape_png(require_str(cape_id, "cape_id", max_len=64))
        self._game.skins.local.set_cape_png(account_id, cape_id, png)
        return self._game.skins.profile(account_id)
