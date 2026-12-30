"""#769. Leaving the shortcut recorder by mouse must restore the window's bindings."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

out = Path(os.environ['SHOTS_DIR']).resolve()
out.mkdir(exist_ok=True, parents=True)
mod = 'cmd' if sys.platform == 'darwin' else 'ctrl'
with tempfile.TemporaryDirectory() as tmp:
    src = Path(tmp)/'source'
    settings = src/'.quiet'
    settings.mkdir(parents=True)
    (settings/'preferences.json').write_text(json.dumps(dict(language='zh', appearance='light',
        seen_version='9.9.9', quick_hotkey=False, auto_update=False)))
    search = 'ctrl-alt-shift-j' if os.environ.get('CUSTOM') == '1' else 'ctrl-j'
    bindings = {'workspace::FocusSearch': search} if search != 'ctrl-j' or mod == 'cmd' else {}
    bindings['global'] = ''  # The migrated form of quick_hotkey=False.
    (settings/'shortcuts.json').write_text(json.dumps(bindings))
    (src/'Alpha.md').write_bytes(b'Body\n')
    steps = Path(tmp)/'steps'
    steps.write_text(f"""resize 1440 900
wait 1700
row Alpha
wait 850
showing Alpha
key {mod}-t
wait 500
tabs 2
key {mod}-,
wait 750
row 快捷键
wait 600
clickat shortcut-key
wait 350
moveat shortcut-recording
key ctrl-j
wait 300
moveat shortcut-recording
clickat first-tab
wait 600
showing Alpha
key ctrl-alt-v
wait 500
key {search}
wait 500
reading-state search-reading
key {search}
wait 400
key ctrl-alt-v
wait 500
reading-state editing
""", encoding='utf-8')
    subprocess.run([sys.executable, '-X', 'utf8', Path(__file__).with_name('run.py'), steps, src, out], check=True)
    assert (out/'lib/Alpha.md').read_bytes() == b'Body\n'
    assert json.loads((out/'lib/.quiet/shortcuts.json').read_text()) == bindings
