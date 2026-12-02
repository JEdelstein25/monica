#!/usr/bin/env python3
"""Records cases from real traffic: a logging proxy in front of the PHP app.

    scripts/compare/record.py --out rust/tests/compare/cases/contacts [--user admin@admin.com]

Browse or curl http://localhost:8001 (--port) as you would the PHP app. Every request is
forwarded to http://php.localhost:8000 and written as one case file under --out, named after
the method and path (get-api-contacts.toml, then -2, -3...). Review the files before you
commit them: trim headers, add ignore rules, and rename them.

The cookie, CSRF and Authorization headers are not recorded, because the runner signs in on
each app itself. A request that carried a session cookie becomes auth = "session", and one
with a bearer token auth = "token", both as --user. Static assets are skipped.
"""

from __future__ import annotations

import argparse
import json
import re
import urllib.error
import urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

DROP = {"host", "cookie", "authorization", "x-xsrf-token", "x-csrf-token", "connection",
        "content-length", "accept-encoding", "user-agent", "referer", "origin", "upgrade-insecure-requests",
        "cache-control", "pragma"}
STATIC = re.compile(r"\.(js|css|map|png|jpe?g|gif|svg|ico|woff2?|ttf)(\?|$)|^/(favicon|build|js|css|img|fonts)/")


def toml_str(s: str) -> str:
    return json.dumps(s, ensure_ascii=False)  # a JSON string is a valid TOML basic string


def case_toml(method: str, path: str, headers: dict[str, str], body: bytes, auth: str, user: str) -> str:
    lines = [f'description = {toml_str(f"Recorded {method} {path}")}', f"method = {toml_str(method)}",
             f"path = {toml_str(path)}"]
    if auth != "none":
        lines += [f"auth = {toml_str(auth)}", f"user = {toml_str(user)}"]
    ctype = headers.get("Content-Type", "").split(";")[0].strip().lower()
    if body and ctype == "application/json":
        try:
            lines.append(f"json = {json.dumps(json.loads(body))}")  # inline JSON is valid TOML for objects
            headers.pop("Content-Type")
        except ValueError:
            lines.append(f"body = {toml_str(body.decode('utf-8', 'replace'))}")
    elif body and ctype == "application/x-www-form-urlencoded":
        from urllib.parse import parse_qsl
        pairs = [(k, v) for k, v in parse_qsl(body.decode(), keep_blank_values=True) if k != "_token"]
        headers.pop("Content-Type")
        lines.append("form = { " + ", ".join(f"{toml_str(k)} = {toml_str(v)}" for k, v in pairs) + " }")
    elif body:
        lines.append(f"body = {toml_str(body.decode('utf-8', 'replace'))}")
    if headers:
        lines += ["", "[headers]"] + [f"{toml_str(k)} = {toml_str(v)}" for k, v in headers.items()]
    return "\n".join(lines) + "\n"


def make_handler(upstream: str, out: Path, user: str, proxy_base: str):
    class Handler(BaseHTTPRequestHandler):
        def _proxy(self):
            body = self.rfile.read(int(self.headers.get("Content-Length") or 0))
            fwd = {k: v for k, v in self.headers.items() if k.lower() not in ("host", "connection", "accept-encoding")}
            req = urllib.request.Request(upstream + self.path, data=body or None, method=self.command, headers=fwd)
            opener = urllib.request.build_opener(_NoRedirect)
            try:
                r = opener.open(req, timeout=120)
            except urllib.error.HTTPError as e:
                r = e
            data = r.read()
            self.send_response(r.status if hasattr(r, "status") else r.code)
            for k, v in r.headers.items():
                if k.lower() in ("transfer-encoding", "connection", "content-length"):
                    continue
                self.send_header(k, v.replace(upstream, proxy_base) if k.lower() == "location" else v)
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)
            if not STATIC.search(self.path.split("?")[0]):
                self._record(body)

        def _record(self, body: bytes):
            cookie = self.headers.get("Cookie", "")
            auth = "none"
            if self.headers.get("Authorization", "").lower().startswith("bearer "):
                auth = "token"
            elif re.search(r"(^|;\s*)monica_php_session=", cookie):
                auth = "session"
            headers = {k: v for k, v in self.headers.items() if k.lower() not in DROP}
            slug = re.sub(r"[^a-z0-9]+", "-", f"{self.command} {self.path.split('?')[0]}".lower()).strip("-")
            path, n = out / f"{slug}.toml", 2
            while path.exists():
                path, n = out / f"{slug}-{n}.toml", n + 1
            path.write_text(case_toml(self.command, self.path, headers, body, auth, user))
            print(f"recorded {path}", flush=True)

        do_GET = do_POST = do_PUT = do_PATCH = do_DELETE = do_HEAD = do_OPTIONS = _proxy

        def log_message(self, *args):
            pass

    return Handler


class _NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs):
        return None


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--out", type=Path, required=True, help="directory to write cases to")
    ap.add_argument("--user", default="admin@admin.com", help="seeded user that authenticated requests run as")
    ap.add_argument("--port", type=int, default=8001)
    ap.add_argument("--upstream", default="http://php.localhost:8000")
    args = ap.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    base = f"http://localhost:{args.port}"
    server = ThreadingHTTPServer(("127.0.0.1", args.port), make_handler(args.upstream.rstrip("/"), args.out, args.user, base))
    print(f"recording {base} -> {args.upstream} into {args.out}", flush=True)
    server.serve_forever()


if __name__ == "__main__":
    main()
