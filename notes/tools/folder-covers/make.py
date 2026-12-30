"""The built-in folder covers (assets/folder-covers/*.jpg): drawn here, project artwork. python3 tools/folder-covers/make.py"""
import math, pathlib, random
from PIL import Image, ImageChops, ImageDraw, ImageFilter
W, H, S = 720, 864, 2
w, h = W * S, H * S
out = pathlib.Path(__file__).resolve().parents[2] / 'assets/folder-covers'
def rgb(x): return tuple(int(x[i:i + 2], 16) for i in (0, 2, 4))
def ramp(a, b, size=(w, h)):
    g = Image.linear_gradient('L').resize(size); return Image.composite(Image.new('RGB', size, rgb(b)), Image.new('RGB', size, rgb(a)), g)
def grain(im, k=0.05): return Image.blend(im, Image.merge('RGB', [Image.effect_noise(im.size, 60)] * 3), k)
def save(im, name): grain(im.resize((W, H), Image.LANCZOS), 0.035).save(out / f'{name}.jpg', quality=86)
def hills(im, layers, seed):
    r = random.Random(seed)
    for base, amp, col in layers:
        a, b, c = r.random() * 6, r.random() * 6, 0.8 + r.random() * 0.8
        pts = [(x, h * base + h * amp * (math.sin(x / w * 3.2 * c + a) + 0.45 * math.sin(x / w * 7 * c + b))) for x in range(0, w + 8, 8)]
        ImageDraw.Draw(im).polygon(pts + [(w, h), (0, h)], fill=rgb(col))
def glow(im, x, y, r, col, blur, a=255):
    m = Image.new('L', im.size, 0); ImageDraw.Draw(m).ellipse([x - r, y - r, x + r, y + r], fill=a); m = m.filter(ImageFilter.GaussianBlur(blur))
    im.paste(Image.new('RGB', im.size, rgb(col)), (0, 0), m)

im = ramp('f9dcc0', 'f3b48e'); glow(im, w * .68, h * .27, w * .13, 'fff3df', 4)
hills(im, [(.46, .035, 'eba37c'), (.57, .045, 'd98462'), (.69, .04, 'b9634c'), (.82, .04, '8a4640')], 4); save(im, 'dunes')

im = ramp('16244a', '45598f'); r = random.Random(3); d = ImageDraw.Draw(im)
for _ in range(150):
    x, y, q = r.random() * w, r.random() ** 1.4 * h * .62, r.choice([1, 1, 2, 2, 3]) * S * .7; d.ellipse([x - q, y - q, x + q, y + q], fill=rgb(r.choice(['ffffff', 'cdd8f5', 'fdeec8'])))
glow(im, w * .3, h * .25, w * .13, 'f7e9bd', 60, 110); glow(im, w * .3, h * .25, w * .085, 'fbf0cf', 3)
hills(im, [(.6, .03, '34477a'), (.7, .035, '26375f'), (.83, .03, '182444')], 9); save(im, 'night')

im = Image.new('RGB', (w, h), rgb('b9d3c2')); base = ImageDraw.Draw(im); r = random.Random(12)
def leaf(cx, cy, L, ang, col, vein):
    n = 40; pts = []
    for side in (1, -1):
        rng = range(n + 1) if side == 1 else range(n, -1, -1)
        for i in rng:
            t = i / n; q = side * L * .23 * math.sin(math.pi * t ** .8); pts.append((cx + (t * L) * math.cos(ang) - q * math.sin(ang), cy + (t * L) * math.sin(ang) + q * math.cos(ang)))
    base.polygon(pts, fill=rgb(col)); base.line([(cx, cy), (cx + L * math.cos(ang), cy + L * math.sin(ang))], fill=rgb(vein), width=3 * S)
for i in range(46):
    c, v = r.choice([('2f6650', '5c8d75'), ('4c8467', '7dab90'), ('8bb69a', 'b2d0bb'), ('eef3e4', 'cfdccb'), ('e8a87f', 'f2c7a9')]); leaf(r.random() * w * 1.1 - w * .05, r.random() * h * 1.1 - h * .05, w * (.2 + .16 * r.random()), r.random() * 6.28, c, v)
save(im, 'leaves')

im = Image.new('RGB', (w, h), rgb('f3e8d3')); d = ImageDraw.Draw(im)
for i, c in enumerate(['24506b', '3f8a8c', 'f0c05a', 'e8884f', 'c94f43', 'f3e8d3']):
    q = w * (1.02 - i * .15); d.ellipse([w - q, h - q, w + q, h + q], fill=rgb(c))
for i, c in enumerate(['e8884f', 'f0c05a', 'f3e8d3']):
    q = w * (.40 - i * .11); d.ellipse([-q, -q, q, q], fill=rgb(c))
save(im, 'arcs')

im = ramp('a9b8ff', 'ffd6c9')
for x, y, q, c in [(.15, .2, .42, '7c8cf8'), (.85, .3, .4, 'f6a6d8'), (.3, .75, .45, 'ffc59b'), (.9, .85, .35, 'c3a6ff'), (.55, .5, .22, 'ffffff')]: glow(im, w * x, h * y, w * q, c, 190, 215)
save(im, 'haze')

im = Image.new('RGB', (w, h), rgb('f6f1e7')); d = ImageDraw.Draw(im); r = random.Random(8)
for _ in range(210):
    x, y, q, a = r.random() * w, r.random() * h, w * (.012 + .03 * r.random()), r.random() * 6.28
    d.polygon([(x + q * (.6 + .7 * r.random()) * math.cos(a + k * 1.256), y + q * (.6 + .7 * r.random()) * math.sin(a + k * 1.256)) for k in range(5)], fill=rgb(r.choice(['d9795d', '35606e', 'e6b566', '8fae9b', '3a3a44', 'e9c9bb'])))
save(im, 'terrazzo')

step = w / 9; im = Image.new('RGB', (w, h), rgb('fbf7ee')); m = Image.new('L', (w, h), 0); n = Image.new('L', (w, h), 0)
for i in range(0, 14, 2):
    ImageDraw.Draw(m).rectangle([i * step, 0, (i + 1) * step, h], fill=105); ImageDraw.Draw(n).rectangle([0, i * step, w, (i + 1) * step], fill=105)
for k in (m, n): im.paste(Image.new('RGB', (w, h), rgb('5b86c4')), (0, 0), k)
save(im, 'gingham')

im = Image.new('RGB', (w, h), rgb('23413a')); d = ImageDraw.Draw(im); q = w / 6; row = 0; y = h + q
rows = []
while y > -q: rows.append((y, row)); y -= q / 2; row += 1
for y, row in reversed(rows):
    for i in range(-1, 8):
        x = i * q + (q / 2 if row % 2 else 0)
        for k, c in enumerate(['d8b26a', '23413a', '2f594e', 'd8b26a', '23413a']):
            z = q / 2 * (1 - k * .19); d.ellipse([x - z, y - z, x + z, y + z], fill=rgb(c))
save(im, 'scales')
