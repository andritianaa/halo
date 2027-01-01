#!/usr/bin/env python3
"""Receives the crash reports of Halo and Halo notes, behind nginx, and appends them to one file a day.

It also counts the new copies of Halo, which say once that they were installed. Only the total is
kept: a copy sends nothing that tells it from another.

Only the fields below are kept, each cut to its size: a report that says more loses the rest. The
sender's address is not written anywhere. Files older than 90 days are deleted.
"""
import datetime
import json
import os
import pathlib
import re
import sys
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

PORT = 4790
MOST_BYTES = 16 * 1024
MOST_A_DAY = 5000
INSTALLED = b"installed"
DAYS = 90
APPS = ("Halo", "Halo notes")
WORDS = {"version": 20, "kind": 12, "os": 10, "os_major": 4, "arch": 12, "commit": 40, "code": 40,
         "thread": 40, "message": 300, "location": 160}
NUMBERS = ("os_build", "uptime", "at")
FRAMES, CRUMBS = 64, 40
MODULE = re.compile(r"[A-Za-z0-9._+-]{0,64}")
CRUMB = re.compile(r"[A-Za-z0-9._ -]{1,60}")


def number(value):
    return isinstance(value, int) and not isinstance(value, bool) and 0 <= value < 2**64


def clean(report):
    """The known fields of a report, or None when it is not one of ours."""
    if not isinstance(report, dict) or report.get("app") not in APPS:
        return None
    if not re.fullmatch(r"\d+\.\d+\.\d+", str(report.get("version", ""))):
        return None
    kept = {"app": report["app"]}
    for name, size in WORDS.items():
        value = report.get(name)
        if isinstance(value, str) and value:
            kept[name] = "".join(c for c in value if c.isprintable())[:size]
    for name in NUMBERS:
        if number(report.get(name)):
            kept[name] = report[name]
    frames = report.get("frames")
    if isinstance(frames, list):
        kept["frames"] = [[f[0], f[1]] for f in frames[:FRAMES]
                          if isinstance(f, list) and len(f) == 2 and isinstance(f[0], str)
                          and MODULE.fullmatch(f[0]) and number(f[1])]
    crumbs = report.get("crumbs")
    if isinstance(crumbs, list):
        kept["crumbs"] = [c for c in crumbs[:CRUMBS] if isinstance(c, str) and CRUMB.fullmatch(c)]
    return kept


class Store:
    def __init__(self, folder):
        self.folder, self.lock = pathlib.Path(folder), threading.Lock()
        self.day, self.count = None, 0

    def add(self, report):
        """Whether there was still room today."""
        with self.lock:
            today = datetime.date.today()
            path = self.folder / f"{today}.jsonl"
            if self.day != today:
                self.day = today
                self.count = sum(1 for _ in path.open("rb")) if path.exists() else 0
                self.forget(today)
            if self.count >= MOST_A_DAY:
                return False
            self.count += 1
            with path.open("a", encoding="utf-8") as file:
                file.write(json.dumps({"received": int(time.time()), **report}, ensure_ascii=False) + "\n")
            return True

    def installs(self):
        path = self.folder / "installs.json"
        return json.loads(path.read_text())["total"] if path.exists() else 0

    def installed(self):
        with self.lock:
            part = self.folder / "installs.part"
            part.write_text(json.dumps({"total": self.installs() + 1}))
            part.replace(self.folder / "installs.json")

    def forget(self, today):
        for path in self.folder.glob("*.jsonl"):
            try:
                old = datetime.date.fromisoformat(path.stem)
            except ValueError:
                continue
            if (today - old).days > DAYS:
                path.unlink()


class Handler(BaseHTTPRequestHandler):
    store = None
    timeout = 10
    server_version, sys_version = "Halo", ""

    def do_POST(self):
        self.send_response(self.receive())
        self.send_header("Content-Length", "0")
        self.end_headers()

    def do_GET(self):
        """For the counter of the site (server/stats). nginx lets only POST in from outside."""
        known = self.path == "/installs"
        body = str(self.store.installs()).encode() if known else b""
        self.send_response(200 if known else 404)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def receive(self):
        try:
            size = int(self.headers.get("Content-Length", ""))
        except ValueError:
            return 411
        if not 0 < size <= MOST_BYTES:
            return 413
        if self.path == "/installed":
            if self.rfile.read(size) != INSTALLED:
                return 400
            self.store.installed()
            return 204
        try:
            report = clean(json.loads(self.rfile.read(size)))
        except (ValueError, RecursionError):
            report = None
        if report is None:
            return 400
        return 204 if self.store.add(report) else 503

    def log_message(self, *_):
        pass


if __name__ == "__main__":
    Handler.store = Store(sys.argv[1] if len(sys.argv) > 1 else os.environ["STATE_DIRECTORY"])
    ThreadingHTTPServer(("127.0.0.1", int(os.environ.get("PORT", PORT))), Handler).serve_forever()
