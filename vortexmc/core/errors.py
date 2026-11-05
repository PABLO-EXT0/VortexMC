"""Typed errors. Anything raised as VortexError reaches the UI as a readable message."""
from __future__ import annotations

from typing import Any


class VortexError(Exception):
    code = "error"

    def __init__(self, message: str, *, details: dict[str, Any] | None = None):
        super().__init__(message)
        self.message = message
        self.details = details or {}

    def to_dict(self) -> dict[str, Any]:
        return {"code": self.code, "message": self.message, "details": self.details}


class ValidationError(VortexError):
    code = "validation"


class NotFoundError(VortexError):
    code = "not_found"


class NetworkError(VortexError):
    code = "network"


class RateLimited(NetworkError):
    """The site answered 429. Still a NetworkError: nothing was refused, the answer just has to wait."""
    code = "rate_limited"


class FileSystemError(VortexError):
    code = "fs"


class NotConfiguredError(VortexError):
    code = "not_configured"


class TaskCancelled(VortexError):
    code = "cancelled"


class ConfirmRequired(VortexError):
    """The action is allowed but needs the person's explicit yes first. `details` says what to show; the UI asks and
    calls again with confirmed=true. Raised by the backend itself, so a page cannot skip the question."""
    code = "confirm_required"
