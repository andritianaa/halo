"""#932. Restart with a missing tab before two copies of the active document."""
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
    (src/'.quiet/preferences.json').write_text(json.dumps(dict(language='zh', appearance='light',
        new_tab=True, start_folder=False, opaque_window=True, seen_version='9.9.9', auto_update=False, quick_hotkey=False)))
    for title in ['本周计划', '会议笔记', '旅行清单']:
        (src/f'{title}.md').write_text(title+'的内容\n')
    steps = Path(tmp)/'steps'
    def run(source, dest, actions):
        steps.write_text("resize 1240 850\nwait 2000\n"+actions)
        subprocess.run([sys.executable, Path(__file__).with_name('run.py'), steps, source, dest], check=True)
        for doc in src.glob('*.md'):
            assert doc.read_bytes() == (dest/'lib'/doc.name).read_bytes()
        return json.loads((dest/'lib/.quiet/settings.json').read_text())
    state = run(src, out, """row 本周计划
wait 950
row 会议笔记
wait 950
row 旅行清单
wait 1300
showing 旅行清单
shot before
""")
    pane = state['tabs']
    assert len(pane['tabs']) == 3, state
    active = pane['tabs'][pane['active']]
    other = next(t for t in pane['tabs'] if t != active)
    pane['tabs'] = [dict(target='missing'),active,other,active]
    pane['active'] = 3
    (out/'lib/.quiet/settings.json').write_text(json.dumps(state))
    restarted = run(out/'lib', out/'restart', """showing 旅行清单
shot restored
key cmd-w
wait 1400
shot next
""")
    assert len(restarted['tabs']['tabs']) == 2, restarted
    assert restarted['tabs']['tabs'] == [active, other], restarted

    # The chosen document was on an unavailable drive. Keep the blank tab
    # without selecting it instead of the remaining readable document.
    pane['tabs'] = [{}, dict(target='offline'), active]
    pane['active'] = 1
    (out/'lib/.quiet/settings.json').write_text(json.dumps(state))
    fallback = run(out/'lib', out/'offline', """showing 旅行清单
shot fallback
wait 900
""")
    assert fallback['tabs']['active'] == 1, fallback
    assert fallback['tabs']['tabs'] == [{}, active], fallback

    # The first pinned page must not steal focus from the next readable tab.
    guide = dict(other, pinned=True)
    pane['tabs'] = [guide, dict(target='gone'), active]
    pane['active'] = 1
    (out/'lib/.quiet/settings.json').write_text(json.dumps(state))
    nearby = run(out/'lib', out/'neighbour', """showing 旅行清单
shot neighbour
wait 900
""")
    assert nearby['tabs']['active'] == 1, nearby
    assert nearby['tabs']['tabs'] == [guide, active], nearby
