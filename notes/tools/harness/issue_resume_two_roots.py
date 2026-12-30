"""#987. A slow scan of the second root must not open the first root's help page."""
import json
import os
from pathlib import Path
import subprocess
import tempfile

out = Path(os.environ['SHOTS_DIR']).resolve()
out.mkdir(parents=True, exist_ok=True)
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    guides = root/'软件使用说明'
    notes = root/'Q笔记'
    for d in [guides, notes]:
        (d/'.halo').mkdir(parents=True)
        (d/'.halo/preferences.json').write_text(json.dumps(dict(language='zh', appearance='light',
            start_folder=False, opaque_window=True, seen_version='9.9.9', auto_update=False, quick_hotkey=False)))
    (guides/'欢迎使用 Halo notes.xml').write_text('<title>欢迎使用 Halo notes</title><p>帮助文档</p>')
    for name in ['画板','日常使用','数据库','文档','Markdown 文件']:
        (guides/name).mkdir()
    note = notes/'项目进度.md'
    original = '这里是上次打开的笔记。\n'
    note.write_text(original)
    folders = root/'folders.json'
    folders.write_text(json.dumps(dict(v=1, folders=[dict(path=str(d), key=k, added=i+1)
        for i,(d,k) in enumerate([(guides,'help'), (notes,'notes')])])))
    steps = root/'steps'
    def run(name, actions):
        steps.write_text('resize 1240 850\n'+actions+'quit\n')
        env = dict(os.environ, HALO_NOTES_HOME=str(guides), HALO_NOTES_FOLDERS=str(folders),
                   FDL_SCRIPT=str(steps), FDL_SHOTS=str(out))
        with (out/(name+'.log')).open('w') as log:
            subprocess.run([os.environ['FDL_BIN']], env=env, stdout=log, stderr=subprocess.STDOUT,
                           check=True, timeout=60)
        assert note.read_text() == original
        return json.loads((guides/'.halo/settings.json').read_text())['tabs']
    saved = run('seed', """wait 2200
shot initial
row Q笔记
wait 900
row 项目进度
wait 1300
showing 项目进度
shot previous
""")
    archive = notes/'归档'
    archive.mkdir()
    for i in range(3050):
        (archive/f'{i:04}.md').write_text(f'# 笔记 {i}\n\n'+'后台扫描期间恢复上次文档。'*60)
    restored = run('restart', f"""record {out}/startup.mp4
wait 6100
shot restored
record stop
""")
    assert 'listing in the background' in (out/'restart.log').read_text(errors='replace')
    assert saved == restored, (saved, restored)
    run('again', 'wait 6100\nshowing 项目进度\nshot again\n')
