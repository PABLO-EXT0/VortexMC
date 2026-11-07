"""M16a backend: settings keys, boot query, quick play rules, home servers and start-up timings."""
import json

import pytest

from vortexmc.core.config import DEFAULTS
from vortexmc.core.errors import ValidationError
from vortexmc.main import boot_query
from vortexmc.services import quickplay, startup_log
from vortexmc.services.home_servers import MAX_SERVERS, HomeServers

NEW_KEYS = ("splash", "lite", "hero", "hero_skin", "sound", "sound_volume")
GONE = ("hero_particles", "hero_parallax", "hero_cycle", "hero_tint", "hero_accent_app")   # the animated panorama layers


def test_new_settings_exist_with_safe_defaults():
    ui = DEFAULTS["ui"]
    assert all(k in ui for k in NEW_KEYS)
    assert not any(k in ui for k in GONE)
    assert ui["sound"] is False and ui["lite"] is False   # sound off by default


def test_boot_query_splash_rules():
    assert "splash=1" in boot_query({}, splash=True)
    assert "splash=0" in boot_query({"splash": False})            # the player turned it off
    assert "splash=0" in boot_query({"lite": True})               # Lite never shows it
    assert "splash=0" in boot_query({}, splash=False)             # CLI and deep-link starts
    assert "lite=1" in boot_query({"lite": True})


def test_quick_play_needs_the_versions_own_support_flag():
    assert quickplay.supported({"arguments": {"game": [{"rules": [{"features": {"has_quick_plays_support": True}}], "value": ["--quickPlayPath", "${quickPlayPath}"]}]}})
    assert not quickplay.supported({"arguments": {"game": ["--username", "x"]}})
    assert not quickplay.supported({}) and not quickplay.supported(None)


class Worlds:
    def list(self, _id):
        return [{"folder": "World One"}]


class Servers:
    def list(self, _id):
        return [{"index": 0, "name": "Mine", "address": "play.example.test:25565"}]


def test_quick_play_resolves_only_saved_worlds_and_servers():
    qp = quickplay.QuickPlay(Worlds(), Servers())
    assert qp.resolve("i", {"kind": "world", "folder": "World One"})["singleplayer"] == "World One"
    for bad in ({"kind": "world", "folder": "../../evil"}, {"kind": "world"}, {"kind": "server", "index": 9}, {"kind": "nope"}, {}):
        with pytest.raises(ValidationError):
            qp.resolve("i", bad)
    assert qp.resolve("i", {"kind": "server", "index": 0})["kind"] == "server"


def test_home_servers_add_remove_limits_and_bad_files(tmp_path):
    hs = HomeServers(tmp_path / "home_servers.json")
    rows = hs.add("  My server ", "play.example.test")
    assert rows[0]["name"] == "My server" and HomeServers(tmp_path / "home_servers.json").list() == rows
    for name, addr in (("", "a.test"), ("x", ""), ("x", "bad host with spaces"), ("x", "a.test:99999")):
        with pytest.raises(ValidationError):
            hs.add(name, addr)
    with pytest.raises(ValidationError):
        hs.remove("nope")
    assert hs.remove(rows[0]["id"]) == []
    for i in range(MAX_SERVERS):
        hs.add(f"s{i}", f"h{i}.example.test")
    with pytest.raises(ValidationError):
        hs.add("one more", "z.example.test")
    (tmp_path / "home_servers.json").write_text("{not json", encoding="utf-8")
    assert hs.list() == []                                           # a broken file is an empty list, never a crash


def test_startup_timings_are_cleaned_and_capped(tmp_path):
    assert startup_log.clean({"first_paint": 80.26, "interactive": -5, "splash_ms": "x", "kind": "warm", "evil": 1, "splash": True}) == {"first_paint": 80.3, "kind": "warm", "splash": True}
    assert startup_log.clean("junk") == {} and startup_log.clean({"first_paint": True}) == {}
    path = tmp_path / "startup.json"
    for i in range(30):
        startup_log.record(path, {"first_paint": i})
    assert len(json.loads(path.read_text())) == startup_log.KEEP
    assert startup_log.record(path, {"nope": 1}) == {}
