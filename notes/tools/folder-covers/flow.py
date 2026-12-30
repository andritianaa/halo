"""The flowing folder covers (assets/folder-covers/{silk,marble,chrome,plume}.jpg): drawn here, project artwork. python3 tools/folder-covers/flow.py"""
import math, pathlib, sys
from multiprocessing import Pool
from PIL import Image, ImageEnhance, ImageFilter
W, H, D = 720, 864, 2
out = pathlib.Path(__file__).resolve().parents[2] / 'assets/folder-covers'
def rgb(x): return tuple(int(x[i:i + 2], 16) for i in (0, 2, 4))
# name: (folds, fold depth, turn, stretch, seed, colours along the flow)
ART = {
    'silk': (4, .62, -.75, (2.6, .55), 1.7, ['0b1020', '1f4f8f', '7fb2e0', 'f3e9e2', 'e58a7e', 'b32640', '10131f', '2b62a6', 'e9d9d3']),
    'marble': (6, .80, .35, (1.3, 1.0), 4.1, ['07181c', '1d4a52', '0a1114', '7e1416', 'ff4a36', 'e2281f', '160809', '2e6a72', '0b1a1e']),
    'chrome': (5, .74, .9, (1.5, .9), 2.6, ['101114', 'd9dde3', '5b6068', 'f7f8fa', '9fc7d8', 'f0c9dc', '2a2c31', 'eceef1', '75797f']),
    'plume': (5, .66, -.3, (1.1, .8), 7.3, ['1a1440', '4b3fa8', '9b8cf0', 'f4d7f0', 'f7a48f', 'c4508c', '2a1a5c', '6f7df0', 'e6e4ff']),
}
def draw(name):
    folds, deep, turn, (sx, sy), seed, cols = ART[name]; cols = [rgb(c) for c in cols]
    w, h = W // D, H // D; im = Image.new('RGB', (w, h)); px = im.load(); c, s = math.cos(turn), math.sin(turn)
    for j in range(h):
        for i in range(w):
            x, y = (i / w - .5), (j / w - .6); x, y = (x * c - y * s) * sx * 2.2, (x * s + y * c) * sy * 2.2
            for k in range(1, folds + 1):
                x, y = x + deep / k * math.sin(k * 1.35 * y + seed + k * .9), y + deep / k * math.cos(k * 1.15 * x + seed * 1.3 + k * 1.7)
            t = (math.sin(x * 1.1 + y * .7 + seed) * .5 + .5) * (len(cols) - 1.001); q = int(t); f = t - q; f = f * f * (3 - 2 * f)
            lit = 1 + .16 * math.sin(x * 5 + y * 3)
            px[i, j] = tuple(max(0, min(255, int((a + (b - a) * f) * lit))) for a, b in zip(cols[q], cols[q + 1]))
    im = im.resize((W, H), Image.BICUBIC).filter(ImageFilter.GaussianBlur(1.2))
    Image.blend(im, Image.merge('RGB', [Image.effect_noise(im.size, 60)] * 3), .045).save(out / f'{name}.jpg', quality=88)
if __name__ == '__main__':
    with Pool(4) as p: p.map(draw, sys.argv[1:] or list(ART))
