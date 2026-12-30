#!/usr/bin/env python3
"""Lists the crashes received, the most frequent first, with their place in the code.

    server/crash/show.py [--version 1.0.2] [--days 30] [--reports FOLDER] [--symbols FOLDER]

The programs sent to users have no names inside. publish.py keeps those of each version (the .exe and
its .pdb) in the symbols folder, and llvm-symbolizer, from the image of the release build, reads them.
"""
import argparse
import collections
import json
import pathlib
import subprocess
import time

IMAGE = "halo-release"
SHOWN = 12


def signature(report):
    """What two reports of the same crash have in common."""
    where = report.get("location") or next((f"{m}+{o:x}" for m, o in report.get("frames", [])), "")
    return report["app"], report["version"], report.get("code", ""), where


def names(folder, frames):
    """The function and line of each frame of our own programs, where the symbols are here."""
    known = {i: (m, o) for i, (m, o) in enumerate(frames) if (folder / m).is_file() and m.endswith(".exe")}
    if not known:
        return {}
    # A frame is where a call returns to: the call itself is just before, but for the first one.
    asked = "".join(f"/s/{m} 0x{max(o - (i > 0), 0):x}\n" for i, (m, o) in known.items())
    done = subprocess.run(
        ["docker", "run", "--rm", "-i", "--network", "none", "-v", f"{folder}:/s:ro", IMAGE,
         "llvm-symbolizer", "--relative-address", "--output-style=JSON"],
        input=asked, capture_output=True, text=True, check=False)
    found = {}
    for i, line in zip(known, done.stdout.splitlines()):
        calls = json.loads(line).get("Symbol") or []
        texts = [f"{c['FunctionName']}  {'/'.join(c['FileName'].split('/')[-3:])}:{c['Line']}" for c in calls if c.get("FunctionName")]
        if texts:
            found[i] = "\n         ".join(texts)
    return found


def main():
    options = argparse.ArgumentParser()
    options.add_argument("--version")
    options.add_argument("--days", type=int, default=30)
    options.add_argument("--reports", type=pathlib.Path, default="/var/lib/halo-crash")
    options.add_argument("--symbols", type=pathlib.Path, default="/srv/halo/symbols")
    given = options.parse_args()
    groups = collections.defaultdict(list)
    for path in sorted(given.reports.glob("*.jsonl")):
        for line in path.read_text(encoding="utf-8").splitlines():
            report = json.loads(line)
            recent = report["received"] > time.time() - given.days * 86400
            if recent and given.version in (None, report["version"]):
                groups[signature(report)].append(report)
    if not groups:
        print("No crash received.")
    for (app, version, code, where), reports in sorted(groups.items(), key=lambda g: -len(g[1])):
        last = max(reports, key=lambda r: r["received"])
        builds = collections.Counter(r.get("os_build", r.get("os_major", "?")) for r in reports)
        print(f"\n{len(reports)} × {app} {version}  {code}  {where}")
        print(f"   last {time.strftime('%Y-%m-%d %H:%M', time.localtime(last['received']))}, "
              f"Windows {', '.join(map(str, builds))}, thread {last.get('thread', '?')}, up {last.get('uptime', '?')} s")
        if last.get("message"):
            print(f"   {last['message']}")
        if last.get("crumbs"):
            print(f"   did: {' '.join(last['crumbs'][-8:])}")
        frames = last.get("frames", [])
        found = names(given.symbols / version, frames)
        for i, (module, offset) in enumerate(frames[:SHOWN] if not found else frames):
            print(f"   {found.get(i, f'{module}+0x{offset:x}')}")


if __name__ == "__main__":
    main()
