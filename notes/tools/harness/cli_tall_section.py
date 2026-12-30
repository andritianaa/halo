"""#978: the CLI must find and render a diagram beyond the first viewport in a Markdown file."""
import os
from pathlib import Path
import subprocess
import tempfile
from PIL import Image
from itertools import groupby

out = Path(os.environ.get("SHOTS_DIR", "out")).resolve()
out.mkdir(exist_ok=True, parents=True)
with tempfile.TemporaryDirectory() as scratch:
    root = Path(scratch)
    app = root / 'halo_notes'
    app.symlink_to(Path(os.environ['FDL_BIN']).resolve())
    lib = root / 'library'
    lib.mkdir()
    env = dict(os.environ, HALO_NOTES_HOME=str(lib), HALO_NOTES_CLOUD_HOME=str(root/'cloud'), HALO_NOTES_NO_TELEMETRY='1',
               APPIMAGE=str(app))
    def cli(*args):
        return subprocess.run([app, '--cli', '--library', lib, *args], env=env, capture_output=True, text=True, timeout=90)
    prose = ''.join(f'Entry {n:03} - ' + 'layout sample ' * 10 + '\n\n' for n in range(198))
    body = '## Pipeline\n\n' + prose
    body += '```mermaid\nflowchart LR\n  Draft --> Review --> Done\n```\n\n## Next\n\nStop.\n'
    (lib/'Example.md').write_text(body, encoding='utf-8')
    result = cli('render','Example.md#Pipeline','--section','--png','--width','520','--scale','1','--out',out/'section.png')
    print(result.stdout, result.stderr, flush=True)
    assert result.returncode == 0
    with Image.open(out/'section.png') as im:
        print(im.size, flush=True)
        assert im.height > 8000, 'only the start of the section was rendered'
        # Locate the common "Entry" prefix on the first line of each paragraph.
        # Their three-digit labels must all be present once across the seams.
        grey = im.convert('L')
        raw = grey.tobytes()
        ink = [min(raw[y*im.width:(y+1)*im.width]) < 130 for y in range(im.height)]
        starts = [y for y, dark in enumerate(ink) if dark and not any(ink[max(0,y-5):y])]
        def prefix(y):
            return grey.crop((16,y,48,y+14)).tobytes()
        token = prefix(starts[1])
        entries = [y for y in starts if prefix(y) == token]
        labels = {grey.crop((16,y,85,y+16)).tobytes() for y in entries}
        assert len(entries) == len(labels) == 198, (len(entries),len(labels))
        tail = im.crop((0,im.height-190,im.width,im.height)).convert('RGB')
        columns = [0] * tail.width
        for i, (r,g,b) in enumerate(tail.getdata()):
            if b > g > r and b-r >= 10:
                columns[i % tail.width] += 1
        nodes = [len(list(run)) for filled,run in groupby(columns,lambda n:n>=8) if filled]
        assert len([w for w in nodes if w>=12]) == 3, nodes
    assert 'only the start' not in result.stdout+result.stderr
    assert (lib/'Example.md').read_text(encoding='utf-8') == body
    # A section ending at EOF and one ending before the next heading must
    # produce the same picture. In particular the last scroll may be shorter.
    (lib/'AtEnd.md').write_text(body.split('## Next')[0], encoding='utf-8')
    end = cli('render','AtEnd.md#Pipeline','--section','--png','--width','520','--scale','1','--out',out/'end.png')
    assert end.returncode == 0, end.stderr
    with Image.open(out/'end.png') as last, Image.open(out/'section.png') as section:
        assert last.size == section.size, (last.size, section.size)
        from PIL import ImageChops
        assert not ImageChops.difference(section.convert('RGB'), last.convert('RGB')).getbbox()
