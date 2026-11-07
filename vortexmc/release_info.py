"""Release identity, filled in by the maintainer before shipping (never secrets: both values are public).

UPDATE_REPO        "owner/name" of the GitHub repository whose Releases carry update.json and its signature.
UPDATE_PUBLIC_KEY  base64 of the 32-byte Ed25519 public key that signs update.json (packaging/make_update.py keygen).

MS_CLIENT_ID       the Azure app's Application (client) ID. A public client ID, not a secret; it is how a shipped build, which
                   has no environment or .env of its own, knows its app. VORTEX_MS_CLIENT_ID and config.local.json override it.
MS_REDIRECT_URI    the redirect URI registered on that app, and MS_SCOPE the scope string ("XboxLive.signin offline_access").
                   Sign-in needs all three; none has a default. The same overrides apply.

UPDATE_REPO also names the project in the User-Agent, which Modrinth's API terms require to identify the application.
While either is empty the updater says "not configured" and never installs anything. In a development checkout
(not a frozen build) VORTEX_UPDATE_REPO and VORTEX_UPDATE_KEY override these for testing; a shipped build ignores them.
"""
UPDATE_REPO = "PABLO-EXT0/VortexMC-releases"
UPDATE_PUBLIC_KEY = "iTd8FgCbEXimze0Az/HGM6ZB/H3vlogAz6/GUTAfuvo="
MS_CLIENT_ID = "00000000402b5328"
MS_REDIRECT_URI = "https://login.live.com/oauth20_desktop.srf"
MS_SCOPE = "service::user.auth.xboxlive.com::MBI_SSL offline_access"
DISCORD_CLIENT_ID = "1567595329434427412"
# The CurseForge key is not public, so it is not in the repository. packaging/build.py writes it into
# vortexmc/_build_keys.py (gitignored) from VORTEX_CF_API_KEY for the build only, then deletes the file. A development
# checkout reads VORTEX_CF_API_KEY, .env or config.local.json instead (core/secrets.py).
try:
    from ._build_keys import CURSEFORGE_API_KEY
except ImportError:
    CURSEFORGE_API_KEY = ""


def project_url() -> str:
    """The public home of the project: Modrinth, CurseForge and Mojang see it in the User-Agent."""
    return f"https://github.com/{UPDATE_REPO}" if UPDATE_REPO else ""
