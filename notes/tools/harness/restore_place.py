"""Halo notes opened again is where it was left (原位恢复, src/restore.rs), after 退出 and after it was
killed (`die`: no quit hooks run, as a crash or a force quit).

Run 1: a page scrolled down with the caret put in it and two folders opened in the sidebar, then
killed a moment later. Run 2 on that library: the same page, scroll, caret and open folders
(`spot` lines); then a folder's page is opened and the app killed again. Run 3: that folder's page
is in front. Run 4 (`quit` this time, after folding Work): Work stays folded. Build with
--features devtools (FDL_BIN for a build other than target/release), then run this file. Only
scratch libraries are used; the window sits at the right edge (`PLACE`).
"""
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
from hlib import scratch_dir

here = Path(__file__).resolve().parent
work = scratch_dir("halo-restore-place-")
PLACE = os.environ.get("PLACE", "1935 -300")
PREFS = json.dumps({"english": True, "language": "en", "seen_version": "9.9.9", "auto_update": False, "quick_hotkey": False})

src = work / "source"
(src / ".halo").mkdir(parents=True)
(src / ".halo" / "preferences.json").write_text(PREFS)
(src / "Work" / "Sub").mkdir(parents=True)
(src / "Work" / "Plan.md").write_text("# Plan\n")
(src / "Work" / "Sub" / "Deep.md").write_text("# Deep\n")
(src / "Other").mkdir()
(src / "Other" / "Thing.md").write_text("# Thing\n")
(src / "Notes.md").write_text("# Notes\n\n" + "\n\n".join(f"Paragraph {i} of the long page, with a few words to make a line." for i in range(200)) + "\n")


run_dir = work / "run"


def run(name, steps):
    """One launch on the library as the last left it, at the same path (a top-level folder is known by its path)."""
    stash = work / "stash"
    shutil.rmtree(stash, ignore_errors=True)
    shutil.copytree(run_dir / "lib" if (run_dir / "lib").exists() else src, stash)
    (work / f"{name}.txt").write_text(f"place {PLACE}\nresize 1100 800\nwait 2500\nmove 1 1\n" + steps)
    r = subprocess.run([sys.executable, str(here / "run.py"), str(work / f"{name}.txt"), str(stash), str(run_dir)],
                       env=dict(os.environ, FDL_NOBLINK="1"), timeout=180, capture_output=True, text=True)
    log = (run_dir / "log").read_text(errors="replace") if (run_dir / "log").exists() else ""
    (work / f"{name}.log").write_text(log)
    assert r.returncode == 0, f"run {name} failed: {r.stderr[-400:]}\n{log[-1500:]}"
    return log


def opened(spot):
    return re.search(r"open (\[.*?\])", spot).group(1)


def place(log, label):
    m = re.search(rf"devtools: spot {label} (.*)", log)
    assert m, f"no spot {label} in the log:\n{log[-1500:]}"
    return m.group(1)


# 1: Notes scrolled, the caret in it, Work and Sub open; killed once the place has stood still
log = run("first", "row Work\nwait 400\nrow Sub\nwait 400\nrow Notes\nwait 800\nclick 700 300\nwait 200\nnotch 700 400 30\nwait 800\n"
          "spot first\nwait 1800\ndie\n")
first = place(log, "first")
assert "view Doc" in first and 'page "Notes"' in first, first
assert '"Sub"' in first and '"Work"' in first, f"the two folders opened: {first}"
assert "scroll Some" in first and "caret Some" in first, f"scrolled, with a caret: {first}"
print("left:     ", first)

# 2: back as it was; then a folder's page in front, killed again
log = run("second", "spot second\nrow Other\nwait 600\nspot other\nwait 1800\ndie\n")
second = place(log, "second")
print("reopened: ", second)
assert second == first, f"opened again elsewhere:\n left {first}\n back {second}"
other = place(log, "other")
assert "view Folder" in other and 'page "Other"' in other, other

# 3: that folder's page is in front again
log = run("third", "spot third\nrow Work\nwait 600\nspot folded\nwait 300\n")
third = place(log, "third")
print("folder:   ", third)
assert "view Folder" in third and 'page "Other"' in third, f"the folder's page should be back: {third}"

# 4: Work folded by hand and quit (the hooks run): it stays folded
folded = place(log, "folded")
assert '"Work"' not in opened(folded), f"Work should have folded: {folded}"
log = run("fourth", "spot fourth\n")
fourth = place(log, "fourth")
print("refolded: ", fourth)
assert '"Work"' not in opened(fourth), f"Work came back open: {fourth}"
print("ok", work)
