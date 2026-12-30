"""#987 #932. Without saved tabs a synthetic root should not win over its last document."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

out = Path(os.environ['SHOTS_DIR']).resolve()
out.mkdir(parents=True, exist_ok=True)
with tempfile.TemporaryDirectory() as tmp:
    src = Path(tmp)/'source'
    (src/'.quiet').mkdir(parents=True)
    (src/'.quiet/preferences.json').write_text(json.dumps(dict(language='zh', appearance='light',
        start_folder=False, opaque_window=True, seen_version='9.9.9', auto_update=False, quick_hotkey=False)))
    for folder, title in [('使用说明', '欢迎使用'), ('工作记录', '项目进度')]:
        (src/folder).mkdir()
        (src/folder/f'{title}.md').write_text(title+'的内容\n')
    steps = Path(tmp)/'steps'
    def run(source, dest, actions):
        steps.write_text("resize 1240 850\nwait 2000\n"+actions)
        subprocess.run([sys.executable, Path(__file__).with_name('run.py'), steps, source, dest], check=True,
                       env=dict(os.environ, FDL_LIB_NAME='lib'))
        for doc in src.glob('*/*.md'):
            assert doc.read_bytes() == (dest/'lib'/doc.relative_to(src)).read_bytes()
        return json.loads((dest/'lib/.quiet/settings.json').read_text())
    state = run(src, out, """shot initial
row 工作记录
wait 950
shot folder
row 项目进度
wait 1200
showing 项目进度
shot before
""")
    # run.py creates a fresh copy. Keep its absolute path stable for the top folder ID.
    previous = Path(tmp)/'previous'
    (out/'lib').rename(previous)
    pane = state.pop('tabs')
    last = pane['tabs'][pane['active']]['target']
    (previous/'.quiet/settings.json').write_text(json.dumps(state))
    restarted = run(previous, out, f"""record {out}/last.mp4
wait 800
shot restored
wait 1000
record stop
""")
    pane = restarted['tabs']
    target = pane['tabs'][pane['active']]['target']
    print(last, target)
    if os.getenv('BASELINE') == '1':
        assert target.startswith('top:'), target
    else:
        assert target == last, target
