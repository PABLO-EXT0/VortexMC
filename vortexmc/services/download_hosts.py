"""Where downloads may come from. Used to re-check every URL read back from the download queue before resuming:
the queue database is on disk, so it is not trusted. Live downloads are checked by the feature that started them."""
from __future__ import annotations

from ..core.security import host_in

# Mojang and Minecraft assets, Modrinth, CurseForge, Adoptium (its builds are GitHub release assets), the loaders'
# own sites, GitHub for launcher updates and Horizon releases, and the host modpack formats list as allowed.
ALLOWED_HOSTS = ("mojang.com", "minecraft.net", "modrinth.com", "forgecdn.net", "curseforge.com", "adoptium.net",
                 "github.com", "githubusercontent.com", "fabricmc.net", "quiltmc.org", "minecraftforge.net",
                 "neoforged.net", "gitlab.com", "playhorizon.dev")


def url_allowed(url: object) -> bool:
    return host_in(url, ALLOWED_HOSTS)
