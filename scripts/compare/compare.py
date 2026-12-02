#!/usr/bin/env python3
"""Replays request cases against the PHP and Rust apps and diffs the responses.

Run it through scripts/compare/run.sh, which loads .amp/env/shared.env. README.md in this
directory describes the case format, the normalization rules and the recorder.
"""

from __future__ import annotations

import argparse
import difflib
import http.cookiejar
import json
import os
import re
import socket
import subprocess
import sys
import tomllib
import urllib.error
import urllib.parse
import urllib.request
from dataclasses import dataclass, field
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CASES_DIR = ROOT / "rust/tests/compare/cases"
REFERENCE_SQL = ROOT / "scripts/legacy/reference.sql"
APPS = {
    "php": os.environ.get("COMPARE_PHP_URL", "http://php.localhost:8000"),
    "rust": os.environ.get("COMPARE_RUST_URL", "http://rust.localhost:8080"),
}
# Passwords of the users in reference.sql (scripts/legacy/README.md).
SEEDED_PASSWORDS = {"admin@admin.com": "admin0", "blank@blank.com": "blank0"}
DEFAULT_HEADERS = ["Content-Type", "Location"]
# Cookies that differ between the apps by design: never part of a diff.
EXCLUDED_COOKIES = re.compile(r"^(XSRF-TOKEN|.*_session|remember_.*|laravel_token)$", re.I)
CASE_KEYS = {
    "description", "method", "path", "auth", "user", "headers", "form", "json", "body",
    "compare_headers", "ignore", "ignore_headers", "replace",
}


class CaseError(Exception):
    """A case file or the environment is wrong; the case cannot run."""


@dataclass
class Case:
    name: str
    method: str
    path: str
    auth: str = "none"
    user: str | None = None
    headers: dict[str, str] = field(default_factory=dict)
    body: bytes | None = None
    compare_headers: list[str] = field(default_factory=lambda: list(DEFAULT_HEADERS))
    ignore: list[str] = field(default_factory=list)
    ignore_headers: list[str] = field(default_factory=list)
    replace: list[tuple[re.Pattern, str]] = field(default_factory=list)


@dataclass
class Response:
    status: int
    headers: list[tuple[str, str]]
    body: bytes
    base_url: str

    def header(self, name: str) -> list[str]:
        return [v for k, v in self.headers if k.lower() == name.lower()]


def load_case(path: Path, cases_dir: Path) -> Case:
    try:
        data = tomllib.loads(path.read_text())
    except tomllib.TOMLDecodeError as e:
        raise CaseError(f"{path}: {e}") from e
    unknown = set(data) - CASE_KEYS
    if unknown:
        raise CaseError(f"{path}: unknown keys {sorted(unknown)}")
    name = path.relative_to(cases_dir).with_suffix("").as_posix()
    for key in ("method", "path"):
        if key not in data:
            raise CaseError(f"{path}: missing {key}")
    auth = data.get("auth", "none")
    if auth not in ("none", "session", "token"):
        raise CaseError(f"{path}: auth must be none, session or token")
    user = data.get("user")
    if auth != "none" and user not in SEEDED_PASSWORDS:
        raise CaseError(f"{path}: auth = {auth!r} needs user, one of {sorted(SEEDED_PASSWORDS)}")
    headers = dict(data.get("headers", {}))
    bodies = [k for k in ("form", "json", "body") if k in data]
    if len(bodies) > 1:
        raise CaseError(f"{path}: use only one of form, json and body")
    body = None
    if "form" in data:
        body = urllib.parse.urlencode(data["form"]).encode()
        headers.setdefault("Content-Type", "application/x-www-form-urlencoded")
    elif "json" in data:
        body = json.dumps(data["json"]).encode()
        headers.setdefault("Content-Type", "application/json")
    elif "body" in data:
        body = data["body"].encode()
    try:
        replace = [(re.compile(r["pattern"]), r.get("with", "")) for r in data.get("replace", [])]
    except (KeyError, re.error) as e:
        raise CaseError(f"{path}: bad replace rule: {e}") from e
    return Case(
        name=name,
        method=data["method"].upper(),
        path=data["path"],
        auth=auth,
        user=user,
        headers=headers,
        body=body,
        compare_headers=data.get("compare_headers", list(DEFAULT_HEADERS)),
        ignore=data.get("ignore", []),
        ignore_headers=data.get("ignore_headers", []),
        replace=replace,
    )


