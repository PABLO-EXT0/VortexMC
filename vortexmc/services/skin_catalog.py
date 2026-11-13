"""Online skin and cape catalogs: LabyMod's (laby.net) and the Critical skin catalog (a GitHub repository), ported from Crit
Launcher (MIT). Read-only browsing; applying a skin is the existing upload_skin.

Every address is built here from a fixed base plus a hash or a name, and a texture is fetched only from a base listed in
`bases`, so nothing the page sends can name another host. Answers are cached (apicache); a stale copy stands in when offline.
"""
from __future__ import annotations

import base64
import re
import urllib.parse
from typing import Any, Callable

from ..core.errors import NetworkError, ValidationError
from .apicache import ApiCache
from .local_skins import check_png_skin
from .net import fetch_bytes, fetch_json

REPO = "snigglaberry/critical-skin-api"
BASES = {"laby": "https://laby.net/api/v3", "laby_texture": "https://texture.laby.net", "github": "https://api.github.com",
         "raw": "https://raw.githubusercontent.com", "mojang": "https://textures.minecraft.net/texture"}
ORDERS = ("most_used", "latest", "trending_24h", "trending_7d", "trending_30d")
PAGE = 40                       # laby.net's page size for tag and search feeds
SCAN = 20                       # feed pages read while filtering by tag or arms
LIST_TTL, TEXTURE_TTL, MAX_PNG = 900, 7 * 86400, 200_001
HASH = re.compile(r"^[0-9a-f]{16,64}$")
CAPES = (   # Mojang's public cape textures (id, name, texture hash), from Crit Launcher (MIT)
    ('minecon2011', 'MINECON 2011', '953cac8b779fe41383e675ee2b86071a71658f2180f56fbce8aa315ea70e2ed6'),
    ('minecon2012', 'MINECON 2012', 'a2e8d97ec79100e90a75d369d1b3ba81273c4f82bc1b737e934eed4a854be1b6'),
    ('minecon2013', 'MINECON 2013', '153b1a0dfcbae953cdeb6f2c2bf6bf79943239b1372780da44bcbb29273131da'),
    ('minecon2015', 'MINECON 2015', 'b0cc08840700447322d953a02b965f1d65a13a603bf64b17c803c21446fe1635'),
    ('minecon2016', 'MINECON 2016', 'e7dfea16dc83c97df01a12fabbd1216359c0cd0ea42f9999b6e97c584963e980'),
    ('mojang', 'Mojang', '5786fe99be377dfb6858859f926c4dbc995751e91cee373468c5fbf4865e7151'),
    ('mojang-classic', 'Mojang (Classic)', '8f120319222a9f4a104e2f5cb97b2cda93199a2ee9e1585cb8d09d6f687cb761'),
    ('mojang-studios', 'Mojang Studios', '9e507afc56359978a3eb3e32367042b853cddd0995d17d0da995662913fb00f7'),
    ('migrator', 'Migrator', '2340c0e03dd24a11b15a8b33c2a7e9e32abb2051b2481d0ba7defd635ca7a933'),
    ('vanilla', 'Vanilla', 'f9a76537647989f9a0b6d001e320dac591c359e9e61a31f4ce11c88f207f0ad4'),
    ('cherry-blossom', 'Cherry Blossom', 'afd553b39358a24edfe3b8a9a939fa5fa4faa4d9a9c3d6af8eafb377fa05c2bb'),
    ('turtle', 'Turtle', '5048ea61566353397247d2b7d946034de926b997d5e66c86483dfb1e031aee95'),
    ('common', 'Common', '5ec930cdd2629c8771655c60eebeb867b4b6559b0e6d3bc71c40c96347fa03f0'),
    ('birthday', 'Birthday', '2056f2eebd759cce93460907186ef44e9192954ae12b227d817eb4b55627a7fc'),
    ('copper', 'Copper', '5e6f3193e74cd16cdd6637d9bae5484e3a37ff2a14c2d157c659a07810b1bdca'),
    ('hero', 'Hero', 'bb384a1079b9a6f2811520c7991b6e8150d02e5a96457e44509e30822f72f38e'),
    ('home', 'Home', '1de21419009db483900da6298a1e6cbf9f1bc1523a0dcdc16263fab150693edd'),
    ('realms-mapmaker', 'Realms MapMaker', '17912790ff164b93196f08ba71d0e62129304776d0f347334f8a6eae509f8a56'),
    ('mojira-moderator', 'Mojira Moderator', 'ae677f7d98ac70a533713518416df4452fe5700365c09cf45d0d156ea9396551'),
    ('translator', 'Translator', '1bf91499701404e21bd46b0191d63239a4ef76ebde88d27e4d430ac211df681e'),
    ('translator-chinese', 'Chinese Translator', '2262fb1d24912209490586ecae98aca8500df3eff91f2a07da37ee524e7e3cb6'),
    ('millionth-customer', 'Millionth Customer', '70efffaf86fe5bc089608d3cb297d3e276b9eb7a8f9f2fe6659c23a2d8b18edf'),
    ('menace', 'Menace', 'dbc21e222528e30dc88445314f7be6ff12d3aeebc3c192054fba7e3b3f8c77b1'),
    ('prismarine', 'Prismarine', 'd8f8d13a1adf9636a16c31d47f3ecc9bb8d8533108aa5ad2a01b13b1a0c55eac'),
    ('pan', 'Pan', '28de4a81688ad18b49e735a273e086c18f1e3966956123ccb574034c06f5d336'),
    ('cobalt', 'Cobalt', 'ca35c56efe71ed290385f4ab5346a1826b546a54d519e6a3ff01efa01acce81'),
    ('yearn', 'Yearn', '308b32a9e303155a0b4262f9e5483ad4a22e3412e84fe8385a0bdd73dc41fa89'),
    ('15th-anniversary', '15th Anniversary', 'cd9d82ab17fd92022dbd4a86cde4c382a7540e117fae7b9a2853658505a80625'),
    ('mcc-15th-year', 'MCC 15th Year', '56c35628fe1c4d59dd52561a3d03bfa4e1a76d397c8b9c476c2f77cb6aebb1df'),
    ('founders', "Founder's", '99aba02ef05ec6aa4d42db8ee43796d6cd50e4b2954ab29f0caeb85f96bf52a1'),
    ('purple-heart', 'Purple Heart', 'cb40a92e32b57fd732a00fc325e7afb00a7ca74936ad50d8e860152e482cfbde'),
    ('zombie-horse', 'Zombie Horse', 'a3f6e4f14801f3ea55e3d95b9b4ef3b5e8802d947f669de93d6ec4b9354a436b'),
    ('scrolls-champion', 'Scrolls Champion', '3efadf6510961830f9fcc077f19b4daf286d502b5f5aafbd807c7bbffcaca245'),
)


