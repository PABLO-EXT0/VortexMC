"""Quick play: start the game straight into a world or onto a server (Minecraft 1.20 and newer).

The UI sends only {kind, folder | index}. The name or address comes from this instance's own saved worlds or
server list, never from the page, so a request cannot make the game connect anywhere the player has not saved.
"""
from __future__ import annotations

import json

from ..core.errors import ValidationError
from .server_ping import parse_address


def supported(meta: dict) -> bool:
    """The version's own launch description lists the quick play options when the game has them."""
    return "quickPlayPath" in json.dumps((meta or {}).get("arguments") or {})


class QuickPlay:
    def __init__(self, worlds, servers, home_servers=None):
        self.worlds, self.servers, self.home_servers = worlds, servers, home_servers

    def resolve(self, instance_id: str, request: dict) -> dict:
        kind = request.get("kind")
        if kind == "world":
            folder = request.get("folder")
            if not isinstance(folder, str) or folder not in {w["folder"] for w in self.worlds.list(instance_id)}:
                raise ValidationError("That world is no longer in this instance")
            return {"kind": "world", "singleplayer": folder}
        if kind == "server":
            index = request.get("index")
            rows = self.servers.list(instance_id)
            row = next((r for r in rows if r["index"] == index), None)
            if row is None:
                raise ValidationError("That server is no longer in this instance's list")
            host, port = parse_address(row["address"])
            return {"kind": "server", "multiplayer": f"[{host}]:{port}" if ":" in host else f"{host}:{port}"}
        if kind == "home_server" and self.home_servers is not None:
            sid = request.get("id")
            host, port = parse_address(self.home_servers.get(sid if isinstance(sid, str) else "")["address"])
            return {"kind": "server", "multiplayer": f"[{host}]:{port}" if ":" in host else f"{host}:{port}"}
        raise ValidationError("Quick play needs a world or a server")
