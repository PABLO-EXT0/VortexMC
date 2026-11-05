"""Small, careful edits to the game's plain-text settings: options.txt (`key:value`) and Java .properties (`key=value`).

Only the lines being changed are touched: comments, unknown keys, odd spacing, line endings and bytes that are not valid
UTF-8 all survive a round trip. Every write makes a timestamped backup first and then replaces the file atomically.
"""
from __future__ import annotations

import json
import shutil
from datetime import datetime
from pathlib import Path

from .errors import ValidationError
from .fsutil import write_bytes

ENCODING = "utf-8"
ERRORS = "surrogateescape"     # undecodable bytes go through unchanged
MAX_FILE = 4 * 1024 ** 2
MAX_LIST = 2000
KEEP_BACKUPS = 10
LATIN1 = "latin-1"             # what java.util.Properties reads and writes


def read_text(path: Path, encoding: str = ENCODING) -> str:
    """The file's text, or "" when it does not exist yet."""
    try:
        if path.stat().st_size > MAX_FILE:
            raise ValidationError(f"{path.name} is too large to edit safely")
        return path.read_bytes().decode(encoding, ERRORS if encoding == ENCODING else "replace")
    except FileNotFoundError:
        return ""
    except OSError as e:
        raise ValidationError(f"Could not read {path.name}: {e}") from e


def backup(path: Path, folder: Path, keep: int = KEEP_BACKUPS) -> Path | None:
    """A copy named with the time, in `folder`. The oldest copies of the same file go once there are more than `keep`."""
    if not path.is_file():
        return None
    folder.mkdir(parents=True, exist_ok=True)
    stamp = datetime.now().strftime("%Y%m%d-%H%M%S-%f")
    target = folder / f"{path.name}.{stamp}.bak"
    shutil.copy2(path, target)
    for old in sorted(folder.glob(f"{path.name}.*.bak"))[:-keep]:
        old.unlink(missing_ok=True)
    return target


def write_text(path: Path, text: str, folder: Path, encoding: str = ENCODING) -> None:
    """Backup, then atomic replace. Nothing happens when the text is unchanged."""
    if path.is_file() and read_text(path, encoding) == text:
        return
    backup(path, folder)
    path.parent.mkdir(parents=True, exist_ok=True)
    write_bytes(path, text.encode(encoding, ERRORS if encoding == ENCODING else "replace"))


def _newline(text: str) -> str:
    return "\r\n" if "\r\n" in text else "\n"


def _split(line: str) -> tuple[str, str]:
    """(body, line ending)."""
    body = line.rstrip("\r\n")
    return body, line[len(body):]


# --- options.txt ---
def get_option(text: str, key: str) -> str | None:
    """The value of `key`. A repeated key: the last one wins, as the game reads them."""
    found = None
    for line in text.splitlines():
        name, sep, value = line.partition(":")
        if sep and name == key:
            found = value
    return found


def set_option(text: str, key: str, value: str) -> str:
    """`text` with `key` set; a key not there yet is added at the end. Every other line stays as it was."""
    if "\n" in value or "\r" in value:
        raise ValidationError("A setting cannot hold a line break")
    out, seen = [], False
    for line in text.splitlines(keepends=True):
        body, end = _split(line)
        if body.partition(":")[0] == key and ":" in body:
            out.append(f"{key}:{value}{end}")
            seen = True
        else:
            out.append(line)
    if seen:
        return "".join(out)
    newline = _newline(text)
    glue = "" if not text or text.endswith(("\n", "\r")) else newline
    return f"{text}{glue}{key}:{value}{newline}"


def parse_list(value: str | None) -> list[str]:
    """A JSON list of strings, the form of resourcePacks. A line that is not one is refused, never guessed at."""
    if value is None or not value.strip():
        return []
    try:
        data = json.loads(value)
    except ValueError as e:
        raise ValidationError("options.txt has a pack list VortexMC cannot read, so it was left alone") from e
    if not isinstance(data, list) or len(data) > MAX_LIST or not all(isinstance(v, str) for v in data):
        raise ValidationError("options.txt has a pack list VortexMC cannot read, so it was left alone")
    return data


def render_list(items: list[str]) -> str:
    return json.dumps(items, ensure_ascii=False, separators=(",", ":"))


# --- .properties ---
def _unescape(value: str) -> str:
    out, i = [], 0
    while i < len(value):
        c = value[i]
        if c != "\\" or i + 1 >= len(value):
            out.append(c)
            i += 1
            continue
        d = value[i + 1]
        if d == "u" and i + 6 <= len(value):
            try:
                out.append(chr(int(value[i + 2:i + 6], 16)))
                i += 6
                continue
            except ValueError:
                pass
        out.append({"t": "\t", "n": "\n", "r": "\r", "f": "\f"}.get(d, d))
        i += 2
    return "".join(out)


def _escape(value: str) -> str:
    """As Properties.store writes a value. Everything outside printable ASCII becomes \\uXXXX."""
    out = []
    for n, c in enumerate(value):
        if c == " " and n == 0 or c in "\\#!=:":
            out.append("\\" + c)
        elif c in "\t\n\r\f":
            out.append({"\t": "\\t", "\n": "\\n", "\r": "\\r", "\f": "\\f"}[c])
        elif not " " <= c <= "~":
            out.extend(f"\\u{u:04X}" for u in _utf16(c))
        else:
            out.append(c)
    return "".join(out)


def _utf16(c: str) -> list[int]:
    raw = c.encode("utf-16-be", "surrogatepass")
    return [int.from_bytes(raw[i:i + 2], "big") for i in range(0, len(raw), 2)]


def _prop_key(body: str) -> tuple[str, str] | None:
    """(key, raw value) of a line, or None for a comment or a blank line."""
    line = body.lstrip()
    if not line or line[0] in "#!":
        return None
    i, n = 0, len(line)
    while i < n and line[i] not in "=: \t":
        i += 2 if line[i] == "\\" else 1
    key, rest = line[:i], line[i:].lstrip(" \t")
    if rest[:1] in ("=", ":"):
        rest = rest[1:].lstrip(" \t")
    return _unescape(key), rest


def get_prop(text: str, key: str) -> str | None:
    found = None
    for line in text.splitlines():
        parsed = _prop_key(line)
        if parsed and parsed[0] == key:
            found = _unescape(parsed[1])
    return found


def set_prop(text: str, key: str, value: str) -> str:
    out, seen = [], False
    written = f"{key}={_escape(value)}"
    for line in text.splitlines(keepends=True):
        body, end = _split(line)
        parsed = _prop_key(body)
        if parsed and parsed[0] == key:
            out.append(f"{written}{end}")
            seen = True
        else:
            out.append(line)
    if seen:
        return "".join(out)
    newline = _newline(text)
    glue = "" if not text or text.endswith(("\n", "\r")) else newline
    return f"{text}{glue}{written}{newline}"