class SkinCatalog:
    def __init__(self, cache: ApiCache, bases: dict[str, str] | None = None):
        self.cache, self.bases = cache, {**BASES, **(bases or {})}

    def _cached(self, key: str, ttl: float, load: Callable[[], Any]) -> Any:
        hit = self.cache.get(key, ttl)
        if hit and hit[1]:
            return hit[0]
        try:
            value = load()
        except NetworkError:
            if hit:
                return hit[0]       # offline: the stale copy
            raise
        self.cache.put(key, value)
        return value

    def _json(self, url: str) -> Any:
        return fetch_json(url)[0]

    # --- LabyMod ---
    def laby(self, offset: int = 0, order: str = "most_used", search: str = "", model: str = "all", size: int = 10) -> dict:
        order = order if order in ORDERS else "most_used"
        model = model if model in ("all", "slim", "classic") else "all"
        offset, size = max(0, int(offset)), min(PAGE, max(1, int(size)))
        terms = [t.strip().casefold() for t in re.split(r"[,;]", search or "") if t.strip()]
        if len(terms) > 5:
            raise ValidationError("Search for up to five tags at a time.")
        found, more = self._cached(f"skins:laby:{order}:{model}:{size}:{offset}:{','.join(terms)}", LIST_TTL,
                                   lambda: self._laby_page(offset, size, order, terms, model))
        return {"skins": found, "has_more": more, "next_offset": offset + size}

    def _laby_tag(self, term: str) -> dict | None:
        api = self.bases["laby"]
        for page in range(SCAN):
            q = urllib.parse.urlencode({"offset": page * PAGE, "size": PAGE})
            tags = self._cached(f"skins:laby:tags:{page}", LIST_TTL, lambda q=q: self._json(f"{api}/tags?{q}"))
            if not isinstance(tags, list):
                raise NetworkError("laby.net sent an unexpected tag list")
            hits = [t for t in tags if isinstance(t, dict) and str(t.get("name") or "").casefold() == term and str(t.get("id") or "").isdigit()]
            if hits:
                return max(hits, key=lambda t: int(t.get("use_count") or 0))
            if len(tags) < PAGE:
                return None
        return None

    def _laby_page(self, offset: int, size: int, order: str, terms: list[str], model: str) -> tuple[list[dict], bool]:
        api = self.bases["laby"]
        tag = self._laby_tag(terms[0]) if len(terms) == 1 else None

        def keep(item: Any, check_tags: bool = True) -> bool:
            if not isinstance(item, dict):
                return False
            if check_tags and terms and not all(t in str(item.get("tags") or "").casefold() for t in terms):
                return False
            return model == "all" or (item.get("slim") is True) == (model == "slim")

        def feed(path: str, params: dict, rows: Callable[[Any], Any], tags: bool) -> tuple[list, bool]:
            got, at, done = [], 0, False
            for _ in range(SCAN):
                q = urllib.parse.urlencode({"size": PAGE, "offset": at, **params})
                data = rows(self._cached(f"skins:laby:feed:{path}:{order}:{at}", LIST_TTL, lambda q=q: self._json(f"{api}/{path}?{q}")))
                if not isinstance(data, list):
                    raise NetworkError("laby.net sent an unexpected answer")
                got += [i for i in data if keep(i, tags)]
                if len(got) > offset + size:
                    break
                if len(data) < PAGE:
                    done = True
                    break
                at += len(data)
            return got, len(got) > offset + size or (not done and len(got) >= offset + size)

        if tag:
            matches, more = feed(f"tag/{int(tag['id'])}", {}, lambda d: d, False)
        elif not terms and model == "all":
            q = urllib.parse.urlencode({"size": size, "offset": offset, "order": order})
            res = self._json(f"{api}/search/textures/skin?{q}")
            matches = res.get("results") if isinstance(res, dict) else None
            if not isinstance(matches, list):
                raise NetworkError("laby.net sent an unexpected answer")
            offset, more = 0, len(matches) >= size
        else:
            matches, more = feed("search/textures/skin", {"order": order}, lambda d: d.get("results") if isinstance(d, dict) else None, True)
        out, seen = [], set()
        for r in matches[offset:offset + size]:
            h = str(r.get("image_hash") or "").lower() if isinstance(r, dict) else ""
            if not HASH.match(h) or h in seen:
                continue
            seen.add(h)
            tags = str(tag.get("name") if tag else r.get("tags") or "")
            words = list(dict.fromkeys(tags.split()))[:3]
            out.append({"id": h, "name": " ".join(words) or "Skin", "tags": tags, "slim": r.get("slim") is True,
                        "uses": r["use_count"] if isinstance(r.get("use_count"), int) and r["use_count"] > 0 else 0,
                        "url": f"{self.bases['laby_texture']}/{h}.png"})
        return out, more

    # --- Critical catalog ---
    def critical(self, offset: int = 0, search: str = "", size: int = 20) -> dict:
        offset, size, q = max(0, int(offset)), min(100, max(1, int(size))), (search or "").strip().casefold()[:80]
        every = self._cached("skins:critical", LIST_TTL, self._critical_all)
        rows = [s for s in every if q in s["name"].casefold()] if q else every
        return {"skins": rows[offset:offset + size], "has_more": len(rows) > offset + size, "next_offset": offset + size, "total": len(rows)}

    def _critical_all(self) -> list[dict]:
        api, raw = self.bases["github"], self.bases["raw"]
        data = self._json(f"{api}/repos/{REPO}/git/trees/main?recursive=1")
        out = []
        for node in (data.get("tree") if isinstance(data, dict) else None) or []:
            parts = str(node.get("path") or "").split("/")
            if node.get("type") == "blob" and len(parts) == 3 and parts[0] == "skin" and parts[2].lower().endswith(".png"):
                out.append({"id": f"{parts[1]}/{parts[2]}", "name": parts[2][:-4], "tags": "", "slim": False, "uses": 0,
                            "url": f"{raw}/{REPO}/main/skin/{urllib.parse.quote(parts[1])}/{urllib.parse.quote(parts[2])}"})
        if not out:
            raise NetworkError("The skin catalog came back empty")
        out.sort(key=lambda s: s["name"].lower())
        return out

    # --- pictures ---
    def capes(self) -> list[dict]:
        return [{"id": i, "name": n, "url": f"{self.bases['mojang']}/{h}"} for i, n, h in CAPES]

    def cape_png(self, cape_id: str) -> bytes:
        """The picture of one catalog cape."""
        row = next((c for c in self.capes() if c["id"] == cape_id), None)
        if row is None:
            raise ValidationError("That cape is not in the catalog")
        return base64.b64decode(self.texture(row["url"], "cape"))

    def texture(self, url: str, kind: str = "skin") -> str:
        """A catalog skin (64x64 or 64x32) or cape as base64 PNG. Only addresses under the catalog bases."""
        bases = [f"{self.bases['laby_texture']}/", f"{self.bases['raw']}/{REPO}/main/skin/", f"{self.bases['mojang']}/"]
        if kind not in ("skin", "cape") or not any(isinstance(url, str) and url.startswith(b) for b in bases) or ".." in urllib.parse.unquote(url):
            raise ValidationError("That is not a catalog picture")

        def load() -> str:
            png = fetch_bytes(url, limit=MAX_PNG)
            if kind == "skin":
                return base64.b64encode(check_png_skin(base64.b64encode(png).decode())).decode()
            if not png.startswith(b"\x89PNG\r\n\x1a\n"):
                raise NetworkError("That is not a PNG picture")
            return base64.b64encode(png).decode()
        return self._cached(f"skins:png:{url}", TEXTURE_TTL, load)
