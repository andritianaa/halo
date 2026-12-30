"""#990. The reading shortcut toggles back to editing; a document lock still wins."""
import json
import os
from pathlib import Path
import stat
import tempfile
from saved_versions import versions

out = Path(os.environ['SHOTS_DIR']).resolve()
out.mkdir(parents=True, exist_ok=True)
with tempfile.TemporaryDirectory() as tmp:
    src = Path(tmp)/'source'
    (src/'.quiet').mkdir(parents=True)
    (src/'.quiet/preferences.json').write_text(json.dumps(dict(language='zh', appearance='light',
        opaque_window=True, seen_version='9.9.9', quick_hotkey=False, auto_update=False)))
    name = '旅行计划.xml'
    (src/name).write_text('<title>旅行计划</title><p>出发时间</p>')
    steps = Path(tmp)/'steps'
    steps.write_text(f"""resize 1120 740
wait 1500
row 旅行计划
wait 900
clicktext 出发时间
key cmd-right
record {out}/toggle.mp4
wait 550
key ctrl-alt-v
wait 800
type 只读输入
wait 850
shot read
key ctrl-alt-v
wait 800
clicktext 出发时间
key cmd-right
type 周六
key cmd-s
wait 1200
shot edit
clickat doc-more
wait 450
row 版本历史
wait 800
reading-state preview
key ctrl-alt-v
wait 350
reading-state preview
key ctrl-alt-e
wait 350
reading-state preview
shot preview
key escape
wait 400
key escape
wait 450
reading-state editing
record stop
key ctrl-alt-e
wait 500
clickat doc-more
wait 500
row 锁定
wait 900
clicktext 出发时间
key ctrl-alt-v
wait 650
key ctrl-alt-v
wait 600
type 锁定输入
key cmd-s
wait 800
shot locked
""")
    target = out/'lib'/name
    try:
        states, last = versions(steps, src, out, name)
        bodies = [''.join(doc.find('p').itertext()) for doc in states]
        print(bodies)
        assert bodies == ['出发时间', '出发时间周六'], bodies
        assert last.findtext('p') == '出发时间周六'
        assert target.stat().st_flags & stat.UF_IMMUTABLE
    finally:
        if target.exists() and target.stat().st_flags & stat.UF_IMMUTABLE:
            os.chflags(target, target.stat().st_flags & ~stat.UF_IMMUTABLE)

# A remapped ReadMode action must toggle in both directions in Markdown too.
with tempfile.TemporaryDirectory() as tmp:
    import subprocess
    import sys
    src = Path(tmp)/'source'
    (src/'.quiet').mkdir(parents=True)
    (src/'.quiet/preferences.json').write_text(json.dumps(dict(language='zh', appearance='light',
        opaque_window=True, seen_version='9.9.9', quick_hotkey=False, auto_update=False)))
    (src/'.quiet/shortcuts.json').write_text(json.dumps({'workspace::ReadMode': 'ctrl-alt-9'}))
    (src/'行程.md').write_text('抵达时间\n')
    steps = Path(tmp)/'steps'
    steps.write_text("""resize 1120 740
wait 1600
row 行程
wait 900
clicktext 抵达时间
key cmd-right
key ctrl-alt-9
wait 600
type 误写
wait 400
key ctrl-alt-9
wait 600
clicktext 抵达时间
key cmd-right
type 周日
key cmd-s
wait 1100
shot editable
""")
    subprocess.run([sys.executable, Path(__file__).with_name('run.py'), steps, src, out/'custom'],
                   env=dict(os.environ, FDL_LIB_NAME='lib'), check=True)
    result = (out/'custom/lib/行程.md').read_text()
    assert result.strip() == '抵达时间周日', result
    print(result.strip())
