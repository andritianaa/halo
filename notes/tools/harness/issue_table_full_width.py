"""#1021. Compare a five-column Markdown grid with the page's own horizontal rules."""
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

from PIL import Image


MD = """一户图6 标签区与跟进记录表格

***

| 标签 | 类型 | 负责人 | 跟进记录 | 状态 |
| --- | --- | --- | --- | --- |
| 首访 | 电话 | 小王 | 请核对上次沟通的内容，补充项目的时间安排、现场照片和跟进意见，确认负责人已经逐项了解变更情况，并在本周五前与客户再次联系，约定下一次回访时间。 | 待办 |
| 回访 | 面谈 | 小李 | 已确认下次沟通时间。 | 完成 |
| 归档 | 邮件 | 小张 | 留存记录。 | 完成 |

***

正文结束
"""
SMALL, LARGE = 1040, 1320


def measure(path, width):
    with Image.open(path) as im:
        scale = im.width / width
        left, top = round(24 * scale), round(80 * scale)
        mask = im.convert('L').point([int(i < 250) for i in range(256)]).crop(
            (left, top, im.width - left, im.height - round(32 * scale)))
    # Text, the caret and header shading never span three complete rows vertically.
    columns = mask.transpose(Image.Transpose.TRANSPOSE)
    vertical = re.compile(b'\x01{%d,}' % round(105 * scale))
    runs = []
    for x in range(columns.height):
        line = columns.crop((0, x, columns.width, x + 1)).tobytes()
        match = vertical.search(line)
        if match:
            if not runs or x > runs[-1][-1][0] + 1:
                runs.append([])
            runs[-1].append((x, match.start(), match.end()))
    assert len(runs) == 6, (path, 'expected six vertical borders', [r[0] for r in runs])
    edges = [(left + (r[0][0] + r[-1][0] + 1) / 2) / scale for r in runs]
    y0 = min(r[0][1] for r in runs)
    y1 = max(r[0][2] for r in runs)
    # The default theme paints dotted rules every 5pt. Also accept solid rules.
    span = re.compile(b'\x01(?:\x00{0,%d}\x01)+' % round(6 * scale))
    def rule(rows):
        candidates = []
        for y in rows:
            for m in span.finditer(mask.crop((0, y, mask.width, y + 1)).tobytes()):
                if m.end() - m.start() > 450 * scale:
                    candidates.append(((left + m.start()) / scale, (left + m.end()) / scale))
        assert candidates, (path, 'no body rule found')
        return max(candidates, key=lambda pair: pair[1] - pair[0])

    gap = round(8 * scale)
    above = rule(range(max(0, y0 - 10 * gap), y0 - gap))
    below = rule(range(y1 + gap, min(mask.height, y1 + 10 * gap)))
    assert max(abs(a - b) for a, b in zip(above, below)) <= 3, (path, above, below)
    print(path.stem, 'body', above, 'grid', edges, 'right gap (pt)', above[1] - edges[-1], flush=True)
    return above, edges, round((top + y0) / scale + 20)


def run(src, out, mode, gesture=''):
    (src / '.halo/preferences.json').write_text(json.dumps(dict(language='zh', appearance='light',
        sidebar_closed=True, hide_outline=True, page_width=mode, seen_version='9.9.9',
        quick_hotkey=False, auto_update=False, remote_images=False, opaque_window=True)))
    steps = src.parent / 'steps'
    steps.write_text(f"""resize {SMALL} 800
wait 2000
showing 跟进
move 30 710
wait 500
{gesture}
shot small
resize {LARGE} 800
wait 1000
shot large
resize {SMALL} 800
wait 900
shot restored
wait 400
""", encoding="utf-8", newline="\n")
    if sys.platform == 'win32':
        import shutil
        out.mkdir(parents=True)
        shutil.copytree(src, out/'lib')
        with steps.open('ab') as f:
            f.write(b'quit\n')
        env = {k: v for k, v in os.environ.items() if not k.startswith(('HALO_NOTES_', 'FDL_'))}
        env.update(HALO_NOTES_HOME=str(out/'lib'), HALO_NOTES_CLOUD_HOME=str(out/'cloud'), HALO_NOTES_NO_TELEMETRY='1',
            FDL_SCRIPT=str(steps), FDL_SHOTS=str(out), FDL_NOBLINK='1')
        with (out/'log').open('wb') as log:
            subprocess.run([str(Path(os.environ['FDL_BIN']).resolve())], cwd=out, env=env,
                stdout=log, stderr=subprocess.STDOUT, check=True, timeout=45)
    else:
        env = {k: os.environ[k] for k in ('HOME', 'PATH', 'TMPDIR', 'FDL_BIN') if k in os.environ}
        env.update(HALO_NOTES_CLOUD_HOME=str(out / "cloud"), FDL_NOBLINK="1")
        subprocess.run([sys.executable, Path(__file__).with_name('run.py'), steps, src, out], env=env, check=True)
    assert (out / 'lib/跟进.md').read_bytes() == MD.encode(), out
    return [measure(out / (name + '.png'), w) for name, w in
            [('small', SMALL), ('large', LARGE), ('restored', SMALL)]]


def check(tmp, out):
    src = tmp / 'source'
    (src / '.halo').mkdir(parents=True)
    (src / '跟进.md').write_bytes(MD.encode())
    auto = run(src, out / 'full', 'full')
    (body, grid, y), (wide, expanded, _), (_, back, _) = auto
    assert wide[1] - body[1] > 200, 'the body did not grow in full-width mode'
    assert max(abs(a - b) for a, b in zip(grid, back)) <= 2, 'grid did not return after resize'
    # Start from another clean copy. Drag the fourth column's measured edge.
    x = round(grid[4])
    fixed = run(src, out / 'manual', 'full', f"""move {x} {y}
wait 300
down {x} {y}
wait 220
dragto {x-18} {y}
wait 220
dragto {x-36} {y}
wait 220
up {x-36} {y}
move 30 710
wait 1200""")
    assert fixed[1][0][1] - fixed[0][0][1] > 200
    for _, edges, _ in fixed:
        assert abs((grid[4]-grid[3]) - (edges[4]-edges[3]) - 36) <= 3, ('drag missed', edges)
        assert abs((edges[-1]-edges[0]) - (grid[-1]-grid[0]) + 36) <= 4, ('manual widths changed', edges)
    if os.getenv('BASELINE') == '1':
        assert wide[1] - expanded[-1] > 100 and abs(expanded[-1] - grid[-1]) <= 3
        print('Reproduced fixed automatic grid in full-width mode.')
        return
    for body, edges, _ in auto:
        assert abs(body[0] - edges[0]) <= 5 and abs(body[1] - edges[-1]) <= 5, (body, edges)
    print('PASS: Markdown follows the body, manual column widths stay fixed.')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='halo-1021-') as root:
        tmp = Path(root)
        out = tmp / 'shots'
        if os.getenv('SHOTS_DIR'):
            base = Path(os.environ['SHOTS_DIR']).resolve()
            base.mkdir(parents=True, exist_ok=True)
            out = Path(tempfile.mkdtemp(prefix='table-1021-', dir=base))
            print(out, flush=True)
        check(tmp, out)
