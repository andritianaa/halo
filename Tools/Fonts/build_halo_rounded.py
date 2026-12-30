#!/usr/bin/env python3
"""Builds Fonts/HaloRounded-Heavy.ttf from the variable font of Inter.

    pip install fonttools skia-pathops
    python build_halo_rounded.py Inter[opsz,wght].ttf ../../Fonts/HaloRounded-Heavy.ttf

Source: https://github.com/google/fonts/tree/main/ofl/inter (SIL Open Font License 1.1, no
Reserved Font Name). The result is a modified version under the same licence, with its own
name: a heavy weight, round corners, and the vertical metrics the interface of Halo is laid
out on (ascent 1950, descent 494, 2048 units per em).
"""

import hashlib
import math
import sys

import pathops
from fontTools.misc.transform import Transform
from fontTools.otlLib.builder import ChainContextSubstBuilder, ChainContextualRule, SingleSubstBuilder
from fontTools.pens.cu2quPen import Cu2QuPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.subset import Options, Subsetter
from fontTools.ttLib import TTFont
from fontTools.ttLib.tables import otTables
from fontTools.ttLib.tables._g_l_y_f import Glyph
from fontTools.varLib.instancer import OverlapMode, instantiateVariableFont

SOURCE_SHA256 = "29160a80ff49ddcab2c97711247e08b1fab27a484a329ce8b813d820dc559031"
FAMILY, STYLE, VERSION = "Halo Rounded", "Heavy", "1.000"
WEIGHT, OPTICAL_SIZE = 850, 16
EM, ASCENT, DESCENT = 2048, 1950, 494
SCALE = 0.978  # height of the capitals: 1457 units, round ends included
# Added to the advances, so that lines are as long as the layout of Halo expects.
TRACKING = -36
TRACKING_DIGITS, TRACKING_TABULAR = 12, 40
TRACKING_STOPS = -90  # . , : ; ' and the like
SPACE = 1.1  # width of the space, next to the other advances
RADIUS = 178  # half a stem: the end of a stroke becomes a half circle
SQUARE = 1.06  # above 1, a corner is a little fuller than a circle
DIGITS = ("zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine")
STOPS = ("period", "comma", "colon", "semicolon", "ellipsis", "quotesingle", "quoteright", "periodcentered")
FEATURES = ["kern", "mark", "mkmk", "ccmp", "locl", "tnum", "pnum", "calt"]


def lerp(a, b, t):
    return (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t)


def dist(a, b):
    return math.hypot(b[0] - a[0], b[1] - a[1])


def unit(a, b):
    d = dist(a, b)
    return ((b[0] - a[0]) / d, (b[1] - a[1]) / d)


def split(curve, t):
    """De Casteljau, for lines, quadratics and cubics alike."""
    left, right, points = [curve[0]], [curve[-1]], list(curve)
    while len(points) > 1:
        points = [lerp(a, b, t) for a, b in zip(points, points[1:])]
        left.append(points[0])
        right.append(points[-1])
    return left, right[::-1]


def point(curve, t):
    return split(curve, t)[0][-1]


def length(curve, steps=16):
    points = [point(curve, i / steps) for i in range(steps + 1)]
    return sum(dist(a, b) for a, b in zip(points, points[1:]))


def start_dir(curve):
    return next(unit(curve[0], p) for p in curve[1:] if dist(curve[0], p) > 0.01)


def end_dir(curve):
    return next(unit(p, curve[-1]) for p in curve[-2::-1] if dist(p, curve[-1]) > 0.01)


def turn(a, b):
    """Angle from a to b; negative turns right, towards the ink of a TrueType contour."""
    return math.atan2(a[0] * b[1] - a[1] * b[0], a[0] * b[0] + a[1] * b[1])


def cut_start(chain, amount):
    chain = list(chain)
    while len(chain) > 1 and length(chain[0]) <= amount:
        amount -= length(chain.pop(0))
    low, high = 0.0, 1.0
    for _ in range(24):
        mid = (low + high) / 2
        low, high = (mid, high) if length(split(chain[0], mid)[0]) < amount else (low, mid)
    chain[0] = split(chain[0], low)[1]
    return chain


def cut_end(chain, amount):
    back = cut_start([c[::-1] for c in reversed(chain)], amount)
    return [c[::-1] for c in reversed(back)]


