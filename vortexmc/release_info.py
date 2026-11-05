"""Release identity, filled in by the maintainer before shipping (never secrets: both values are public).

UPDATE_REPO        "owner/name" of the GitHub repository whose Releases carry update.json and its signature.
UPDATE_PUBLIC_KEY  base64 of the 32-byte Ed25519 public key that signs update.json (packaging/make_update.py keygen).

UPDATE_REPO also names the project in the User-Agent, which Modrinth's API terms require to identify the application.
While either is empty the updater says "not configured" and never installs anything. In a development checkout
(not a frozen build) VORTEX_UPDATE_REPO and VORTEX_UPDATE_KEY override these for testing; a shipped build ignores them.
"""
UPDATE_REPO = ""
UPDATE_PUBLIC_KEY = ""


def project_url() -> str:
    """The public home of the project: Modrinth, CurseForge and Mojang see it in the User-Agent."""
    return f"https://github.com/{UPDATE_REPO}" if UPDATE_REPO else ""
