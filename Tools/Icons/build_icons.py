#!/usr/bin/env python3
"""Draws the icons that Halo replaced in the strips it inherited, and the flags of the setup.

    pip install pillow resvg-py fonttools skia-pathops
    python build_icons.py LUCIDE_ICONS FLAG_ICONS_4X3 SIMPLE_ICONS INTER

The first three arguments are folders of SVG files, from npm packages: `icons` of lucide-static
1.97.0 (ISC), `flags/4x3` of flag-icons 7.10.0 (MIT) and `icons` of simple-icons 16.42.0 (CC0).
The last one is the variable font of Inter (SIL OFL 1.1), for the few words that are kept as
pictures. The other shapes are drawn below.
"""

import io
import json
import math
import re
import sys
import xml.etree.ElementTree as ElementTree
from pathlib import Path

import pathops
import resvg_py
from fontTools.svgLib import SVGPath
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[2]
APP = ROOT / "rust/crates/vnotch-app/src"

SHEET = """<path d="M26 6h30l22 22v56a6 6 0 0 1-6 6H26a6 6 0 0 1-6-6V12a6 6 0 0 1 6-6z" fill="#f1f4f8" stroke="#b9c2cd" stroke-width="2"/>
<path d="M56 6v16a6 6 0 0 0 6 6h16z" fill="#cdd6e1"/>"""
LINES = '<path d="M30 44h36M30 54h36M30 64h36M30 74h20" stroke="#98a5b5" stroke-width="4" stroke-linecap="round"/>'
PDF = """<rect x="12" y="48" width="58" height="28" rx="6" fill="#e5484d"/>
<path d="M22 69V55h5a4.500 4.500 0 0 1 0 9h-5M38 55v14h4a7 7 0 0 0 0-14zM61 55h-8v14M53 62h6" fill="none" stroke="#fff" stroke-width="3.600" stroke-linecap="round" stroke-linejoin="round"/>"""
ZIP = """<path d="M42 7v44" stroke="#8a7a62" stroke-width="7" stroke-dasharray="5 4"/>
<rect x="34" y="50" width="16" height="22" rx="5" fill="#e0a83c"/><rect x="39" y="60" width="6" height="7" rx="2" fill="#7a5a1c"/>"""
FOLDER = """<path d="M8 24a7 7 0 0 1 7-7h20a7 7 0 0 1 5 2l6 6h35a7 7 0 0 1 7 7v12H8z" fill="#2f8fd8"/>
<rect x="8" y="33" width="80" height="47" rx="7" fill="#5cb8f2"/>"""
# What each cell of the tray stands for, in the order of `TRAY_ICON_*`. None keeps the cell.
TRAY = [
    ("sticky-note", "#ffcf4a", "#f0a51e"),
    ("folder", "#5ab4ff", "#2478e6"),
    ("link", "#4fd0e6", "#1c8fc4"),
    ("globe", "#66d19e", "#249a68"),
    ("image", "#b48cff", "#7a4fe0"),
    None,  # the colour wheel, computed by the application
    ("pen-tool", "#ff9d7a", "#e65f4a"),
    ("terminal", "#4a4d57", "#22242b"),
    SHEET + LINES,
    SHEET + PDF,
    SHEET + ZIP,
    ("music", "#ff8a9a", "#e0405f"),
    ("video", "#9a86f5", "#6446cf"),
    FOLDER,
]
# Cells of 80 pixels in the monochrome strips: icon, size, stroke, mirrored.
CELLS = {
    "mixer-icons.png": {2: ("list", 66, 1.8, False), 3: ("volume-2", 60, 1.7, False), 4: ("arrow-up-to-line", 58, 1.5, False)},
    "settings-icons.png": {
        7: ("search", 64, 1.7, True),
        9: ("languages", 62, 2.4, False),
        12: ("cpu", 64, 1.9, False),
        13: ("refresh-cw", 62, 1.9, False),
        15: ("search", 64, 1.9, True),
    },
}
# Marks of services, drawn over the ink of the cell they replace: mark and size.
MARKS = {
    "settings-icons.png": {17: ("github", 64), 18: ("facebook", 64), 19: ("discord", 64)},
    "spotlight-brands.png": {2: ("claude", 80)},
    "usage-icons.png": {1: ("claude", 64)},
}
# Outlines of the title bar of the settings, which change into one another: icon, stroke, mirrored.
OUTLINES = {
    "Searching": ("search", 1.35, True),
    "Spotlight": ("search", 1.35, True),
    "Translation": ("languages", 1.9, False),
    "Performance": ("cpu", 1.4, False),
    "Updates": ("refresh-cw", 1.3, False),
}
WAVE = 1.9  # pixels
FLAGS = dict(ar="sa", de="de", en="us", es="es", fr="fr", hi="in", id="id", it="it", ja="jp", ko="kr", nl="nl", pl="pl", pt="br", ru="ru", tr="tr", vi="vn", zh="cn")


