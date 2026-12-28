"""Import only MIT engine tables from the matching public Android release.

The release and its nested payload have independent pins. No APK code, UI,
game resources or user data are copied into Vortex.
"""
from pathlib import Path
import hashlib
import io
import tempfile
import urllib.request
import zipfile
from prepare_starling import extract_tables

RELEASE = "https://github.com/starling-client/starling/releases/download/v0.7.8/Horizon-Android-0.7.8-arm64-v8a.apk"
APK_SHA256 = "d034b76bf583526824bb9fbf7634c2052eab94ec37b1b5b91c7bbc61e778a956"
TABLES_SHA256 = "26a9f29f927aa061256537e0b49c893606898ab0e14b05d5cd5bf6ce757288eb"

def main():
    with urllib.request.urlopen(RELEASE, timeout=90) as response:
        apk = response.read(37484905)
    if len(apk) != 37484904 or hashlib.sha256(apk).hexdigest() != APK_SHA256:
        raise ValueError("Horizon public release digest changed")
    with zipfile.ZipFile(io.BytesIO(apk)) as archive:
        data = archive.read("assets/engine-data.zip")
    if hashlib.sha256(data).hexdigest() != TABLES_SHA256:
        raise ValueError("Unexpected generated tables")
    with tempfile.TemporaryDirectory() as scratch:
        path = Path(scratch) / "engine-data.zip"
        path.write_bytes(data)
        files = extract_tables(path, Path(scratch) / "audit")
        if len(files) != 33:
            raise ValueError("Incomplete Horizon release tables")
    output = Path(__file__).parent / "staged"
    output.mkdir(exist_ok=True)
    (output / "engine-data.zip").write_bytes(data)
    (output / "engine-tables.sha256").write_text(TABLES_SHA256 + "\n")
    print("Verified 33 generated engine tables", TABLES_SHA256)

if __name__ == "__main__":
    main()
