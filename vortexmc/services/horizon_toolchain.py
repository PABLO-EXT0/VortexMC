"""The Rust toolchain native mods build with: VortexMC's own, never the player's.

Pins are Horizon's (launcher/src/rust_toolchain.rs, Rust 1.99.1): the official rustc, cargo and rust-std archives, each
checked by SHA-256 and unpacked under the data folder. No rustup, nothing on the system, nothing added to PATH. On
Windows the `windows-gnu` host links with MinGW-w64, so no Visual Studio is needed. Linkers on Linux and macOS are the
system's: they are checked first and the player is told the exact command. Nothing here ever runs sudo or asks for admin.
"""
from __future__ import annotations

import logging
import platform
import re
import shutil
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path

from ..core.errors import VortexError
from ..core.fsutil import write_bytes
from ..core.longpath import long_path
from ..core.proc import child_env
from ..core.security import safe_extract, safe_join
from ..core.tasks import SubTask, Task
from .downloader import Downloader, Item
from .gameproc import spawn_flags

log = logging.getLogger(__name__)

VERSION = "1.99.1"
DIST = "https://static.rust-lang.org/dist/2026-10-15"
COMPLETE = ".installed"
PROBE_TIMEOUT = 20
EXE = ".exe" if sys.platform == "win32" else ""
MINGW_URL = ("https://github.com/brechtsanders/winlibs_mingw/releases/download/16.2.0posix-23.1.3-14.0.0-msvcrt-r3/"
             "winlibs-x86_64-posix-seh-gcc-16.2.0-mingw-w64msvcrt-14.0.0-r3.zip")
MINGW_SHA256 = "62af32ea58acdea1318ea5dd8eb7017eaee694dd40b269d52a59c769dcfefb82"
HOSTS = {
    "aarch64-apple-darwin": {
        "rustc": "cc998c1dc8df006106472357aa87838b2da3f7b25446b98a94cfd58796cb0610",
        "cargo": "b5cc7634f919949c3e5e131123f813416dc47f6b809a5371d12f1f593595ae13",
        "rust-std": "c124006d63885ba1029aca49efd59e93be6b2b171c379318ff94a00ef5eba664"},
    "x86_64-unknown-linux-gnu": {
        "rustc": "85e7c0e6f21636f714e2a42966011364a6cc56b6548126d32144d6ba90904966",
        "cargo": "47babc028247e26577f8a1bf390b11f447ad9b7ab93f5c9a0dda078935fc149b",
        "rust-std": "d1290c05994a59c029e562cb75be1bddc6fb11a4c501e1b7b0f61d119c6cbb12"},
    "x86_64-pc-windows-gnu": {
        "rustc": "43b17e9a9134ea72562bfbb23728a830f671ea9be1db6a72597a8d240e986b35",
        "cargo": "57e54617be4420dbb967ca8293f5ace7168104ac12efa9dc7c5c3bda112f8b36",
        "rust-std": "6546651238a3ac092b763511be524ca6eda6103e5d47342416923be1b3ce837c",
        "rust-mingw": "30263d7bb4fd0bf63a153afe36d7fc102f929a7d42781651c6b3a03a414ba428"},
}
INSTALL_COMMANDS = (
    (("debian", "ubuntu", "linuxmint", "pop"), "sudo apt install build-essential pkg-config libasound2-dev libudev-dev"),
    (("fedora", "rhel", "centos"), "sudo dnf install gcc pkgconf-pkg-config alsa-lib-devel systemd-devel"),
    (("arch", "manjaro", "endeavouros"), "sudo pacman -S --needed base-devel alsa-lib systemd-libs"),
    (("opensuse", "suse"), "sudo zypper install gcc pkg-config alsa-devel libudev-devel"),
)


def host_target(system: str | None = None, machine: str | None = None) -> str | None:
    """The toolchain for this computer. Intel Macs and Windows ARM have none upstream."""
    system = system or sys.platform
    machine = (machine or platform.machine()).lower()
    if system == "darwin" and machine == "arm64":
        return "aarch64-apple-darwin"
    if system.startswith("linux") and machine in ("x86_64", "amd64"):
        return "x86_64-unknown-linux-gnu"
    if system == "win32" and machine in ("x86_64", "amd64"):
        return "x86_64-pc-windows-gnu"
    return None


def linux_command(os_release: str) -> str:
    ids = " ".join(re.findall(r"^(?:ID|ID_LIKE)=\"?([^\"\n]*)", os_release, re.M)).lower().split()
    for names, command in INSTALL_COMMANDS:
        if any(n in ids for n in names):
            return command
    return ""


def linux_gaps(ok, os_release: str) -> dict | None:
    """What a Linux build lacks. `ok(argv)` runs a probe. None when everything is there."""
    cc = ok(["cc", "--version"])
    pkg = ok(["pkg-config", "--version"])
    has = lambda name: pkg and ok(["pkg-config", "--exists", name])   # noqa: E731
    checks = ((cc, "a C compiler (cc)"),
              (not cc or ok(["cc", "-fsyntax-only", "-x", "c", "-include", "stdint.h", "/dev/null"]), "the C library's headers"),
              (pkg, "pkg-config"), (has("alsa"), "ALSA's development files"), (has("libudev"), "libudev's development files"))
    missing = [text for found, text in checks if not found]
    if not missing:
        return None
    command = linux_command(os_release)
    return {"missing": missing, "command": command,
            "message": f"Native mods need {', '.join(missing)} to build the game."
                       + (f" Run this in a terminal, then try again: {command}" if command else " Install them with your system's package manager, then try again.")}