def render(svg):
    return Image.open(io.BytesIO(bytes(resvg_py.svg_to_bytes(svg_string=svg)))).convert("RGBA")


def inner(path):
    text = re.sub(r"<!--.*?-->", "", path.read_text(encoding="utf-8"), flags=re.S)
    return re.sub(r"^.*?<svg[^>]*>|</svg>\s*$", "", text, flags=re.S)


def lucide(icons, name, size, stroke, box, mirrored=False):
    at = (box - size) / 2
    flip = f"translate({box},0) scale(-1,1)" if mirrored else ""
    return (
        f'<g transform="{flip} translate({at},{at}) scale({size / 24})" fill="none" stroke="#fff" '
        f'stroke-width="{stroke}" stroke-linecap="round" stroke-linejoin="round">{inner(icons / f"{name}.svg")}</g>'
    )


def tray(icons):
    path = APP / "tray-app-icons.png"
    strip = Image.open(path).convert("RGBA")
    for index, cell in enumerate(TRAY):
        if cell is None:
            continue
        if isinstance(cell, tuple):
            name, top, bottom = cell
            cell = (
                f'<linearGradient id="g" x2="0" y2="1"><stop stop-color="{top}"/><stop offset="1" stop-color="{bottom}"/></linearGradient>'
                f'<rect x="5" y="5" width="86" height="86" rx="20" fill="url(#g)"/>{lucide(icons, name, 54, 2.2, 96)}'
            )
        picture = render(f'<svg xmlns="http://www.w3.org/2000/svg" width="96" height="96">{cell}</svg>')
        strip.paste(picture, (index * 96, 0))
    strip.save(path, optimize=True)


def replace(strip, index, body):
    """Puts white shapes in a cell, with the colour and the strength of its old ink."""
    box = (index * 80, 0, index * 80 + 80, 80)
    ink = max(strip.crop(box).get_flattened_data(), key=lambda pixel: pixel[3])
    shape = render(f'<svg xmlns="http://www.w3.org/2000/svg" width="80" height="80">{body}</svg>')
    new = Image.new("RGBA", (80, 80), (*ink[:3], 0))
    new.putalpha(shape.getchannel("A").point(lambda value: round(value * ink[3] / 255)))
    strip.paste(new, box)


def strips(icons, marks):
    for file in sorted({*CELLS, *MARKS}):
        path = APP / file
        strip = Image.open(path).convert("RGBA")
        for index, (name, size, stroke, mirrored) in CELLS.get(file, {}).items():
            replace(strip, index, lucide(icons, name, size, stroke, 80, mirrored))
        for index, (name, size) in MARKS.get(file, {}).items():
            at = (80 - size) / 2
            shape = inner(marks / f"{name}.svg")
            replace(strip, index, f'<g transform="translate({at},{at}) scale({size / 24})" fill="#fff">{shape}</g>')
        strip.save(path, optimize=True)


def outline(icons, name, stroke, mirrored):
    """The filled shape of an icon in the 56 units of the title bar, 48 of them inked, as polygons."""
    shape = pathops.Path()
    SVGPath(str(icons / f"{name}.svg")).draw(shape.getPen())
    shape.stroke(stroke, pathops.LineCap.ROUND_CAP, pathops.LineJoin.ROUND_JOIN, 4)
    shape.convertConicsToQuads()
    shape.simplify(fix_winding=True)
    left, top, right, bottom = shape.bounds
    scale = 48 / max(right - left, bottom - top)

    def place(x, y):
        x, y = (x - (left + right) / 2) * scale, (y - (top + bottom) / 2) * scale
        return 28 - x if mirrored else 28 + x, 28 + y

    polygons = []
    for contour in shape.contours:
        points = []
        for verb, ends in contour.segments:
            ends = [place(*end) for end in ends]
            if verb in ("moveTo", "lineTo"):
                points.append(ends[0])
            elif verb == "qCurveTo":
                # Points between two controls are implied halfway.
                controls = ends[:-1]
                for index, control in enumerate(controls):
                    last = index + 1 == len(controls)
                    after = controls[index + 1] if not last else ends[-1]
                    end = after if last else tuple((a + b) / 2 for a, b in zip(control, after))
                    start = points[-1]
                    steps = max(1, math.ceil(math.dist(start, control) + math.dist(control, end)))
                    for step in range(1, steps + 1):
                        t = step / steps
                        points.append(tuple((1 - t) ** 2 * a + 2 * t * (1 - t) * b + t * t * c for a, b, c in zip(start, control, end)))
            elif verb != "closePath":
                raise ValueError(verb)
        polygons.append([round(value, 5) for point in points for value in point])
    return sorted(polygons, key=len, reverse=True)


