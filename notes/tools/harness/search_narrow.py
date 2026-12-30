"""#881 The desktop minimum width must leave both search resize handles reachable."""
from pathlib import Path
import json
import os
import subprocess
import sys
import tempfile

out = Path(os.environ['SHOTS_DIR']).resolve()
out.mkdir(parents=True, exist_ok=True)
with tempfile.TemporaryDirectory() as tmp:
    src = Path(tmp)/'source'
    (src/'.quiet').mkdir(parents=True)
    (src/'.quiet/preferences.json').write_text(json.dumps(dict(language='zh', appearance='light', seen_version='9.9.9', quick_hotkey=False, auto_update=False)))
    (src/'周末计划.md').write_text('图书馆和公园\n')
    steps = Path(tmp)/'steps'
    steps.write_text(f"""resize 1060 720
wait 1500
row 周末计划
wait 650
resize 480 600
wait 600
record {out}/narrow.mp4
key cmd-j
wait 800
type 周末
wait 700
shot narrow
pointer 12 240
pointer 468 240
move 468 240
wait 300
down 468 240
wait 250
dragto 458 240
wait 300
up 458 240
wait 700
pointer 458 240
shot dragged
record stop
resize 960 720
wait 900
shot wide
""")
    subprocess.run([sys.executable, Path(__file__).with_name('run.py'), steps, src, out], check=True)
    log = (out/'log').read_text()
    for x in (12, 468, 458):
        assert f'pointer {x} 240 ResizeLeftRight' in log, log[-900:]
    settings = json.loads((out/'lib/.quiet/settings.json').read_text())
    assert settings.get('search_size') == [428, 630], settings.get('search_size')
