"""Turn game stdout into console lines.

Mojang's log configs print log4j XML events to stdout, while early startup, crashes and JVM
messages are plain text. Both come through here, one physical line at a time.
"""
from __future__ import annotations

import re
from dataclasses import dataclass

EVENT_OPEN = re.compile(r"<log4j:Event\b([^>]*)>")
ATTR = re.compile(r'(\w+)="([^"]*)"')
CDATA_OPEN = "<![CDATA["
CDATA_CLOSE = "]]>"
PLAIN_LEVEL = re.compile(r"\[[^\]]*/(TRACE|DEBUG|INFO|WARN|ERROR|FATAL)\]")
STACK = re.compile(r"^\s+at |^Caused by: |^Exception in thread |^\s+\.\.\. \d+ more")
UNESCAPE = (("&lt;", "<"), ("&gt;", ">"), ("&quot;", '"'), ("&apos;", "'"), ("&amp;", "&"))


def _unescape(text: str) -> str:
    for a, b in UNESCAPE:
        text = text.replace(a, b)
    return text


@dataclass
class Line:
    level: str
    text: str


class LogParser:
    def __init__(self) -> None:
        self.attrs: dict[str, str] | None = None  # inside an event
        self.buffer: list[str] | None = None      # inside CDATA
        self.parts: list[str] = []

    def feed(self, raw: str) -> list[Line]:
        line = raw.rstrip("\r\n")
        if self.attrs is None:
            m = EVENT_OPEN.search(line)
            if not m:
                return [self._plain(line)] if line.strip() else []
            self.attrs = dict(ATTR.findall(m.group(1)))
            self.parts = []
            line = line[m.end():]
        return self._inside(line)

    def _inside(self, line: str) -> list[Line]:
        if self.buffer is None:
            start = line.find(CDATA_OPEN)
            if start < 0:
                return self._finish() if "</log4j:Event>" in line else []
            self.buffer = []
            line = line[start + len(CDATA_OPEN):]
        end = line.find(CDATA_CLOSE)
        if end < 0:
            self.buffer.append(line)
            return []
        self.buffer.append(line[:end])
        self.parts.append("\n".join(self.buffer))
        self.buffer = None
        return self._inside(line[end + len(CDATA_CLOSE):])

    def _finish(self) -> list[Line]:
        attrs, self.attrs = self.attrs or {}, None
        level = attrs.get("level", "INFO")
        thread = _unescape(attrs.get("thread", ""))
        prefix = f"[{thread}/{level}] " if thread else ""
        body = "\n".join(p.rstrip("\n") for p in self.parts)
        self.parts = []
        return [Line(level, part if i else prefix + part) for i, part in enumerate(body.split("\n"))]

    @staticmethod
    def _plain(line: str) -> Line:
        m = PLAIN_LEVEL.search(line)
        if m:
            return Line(m.group(1), line)
        return Line("ERROR" if STACK.search(line) else "INFO", line)
