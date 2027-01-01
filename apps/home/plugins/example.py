#!/usr/bin/env python3
"""An example plug-in for LectusPlay Home (docs/plugins.md). It needs nothing but Python 3.

    python3 example.py [--port 9100] [--secret SECRET] [--file events.txt]

It writes what happens at home into a file, one line for each event, and puts one row on the
Home screen, "Short films tonight". Start it, add http://<this computer>:9100 in LectusPlay
under Settings, Home itself, Plug-ins, and start it again with the secret that is shown there.
"""

import argparse
import hashlib
import hmac
import json
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

ABOUT = {
    "name": "Short films",
    "version": "1.0",
    "about": "One row of short films for tonight, and a file with what happens at home.",
    "can": ["events", "rows"],
}

# Films that are short and free for everybody. Home shows those that are in its own library.
FILMS = [
    {"title": "A Trip to the Moon", "year": 1902, "kind": "movie", "tmdb": 775},
    {"title": "The Great Train Robbery", "year": 1903, "kind": "movie"},
    {"title": "The Immigrant", "year": 1917, "kind": "movie"},
    {"title": "One Week", "year": 1920, "kind": "movie"},
    {"title": "The Kid", "year": 1921, "kind": "movie"},
    {"title": "Sherlock Jr.", "year": 1924, "kind": "movie"},
]
LARGEST = 64 * 1024


def is_from_home(secret, header, method, path, body):
    """Whether the signature is right and not older than five minutes."""
    parts = dict(p.split("=", 1) for p in header.split(",") if "=" in p)
    at, given = parts.get("t", ""), parts.get("v1", "")
    if not at.isdigit() or abs(time.time() - int(at)) > 300:
        return False
    signed = f"{at}.{method}.{path}.".encode() + body
    right = hmac.new(secret.encode(), signed, hashlib.sha256).hexdigest()
    return hmac.compare_digest(right.encode(), given.encode())


class Plugin(BaseHTTPRequestHandler):
    secret = ""
    file = "events.txt"

    def say(self, code, answer=None):
        body = b"" if answer is None else json.dumps(answer).encode()
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def answer(self, method):
        length = self.headers.get("Content-Length", "0")
        if not length.isdigit() or int(length) > LARGEST:
            return self.say(413)
        body = self.rfile.read(int(length))
        path = self.path.split("?")[0]
        # Everybody may ask this: Home does so before there is a secret.
        if (method, path) == ("GET", "/plugin.json"):
            return self.say(200, ABOUT)
        if self.secret and not is_from_home(self.secret, self.headers.get("X-LectusPlay-Signature", ""), method, self.path, body):
            return self.say(401)
        if (method, path) == ("GET", "/rows"):
            return self.say(200, {"rows": [{"name": "Short films tonight", "titles": FILMS}]})
        if (method, path) == ("POST", "/event"):
            try:
                event = json.loads(body)
            except ValueError:
                return self.say(400)
            with open(self.file, "a", encoding="utf-8") as f:
                f.write(json.dumps(event, ensure_ascii=False) + "\n")
            return self.say(200)
        return self.say(404)

    def do_GET(self):
        self.answer("GET")

    def do_POST(self):
        self.answer("POST")

    def log_message(self, *_):
        pass


if __name__ == "__main__":
    a = argparse.ArgumentParser(description="An example plug-in for LectusPlay Home")
    a.add_argument("--port", type=int, default=9100)
    a.add_argument("--secret", default="", help="what LectusPlay showed when the plug-in was added")
    a.add_argument("--file", default="events.txt", help="where the events are written")
    o = a.parse_args()
    Plugin.secret, Plugin.file = o.secret, o.file
    print(f"The plug-in listens on port {o.port}." + ("" if o.secret else " It does not check who asks: start it again with --secret."))
    try:
        ThreadingHTTPServer(("", o.port), Plugin).serve_forever()
    except KeyboardInterrupt:
        pass
