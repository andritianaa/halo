"""#769. Repeatedly enter search from the editor in both modes without changing either note."""
from pathlib import Path
import json, os, subprocess, sys, tempfile

out = Path(os.environ['SHOTS_DIR']).resolve()
out.mkdir(parents=True, exist_ok=True)
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    lib = root/'book'
    (lib/'.halo').mkdir(parents=True)
    (lib/'.halo/preferences.json').write_text(json.dumps(dict(language='zh', appearance='light',
        seen_version='9.9.9', quick_hotkey=False, auto_update=False, start_folder=False)), encoding='utf-8')
    (root/'folders.json').write_text(json.dumps(dict(v=1, folders=[dict(key='k-book', path=str(lib), added=1)])), encoding='utf-8')
    notes = {'阅读': '阅读普通正文', '项目进度': '本周任务'}
    original = {}
    for title, text in notes.items():
        file = lib/f'{title}.md'
        original[file] = (text+'\n').encode()
        file.write_bytes(original[file])
    mod = 'cmd' if sys.platform == 'darwin' else 'ctrl'
    steps = ['resize 1250 900', 'wait 1800', 'row 阅读', 'wait 900']
    for n in range(6):
        current, target = list(notes)[::1 if n%2 == 0 else -1]
        steps += [f'showing {current}', f'clicktext {notes[current]}', 'wait 250', 'reading-state editing',
                  'key ctrl-alt-v', 'wait 350', f'key {mod}-j', 'wait 450', 'reading-state search-reading',
                  'key ctrl-alt-v', 'wait 350', 'reading-state search-editing', f'key {mod}-a',
                  f'type {target}', 'wait 800', 'key enter', 'wait 1100', f'showing {target}']
    script = root/'steps'
    script.write_text('\n'.join(steps+['quit','']), encoding='utf-8')
    env = dict(os.environ, HALO_NOTES_HOME=str(lib), HALO_NOTES_FOLDERS=str(root/'folders.json'),
               HALO_NOTES_CLOUD_HOME=str(root/'cloud'), HALO_NOTES_NO_TELEMETRY='1', HOME=str(root),
               USERPROFILE=str(root), FDL_SCRIPT=str(script), FDL_SHOTS=str(out))
    env.pop('FDL_KEEP_OPEN', None)
    with (out/'log').open('w') as log:
        subprocess.run([str(Path(env['FDL_BIN']).resolve())], cwd=root, env=env,
                       stdout=log, stderr=subprocess.STDOUT, check=True, timeout=90)
    trace = (out/'log').read_text(encoding='utf-8', errors='replace')
    for title in notes:
        assert trace.count(f'devtools: showing "{title}"') == 6, trace[-800:]
    for file, data in original.items():
        assert file.read_bytes() == data, file

    # Restore two tabs of the same page. Load both editors, then change
    # the mode under search and switch back without moving query focus.
    settings = lib/'.halo/settings.json'
    state = json.loads(settings.read_text(encoding='utf-8'))
    pane = state['tabs']
    active = pane['tabs'][pane['active']]
    assert active.get('target'), pane
    pane.update(tabs=[active, active], active=0)
    settings.write_text(json.dumps(state), encoding='utf-8')
    script.write_text(f'''resize 1250 900
wait 2000
tabbar *阅读 阅读
reading-state editing
key ctrl-tab
wait 1000
tabbar 阅读 *阅读
reading-state editing
key {mod}-j
wait 450
reading-state search-editing
key ctrl-alt-v
wait 350
reading-state search-reading
key ctrl-tab
wait 500
tabbar *阅读 阅读
reading-state search-reading
key ctrl-alt-v
wait 350
reading-state search-editing
key ctrl-tab
wait 500
tabbar 阅读 *阅读
reading-state search-editing
key {mod}-a
type 项目进度
wait 800
key enter
wait 1000
showing 项目进度
quit
''', encoding='utf-8')
    with (out/'reactivate.log').open('w') as log:
        subprocess.run([str(Path(env['FDL_BIN']).resolve())], cwd=root, env=env,
                       stdout=log, stderr=subprocess.STDOUT, check=True, timeout=60)
    trace = (out/'reactivate.log').read_text(encoding='utf-8', errors='replace')
    assert trace.count('devtools: tabbar ') == 4 and 'devtools: showing "项目进度"' in trace, trace[-900:]
    for file, data in original.items():
        assert file.read_bytes() == data, file

    # The middle column has its own key handler. Require its actual focus
    # before each shortcut, including when the document is already read-only.
    prefs = lib/'.halo/preferences.json'
    prefs.write_text(json.dumps(dict(json.loads(prefs.read_text(encoding='utf-8')), three_pane=True)), encoding='utf-8')
    note = lib/'列表测试'/'次栏笔记.md'
    note.parent.mkdir()
    original[note] = '保留次栏正文\n'.encode()
    note.write_bytes(original[note])
    script.write_text(f'''resize 1350 900
wait 2200
row 列表测试
wait 900
showing 次栏笔记
reading-state notes-editing
key ctrl-alt-v
wait 400
row 列表测试
wait 500
reading-state notes-reading
key {mod}-j
wait 500
reading-state search-reading
key {mod}-j
wait 450
row 列表测试
wait 500
reading-state notes-reading
key ctrl-alt-v
wait 400
row 列表测试
wait 500
reading-state notes-editing
key {mod}-j
wait 450
reading-state search-editing
key {mod}-a
type 项目进度
wait 850
key enter
wait 1000
showing 项目进度
quit
''', encoding='utf-8')
    with (out/'notes-focus.log').open('w') as log:
        subprocess.run([str(Path(env['FDL_BIN']).resolve())], cwd=root, env=env,
                       stdout=log, stderr=subprocess.STDOUT, check=True, timeout=60)
    trace = (out/'notes-focus.log').read_text(encoding='utf-8', errors='replace')
    assert 'devtools: showing "次栏笔记"' in trace and 'devtools: showing "项目进度"' in trace, trace[-900:]
    assert 'devtools: unknown step' not in trace and 'devtools: bad keystroke' not in trace, trace[-900:]
    for file, data in original.items():
        assert file.read_bytes() == data, file
