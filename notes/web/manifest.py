#!/usr/bin/env python3
"""A web build's list for the `halo-note --cli` command (scripts/publish-web-panel.sh, crates/cli/src/panel/web.rs):
the channel it is for, the build's name and where it comes from, every file of <built> with its SHA-256 and
size, and the size of its brotli copy in <packed> (<file>.br) where there is one.
usage: web/manifest.py <built> <packed> <channel> <build> <version> <commit>"""
import hashlib, json, os, sys
root, packed, channel, build, ver, commit = sys.argv[1:7]
files, sizes, br = {}, {}, {}
for d, _, names in os.walk(root):
    for n in names:
        p = os.path.join(d, n); rel = os.path.relpath(p, root).replace(os.sep, "/")
        files[rel] = hashlib.sha256(open(p, "rb").read()).hexdigest(); sizes[rel] = os.path.getsize(p)
        b = os.path.join(packed, rel + ".br")
        if os.path.isfile(b): br[rel] = os.path.getsize(b)
s = lambda m: dict(sorted(m.items()))
print(json.dumps({"channel": channel, "build": build, "version": ver, "commit": commit,
                  "files": s(files), "sizes": s(sizes), "br": s(br)}, indent=1))