def contours(path):
    current, last = [], None
    for verb, points in path:
        if verb == pathops.PathVerb.MOVE:
            current, last = [], points[0]
        elif verb == pathops.PathVerb.CLOSE:
            if current and dist(last, current[0][0]) > 0.01:
                current.append([last, current[0][0]])
            yield [c for c in current if length(c, 4) > 0.5]
        else:
            current.append([last, *points])
            last = points[-1]


def round_contour(curves, radius):
    count = len(curves)
    if count < 2:
        return curves
    turns = [turn(end_dir(curves[i - 1]), start_dir(curves[i])) for i in range(count)]
    corners = [i for i in range(count) if abs(turns[i]) > math.radians(22)]
    if not corners:
        return curves
    # Everything between two corners is one smooth chain.
    chains = []
    for at, start in enumerate(corners):
        end = corners[(at + 1) % len(corners)]
        size = (end - start) % count or count
        chains.append([curves[(start + k) % count] for k in range(size)])
    sizes = [sum(map(length, chain)) for chain in chains]
    convex = [turns[i] < 0 for i in corners]
    trims = []
    for at, start in enumerate(corners):
        if not convex[at]:
            trims.append(0.0)
            continue
        wanted = min(radius * math.tan(min(abs(turns[start]), 3.0) / 2), radius * 1.6)
        before, after = (at - 1) % len(corners), (at + 1) % len(corners)
        limit_before = sizes[before] * (0.49 if convex[before] else 0.85)
        limit_after = sizes[at] * (0.49 if convex[after] else 0.85)
        trims.append(min(wanted, limit_before, limit_after) if min(sizes[before], sizes[at]) > 4 else 0.0)
    for at, chain in enumerate(chains):
        after = (at + 1) % len(corners)
        if trims[at] > 0.5:
            chain = cut_start(chain, trims[at])
        if trims[after] > 0.5:
            chain = cut_end(chain, trims[after])
        chains[at] = chain
    result = []
    for at, chain in enumerate(chains):
        result += chain
        after = (at + 1) % len(corners)
        if trims[after] <= 0.5:
            continue
        a, b = chain[-1][-1], chains[after][0][0]
        da, db = end_dir(chain[-1]), start_dir(chains[after][0])
        angle = abs(turn(da, db))
        if angle < math.radians(3):
            result.append([a, b])
            continue
        # Handles of the arc that meets both sides, for a chord of this length.
        arc = dist(a, b) / (2 * math.sin(angle / 2))
        handle = 4 / 3 * math.tan(angle / 4) * arc * SQUARE
        result.append([
            a,
            (a[0] + da[0] * handle, a[1] + da[1] * handle),
            (b[0] - db[0] * handle, b[1] - db[1] * handle),
            b,
        ])
    return result


def draw(curves, pen):
    pen.moveTo(curves[0][0])
    for curve in curves:
        {2: pen.lineTo, 3: pen.qCurveTo, 4: pen.curveTo}[len(curve)](*curve[1:])
    pen.closePath()


def rounded(glyphs, name, scale, radius, shift):
    path = pathops.Path()
    glyphs[name].draw(TransformPen(path.getPen(glyphSet=glyphs), Transform(scale, 0, 0, scale, shift, 0)))
    path.simplify(fix_winding=True, keep_starting_points=True, clockwise=True)
    pen = TTGlyphPen(None)
    quadratic = Cu2QuPen(pen, max_err=0.8, reverse_direction=False)
    for curves in contours(path):
        if curves:
            draw(round_contour(curves, radius) if radius else curves, quadratic)
    return pen.glyph()


# Signs of the interface that Inter does not have, drawn here in font units.


def disc(path, x, y, r):
    pen, k = path.getPen(), r * 0.5523
    pen.moveTo((x + r, y))
    pen.curveTo((x + r, y - k), (x + k, y - r), (x, y - r))
    pen.curveTo((x - k, y - r), (x - r, y - k), (x - r, y))
    pen.curveTo((x - r, y + k), (x - k, y + r), (x, y + r))
    pen.curveTo((x + k, y + r), (x + r, y + k), (x + r, y))
    pen.closePath()


def polygon(*points):
    path = pathops.Path()
    pen = path.getPen()
    pen.moveTo(points[0])
    for p in points[1:]:
        pen.lineTo(p)
    pen.closePath()
    return path


def line(width, *points):
    path = pathops.Path()
    pen = path.getPen()
    pen.moveTo(points[0])
    for p in points[1:]:
        pen.lineTo(p)
    pen.endPath()
    path.stroke(width, pathops.LineCap.ROUND_CAP, pathops.LineJoin.ROUND_JOIN, 4)
    path.convertConicsToQuads()
    return path


