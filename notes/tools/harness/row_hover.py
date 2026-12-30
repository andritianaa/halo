"""A sidebar row hovered keeps its name and icon at the same height (the user, 2026-12-16: 「上下会动一下」).
The hover fades in "…" (and a folder's "+") and the name gives way to them, so its cut moves left; that is
meant. What must not move is the line: GPUI sets a line's baseline by the tallest font in the part shown,
and a name cut after a full-width bracket (PingFang) at rest and before it hovered dropped half a point.

Each look (light, dark) runs in a temporary library: names of several lengths around a bracket and a Latin
word, in an open folder and at the top, a folder named the same way, and a plain Chinese name. It shoots
the sidebar at rest and with the pointer on each row, and compares the vertical middle of the name's first
characters and of the icon with the shot at rest. Build with --release --features devtools.
HALO_NOTES_KEEP_TEST_DIRS=1 keeps the shots; `PLACE="x y"` puts the window there first.
"""
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from PIL import Image
from hlib import scratch_dir

here = Path(__file__).resolve().parent
work = scratch_dir("halo-row-hover-")
PLACE = os.environ.get("PLACE", "1935 -300")
NAMES = ["有史以来最成功的桌面软件（Mac ／ Windows）", "有史以来最成功的桌面软（Mac ／ Windows）",
         "有史以来最成功的桌面（Mac ／ Windows）", "有史以来最成功的桌（Mac ／ Windows）", "有史以来最成功的桌面软件是怎样炼成的"]
TOP = "最成功的桌面软件清单（Mac ／ Windows）"
FOLDER = "桌面软件调研（Mac ／ Windows）资料"
INNER = "调研"


def library(src, look):
    (src / ".halo").mkdir(parents=True)
    (src / ".halo" / "preferences.json").write_text(json.dumps({"theme": "feishu", "feishu": True, "appearance": look, "english": False, "language": "zh", "seen_version": "9.9.9", "auto_update": False, "quick_hotkey": False, "remote_images": False}))
    (src / ".halo" / "settings.json").write_text(json.dumps({"sidebar_width": 274.48438, "folders_first": True}))
    (src / INNER).mkdir()
    for n in NAMES: (src / INNER / f"{n}.md").write_text(f"# {n}\n")
    (src / f"{TOP}.md").write_text(f"# {TOP}\n")
    (src / FOLDER).mkdir()
    (src / FOLDER / "里面.md").write_text("# 里面\n")
    return src


def middle(img, x0, x1, y, k):
    """The vertical middle (points) of the ink in columns x0..x1 of the row centred on y, weighted by how
    far each pixel stands off the row's ground (sampled at the band's right end, above the text)."""
    part = img.crop((int(x0 * k), int((y - 12) * k), int(x1 * k), int((y + 12) * k)))
    w, h = part.size
    px = part.load()
    ground = sum(px[w - 1, 1])
    total = weighted = 0
    for yy in range(h):
        for xx in range(w):
            v = abs(sum(px[xx, yy]) - ground)
            if v > 150: total += v; weighted += v * yy
    return weighted / total / k + y - 12 if total else None


def run(look):
    out = work / look
    away = "move 900 600\nwait 900"
    rows = [*NAMES, TOP, FOLDER, "lib"]
    steps = [f"place {PLACE}", "resize 1000 640", "wait 2500", f"row {INNER}", "wait 1000", away, "shot rest"]
    for i, n in enumerate(rows): steps += [f"hoverrow {n}", "wait 900", f"shot h{i}", away]
    (work / f"{look}.txt").write_text("\n".join(steps + ["quit"]) + "\n")
    r = subprocess.run([sys.executable, str(here / "run.py"), str(work / f"{look}.txt"), str(library(work / f"src-{look}", look)), str(out)],
                       env=dict(os.environ, FDL_NOBLINK="1"), timeout=240)
    log = (out / "log").read_text(errors="replace") if (out / "log").exists() else ""
    assert r.returncode == 0, log[-800:]
    rest = Image.open(out / "rest.png").convert("RGB")
    k = rest.width / 1000
    moved = []
    for i, n in enumerate(rows):
        m = re.search(r'devtools: hoverrow "' + re.escape(n) + r'" at (\S+) (\S+)', log)
        y = float(m.group(2))
        hovered = Image.open(out / f"h{i}.png").convert("RGB")
        # where the row's text starts: right of its icon, which sits deeper in an open folder
        start = next(x for x in range(int(8 * k), int(120 * k)) if any(abs(sum(rest.getpixel((x, int((y + d) * k)))) - sum(rest.getpixel((int(250 * k), int((y - 11) * k))))) > 150 for d in range(-6, 7)))
        icon_end = start / k + (24 if n != "lib" else 0)
        for part, (x0, x1) in (("name", (icon_end + 4, icon_end + 64)), ("icon", (start / k, start / k + 20))):
            # a folder's icon turns into its chevron on hover: another picture, not a move
            if n in ("lib", FOLDER) and part == "icon": continue
            a, b = middle(rest, x0, x1, y, k), middle(hovered, x0, x1, y, k)
            print(f"{look} {n} {part}: {a:.2f} → {b:.2f}")
            if abs(a - b) > 0.05: moved.append(f"{n} {part} {a:.2f}→{b:.2f}")
    assert not moved, f"{look}: hovering moved {moved}"
    left = subprocess.run(["pgrep", "-fl", "halo_notes"], capture_output=True, text=True).stdout
    assert str(out / "lib") not in left, f"still running: {left}"


for look in ("light", "dark"): run(look)
print("ok")
