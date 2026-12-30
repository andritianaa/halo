"""Arrowing onto a visible divider should only highlight it (#915)."""
import json
import os
from pathlib import Path
import subprocess
import sys

from PIL import Image, ImageChops
from hlib import scratch_dir

here = Path(__file__).resolve().parent
work = scratch_dir("quiet-divider-")
steps = work / "steps"
steps.write_text("""resize 1200 850
wait 1400
key right
wait 300
row Divider
wait 700
showing Divider
click 580 361
key home
wait 500
move 1100 750
sel before
shot before
key down
wait 700
sel line
shot line
key down
wait 700
sel after
""")

for typewriter in (False, True):
    source = work / f"source-{typewriter}"
    (source / ".quiet").mkdir(parents=True)
    (source / ".quiet/preferences.json").write_text(json.dumps({
        "language": "en", "appearance": "light", "seen_version": "9.9.9",
        "auto_update": False, "usage_stats": False, "quick_hotkey": False,
        "typewriter": typewriter,
    }))
    (source / "Divider.xml").write_text(
        "<title>Divider</title>\n" + "<p>Intro</p>\n" * 5 + "<p>Above</p>\n<hr/>\n"
        + "".join(f"<p>Paragraph {i}</p>\n" for i in range(65)))
    out = work / f"run-{typewriter}"
    subprocess.run([sys.executable, str(here / "run.py"), str(steps), str(source), str(out)],
                   env=dict(os.environ, FDL_NOBLINK="1"), check=True, timeout=90)
    log = (out / "log").read_text()
    for unit, name in enumerate(("before", "line", "after"), 6):
        assert f"sel {name} unit {unit} " in log, out
    before, line = (Image.open(out / f"{name}.png").convert("RGB") for name in ("before", "line"))
    # The rows well below the selection should remain stationary.
    scale = before.width / 1200
    area = tuple(round(v * scale) for v in (330, 535, 680, 740))
    assert not ImageChops.difference(before.crop(area), line.crop(area)).getbbox(), out
    print("ok divider navigation, typewriter", typewriter)
