"""#846. Editing a paragraph must not normalize surrounding Markdown or insert HTML spacers."""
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
    (src/'.quiet/preferences.json').write_text(json.dumps(dict(language='zh', appearance='light', seen_version='9.9.9',
        quick_hotkey=False, auto_update=False, opaque_window=True)))
    original = '---\ntags: [draft]\n---\n\n出行清单  \n相机与电池\n\n\n行程安排\n周六出发\n\n```txt\n原样保留  \n```\n'
    samples = [('日程甲','lf',original), ('日程乙','crlf',original.replace('\n','\r\n')),
               ('日程丙','mixed',original.replace('电池\n','电池\r\n').replace('行程安排\n','行程安排\r\n'))]
    for label, _, content in samples:
        (src/(label+'.md')).write_bytes(content.encode())
    imported = Path(tmp)/'导入日程.md'
    raw = ('\ufeff'+original.rstrip('\n')).replace('\n','\r\n').encode()
    imported.write_bytes(raw)
    steps = Path(tmp)/'steps'
    steps.write_text('resize 1280 900\nwait 1900\n'+''.join(f"""{'record '+str(out/'mixed.mp4') if shot == 'mixed' else ''}
row {label}
wait 900
clicktext 周六出发
key cmd-right
wait 250
type 去海边
wait 650
key cmd-s
wait 1100
shot {shot}
{'record stop' if shot == 'mixed' else ''}
""" for label, shot, _ in samples)+f"""record {out}/spacing.mp4
wait 600
pick {imported}
key cmd-shift-i
wait 2100
showing 导入日程
shot imported
wait 750
record stop
""")
    subprocess.run([sys.executable, Path(__file__).with_name('run.py'), steps, src, out],
                   env=dict(os.environ, FDL_LIB_NAME='lib'), check=True)
    for label, shot, content in samples:
        actual = (out/'lib'/(label+'.md')).read_bytes()
        expected = content.replace('周六出发','周六出发去海边').encode()
        if shot == 'mixed' and os.environ.get('BASELINE'):
            assert actual != expected and actual.splitlines() == expected.splitlines()
        else:
            assert actual == expected, (actual.decode(),expected.decode())
    assert imported.read_bytes() == raw
    target = out/'lib'/imported.name
    assert target.is_file()
    assert (target.read_bytes() != raw) == bool(os.environ.get('BASELINE')), target.read_bytes()
