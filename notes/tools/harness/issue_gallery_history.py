"""#1016 Gallery creation under an automatically sorted parent."""
from pathlib import Path
import json
import os
import subprocess
import sys
import tempfile
import time
from PIL import Image

out = Path(os.environ['SHOTS_DIR']).resolve()
out.mkdir(parents=True, exist_ok=True)
with tempfile.TemporaryDirectory() as tmp:
    src = Path(tmp)/'library'
    (src/'.quiet').mkdir(parents=True)
    (src/'.quiet/preferences.json').write_text(json.dumps(dict(language='en', english=True, appearance='light', seen_version='9.9.9', auto_update=False, quick_hotkey=False)))
    (src/'Trip').mkdir()
    (src/'Trip/Start.md').write_text('Keep this page.')
    Image.new('RGB', (320, 180), '#5599cc').save(src/'Trip/lake.png')
    steps = Path(tmp)/'steps'
    collision = os.getenv('GALLERY_COLLISION') == '1'
    steps.write_text(f"""resize 1250 850
wait 2500
rrow Trip
wait 600
hoverrow Sort
wait 500
row Title
wait 600
key escape
wait 300
key escape
wait 300
row Trip
wait 1800
shot trip
anchor page-view
wait 850
shot menu
row Make a Gallery
wait 1300
key escape
wait 850
shot created
key cmd-z
wait 1700
shot undone
key cmd-shift-z
wait 1700
shot redone
key cmd-z
wait 1700
shot restored
""")
    trip = out/'lib/Trip'
    states = []
    parent_name = 'lake 2.png' if collision else 'lake.png'
    external = b'new file from another application'
    added = False
    original = (src/'Trip/lake.png').read_bytes()
    with subprocess.Popen([sys.executable, Path(__file__).with_name('run.py'), steps, src, out], env=dict(os.environ, FDL_LIB_NAME='lib')) as proc:
        while proc.poll() is None:
            if collision and not added and (trip/'Pictures/lake.png').is_file() and not (trip/'lake.png').exists():
                with (trip/'lake.png').open('xb') as f:
                    f.write(external)
                added = True
            for path in (parent_name if added else 'lake.png', 'Pictures/lake.png'):
                try:
                    data = (trip/path).read_bytes()
                except FileNotFoundError:
                    continue
                if data == original and (not states or states[-1] != path):
                    states.append(path)
            time.sleep(.05)
    print('Image locations:', states, flush=True)
    assert proc.returncode == 0
    assert states == ['lake.png', 'Pictures/lake.png', parent_name, 'Pictures/lake.png', parent_name], states
    assert (trip/'Start.md').read_text() == 'Keep this page.'
    assert (trip/parent_name).read_bytes() == original
    if collision:
        assert (trip/'lake.png').read_bytes() == external
    assert not (trip/'Pictures').exists()
