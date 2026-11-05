import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))
sys.path.insert(0, str(ROOT / "tests"))

from vortexmc.core.context import AppContext  # noqa: E402


@pytest.fixture(autouse=True)
def clean_env(monkeypatch):
    for var in ("VORTEXMC_HOME", "VORTEX_MS_CLIENT_ID", "VORTEX_MS_REDIRECT_URI", "VORTEX_MS_SCOPE", "VORTEX_CF_API_KEY", "VORTEX_DISCORD_CLIENT_ID"):
        monkeypatch.delenv(var, raising=False)
    monkeypatch.delenv("VORTEX_OWNER_GATE", raising=False)
    monkeypatch.setenv("VORTEX_MS_LOGIN", "0")    # most tests are about offline profiles; sign-in tests turn it on
    monkeypatch.setenv("NO_PROXY", "127.0.0.1,localhost")
    monkeypatch.setenv("VORTEXMC_TOKEN_STORE", "memory")  # tests never touch the real keychain


@pytest.fixture
def ctx(tmp_path):
    return AppContext.create(tmp_path / "home")


@pytest.fixture
def server():
    from fakeserver import FakeServer
    s = FakeServer()
    yield s
    s.stop()


@pytest.fixture(autouse=True)
def _local_fixture_server(monkeypatch):
    """Fixtures are served by a fake server on 127.0.0.1; the real launcher only ever talks HTTPS to trusted sites."""
    monkeypatch.setattr("vortexmc.services.download_hosts.ALLOW_LOOPBACK_FOR_TESTS", True)
