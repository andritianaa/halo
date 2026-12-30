"""#985 #932. A slow first scan must not replace saved pinned tabs with a folder."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

out = Path(os.environ['SHOTS_DIR']).resolve()
out.mkdir(exist_ok=True, parents=True)
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    src = root/'source'
    (src/'.quiet').mkdir(parents=True)
    (src/'.quiet/preferences.json').write_text(json.dumps(dict(language='zh', appearance='light',
        new_tab=True, start_folder=False, close_to_tray=True, opaque_window=True,
        seen_version='9.9.9', auto_update=False, quick_hotkey=False)))
    for title in ['第一篇','第二篇']:
        (src/f'{title}.md').write_text(f'{title}的内容，不要改动。\n')

    def run(source, name, steps):
        script = root/'steps'
        script.write_text('resize 1160 760\n'+steps)
        work = root/name
        try:
            subprocess.run([sys.executable, Path(__file__).with_name('run.py'), script, source, work],
                env=dict(os.environ, FDL_LIB_NAME='lib'), check=True)
        finally:
            for p in [work/'log', *work.glob('*.png')]:
                if p.exists(): shutil.copy2(p, out/(name+'-'+p.name))
        return work/'lib'

    lib = run(src, 'seed', """wait 2100
row 第一篇
wait 900
row 第二篇
wait 1250
showing 第二篇
shot pinned
""")
    settings = lib/'.quiet/settings.json'
    state = json.loads(settings.read_text())
    pane = state['tabs']
    assert len(pane['tabs']) == 2, pane
    for tab in pane['tabs']: tab['pinned'] = True
    settings.write_text(json.dumps(state))
    folder = lib/'资料'
    folder.mkdir()
    for i in range(3050):
        (folder/f'{i:04}.md').write_text(f'# 文档 {i}\n\n'+'扫描时保留固定标签。'*60)
    verify = '' if os.environ.get('BASELINE') else f"""showing 第二篇
key cmd-{2-pane["active"]}
wait 1100
showing 第一篇
shot switched
"""
    again = run(lib, 'again', f"""record {out}/start.mp4
wait 6100
shot restored
{verify}record stop
""")
    saved = json.loads((again/'.quiet/settings.json').read_text())['tabs']
    assert 'listing in the background' in (out/'again-log').read_text(errors='replace')
    if os.environ.get('BASELINE'):
        assert len(saved['tabs']) == 1 and saved['tabs'][0]['target'].startswith('top:'), saved
    else:
        assert [t['target'] for t in saved['tabs']] == [t['target'] for t in pane['tabs']]
        assert all(t.get('pinned') for t in saved['tabs'])
    for note in src.glob('*.md'):
        assert note.read_bytes() == (again/note.name).read_bytes()
    if not os.environ.get('BASELINE'):
        prefs = lib/'.quiet/preferences.json'
        prefs.write_text(json.dumps(dict(json.loads(prefs.read_text()), start_folder=True)))
        home = run(lib, 'home', 'wait 4200\nshot folder\n')
        first = json.loads((home/'.quiet/settings.json').read_text())['tabs']
        assert len(first['tabs']) == 1 and first['tabs'][0]['target'].startswith('top:'), first
        prefs.write_text(json.dumps(dict(json.loads(prefs.read_text()), start_folder=False)))
        # Repeat at the reporter's library size. Depending on the disk this can
        # finish inside the synchronous wait; the large run above must not.
        smaller = root/'smaller'
        shutil.copytree(lib, smaller, ignore=shutil.ignore_patterns('资料'))
        (smaller/'资料').mkdir()
        for i in range(698):
            (smaller/f'资料/{i:04}.md').write_text(f'# 文档 {i}\n\n'+'扫描时保留固定标签。'*260)
        run(smaller, 'smaller-launch', 'wait 3900\nshowing 第二篇\nshot restored\n'+verify)
