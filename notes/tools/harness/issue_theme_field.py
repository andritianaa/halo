"""#953. Enter a name, switch appearance without restarting, and check text pixels against the field."""
from pathlib import Path
import json
import re
import os
import subprocess
import sys
import tempfile
from PIL import Image

out = Path(os.environ['SHOTS_DIR']).resolve()
out.mkdir(exist_ok=True, parents=True)
with tempfile.TemporaryDirectory() as tmp:
    src = Path(tmp)/'source'
    (src/'.quiet').mkdir(parents=True)
    (src/'.quiet/preferences.json').write_text(json.dumps(dict(language='zh', appearance='light', seen_version='9.9.9',
        quick_hotkey=False, auto_update=False)))
    (src/'笔记.md').write_text('临时数据\n')
    steps = Path(tmp)/'steps'
    steps.write_text(f"""resize 1140 720
wait 1700
key cmd-,
wait 750
shot start
bounds profile-name
clickat profile-name
key cmd-a
type 墨色测试
key enter
wait 600
record {out}/theme.mp4
shot light
wait 850
row 外观
wait 650
click 986 283
wait 1150
shot appearance
row 通用
wait 950
shot dark
wait 1100
record stop
resize 1440 900
wait 650
row 快捷键
wait 700
click 1060 64
type delet
wait 800
shot filter
""")
    subprocess.run([sys.executable, Path(__file__).with_name('run.py'), steps, src, out],
                   env=dict(os.environ, FDL_LIB_NAME='lib'), check=True)
    m = re.search(r'devtools: bounds "profile-name" ([\d.]+) ([\d.]+) ([\d.]+) ([\d.]+)', (out/'log').read_text())
    assert m, (out/'log').read_text()[-1000:]
    x,y,w,h = map(float, m.groups())
    def ink(name):
        with Image.open(out/(name+'.png')) as image:
            scale = image.width/1140
            field = image.convert('L').crop(tuple(round(x*scale) for x in (x,y,x+w,y+h)))
            hist = field.histogram()
            return hist.index(max(hist)), sum(hist[:95]), sum(hist[165:])
    a,b = ink('light'),ink('dark')
    assert a[0]>180 and a[1]>12 and b[0]<90 and b[2]>12, (a,b)
    assert "墨色测试" in (out/'lib/.quiet/preferences.json').read_text()
    print(a,b)

    # #953 also affected shortcut filtering. Exclude the search icon, border and caret.
    with Image.open(out/'filter.png') as image:
        scale = image.width/1440
        field = image.convert('L').crop(tuple(round(v*scale) for v in (1011,55,1036,76)))
        hist = field.histogram()
        assert hist.index(max(hist)) < 90 and sum(hist[165:]) > 20, hist
