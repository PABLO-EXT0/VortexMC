"""Local stand-in for Mojang and Adoptium: real HTTP with Range support and fault injection."""
from __future__ import annotations

import json
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer


class FakeServer:
    def __init__(self):
        self.files: dict[str, bytes] = {}
        self.faults: dict[str, list] = {}  # path -> queue of int status | "cut" | "norange"
        self.hits: dict[str, int] = {}
        self.ranges: list[str] = []
        self.posts: dict = {}  # path -> callable(request json) -> response json
        self.bodies: list[tuple[str, object]] = []  # (path, request json) of every POST
        self.seen: list[tuple[str, dict]] = []  # (path?query, headers) of every request
        self.etags: dict[str, str] = {}  # path -> ETag sent with GET answers; If-None-Match and If-Range are honored
        self.latency = 0.0  # seconds every GET waits, to stand in for a slow network
        self.redirects: dict[str, str] = {}  # path -> Location of a 302
        outer = self

        class Handler(BaseHTTPRequestHandler):
            protocol_version = "HTTP/1.1"

            def log_message(self, *a):
                pass

            def do_POST(self):
                path = self.path.split("?")[0]
                raw = self.rfile.read(int(self.headers.get("Content-Length") or 0))
                try:
                    body = json.loads(raw or b"null")
                except ValueError:
                    body = None
                outer.bodies.append((path, body))
                handler = outer.posts.get(path)
                out = json.dumps(handler(body) if handler else {}).encode()
                self.send_response(200 if handler else 404)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(out)))
                self.end_headers()
                self.wfile.write(out)

            def do_GET(self):
                outer.seen.append((self.path, {k.lower(): v for k, v in self.headers.items()}))
                if outer.latency:
                    time.sleep(outer.latency)
                path = self.path.split("?")[0]
                outer.hits[path] = outer.hits.get(path, 0) + 1
                if path in outer.redirects:
                    self.send_response(302)
                    self.send_header("Location", outer.redirects[path])
                    self.send_header("Content-Length", "0")
                    self.end_headers()
                    return
                fault = outer.faults[path].pop(0) if outer.faults.get(path) else None
                if isinstance(fault, int):
                    self.send_response(fault)
                    self.send_header("Content-Length", "0")
                    self.end_headers()
                    return
                body = outer.files.get(path)
                if body is None:
                    self.send_response(404)
                    self.send_header("Content-Length", "0")
                    self.end_headers()
                    return
                tag = outer.etags.get(path)
                if tag and self.headers.get("If-None-Match") == tag:
                    self.send_response(304)
                    self.send_header("ETag", tag)
                    self.send_header("Content-Length", "0")
                    self.end_headers()
                    return
                start = 0
                rng = self.headers.get("Range")
                if tag and self.headers.get("If-Range") not in (None, tag):
                    rng = None   # the file changed since the partial copy: a whole new answer, not a range
                if rng and fault != "norange":
                    outer.ranges.append(rng)
                    start = int(rng.split("=")[1].split("-")[0])
                    if start >= len(body):
                        self.send_response(416)
                        self.send_header("Content-Length", "0")
                        self.end_headers()
                        return
                    self.send_response(206)
                    self.send_header("Content-Range", f"bytes {start}-{len(body) - 1}/{len(body)}")
                else:
                    self.send_response(200)
                if tag:
                    self.send_header("ETag", tag)
                chunk = body[start:]
                self.send_header("Content-Length", str(len(chunk)))
                self.end_headers()
                if fault == "cut":
                    self.wfile.write(chunk[: len(chunk) // 2])
                    self.wfile.flush()
                    self.close_connection = True
                    return
                self.wfile.write(chunk)

        self.httpd = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.httpd.daemon_threads = True
        self.base = f"http://127.0.0.1:{self.httpd.server_address[1]}"
        threading.Thread(target=self.httpd.serve_forever, daemon=True).start()

    def stop(self):
        self.httpd.shutdown()
        self.httpd.server_close()
