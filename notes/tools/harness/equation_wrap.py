"""A long unbroken LaTeX source wraps inside the 400pt popup (#883)."""
import json
import os
from pathlib import Path
import subprocess
import sys

from PIL import Image
from hlib import scratch_dir

here = Path(__file__).resolve().parent
work = scratch_dir("quiet-equation-wrap-")
src = work / "source"
(src / ".quiet").mkdir(parents=True)
(src / ".quiet/preferences.json").write_text(json.dumps({
    "language": "en", "appearance": "light", "seen_version": "9.9.9", "auto_update": False,
    "usage_stats": False, "quick_hotkey": False,
}))
(src / "Formula.xml").write_text("<title>Formula</title>\n<p>Start</p>\n")
formula = "x+" * 120 + "z"
steps = work / "steps"
steps.write_text(f"""resize 1200 850
wait 1400
key right
wait 300
row Formula
wait 700
showing Formula
click 580 181
key cmd-down
key enter
type /latex
wait 200
key enter
wait 500
type {formula}
wait 500
move 1100 750
shot formula
key escape
wait 1000
""")
out = work / "run"
subprocess.run([sys.executable, str(here / "run.py"), str(steps), str(src), str(out)],
               env=dict(os.environ, FDL_NOBLINK="1"), check=True, timeout=90)
assert f"<latex>{formula}</latex>" in (out / "lib/Formula.xml").read_text()
im = Image.open(out / "formula.png").convert("L")
scale = im.width / 1200
# With this window and a new library the popup starts at x=347. Below the
# formula preview, several rows must have ink and none can cross its right edge.
def ink(x, y, w, h):
    box = tuple(round(n * scale) for n in (x, y, x+w, y+h))
    return sum(im.crop(box).histogram()[:130])

assert ink(365, 292, 360, 70) > 100 and ink(750, 250, 420, 120) == 0, out
print("equation wrap: passed")