def outlines(icons):
    path = APP / "settings-header.json"
    shapes = json.loads(path.read_text(encoding="utf-8"))
    for section, (name, stroke, mirrored) in OUTLINES.items():
        shapes[section] = outline(icons, name, stroke, mirrored)
    rows = (
        f'  "{section}": [\n' + ",\n".join("    " + json.dumps(polygon, separators=(",", ":")) for polygon in shape) + "\n  ]"
        for section, shape in shapes.items()
    )
    path.write_text("{\n" + ",\n".join(rows) + "\n}\n", encoding="utf-8")


def words(inter):
    """The idle player, the months and the days, at four times their size on the screen."""
    path = APP / "icons.png"
    strip = Image.open(path).convert("RGBA")

    def put(text, box, size, origin, centred):
        left, top, width, height = box
        old = strip.crop((left, top, left + width, top + height))
        ink = max(old.get_flattened_data(), key=lambda pixel: pixel[3])
        mask = Image.new("L", (width * 4, height * 4), 0)
        font = ImageFont.truetype(inter, size * 4)
        font.set_variation_by_axes([24, 700])
        at = (width * 2 if centred else origin[0] * 4, origin[1] * 4)
        ImageDraw.Draw(mask).text(at, text, font=font, fill=255, anchor="ms" if centred else "ls")
        mask = mask.resize((width, height), Image.BOX).point(lambda value: round(value * ink[3] / 255))
        new = Image.new("RGBA", (width, height), (*ink[:3], 0))
        new.putalpha(mask)
        strip.paste(new, (left, top))

    for index, (text, size, baseline) in enumerate((("No media playing", 54.2, 60), ("Artist name", 42.6, 50), ("0:00", 42.6, 48))):
        put(text, (index * 528, 144, 528, 112), size, (8, baseline), False)
    for index, text in enumerate("Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec".split()):
        put(text, (index * 168, 256, 168, 96), 58.1, (0, 69.5), True)
    for index in range(31):
        put(str(index + 1), (index % 16 * 96, 352 + index // 16 * 80, 96, 80), 50.4, (0, 58.5), True)
    strip.save(path, optimize=True)


def wave(flat):
    """A flag in the wind: every column slides along a sine and gets a little light or shadow."""
    width, height, scale = 64 * 4, 48 * 4, 4
    margin, cloth = 2 * scale, height - 4 * scale
    flat = flat.convert("RGB").resize((width, cloth), Image.LANCZOS)
    result = Image.new("RGBA", (width, height), (0, 0, 0, 0))
    for x in range(width):
        phase = 2 * math.pi * x / width
        light = 1 + 0.10 * math.cos(phase + 0.4)
        column = flat.crop((x, 0, x + 1, cloth)).point(lambda value, light=light: min(255, round(value * light)))
        result.paste(column, (x, margin - round(WAVE * scale * math.sin(phase + 0.35))))
    return result.resize((64, 48), Image.LANCZOS)


def flags(folder):
    for language, country in FLAGS.items():
        svg = (folder / f"{country}.svg").read_text(encoding="utf-8")
        svg = re.sub(r"<svg ", '<svg width="256" height="192" ', svg, count=1)
        wave(render(svg)).save(ROOT / f"Assets/Flags/flag_{language}.png", optimize=True)


if __name__ == "__main__":
    lucide_icons, flag_icons, simple_icons, inter_font = map(Path, sys.argv[1:5])
    tray(lucide_icons)
    strips(lucide_icons, simple_icons)
    outlines(lucide_icons)
    words(inter_font)
    flags(flag_icons)
