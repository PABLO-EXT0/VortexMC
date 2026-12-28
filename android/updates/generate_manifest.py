#!/usr/bin/env python3
"""Create an Android stable update feed from an existing signed APK.

Requires apksigner and Python cryptography. Reads the existing raw Ed25519 seed
from UPDATE_SIGNING_KEY, validates its public key, and never writes the key.
"""
import argparse
import base64
import hashlib
import json
import os
import re
import subprocess
import zipfile
from pathlib import Path
from cryptography.hazmat.primitives import serialization
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

REPO = "PABLO-EXT0/VortexMC-releases"
PACKAGE = "space.vortexmc.android"
ABIS = ("arm64-v8a", "x86_64")
PINNED_PUBLIC_KEY = "iTd8FgCbEXimze0Az/HGM6ZB/H3vlogAz6/GUTAfuvo="

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--apk", required=True, type=Path)
    parser.add_argument("--version", required=True, help="Semver, for example 0.4.0")
    parser.add_argument("--version-code", required=True, type=int)
    parser.add_argument("--abi", required=True, choices=ABIS)
    parser.add_argument("--output", type=Path, default=Path(__file__).parent / "update-android.json")
    args = parser.parse_args()
    if not re.fullmatch(r"\d+\.\d+\.\d+", args.version) or args.version_code <= 0:
        parser.error("version must be X.Y.Z and version-code must be positive")
    if not args.apk.is_file(): parser.error("APK must exist")
    encoded_seed = os.environ.pop("UPDATE_SIGNING_KEY", None)
    if not encoded_seed: parser.error("UPDATE_SIGNING_KEY must contain the existing base64 raw Ed25519 seed")
    try:
        seed = base64.b64decode(encoded_seed, validate=True)
        if len(seed) != 32: raise ValueError("seed must be 32 bytes")
        private_key = Ed25519PrivateKey.from_private_bytes(seed)
    except Exception as exc: parser.error(f"invalid Ed25519 seed: {exc}")
    public_key = private_key.public_key().public_bytes(serialization.Encoding.Raw, serialization.PublicFormat.Raw)
    if base64.b64encode(public_key).decode("ascii") != PINNED_PUBLIC_KEY:
        parser.error("provided signing key does not match the pinned Android update public key")
    cert_text = subprocess.check_output(
        ["apksigner", "verify", "--print-certs", str(args.apk)], text=True)
    match = re.search(r"certificate SHA-256 digest:\s*([0-9a-fA-F]{64})", cert_text)
    if not match:
        parser.error("apksigner did not report a verified certificate SHA-256")
    badging = subprocess.check_output(["aapt", "dump", "badging", str(args.apk)], text=True)
    app = re.search(r"^package: name='([^']+)' versionCode='([^']+)' versionName='([^']+)'", badging, re.MULTILINE)
    if not app or app.group(1) != PACKAGE or int(app.group(2)) != args.version_code or app.group(3) != args.version:
        parser.error("APK package, version code, or version name does not match requested stable manifest")
    with zipfile.ZipFile(args.apk) as archive:
        if not any(entry.startswith(f"lib/{args.abi}/") for entry in archive.namelist()):
            parser.error("APK does not contain native libraries for the requested ABI")
    raw_apk = args.apk.read_bytes()
    name = f"VortexMC-android-{args.abi}-v{args.version}.apk"
    manifest = {
        "schema": 1,
        "channel": "android-stable",
        "packageName": PACKAGE,
        "abi": args.abi,
        "versionName": args.version,
        "versionCode": args.version_code,
        "assetName": name,
        "url": f"https://github.com/{REPO}/releases/download/android-v{args.version}/{name}",
        "size": len(raw_apk),
        "sha256": hashlib.sha256(raw_apk).hexdigest(),
        "certificateSha256": match.group(1).lower(),
    }
    data = (json.dumps(manifest, sort_keys=True, separators=(",", ":")) + "\n").encode("utf-8")
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_bytes(data)
    signature = private_key.sign(data)
    args.output.with_name(args.output.name + ".sig").write_text(base64.b64encode(signature).decode("ascii") + "\n")
    print(f"Wrote {args.output} and detached signature; release the APK as android-v{args.version}/{name}.")

if __name__ == "__main__":
    main()