@dataclass(frozen=True)
class Toolchain:
    dir: Path

    @property
    def bin(self) -> Path:
        return self.dir / "bin"

    @property
    def cargo(self) -> Path:
        return self.bin / f"cargo{EXE}"

    @property
    def rustc(self) -> Path:
        return self.bin / f"rustc{EXE}"

    @property
    def mingw_bin(self) -> Path:
        return self.dir / "mingw64" / "bin"


class ToolchainManager:
    def __init__(self, root: Path, downloader: Downloader, *, target: str | None = None, dist: str = DIST, mingw_url: str = MINGW_URL,
                 hosts: dict | None = None, mingw_sha256: str = MINGW_SHA256):
        self.root, self.dl, self.dist, self.mingw_url = root, downloader, dist, mingw_url
        self.target = target if target is not None else host_target()
        self.hosts, self.mingw_sha256 = hosts or HOSTS, mingw_sha256

    @property
    def dir(self) -> Path:
        return self.root / f"{VERSION}-{self.target}"

    def installed(self) -> Toolchain | None:
        if self.target and (self.dir / COMPLETE).is_file():
            chain = Toolchain(self.dir)
            if "windows" not in self.target or (chain.mingw_bin / "gcc.exe").is_file():
                return chain
        return None

    def supported(self) -> bool:
        return self.target in self.hosts

    def prerequisites(self, probe=None) -> dict | None:
        """Checked before anything downloads, so a build cannot fail minutes in on a missing package."""
        if not self.supported():
            return {"missing": ["a Rust toolchain for this computer"], "command": "",
                    "message": f"Horizon ships no native-mod compiler for {sys.platform} {platform.machine()}."}
        ok = probe or self._probe
        if sys.platform == "darwin" and not ok(["xcode-select", "-p"]):
            return {"missing": ["Apple's Command Line Tools"], "command": "xcode-select --install",
                    "message": "Native mods need Apple's Command Line Tools to link the game. Run this in Terminal, then try again: xcode-select --install"}
        if sys.platform.startswith("linux"):
            try:
                os_release = Path("/etc/os-release").read_text(encoding="utf-8", errors="replace")
            except OSError:
                os_release = ""
            return linux_gaps(ok, os_release)
        return None

    @staticmethod
    def _probe(argv: list[str]) -> bool:
        if shutil.which(argv[0]) is None:
            return False
        try:
            res = subprocess.run(argv, capture_output=True, stdin=subprocess.DEVNULL, timeout=PROBE_TIMEOUT, env=child_env(), **spawn_flags())
        except (OSError, subprocess.SubprocessError):
            return False
        return res.returncode == 0

    def install(self, task: Task | SubTask) -> Toolchain:
        """Once. Downloads resume through the shared downloader; a half-unpacked toolchain never counts as installed."""
        done = self.installed()
        if done:
            return done
        if not self.supported():
            raise VortexError(f"Horizon ships no native-mod compiler for {sys.platform} {platform.machine()}.")
        partial = self.root / f".{VERSION}-{self.target}.partial"
        shutil.rmtree(partial, ignore_errors=True)
        partial.mkdir(parents=True)
        parts = self.hosts[self.target]
        count = len(parts) + ("windows" in self.target)
        for i, (name, sha256) in enumerate(parts.items()):
            file = f"{name}-{VERSION}-{self.target}.tar.gz"
            archive = self.root / "downloads" / file
            span = (i / count, (i + 0.8) / count)
            self.dl.run([Item(f"{self.dist}/{file}", archive, sha256=sha256)], task, label=f"Rust {name}", span=span, thorough=True)
            task.check_cancelled()
            task.update(span[1], f"Unpacking {name}")
            self._unpack_component(archive, partial)
            archive.unlink(missing_ok=True)
        if "windows" in self.target:
            archive = self.root / "downloads" / "mingw.zip"
            self.dl.run([Item(self.mingw_url, archive, sha256=self.mingw_sha256)], task, label="MinGW-w64", span=((count - 1) / count, 0.95), thorough=True)
            task.check_cancelled()
            safe_extract(archive, partial)
            archive.unlink(missing_ok=True)
        write_bytes(partial / COMPLETE, VERSION.encode())
        shutil.rmtree(self.dir, ignore_errors=True)
        partial.rename(self.dir)
        task.update(1.0, "Rust is ready")
        return Toolchain(self.dir)

    @staticmethod
    def _unpack_component(archive: Path, prefix: Path) -> None:
        """An archive holds <top>/<component>/<files>; only the component's files go under `prefix`."""
        work = long_path(prefix.parent / ".u")     # short name and the \\?\ form: Rust's std has paths near 300 characters
        shutil.rmtree(work, ignore_errors=True)
        work.mkdir(parents=True)
        try:
            safe_extract(archive, work)
            for path in sorted(work.glob("*/*/**/*")):
                relative = path.relative_to(work)
                if path.is_dir() or path.is_symlink() or relative.parts[2:] == ("manifest.in",):
                    continue
                target = safe_join(prefix, "/".join(relative.parts[2:]))
                target.parent.mkdir(parents=True, exist_ok=True)
                path.replace(target)
        finally:
            shutil.rmtree(work, ignore_errors=True)
