"""Find Java installs and read what they are, by asking each one."""
from __future__ import annotations

import glob
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

from ..core.proc import child_env

EXE = "java.exe" if sys.platform == "win32" else "java"
PROP = re.compile(r"^\s*([\w.]+) = (.*)$", re.M)
HIDDEN = subprocess.CREATE_NO_WINDOW if sys.platform == "win32" else 0  # type: ignore[attr-defined]


def major_of(version: str) -> int | None:
    """1.8.0_392 -> 8, 21.0.5 -> 21."""
    m = re.match(r"(\d+)(?:\.(\d+))?", version)
    if not m:
        return None
    first = int(m.group(1))
    return int(m.group(2) or 0) if first == 1 else first


def normal_arch(arch: str) -> str:
    return {"amd64": "x64", "x86_64": "x64", "aarch64": "aarch64", "arm64": "aarch64"}.get(arch, arch)


def probe(java: Path) -> dict | None:
    """{path, major, version, arch, vendor}, or None if this is not a working Java."""
    try:
        res = subprocess.run([str(java), "-XshowSettings:properties", "-version"], capture_output=True,
                             text=True, errors="replace", timeout=15, env=child_env(), creationflags=HIDDEN)
    except (OSError, subprocess.SubprocessError):
        return None
    if res.returncode != 0:
        return None
    props = dict(PROP.findall(res.stderr + res.stdout))
    version = props.get("java.version", "")
    major = major_of(version)
    if major is None:
        return None
    return {"path": str(java), "major": major, "version": version,
            "arch": normal_arch(props.get("os.arch", "")), "vendor": props.get("java.vendor", "")}


def _patterns() -> list[str]:
    if sys.platform == "win32":
        bases = [os.environ.get(k) for k in ("ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA")]
        vendors = ("Java", "Eclipse Adoptium", "Microsoft", "Zulu", "BellSoft", "Amazon Corretto", "Programs/Eclipse Adoptium")
        return [f"{b}/{v}/*/bin/{EXE}" for b in bases if b for v in vendors]
    if sys.platform == "darwin":
        return [f"/Library/Java/JavaVirtualMachines/*/Contents/Home/bin/{EXE}",
                str(Path.home() / f"Library/Java/JavaVirtualMachines/*/Contents/Home/bin/{EXE}")]
    return [f"/usr/lib/jvm/*/bin/{EXE}", f"/usr/java/*/bin/{EXE}", f"/opt/*/bin/{EXE}",
            str(Path.home() / f".sdkman/candidates/java/*/bin/{EXE}")]


def system_candidates() -> list[Path]:
    found: dict[Path, None] = {}
    home = os.environ.get("JAVA_HOME")
    paths = [Path(home) / "bin" / EXE] if home else []
    on_path = shutil.which("java")
    if on_path:
        paths.append(Path(on_path))
    for pattern in _patterns():
        paths.extend(Path(p) for p in glob.glob(pattern))
    for p in paths:
        try:
            if p.is_file():
                found[p.resolve()] = None
        except OSError:
            continue
    return list(found)
