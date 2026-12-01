#!/usr/bin/env python3
"""Geolocation fake for Monica's dev orbs.

Answers the lookups Monica makes through RequestHelper::infos
(app/Helpers/RequestHelper.php) and the stevebauman/location fallback drivers,
from fixtures.json keyed by IP, with a fixed default for unknown IPs:

  ipdata     GET /{ip}?api-key=...          (Host api.ipdata.co, or any other host)
             GET /ipdata/{ip}?api-key=...
  ipinfo     GET /{ip}[/json]               (Host ipinfo.io)
             GET /ipinfo/{ip}[/json]
  geoPlugin  GET /php.gp?ip=...             PHP-serialized, as the GeoPlugin driver reads it
             GET /json.gp?ip=...
             GET /geoplugin/php.gp?ip=...   and /geoplugin/json.gp?ip=...
  health     GET /healthz

It listens on every --http port, and on every --https port with --cert/--key,
so the legacy app can point the real hostnames at 127.0.0.1.
"""

import argparse
import ipaddress
import json
import ssl
import sys
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import parse_qs, urlsplit

FIXTURES = {}


def lookup(ip):
    return {**FIXTURES["default"], **FIXTURES["ips"].get(ip, {})}


def ipdata(ip, r):
    return {
        "ip": ip,
        "is_eu": r["country_code"] in {"FR", "SE", "DE", "IT", "ES", "NL"},
        "city": r["city"],
        "region": r["region"],
        "region_code": r["region_code"],
        "country_name": r["country_name"],
        "country_code": r["country_code"],
        "latitude": r["latitude"],
        "longitude": r["longitude"],
        "postal": r["postal"],
        "currency": {
            "name": r["currency_name"],
            "code": r["currency_code"],
            "symbol": r["currency_symbol"],
            "native": r["currency_symbol"],
            "plural": r["currency_name"] + "s",
        },
        "time_zone": {"name": r["time_zone"]},
    }


def ipinfo(ip, r):
    return {
        "ip": ip,
        "city": r["city"],
        "region": r["region"],
        "country": r["country_code"],
        "loc": f'{r["latitude"]:.4f},{r["longitude"]:.4f}',
        "postal": r["postal"],
        "timezone": r["time_zone"],
    }


def geoplugin(ip, r):
    return {
        "geoplugin_request": ip,
        "geoplugin_status": 200,
        "geoplugin_city": r["city"],
        "geoplugin_region": r["region"],
        "geoplugin_regionCode": r["region_code"],
        "geoplugin_regionName": r["region"],
        "geoplugin_areaCode": "",
        "geoplugin_countryCode": r["country_code"],
        "geoplugin_countryName": r["country_name"],
        "geoplugin_latitude": str(r["latitude"]),
        "geoplugin_longitude": str(r["longitude"]),
        "geoplugin_timezone": r["time_zone"],
        "geoplugin_currencyCode": r["currency_code"],
        "geoplugin_currencySymbol": r["currency_symbol"],
    }


def php_serialize(value):
    if value is None:
        return "N;"
    if isinstance(value, bool):
        return f"b:{int(value)};"
    if isinstance(value, int):
        return f"i:{value};"
    if isinstance(value, float):
        return f"d:{value!r};"
    if isinstance(value, str):
        return f's:{len(value.encode())}:"{value}";'
    if isinstance(value, dict):
        body = "".join(php_serialize(k) + php_serialize(v) for k, v in value.items())
        return f"a:{len(value)}:{{{body}}}"
    raise TypeError(type(value))


def valid_ip(ip):
    try:
        ipaddress.ip_address(ip)
        return True
    except ValueError:
        return False


class Handler(BaseHTTPRequestHandler):
    server_version = "monica-geo-fake/1"

    def send(self, status, body, content_type="application/json"):
        data = body.encode() if isinstance(body, str) else json.dumps(body).encode()
        self.send_response(status)
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self):
        url = urlsplit(self.path)
        query = {k: v[0] for k, v in parse_qs(url.query).items()}
        parts = [p for p in url.path.split("/") if p]
        host = (self.headers.get("Host") or "").split(":")[0].lower()

        if parts == ["healthz"]:
            return self.send(200, {"status": "ok"})

        if parts and parts[0] == "geoplugin":
            parts = parts[1:]
        if parts in (["php.gp"], ["json.gp"]):
            ip = query.get("ip", "")
            if not valid_ip(ip):
                return self.send(200, php_serialize({"geoplugin_status": 404}) if parts[0] == "php.gp" else {"geoplugin_status": 404})
            body = geoplugin(ip, lookup(ip))
            if parts[0] == "php.gp":
                return self.send(200, php_serialize(body), "text/plain; charset=utf-8")
            return self.send(200, body)

        kind = "ipinfo" if host.endswith("ipinfo.io") else "ipdata"
        if parts and parts[0] in ("ipdata", "ipinfo"):
            kind, parts = parts[0], parts[1:]
        if parts[-1:] == ["json"]:
            parts = parts[:-1]
        if len(parts) != 1:
            return self.send(404, {"message": "Not found"})
        ip = parts[0]

        if kind == "ipinfo":
            if not valid_ip(ip):
                return self.send(404, {"error": {"title": "Wrong ip", "message": "Please provide a valid IP address"}})
            return self.send(200, ipinfo(ip, lookup(ip)))

        if not query.get("api-key"):
            return self.send(401, {"message": "You have not provided a valid API Key."})
        if not valid_ip(ip):
            return self.send(400, {"message": f"{ip} does not appear to be an IPv4 or IPv6 address"})
        return self.send(200, ipdata(ip, lookup(ip)))

    def log_message(self, fmt, *args):
        sys.stderr.write("%s %s\n" % (self.address_string(), fmt % args))


def main():
    here = Path(__file__).resolve().parent
    p = argparse.ArgumentParser()
    p.add_argument("--host", default="127.0.0.1")
    p.add_argument("--http", type=int, action="append", default=[])
    p.add_argument("--https", type=int, action="append", default=[])
    p.add_argument("--cert")
    p.add_argument("--key")
    p.add_argument("--fixtures", default=str(here / "fixtures.json"))
    args = p.parse_args()

    FIXTURES.update(json.loads(Path(args.fixtures).read_text()))

    servers = []
    for port in args.http:
        servers.append(ThreadingHTTPServer((args.host, port), Handler))
    if args.https:
        ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        ctx.load_cert_chain(args.cert, args.key)
        for port in args.https:
            srv = ThreadingHTTPServer((args.host, port), Handler)
            srv.socket = ctx.wrap_socket(srv.socket, server_side=True)
            servers.append(srv)
    if not servers:
        p.error("pass at least one --http or --https port")

    for srv in servers:
        scheme = "https" if srv.server_address[1] in args.https else "http"
        print(f"geo-fake listening on {scheme}://{args.host}:{srv.server_address[1]}", flush=True)
        threading.Thread(target=srv.serve_forever, daemon=True).start()
    threading.Event().wait()


if __name__ == "__main__":
    main()