# ---------------------------------------------------------------- normalization and diff


def ignore_paths(value, paths: list[str]):
    """Replaces the values at each dotted path with "<ignored>".

    `*` matches one key or list index, `**` any number of levels (including none).
    """
    for p in paths:
        value = _ignore(value, p.split("."))
    return value


def _ignore(value, parts: list[str]):
    if not parts:
        return "<ignored>"
    head, rest = parts[0], parts[1:]
    if head == "**":
        value = _ignore(value, rest)  # zero levels
        children = value.items() if isinstance(value, dict) else enumerate(value) if isinstance(value, list) else []
        for k, v in list(children):
            value[k] = _ignore(v, parts)
        return value
    if isinstance(value, dict):
        for k in list(value):
            if head in ("*", k):
                value[k] = _ignore(value[k], rest)
    elif isinstance(value, list):
        for i, v in enumerate(value):
            if head == "*" or head == str(i):
                value[i] = _ignore(v, rest)
    return value


def _replace_strings(value, old: str, new: str):
    if isinstance(value, str):
        return value.replace(old, new)
    if isinstance(value, list):
        return [_replace_strings(v, old, new) for v in value]
    if isinstance(value, dict):
        return {k: _replace_strings(v, old, new) for k, v in value.items()}
    return value


def is_json(resp: Response) -> bool:
    ct = (resp.header("Content-Type") or [""])[0].split(";")[0].strip().lower()
    return ct == "application/json" or ct.endswith("+json")


def is_html(resp: Response) -> bool:
    return "html" in (resp.header("Content-Type") or [""])[0].lower()


CSRF_PATTERNS = [
    re.compile(r'(<meta[^>]*name="csrf-token"[^>]*content=")[^"]*'),
    re.compile(r'(<input[^>]*name="_token"[^>]*value=")[^"]*'),
    re.compile(r'(<input[^>]*value=")[^"]*("[^>]*name="_token")'),
]


def normalize_text(resp: Response, case: Case) -> str:
    text = resp.body.decode("utf-8", errors="replace").replace("\r\n", "\n")
    text = text.replace(resp.base_url, "{base}").replace(resp.base_url.replace("/", "\\/"), "{base}")
    for pat in CSRF_PATTERNS:
        text = pat.sub(lambda m: m.group(1) + "<csrf>" + (m.group(2) if m.lastindex == 2 else ""), text)
    for pat, repl in case.replace:
        text = pat.sub(repl, text)
    if is_html(resp):
        # Templates differ in indentation; tags stay the unit of comparison.
        text = re.sub(r"\s+", " ", text).strip()
        text = re.sub(r"\s*<", "\n<", text).strip()
    return text


def normalize_json(resp: Response, case: Case):
    value = json.loads(resp.body)
    value = _replace_strings(value, resp.base_url, "{base}")
    for pat, repl in case.replace:
        value = json.loads(pat.sub(repl, json.dumps(value)))
    return ignore_paths(value, case.ignore)


def normalize_header(name: str, values: list[str], resp: Response) -> list[str]:
    out = []
    for v in values:
        v = v.replace(resp.base_url, "{base}")
        if name.lower() == "content-type":
            # Media types and charset names are case-insensitive (RFC 9110).
            v = re.sub(r"\s*;\s*", "; ", v.lower().strip())
        if name.lower() == "set-cookie":
            cname = v.split("=", 1)[0].strip()
            if EXCLUDED_COOKIES.match(cname):
                continue
            # Keep the name and the attributes; values and expiry dates differ per request.
            attrs = [a.strip().lower() for a in v.split(";")[1:]]
            attrs = sorted(a for a in attrs if not a.startswith("expires="))
            v = "; ".join([cname, *attrs])
        out.append(v)
    return sorted(out) if name.lower() == "set-cookie" else out


