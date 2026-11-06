"""Maintainer tool: make the signing key once, then sign each release's update.json.

    python packaging/make_update.py keygen --out ~/secrets/vortexmc-update.key
    python packaging/make_update.py pubkey --key ~/secrets/vortexmc-update.key     (print the public key of an existing key)
    python packaging/make_update.py manifest --key ~/secrets/vortexmc-update.key [--notes notes.txt]

The private key never goes in the repository. The public key printed by keygen goes in vortexmc/release_info.py.
`manifest` reads dist/ (built by build.py), writes dist/update.json and dist/update.json.sig, and checks the result with
the same code the launcher uses, so a manifest the launcher would refuse is never produced.
"""
from __future__ import annotations

import argparse
import base64
import hashlib
import json
import os
import stat
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))
from cryptography.hazmat.primitives import serialization  # noqa: E402
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey  # noqa: E402

from vortexmc import __version__  # noqa: E402
from vortexmc.services.update_manifest import FORMAT, UpdateError, parse_manifest  # noqa: E402

# platform key -> (file name pattern, kind)
ASSETS = {"windows-x64": ("VortexMC-{v}-setup.exe", "installer"), "linux-x64": ("VortexMC-{v}-x86_64.AppImage", "appimage")}


def public_b64(key: Ed25519PrivateKey) -> str:
    raw = key.public_key().public_bytes(serialization.Encoding.Raw, serialization.PublicFormat.Raw)
    return base64.b64encode(raw).decode()


def load_key(path: Path) -> Ed25519PrivateKey:
    return Ed25519PrivateKey.from_private_bytes(base64.b64decode(path.read_text().strip(), validate=True))


def keygen(out: Path) -> None:
    if out.exists():
        sys.exit(f"{out} already exists. Refusing to overwrite a signing key.")
    key = Ed25519PrivateKey.generate()
    seed = key.private_bytes(serialization.Encoding.Raw, serialization.PrivateFormat.Raw, serialization.NoEncryption())
    out.parent.mkdir(parents=True, exist_ok=True)
    fd = os.open(out, os.O_WRONLY | os.O_CREAT | os.O_EXCL, stat.S_IRUSR | stat.S_IWUSR)
    with os.fdopen(fd, "w") as f:
        f.write(base64.b64encode(seed).decode() + "\n")
    print(f"Private key written to {out} (owner-only). Back it up somewhere safe and never commit it.")
    print("Put this in vortexmc/release_info.py as UPDATE_PUBLIC_KEY:\n\n    " + public_b64(key))


def manifest(key_path: Path, dist: Path, notes: str) -> None:
    key = load_key(key_path)
    assets = {}
    for plat, (pattern, kind) in ASSETS.items():
        f = dist / pattern.format(v=__version__)
        if f.is_file():
            assets[plat] = {"name": f.name, "kind": kind, "size": f.stat().st_size, "sha256": hashlib.sha256(f.read_bytes()).hexdigest()}
    if not assets:
        sys.exit(f"No release files for {__version__} in {dist}. Run packaging/build.py first.")
    doc = {"format": FORMAT, "version": __version__, "released": __import__("datetime").date.today().isoformat(),
           "notes": notes, "assets": assets}
    data = json.dumps(doc, indent=2).encode()
    sig = base64.b64encode(key.sign(data))
    try:
        parse_manifest(data, public_b64(key), sig)       # exactly what the launcher will do
    except UpdateError as e:
        sys.exit(f"The launcher would refuse this manifest: {e.message}")
    (dist / "update.json").write_bytes(data)
    (dist / "update.json.sig").write_bytes(sig)
    print(f"Wrote update.json and update.json.sig for {__version__} ({', '.join(assets)}).")
    print(f"Upload to the GitHub release tagged v{__version__}: update.json, update.json.sig and: " + ", ".join(a["name"] for a in assets.values()))


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    k = sub.add_parser("keygen"); k.add_argument("--out", type=Path, required=True)
    pk = sub.add_parser("pubkey"); pk.add_argument("--key", type=Path, required=True)
    m = sub.add_parser("manifest"); m.add_argument("--key", type=Path, required=True)
    m.add_argument("--dist", type=Path, default=ROOT / "dist"); m.add_argument("--notes", type=Path)
    a = ap.parse_args()
    if a.cmd == "keygen":
        keygen(a.out.expanduser())
    elif a.cmd == "pubkey":
        print(public_b64(load_key(a.key.expanduser())))
    else:
        manifest(a.key.expanduser(), a.dist, a.notes.read_text(encoding="utf-8")[:4000] if a.notes else "")


if __name__ == "__main__":
    main()
