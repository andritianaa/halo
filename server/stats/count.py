#!/usr/bin/env python3
"""Counts the downloads and the installations of Halo for the small line at the foot of the site.

From the site: one a day for each address that received the whole file, read in nginx's log. The
app's own updates, robots and command lines are left out. Only the number of each day is kept,
never an address. From GitHub: what its releases say.
The installations are counted by server/crash: each new copy of Halo says so once.
"""
import json
import os
import pathlib
import re
import sys
import urllib.request

LOGS = ("/var/log/nginx/halo.access.log.1", "/var/log/nginx/halo.access.log")
RELEASES = "https://api.github.com/repos/andritianaa/halo/releases?per_page=100"
# The checks made after publishing 1.0.0 to 1.0.4 downloaded each installer once.
OWN_CHECKS = 5
INSTALLS = "http://127.0.0.1:4790/installs"
LINE = re.compile(r'(\S+) \S+ \S+ \[([^:\]]+)[^\]]*\] "GET (/download/[\w./-]+\.exe)[^"]*" 20[06] (\d+) "[^"]*" "([^"]*)"')
NOT_PEOPLE = re.compile(r"halo-updater|curl|wget|python|bot|crawl|spider|scan|preview|headless|^-?$", re.I)


def site(lines, size):
    """The downloads of each day. `size` gives the length of a file of the site, or None."""
    received = {}
    for line in lines:
        match = LINE.match(line)
        if match and not NOT_PEOPLE.search(match[5]):
            key = (match[2], match[1], match[3])
            received[key] = received.get(key, 0) + int(match[4])
    people = {(day, address) for (day, address, path), got in received.items()
              if (whole := size(path)) and got >= 0.95 * whole}
    days = {}
    for day, _ in people:
        days[day] = days.get(day, 0) + 1
    return days


def github():
    request = urllib.request.Request(RELEASES, headers={"User-Agent": "halo-stats"})
    with urllib.request.urlopen(request, timeout=20) as answer:
        releases = json.load(answer)
    return sum(asset["download_count"] for release in releases for asset in release["assets"]
               if asset["name"].endswith((".exe", ".msi")))


def write(path, data):
    part = path.with_suffix(".part")
    part.write_text(json.dumps(data))
    part.chmod(0o644)
    part.replace(path)


def main():
    web, state = pathlib.Path(sys.argv[1]), pathlib.Path(os.environ["STATE_DIRECTORY"]) / "counts.json"
    counts = json.loads(state.read_text()) if state.exists() else {"days": {}, "github": 0}

    def size(path):
        file = web / path.lstrip("/")
        return file.stat().st_size if ".." not in path and file.is_file() else None

    lines = []
    for log in LOGS:
        if os.path.exists(log):
            with open(log, encoding="utf-8", errors="replace") as file:
                lines.extend(file)
    # A day that leaves the logs keeps the number it had.
    for day, number in site(lines, size).items():
        counts["days"][day] = max(number, counts["days"].get(day, 0))
    try:
        counts["github"] = max(github(), counts["github"])
    except (OSError, ValueError, KeyError) as error:
        print(f"GitHub did not answer: {error}", file=sys.stderr)
    try:
        with urllib.request.urlopen(INSTALLS, timeout=10) as answer:
            counts["installs"] = int(answer.read())
    except (OSError, ValueError) as error:
        print(f"The installations are not known: {error}", file=sys.stderr)
    write(state, counts)
    total = sum(counts["days"].values()) + max(counts["github"] - OWN_CHECKS, 0)
    write(web / "stats/downloads.json", {"downloads": total, "installs": counts.get("installs", 0)})
    print(f"{total} downloads, {counts.get('installs', 0)} installations")


if __name__ == "__main__":
    main()