def union(*paths):
    result = pathops.Path()
    for path in paths:
        result = pathops.op(result, path, pathops.PathOp.UNION)
    return result


def difference(a, b):
    return pathops.op(a, b, pathops.PathOp.DIFFERENCE)


def signs():
    full, bite = pathops.Path(), pathops.Path()
    disc(full, 900, 720, 640)
    disc(bite, 1190, 930, 560)
    yield 0x263E, "moon", difference(full, bite), 1700, 60

    dome = pathops.Path()
    disc(dome, 900, 640, 680)
    dome = difference(dome, polygon((0, -200), (0, 640), (1800, 640), (1800, -200)))
    stick = line(150, (900, 1340), (900, 100), (860, 20), (780, -10), (700, 20), (660, 110))
    yield 0x2602, "umbrella", union(dome, stick), 1800, 40

    arms = []
    for k in range(6):
        angle = math.radians(60 * k + 30)
        def at(r, side=0.0, angle=angle):
            return (900 + r * math.cos(angle) - side * math.sin(angle), 720 + r * math.sin(angle) + side * math.cos(angle))
        arms.append(line(140, (900, 720), at(660)))
        arms.append(line(120, at(600, 190), at(400), at(600, -190)))
    yield 0x2744, "snowflake", union(*arms), 1800, 0

    box = polygon((200, 0), (200, 1360), (1560, 1360), (1560, 0))
    hole = polygon((350, 150), (350, 1210), (1410, 1210), (1410, 150))
    yield 0x2610, "ballotbox", difference(box, hole), 1760, 150
    tick = line(190, (520, 690), (790, 410), (1260, 960))
    yield 0x2611, "ballotboxwithcheck", difference(box, tick), 1760, 150

    yield 0x25B8, "smalltriangleright", polygon((240, 180), (240, 1140), (980, 660)), 1140, 90
    yield 0x25BE, "smalltriangledown", polygon((130, 960), (1090, 960), (610, 220)), 1220, 90


def raise_colon_between_digits(font):
    """Keeps one contextual rule: 18:42 has its colon at mid height."""
    gsub = font["GSUB"].table
    glyphs = set(font.getGlyphOrder())
    digits = {f"{d}{s}" for d in DIGITS for s in ("", ".tf")} & glyphs
    swap = SingleSubstBuilder(font, None)
    swap.mapping = {"colon": "colon.case"}
    swap.lookup_index = len(gsub.LookupList.Lookup)
    rule = ChainContextSubstBuilder(font, None)
    rule.rules.append(ChainContextualRule([digits], [{"colon"}], [digits], [[swap]]))
    rule.lookup_index = swap.lookup_index + 1
    gsub.LookupList.Lookup += [swap.build(), rule.build()]
    gsub.LookupList.LookupCount = len(gsub.LookupList.Lookup)
    for record in gsub.FeatureList.FeatureRecord:
        if record.FeatureTag == "calt":
            record.Feature.LookupListIndex = [rule.lookup_index]
            record.Feature.LookupCount = 1


def scale_positions(table, scale):
    """Kerning and accents follow the outlines."""
    seen = set()

    def walk(node):
        if id(node) in seen:
            return
        seen.add(id(node))
        if isinstance(node, list):
            for item in node:
                walk(item)
        elif isinstance(node, dict):
            for item in node.values():
                walk(item)
        elif isinstance(node, otTables.Anchor):
            node.XCoordinate = round(node.XCoordinate * scale)
            node.YCoordinate = round(node.YCoordinate * scale)
        elif type(node).__name__ == "ValueRecord":
            for key, value in vars(node).items():
                if isinstance(value, int):
                    setattr(node, key, round(value * scale))
        elif hasattr(node, "__dict__"):
            if hasattr(node, "ensureDecompiled"):
                node.ensureDecompiled()
            for item in list(vars(node).values()):
                if not isinstance(item, (int, float, str, bytes)):
                    walk(item)

    walk(table.LookupList)


