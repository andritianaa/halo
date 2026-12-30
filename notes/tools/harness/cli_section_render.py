"""#978: the CLI must find and render a diagram beyond the first viewport in a Markdown file."""
import json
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
    body = ''.join(f'Paragraph {n} ' + 'layout sample ' * 62 + '\n\n' for n in range(51))
    body += '## Pipeline\n\nDraft\n\nReview\n\nCheck\n\nDiagram\n\n\x60\x60\x60mermaid\nflowchart LR\n  Draft --> Review --> Done\n\x60\x60\x60\n\n## Next\n\nStop.\n'
    body += ''.join(f'\n\nAppendix {n} ' + 'additional notes ' * 40 for n in range(18))
    (lib/'Example.md').write_text(body)
    listing = cli('blocks', 'Example.md', '--json')
    assert listing.returncode == 0, listing.stderr
    rows = json.loads(listing.stdout)['blocks']
    code = next(r['ref'] for r in rows if r['kind'] == 'code')
    heading = rows[51]['ref']
    assert len(rows) == 77 and heading.startswith('#52~') and code.startswith('#57~'), (len(rows), heading, code)
    section = cli('blocks', 'Example.md'+heading, '--section', '--kind', 'code', '--json')
    errors = []
    if [r['ref'] for r in json.loads(section.stdout)['blocks']] != [code]:
        errors.append('section missed its code block')
    block_size = None
    for name, target, flags in [('block', code, []), ('section', heading, ['--section'])]:
        png = out / (name + '.png')
        result = cli('render', 'Example.md'+target, *flags, '--png', '--out', png)
        print(target, result.returncode, result.stderr, flush=True)
        if result.returncode or not png.exists():
            errors.append(name + ' did not render')
            continue
        # The three node fills span separate columns. A completed request can
        # still show a loading message, so checking for a PNG alone isn't enough.
        with Image.open(png) as im:
            if name == 'block':
                block_size = im.size
            elif block_size:
                # The section ends in this same diagram. Exclude the heading and
                # four preceding paragraphs whose text can also be blue-grey.
                width, height = block_size
                assert im.width == width and im.height > height + 100, im.size
                im = im.crop((0, im.height - height, width, im.height))
            columns = [0] * im.width
            for i, (r, g, b) in enumerate(im.convert('RGB').getdata()):
                if b > g > r and b - r >= 10:
                    columns[i % im.width] += 1
            nodes = [len(list(run)) for filled, run in groupby(columns, lambda n: n >= 12) if filled]
            if len([w for w in nodes if w >= 20]) != 3:
                errors.append(f'{name} missing diagram nodes: {nodes}')
    assert not errors, errors
