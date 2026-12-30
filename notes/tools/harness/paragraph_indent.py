"""Return should put the empty paragraph's caret at the first glyph's x (#918)."""
import json
import os
from pathlib import Path
import subprocess
import sys

from PIL import Image
from hlib import scratch_dir

here = Path(__file__).resolve().parent
work = scratch_dir("quiet-indent-")
steps = work / "steps"
steps.write_text("""resize 1200 850
wait 1400
key right
wait 300
row Indent
wait 700
showing Indent
click 580 181
key cmd-down
key enter
wait 500
move 1100 750
shot empty
type Hello
wait 800
shot filled
""")

def check(enabled):
    source = work / f"source-{enabled}"
    (source / ".quiet").mkdir(parents=True)
    (source / ".quiet/preferences.json").write_text(json.dumps({
        "language": "en", "appearance": "light", "seen_version": "9.9.9",
        "auto_update": False, "usage_stats": False, "quick_hotkey": False,
        "first_line_indent": enabled,
    }))
    (source / "Indent.xml").write_text("<title>Indent</title>\n<p>First line</p>\n")
    out = work / f"run-{enabled}"
    subprocess.run([sys.executable, str(here / "run.py"), str(steps), str(source), str(out)],
                   env=dict(os.environ, FDL_NOBLINK="1"), check=True, timeout=90)
    assert "<p>Hello</p>" in (out / "lib/Indent.xml").read_text()
    def left(name):
        image = Image.open(out / f"{name}.png").convert("RGB")
        scale = image.width / 1200
        area = image.crop(tuple(round(v * scale) for v in (300, 210, 850, 300)))
        pixels = area.load()
        return min(x for x in range(area.width) if any(
            min(pixels[x, y]) < 160 for y in range(area.height))) / scale
    caret, first = left("empty"), left("filled")
    assert abs(first - caret) <= 4, (out, caret, first)
    return caret

plain, indented = check(False), check(True)
assert indented - plain > 20, (plain, indented, work)
print("paragraph indent: passed", plain, indented)