def diff_responses(case: Case, php: Response, rust: Response) -> list[str]:
    """Returns one readable block per difference; an empty list means the responses match."""
    problems = []
    if php.status != rust.status:
        problems.append(f"status: php {php.status}, rust {rust.status}")
    ignored = {h.lower() for h in case.ignore_headers}
    for name in case.compare_headers:
        if name.lower() in ignored:
            continue
        a = normalize_header(name, php.header(name), php)
        b = normalize_header(name, rust.header(name), rust)
        if a != b:
            problems.append(f"header {name}: php {a or '(none)'}, rust {b or '(none)'}")
    if is_json(php) and is_json(rust):
        try:
            a = json.dumps(normalize_json(php, case), indent=2, sort_keys=True, ensure_ascii=False)
            b = json.dumps(normalize_json(rust, case), indent=2, sort_keys=True, ensure_ascii=False)
        except json.JSONDecodeError as e:
            problems.append(f"body: invalid JSON ({e})")
            return problems
    else:
        a, b = normalize_text(php, case), normalize_text(rust, case)
    if a != b:
        diff = difflib.unified_diff(a.splitlines(), b.splitlines(), "php", "rust", lineterm="", n=3)
        problems.append("body:\n" + "\n".join("    " + line for line in diff))
    return problems


# ---------------------------------------------------------------- database, tokens, HTTP


class Database:
    """Resets `monica` to reference.sql, but only when a table changed since the last reset."""

    def __init__(self):
        try:
            self.args = [
                "mysql", "--protocol=tcp", "-h", os.environ["DB_HOST"], "-P", os.environ["DB_PORT"],
                "-u", os.environ["DB_USERNAME"], os.environ["DB_DATABASE"],
            ]
            self.env = {**os.environ, "MYSQL_PWD": os.environ["DB_PASSWORD"]}
        except KeyError as e:
            raise CaseError(f"{e.args[0]} is not set; run through scripts/compare/run.sh") from e
        self.baseline: str | None = None
        self.tables: list[str] = []
        self.tokens: dict[str, str] = {}

    def _mysql(self, sql: str) -> str:
        r = subprocess.run([*self.args, "-N", "-B", "-e", sql], env=self.env, capture_output=True, text=True)
        if r.returncode:
            raise CaseError(f"mysql: {r.stderr.strip()}")
        return r.stdout

    def checksum(self) -> str:
        return self._mysql("CHECKSUM TABLE " + ", ".join(f"`{t}`" for t in self.tables))

    def reset(self):
        with REFERENCE_SQL.open("rb") as f:
            r = subprocess.run(self.args, stdin=f, env=self.env, capture_output=True)
        if r.returncode:
            raise CaseError(f"loading reference.sql failed: {r.stderr.decode().strip()}")
        flush_redis()
        self.tables = self._mysql("SHOW TABLES").split()
        self.tokens = {}
        self.baseline = self.checksum()

    def ensure_clean(self):
        if self.baseline is None or self.checksum() != self.baseline:
            self.reset()

    def token(self, email: str) -> str:
        """A Passport personal access token for a seeded user, valid on both apps.

        PHP mints it into oauth_access_tokens; both apps share the database and the Passport
        key pair, so the Rust guard accepts the same token. The new row becomes part of the
        baseline until the next reset.
        """
        if email not in self.tokens:
            php = (
                f'echo "TOKEN=", App\\Models\\User\\User::where("email", {json.dumps(email)})'
                '->firstOrFail()->createToken("compare")->accessToken, "\\n";'
            )
            r = subprocess.run(
                [str(ROOT / "scripts/legacy/tinker.sh"), "--execute", php],
                capture_output=True, text=True, cwd=ROOT,
            )
            m = re.search(r"^TOKEN=(\S+)$", r.stdout, re.M)
            if not m:
                raise CaseError(f"minting a token for {email} failed: {r.stdout}{r.stderr}".strip())
            self.tokens[email] = m.group(1)
            self.baseline = self.checksum()
        return self.tokens[email]


def flush_redis():
    """Clears cached values and rate limiter counters along with the database."""
    host, port = os.environ.get("REDIS_HOST", "127.0.0.1"), int(os.environ.get("REDIS_PORT", "6379"))
    with socket.create_connection((host, port), timeout=5) as s:
        s.sendall(b"*1\r\n$8\r\nFLUSHALL\r\n")
        if not s.recv(64).startswith(b"+OK"):
            raise CaseError("redis FLUSHALL failed")


class _NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs):
        return None


