"""#925 #931. Side buttons and keys walk plain folders and documents without spawning folder tabs."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

out = Path(os.environ['SHOTS_DIR']).resolve()
mod = 'cmd' if sys.platform == 'darwin' else 'ctrl'
with tempfile.TemporaryDirectory() as tmp:
    src = Path(tmp)/'source'
    (src/'.quiet').mkdir(parents=True)
    (src/'旅行/关西').mkdir(parents=True)
    for note in ['首页','旅行/关西/京都','清单']:
        (src/(note+'.md')).write_text(note+'的内容\n', encoding='utf-8')
    for tabs in [False,True]:
        dest = out/('tabs' if tabs else 'here')
        dest.mkdir(parents=True, exist_ok=True)
        (src/'.quiet/preferences.json').write_text(json.dumps(dict(language='zh', appearance='light', opaque_window=True,
            quick_hotkey=False, auto_update=False, seen_version='9.9.9', start_folder=True, new_tab=tabs, three_pane=False)))
        actions = ['resize 1200 800','wait 2000']
        for title in ['首页','旅行','关西','京都']:
            actions += ['row '+title,'wait 850','showing '+title]
        actions += ['wait 600','shot start']
        # Mouse navigation behind a modal search must not consume the next Back.
        actions += [f'key {mod}-j','wait 600','type 京都','wait 600','nav back','wait 400',
                    'shot search','key escape','wait 600','showing 京都']
        for i,(action,title) in enumerate([('nav back','关西'),(f'key {mod}-[','旅行'),('nav back','首页'),
                ('nav forward','旅行'),(f'key {mod}-]','关西'),('nav forward','京都')]):
            actions += [action,'wait 950','shot step'+str(i)]
            actions += ['showing '+title]
        actions += ['wait 450']
        actions += ['tabs '+('4' if tabs else '1'),'nav back','wait 800','showing 关西',
                'row 清单','wait 850','nav forward','wait 800','showing 清单']
        script = Path(tmp)/'steps'
        script.write_text('\n'.join(actions)+'\n', encoding='utf-8')
        subprocess.run([sys.executable,"-X","utf8",Path(__file__).with_name('run.py'),script,src,dest],check=True)
        for note in src.rglob('*.md'):
            assert note.read_bytes()==(dest/'lib'/note.relative_to(src)).read_bytes()
