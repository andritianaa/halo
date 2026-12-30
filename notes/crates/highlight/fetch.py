#!/usr/bin/env python3
"""Remakes grammars/ from an unpacked irosashi crate (its grammars are shiki's tm-grammars, VS Code's own among
them) and tm-grammars' index.js and NOTICE at the commit that crate names:

    python3 -I crates/highlight/fetch.py <irosashi-0.5.0 directory> <directory of index.js and NOTICE>

Takes the grammars languages.txt opens, and those they embed; leaves out any without a permissive licence.
"""
import json, re, shutil, sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
SRC, META = Path(sys.argv[1]) / "assets/grammars", Path(sys.argv[2])
OPEN = {"MIT", "Apache-2.0", "BSD-3-Clause", "BSD-2-Clause", "ISC", "0BSD", "Unlicense", "CC0-1.0", "MIT-0"}
# index.js names no licence, the grammar's own repository does (looked up 2026-12-27): TextMate's bundles
# ("Permission to copy, use, modify, sell and distribute this software is granted"), and three more
TEXTMATE = {"abap", "applescript", "erb", "logo", "mipsasm", "po", "ssh-config", "toml", "yaml"}
FOUND = {"elixir": "Apache-2.0", "nsis": "Apache-2.0", "matlab": "BSD-2-Clause", "ts-tags": "MIT"}

lic, where = {}, {}
for b in re.split(r"\n  \{\n", (META / "index.js").read_text())[1:]:
    b = "\n" + b
    get = lambda k: (re.search(rf"\n    {k}: '([^']+)'", b) or [None, None])[1]
    if get("name"): lic[get("name")], where[get("name")] = get("license"), get("source")
def licence(n): return "TextMate bundle licence" if n in TEXTMATE else FOUND.get(n) or (lic.get(n) if lic.get(n) in OPEN else None)

index = json.loads((SRC / "index.json").read_text())["grammars"]
of_scope = {m["scopeName"]: n for n, m in index.items()}
def includes(v, out):
    if isinstance(v, dict):
        i = v.get("include")
        if isinstance(i, str) and i[:1] not in "#$": out.add(i.split("#")[0])
        for x in v.values(): includes(x, out)
    elif isinstance(v, list):
        for x in v: includes(x, out)
    return out

wanted = [l.split()[0] for l in (HERE / "languages.txt").read_text().splitlines() if l.strip() and l[0] != "#"]
deps, dropped, todo = {}, set(), list(wanted)
while todo:
    n = todo.pop()
    if n in deps or n in dropped: continue
    if n not in index: sys.exit(f"no grammar {n}")
    if not licence(n): dropped.add(n); continue
    g = json.loads((SRC / f"{n}.json").read_text())
    d = {of_scope[s] for s in includes(g, set()) if s in of_scope}
    # what puts itself into this one (Vue's directives, Angular's templates)
    d |= {k for k, m in index.items() if g["scopeName"] in m.get("injectTo", [])}
    deps[n] = d - {n}
    todo += deps[n]
for n in deps: deps[n] -= dropped
shutil.rmtree(HERE / "grammars", ignore_errors=True)
(HERE / "grammars").mkdir()
for n in deps:
    g = json.loads((SRC / f"{n}.json").read_text())
    (HERE / "grammars" / f"{n}.json").write_text(json.dumps(g, ensure_ascii=False, separators=(",", ":")) + "\n")
(HERE / "grammars/deps.txt").write_text("".join(" ".join([n, *sorted(deps[n])]) + "\n" for n in sorted(deps)))
(HERE / "grammars/SOURCES.md").write_text("# Grammars\n\nMade by `../fetch.py`. The licence texts are in `NOTICE`.\n\n| Grammar | Licence | From |\n|---|---|---|\n" + "".join(f"| {n} | {licence(n)} | {where.get(n) or 'tm-grammars'} |\n" for n in sorted(deps)))
# NOTICE: the blocks about the grammars kept
rule = "=" * 105
kept = []
for block in re.split(r"\n=+\n(?=Files:)", (META / "NOTICE").read_text())[1:]:
    files = [f.strip().removesuffix(".json") for f in re.sub(r"^Files:", "", block.split("\nLicense:")[0]).replace(",", "\n").split()]
    if any(f in deps for f in files): kept.append(block.strip())
(HERE / "grammars/NOTICE").write_text(f"\n\n{rule}\n".join(["Licences of the grammars in this directory (SOURCES.md says where each is from).", *kept]) + "\n")
print(len(deps), "grammars; left out:", sorted(dropped), "; opened but left out:", sorted(set(wanted) & dropped))
