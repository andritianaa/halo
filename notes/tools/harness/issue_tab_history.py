"""#931. Walk back and forward across documents opened in separate tabs."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

out = Path(os.environ.get('SHOTS_DIR', 'out')).resolve()
out.mkdir(parents=True, exist_ok=True)
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    lib = root/'source'
    (lib/'.quiet').mkdir(parents=True)
    (lib/'.quiet/preferences.json').write_text(json.dumps(dict(language='zh', appearance='light', seen_version='9.9.9',
        quick_hotkey=False, auto_update=False, remote_images=False, new_tab=True)))
    (lib/'杭州.xml').write_text('<title>杭州</title><p>西湖 · 苏堤 · 龙井村</p>')
    (lib/'京都.xml').write_text('<title>京都</title><p>东山 · 祇园 · 鸭川</p>')
    steps = root/'steps'
    steps.write_text(f'''resize 1000 640
wait 1600
row 杭州
wait 750
record {out}/nav.mp4
wait 750
row 京都
wait 950
shot kyoto
key cmd-[
wait 1200
showing 杭州
shot back
key cmd-]
wait 950
showing 京都
shot next
record stop
''')
    subprocess.run([sys.executable, Path(__file__).with_name('run.py'), steps, lib, out], check=True)
