"""authlib-injector: the Java agent that points the game at Ely.by, so its skins and servers work in game.

It is not bundled. The jar is fetched from the project's GitHub release the first time an Ely.by account launches a Java
game, and checked against a pinned SHA-256 every time (the same bytes came from the project's own download mirror, so
the pin does not depend on one host). To move to a newer release, change the four constants together.
Licence: AGPL-3.0, as a separate program the game loads; see THIRD_PARTY_LICENSES/README.md.
"""
from __future__ import annotations

from pathlib import Path

from ..core.errors import ValidationError
from ..core.tasks import Task
from .downloader import Downloader, Item

VERSION = "1.2.8"
URL = f"https://github.com/yushijinhun/authlib-injector/releases/download/v{VERSION}/authlib-injector-{VERSION}.jar"
SHA256 = "9c7f4343e6c82034958ffb48c14a2cb0c85928be7283103ce17da00c6d5a7b10"
SIZE = 349681
API_ROOT = "ely.by"       # Ely.by's documented value: the agent finds the API through the site's own header


class AuthlibInjector:
    def __init__(self, folder: Path, downloader: Downloader):
        self.folder, self.dl = folder, downloader

    def ensure(self, task: Task | None = None, span: tuple[float, float] = (0.0, 1.0)) -> Path:
        jar = self.folder / f"authlib-injector-{VERSION}.jar"
        self.dl.run([Item(URL, jar, SIZE, sha256=SHA256)], task, label="Ely.by sign-in support", span=span, thorough=True)
        return jar

    @staticmethod
    def agent_arg(jar: Path, root: str = API_ROOT) -> str:
        """The JVM option. The JVM splits it at the first '=', so a folder with one in its name cannot be used."""
        if "=" in str(jar):
            raise ValidationError("VortexMC's data folder has an '=' in its path, which Ely.by sign-in cannot use. Move the data folder in Settings.")
        return f"-javaagent:{jar}={root}"
