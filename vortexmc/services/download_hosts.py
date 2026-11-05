"""Where the launcher may download from: every URL and every redirect hop is checked here, HTTPS only.

Features narrow this further (a mod only from the content CDNs, an update only from GitHub); this is the outer wall
that holds for all of them, and for URLs read back from the download queue, which is on disk and so not trusted.
"""
from __future__ import annotations

from urllib.parse import urlsplit, urlunsplit

from ..core.errors import NetworkError
from ..core.security import host_in

# Mojang and Minecraft assets, Modrinth, CurseForge, Adoptium (its builds are GitHub release assets), the loaders'
# own sites and Maven Central (old loader profiles list it), GitHub for launcher updates and Horizon releases, and the
# hosts the modpack format allows. Horizon's registry index lives on GitHub Pages; native mods need Rust's official archives.
ALLOWED_HOSTS = ("mojang.com", "minecraft.net", "minecraftservices.com", "modrinth.com", "forgecdn.net", "curseforge.com",
                 "adoptium.net", "github.com", "githubusercontent.com", "fabricmc.net", "quiltmc.org", "minecraftforge.net",
                 "neoforged.net", "maven.org", "maven.apache.org", "gitlab.com", "playhorizon.dev",
                 "horizon-rust.github.io", "static.rust-lang.org")
MAX_REDIRECTS = 5

# Set only by the test suite (tests/conftest.py), which serves fixtures from a local fake server. Code, not config:
# no setting, environment variable or file can reach it.
ALLOW_LOOPBACK_FOR_TESTS = False


def _loopback(url: object) -> bool:
    return ALLOW_LOOPBACK_FOR_TESTS and isinstance(url, str) and url.startswith(("http://127.0.0.1", "http://localhost"))


def url_allowed(url: object) -> bool:
    return host_in(url, ALLOWED_HOSTS) or _loopback(url)


def trusted_url(url: object) -> str:
    """The URL to fetch, or NetworkError. Old version files name allowed hosts over plain http: those move to https."""
    text = url if isinstance(url, str) else ""
    if text.startswith("http://") and not _loopback(text):
        try:
            text = urlunsplit(("https", *urlsplit(text)[1:]))
        except ValueError:
            text = ""
    if not url_allowed(text):
        try:
            host = urlsplit(text or str(url)).hostname or "an unknown site"
        except ValueError:
            host = "an unknown site"
        raise NetworkError(f"Refused a download from {host[:80]}: it is not on the list of trusted sites", details={"url": str(url)[:300]})
    return text
