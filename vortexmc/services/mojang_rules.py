"""Rule evaluation for version JSON (libraries and arguments)."""
from __future__ import annotations

import platform
import re
import sys
from dataclasses import dataclass
from typing import Any, Iterable


@dataclass(frozen=True)
class OsInfo:
    name: str     # windows | osx | linux
    arch: str     # x86 (32-bit) | x86_64 | arm64
    version: str


def current_os() -> OsInfo:
    if sys.platform == "win32":
        name, version = "windows", platform.version()
    elif sys.platform == "darwin":
        name, version = "osx", platform.mac_ver()[0]
    else:
        name, version = "linux", platform.release()
    return OsInfo(name, normal_arch(platform.machine()), version)


def normal_arch(machine: str) -> str:
    m = machine.lower()
    if m in ("amd64", "x86_64", "x64"):
        return "x86_64"
    if m in ("arm64", "aarch64"):
        return "arm64"
    if m in ("x86", "i386", "i686"):
        return "x86"
    return m


def _numbers(version: str) -> tuple[int, ...]:
    return tuple(int(n) for n in re.findall(r"\d+", version)[:4])


def _in_range(version: str, span: dict) -> bool:
    """min is inclusive and max exclusive, so a split at one build selects exactly one side."""
    v = _numbers(version)
    if "min" in span and v < _numbers(str(span["min"])):
        return False
    return not ("max" in span and v >= _numbers(str(span["max"])))


def _os_matches(spec: dict, os: OsInfo) -> bool:
    if "name" in spec and spec["name"] != os.name:
        return False
    if "arch" in spec and spec["arch"] != os.arch:
        return False
    if "version" in spec:
        try:
            if not re.search(str(spec["version"]), os.version):
                return False
        except re.error:
            return False
    return not ("versionRange" in spec and not _in_range(os.version, spec["versionRange"]))


def allowed(rules: Any, os: OsInfo, features: dict[str, bool] | None = None) -> bool:
    if not rules:
        return True
    features = features or {}
    verdict = False
    for rule in rules:
        if not isinstance(rule, dict):
            continue
        if "os" in rule and not _os_matches(rule["os"], os):
            continue
        wanted = rule.get("features") or {}
        if any(bool(features.get(k)) != bool(v) for k, v in wanted.items()):
            continue
        verdict = rule.get("action") == "allow"
    return verdict


def expand_args(args: Iterable[Any], os: OsInfo, features: dict[str, bool] | None = None) -> list[str]:
    """Flatten an arguments list: plain strings plus {rules, value} entries."""
    out: list[str] = []
    for arg in args or []:
        if isinstance(arg, str):
            out.append(arg)
        elif isinstance(arg, dict) and allowed(arg.get("rules"), os, features):
            value = arg.get("value")
            out.extend([value] if isinstance(value, str) else value or [])
    return out