def build(source, target):
    with open(source, "rb") as file:
        if hashlib.sha256(file.read()).hexdigest() != SOURCE_SHA256:
            print("warning: this is not the version of Inter the shipped font was made from", file=sys.stderr)
    font = TTFont(source, recalcTimestamp=False)
    font = instantiateVariableFont(font, {"wght": WEIGHT, "opsz": OPTICAL_SIZE}, overlap=OverlapMode.KEEP_AND_SET_FLAGS)
    options = Options(layout_features=FEATURES, name_IDs=["*"], notdef_outline=True, glyph_names=True, hinting=False)
    subsetter = Subsetter(options)
    subsetter.populate(unicodes=font.getBestCmap().keys(), glyphs=["colon.case"])
    subsetter.subset(font)
    raise_colon_between_digits(font)

    scale = SCALE * EM / font["head"].unitsPerEm
    scale_positions(font["GPOS"].table, scale)
    cmap = font.getBestCmap()
    # Blocks and box drawings must keep touching each other.
    square = {name for code, name in cmap.items() if 0x2500 <= code <= 0x259F}
    glyphs, metrics = font.getGlyphSet(), font["hmtx"].metrics
    drawn = {}
    for name in font.getGlyphOrder():
        advance = metrics[name][0]
        base = name.split(".")[0]
        # On both sides of digits and stops; letters keep their place, for their accents.
        shift = 0
        if advance < 200 or name in square:
            tracking = 0
        elif base in DIGITS:
            tracking = TRACKING_TABULAR if name.endswith(".tf") else TRACKING_DIGITS
            shift = tracking / 2
        elif base in STOPS:
            tracking = TRACKING_STOPS
            shift = tracking / 2
        else:
            tracking = TRACKING
        width = round(advance * scale) + tracking
        if name in (cmap[0x20], cmap[0xA0]):
            width = round(width * SPACE)
        drawn[name] = (width, rounded(glyphs, name, scale, 0 if name in square else RADIUS, shift))
    order = font.getGlyphOrder()
    for code, name, path, width, radius in signs():
        path.simplify(fix_winding=True, keep_starting_points=True, clockwise=True)
        pen = TTGlyphPen(None)
        for curves in contours(path):
            draw(round_contour(curves, radius) if radius else curves, Cu2QuPen(pen, max_err=0.8))
        drawn[name] = (width, pen.glyph())
        order = [*order, name]
        for table in font["cmap"].tables:
            if table.isUnicode():
                table.cmap[code] = name
    font.setGlyphOrder(order)
    glyf = font["glyf"]
    glyf.glyphOrder = order
    for name, (width, glyph) in drawn.items():
        glyf[name] = glyph if glyph.numberOfContours else Glyph()
        glyph.recalcBounds(glyf)
        metrics[name] = (width, getattr(glyph, "xMin", 0) or 0)
    font["maxp"].numGlyphs = len(order)

    head, hhea, os2, post = font["head"], font["hhea"], font["OS/2"], font["post"]
    head.unitsPerEm = EM
    head.fontRevision = float(VERSION)
    head.macStyle = 0
    hhea.ascent, hhea.descent, hhea.lineGap = ASCENT, -DESCENT, 0
    os2.sTypoAscender, os2.sTypoDescender, os2.sTypoLineGap = ASCENT, -DESCENT, 0
    os2.usWinAscent, os2.usWinDescent = ASCENT, DESCENT
    os2.sCapHeight, os2.sxHeight = round(os2.sCapHeight * scale), round(os2.sxHeight * scale)
    os2.usWeightClass = 800
    os2.fsSelection = 1 << 6
    os2.achVendID = "HALO"
    post.underlinePosition, post.underlineThickness = round(post.underlinePosition * scale), round(post.underlineThickness * scale)

    names = font["name"]
    copyright = names.getDebugName(0)
    names.names = []
    for key, value in {
        0: f"{copyright}. Modified for Halo in 2026 as {FAMILY}.",
        1: f"{FAMILY} {STYLE}",
        2: "Regular",
        3: f"{VERSION};HALO;HaloRounded-{STYLE}",
        4: f"{FAMILY} {STYLE}",
        5: f"Version {VERSION}",
        6: f"HaloRounded-{STYLE}",
        10: "A modified version of Inter, heavier and with round corners. Not made or endorsed by the authors of Inter.",
        13: "This Font Software is licensed under the SIL Open Font License, Version 1.1.",
        14: "https://openfontlicense.org",
        16: FAMILY,
        17: STYLE,
    }.items():
        names.setName(value, key, 3, 1, 0x409)
    for tag in ("STAT", "gasp", "prep"):
        if tag in font:
            del font[tag]
    post.formatType = 3.0
    font.save(target)
    print(f"{target}: {len(order)} glyphs")


if __name__ == "__main__":
    build(*sys.argv[1:3])
