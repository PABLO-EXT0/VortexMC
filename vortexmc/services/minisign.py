"""Minisign signature checks, verify only, on the launcher's own Ed25519 (`ed25519.py`).

Format (jedisct1.github.io/minisign): a public key is base64 of `Ed` + 8-byte key id + 32-byte key. A
signature file is four lines: `untrusted comment:`, base64 of `Ed` or `ED` + key id + 64-byte signature,
`trusted comment:`, and base64 of a global signature over that signature + the trusted comment's text.
`Ed` signs the file, `ED` (the default since 0.8) signs its BLAKE2b-512 hash. Both signatures must verify.
"""
from __future__ import annotations

import base64
import binascii
import hashlib
from dataclasses import dataclass

from ..core.errors import ValidationError
from .ed25519 import verify

TRUSTED = "trusted comment: "
UNTRUSTED = "untrusted comment:"
MAX_SIGNATURE_TEXT = 4096


class BadSignature(ValidationError):
    code = "bad_signature"


@dataclass(frozen=True)
class PublicKey:
    key_id: bytes
    key: bytes


def _b64(text: str) -> bytes:
    try:
        return base64.b64decode(text.strip(), validate=True)
    except (binascii.Error, ValueError) as e:
        raise BadSignature("The signature is not readable") from e


def read_key(text: object) -> PublicKey:
    """A bare base64 key (`RWT...`) or a whole `.pub` file."""
    if not isinstance(text, str) or not text.strip():
        raise BadSignature("The signing key is not readable")
    lines = [ln for ln in text.strip().splitlines() if ln.strip() and not ln.startswith(UNTRUSTED)]
    if len(lines) != 1:
        raise BadSignature("The signing key is not readable")
    raw = _b64(lines[0])
    if len(raw) != 42 or raw[:2] != b"Ed":
        raise BadSignature("The signing key is not a minisign key")
    return PublicKey(raw[2:10], raw[10:])


def check(data: bytes, signature: object, key: PublicKey) -> str:
    """The trusted comment if `signature` is `key`'s over `data`; BadSignature otherwise."""
    if not isinstance(signature, str) or len(signature) > MAX_SIGNATURE_TEXT:
        raise BadSignature("The signature is not readable")
    lines = signature.replace("\r\n", "\n").strip("\n").split("\n")
    if len(lines) != 4 or not lines[0].startswith(UNTRUSTED) or not lines[2].startswith(TRUSTED):
        raise BadSignature("The signature is not readable")
    raw, global_sig = _b64(lines[1]), _b64(lines[3])
    if len(raw) != 74 or len(global_sig) != 64:
        raise BadSignature("The signature is not readable")
    algorithm, key_id, sig = raw[:2], raw[2:10], raw[10:]
    if key_id != key.key_id:
        raise BadSignature("The file is signed with a different key than this project's")
    if algorithm == b"ED":
        message = hashlib.blake2b(data, digest_size=64).digest()
    elif algorithm == b"Ed":
        message = data
    else:
        raise BadSignature("The signature uses an unknown method")
    if not verify(key.key, message, sig):
        raise BadSignature("The signature does not match this file")
    comment = lines[2][len(TRUSTED):]
    if not verify(key.key, sig + comment.encode("utf-8"), global_sig):
        raise BadSignature("The signature's trusted comment was changed")
    return comment
