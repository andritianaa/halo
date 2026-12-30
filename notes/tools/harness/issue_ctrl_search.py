"""#955 #990. Search from the editor and keep focus when toggling reading mode."""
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
    (src/'.quiet/shortcuts.json').write_text(json.dumps({"workspace::FocusSearch": "ctrl-j"}))
    (src/'项目进度.md').write_text('本周任务\n')
    (src/'阅读.md').write_text('阅读普通正文\n')
    steps = Path(tmp)/'steps'
    steps.write_text(f"""resize 1250 900
wait 1600
row 阅读
wait 800
clicktext 阅读普通正文
record {out}/search.mp4
key ctrl-alt-v
wait 600
shot read
key ctrl-alt-e
wait 600
shot edit
key ctrl-j
wait 450
key ctrl-alt-v
wait 400
reading-state search-reading
key ctrl-alt-v
wait 400
reading-state search-editing
type 项目进度
wait 850
shot search
key enter
wait 1200
shot revealed
showing 项目进度
clicktext 本周任务
key ctrl-j
wait 450
key cmd-a
type 阅读
wait 800
key enter
wait 1200
shot again
showing 阅读
key cmd-,
wait 650
key ctrl-j
wait 450
reading-state search-editing
key ctrl-j
wait 450
reading-state settings
key ctrl-alt-v
wait 450
reading-state settings
record stop
""")
    subprocess.run([sys.executable, Path(__file__).with_name('run.py'), steps, src, out], check=True)
    log = (out/'log').read_text()
    for name in ['项目进度', '阅读']:
        assert f'devtools: showing "{name}"' in log, log[-500:]
    for f in src.rglob('*.md'):
        assert (out/'lib'/f.relative_to(src)).read_bytes() == f.read_bytes()

    # Ctrl+Tab changes the underlying editor without dismissing search.
    # The remaining query must select a result, never edit the other tab.
    dest = out/'tab-focus'
    dest.mkdir(exist_ok=True)
    (src/'草稿.md').write_text('临时正文\n')
    mod = 'cmd' if sys.platform == 'darwin' else 'ctrl'
    steps.write_text(f"""resize 1250 900
wait 1600
row 阅读
wait 800
key {mod}-t
wait 500
row 草稿
wait 800
showing 草稿
record {dest}/focus.mp4
key ctrl-j
wait 550
type 项目
wait 650
tabs 2
key ctrl-tab
wait 650
showing 阅读
tabs 2
type 进度
wait 850
shot query
key enter
wait 1100
shot result
record stop
showing 项目进度
""")
    subprocess.run([sys.executable, Path(__file__).with_name('run.py'), steps, src, dest], check=True,
                   env=dict(os.environ, FDL_LIB_NAME='lib'))
    log = (dest/'log').read_text()
    assert log.count('devtools: tabs 2, typing false') == 2, log[-900:]
    for f in src.rglob('*.md'):
        assert (dest/'lib'/f.relative_to(src)).read_bytes() == f.read_bytes()
