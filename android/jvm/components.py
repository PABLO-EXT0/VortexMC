"""Stage pinned Android LWJGL, OpenAL and MobileGlues components for the CI debug APK."""
import hashlib
import io
from pathlib import Path
import sys
import time
import urllib.error
import urllib.request
import zipfile

revision = 'b0c24f8b7646aeda6dba23bdbb1c71d778ef904f'
abi = sys.argv[1]
if abi not in ('arm64-v8a', 'x86_64'):
    raise ValueError(abi)
assets = Path('app/build/generated/gameComponents')
libs = Path('app/src/main/jniLibs') / abi
jars = assets / 'bindings'
credits = assets / 'licenses'
for folder in (libs, jars, credits):
    folder.mkdir(parents=True, exist_ok=True)
(credits / 'SOURCES.txt').write_text(
    'Android LWJGL bindings, MobileGlues and OpenAL via AngelAuraMC / Amethyst-Android\n'
    f'https://github.com/AngelAuraMC/Amethyst-Android/tree/{revision}\n'
    'See accompanying Amethyst and component licenses.\n')
required = {'lib' + name + '.so' for name in (
    'lwjgl', 'lwjgl_opengl', 'lwjgl_stb', 'lwjgl_tinyfd', 'mobileglues', 'openal', 'freetype')}
cache = Path('build/component-cache')
cache.mkdir(parents=True, exist_ok=True)


def fetch(url, size):
    delays = (3, 12, 30)
    for attempt in range(len(delays) + 1):
        try:
            with urllib.request.urlopen(url, timeout=90) as response:
                return response.read(size + 1)
        except (urllib.error.URLError, TimeoutError, ConnectionError) as error:
            if isinstance(error, urllib.error.HTTPError) and error.code not in (408, 429, 500, 502, 503, 504):
                raise
            if attempt == len(delays):
                raise
            time.sleep(delays[attempt])


for row in Path('jvm/components.tsv').read_text().splitlines():
    path, length, digest = row.split('\t')
    url = f'https://raw.githubusercontent.com/AngelAuraMC/Amethyst-Android/{revision}/{path}'
    cached = cache / digest
    data = cached.read_bytes() if cached.is_file() else fetch(url, int(length))
    if len(data) != int(length) or hashlib.sha1(f'blob {length}\0'.encode() + data).hexdigest() != digest:
        raise ValueError('Upstream component mismatch: ' + path)
    if not cached.exists():
        cached.write_bytes(data)
    if path == 'LICENSE':
        (credits / 'Amethyst-LICENSE').write_bytes(data)
    elif path.endswith('.jar'):
        (jars / Path(path).name).write_bytes(data)
    else:
        with zipfile.ZipFile(io.BytesIO(data)) as archive:
            for entry in archive.namelist():
                name = Path(entry).name
                if entry.startswith('assets/licenses/') and not entry.endswith('/'):
                    (credits / (Path(path).stem + '-' + name)).write_bytes(archive.read(entry))
                if entry in (f'jni/{abi}/{name}', f'assets/components/lwjgl-3.3.3-natives/{abi}/{name}') and name in required:
                    (libs / name).write_bytes(archive.read(entry))
                    required.remove(name)
if required:
    raise ValueError(f'Missing native libraries: {required}')