class Client:
    """One app's browser: its own cookie jar, so no session or CSRF token crosses apps."""

    def __init__(self, base_url: str):
        self.base_url = base_url.rstrip("/")
        self.jar = http.cookiejar.CookieJar()
        self.opener = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(self.jar), _NoRedirect)

    def xsrf(self) -> str | None:
        for c in self.jar:
            if c.name == "XSRF-TOKEN":
                return urllib.parse.unquote(c.value)
        return None

    def send(self, method: str, path: str, headers: dict[str, str], body: bytes | None) -> Response:
        req = urllib.request.Request(self.base_url + path, data=body, method=method, headers=headers)
        try:
            with self.opener.open(req, timeout=60) as r:
                return Response(r.status, list(r.headers.items()), r.read(), self.base_url)
        except urllib.error.HTTPError as r:
            return Response(r.code, list(r.headers.items()), r.read(), self.base_url)
        except urllib.error.URLError as e:
            raise CaseError(f"{self.base_url}: {e.reason}") from e

    def sign_in(self, email: str):
        """Signs in through the login form, the way a browser does."""
        self.send("GET", "/login", {"Accept": "text/html"}, None)
        token = self.xsrf()
        if not token:
            raise CaseError(f"{self.base_url}/login set no XSRF-TOKEN cookie")
        form = urllib.parse.urlencode({"email": email, "password": SEEDED_PASSWORDS[email]}).encode()
        r = self.send("POST", "/login", {
            "Accept": "text/html", "Content-Type": "application/x-www-form-urlencoded", "X-XSRF-TOKEN": token,
        }, form)
        location = (r.header("Location") or [""])[0]
        if r.status not in (301, 302, 303) or location.rstrip("/").endswith("/login"):
            raise CaseError(f"signing in as {email} on {self.base_url} failed: {r.status} {location}")


def run_side(case: Case, base_url: str, db: Database | None) -> Response:
    if db:
        db.ensure_clean()
    client = Client(base_url)
    headers = dict(case.headers)
    if case.auth == "token":
        if not db:
            raise CaseError("auth = token needs the database (drop --no-reset)")
        headers["Authorization"] = f"Bearer {db.token(case.user)}"
    elif case.auth == "session":
        client.sign_in(case.user)
    if case.method not in ("GET", "HEAD", "OPTIONS") and not case.path.startswith("/api"):
        if not client.xsrf():
            client.send("GET", "/login", {"Accept": "text/html"}, None)
        if client.xsrf():
            headers.setdefault("X-XSRF-TOKEN", client.xsrf())
    return client.send(case.method, case.path, headers, case.body)


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(prog="scripts/compare/run.sh", description=__doc__.split("\n")[0])
    ap.add_argument("--case", action="append", default=[],
                    help="case name relative to the cases directory, without .toml, or a directory of cases "
                         "(repeatable; default: every case)")
    ap.add_argument("--cases-dir", type=Path, default=CASES_DIR)
    ap.add_argument("--no-reset", action="store_true", help="skip the database reset (auth = token needs it)")
    args = ap.parse_args(argv)

    cases_dir = args.cases_dir.resolve()
    if args.case:
        files = []
        for name in args.case:
            p = cases_dir / name
            if p.is_dir():
                files += sorted(p.rglob("*.toml"))
            elif p.with_suffix(".toml").is_file():
                files.append(p.with_suffix(".toml"))
            else:
                print(f"no case {name} under {cases_dir}", file=sys.stderr)
                return 2
    else:
        files = sorted(cases_dir.rglob("*.toml"))
    if not files:
        print(f"no cases under {cases_dir}", file=sys.stderr)
        return 2

    try:
        db = None if args.no_reset else Database()
    except CaseError as e:
        print(e, file=sys.stderr)
        return 2
    passed, failed = [], []
    for f in files:
        name = f.relative_to(cases_dir).with_suffix("").as_posix()
        try:
            case = load_case(f, cases_dir)
            php = run_side(case, APPS["php"], db)
            rust = run_side(case, APPS["rust"], db)
            problems = diff_responses(case, php, rust)
        except CaseError as e:
            problems = [f"error: {e}"]
        if problems:
            failed.append(name)
            print(f"FAIL {name}")
            for p in problems:
                print("  " + p)
        else:
            passed.append(name)
            print(f"PASS {name}")
    print(f"\n{len(passed)} passed, {len(failed)} failed")
    for name in failed:
        print(f"  failed: {name}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
