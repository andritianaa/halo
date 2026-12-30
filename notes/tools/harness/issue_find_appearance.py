"""#1015. Switch the running app's appearance, then type in the editor's Find field."""
from pathlib import Path
import json
import os
import subprocess
import sys
import tempfile
from PIL import Image

out = Path(os.environ['SHOTS_DIR']).resolve()
out.mkdir(exist_ok=True, parents=True)
appearance = ""
with tempfile.TemporaryDirectory() as tmp:
    src = Path(tmp)/'source'
    (src/'.quiet').mkdir(parents=True)
    (src/'.quiet/preferences.json').write_text(json.dumps(dict(language='zh', appearance=appearance,
        seen_version='9.9.9', quick_hotkey=False, auto_update=False)))
    doc = '临时数据\n'
    (src/'搜索测试.md').write_text(doc)
    steps = Path(tmp)/'steps'
    actions = """resize 1140 720
wait 1700
row 搜索测试
wait 650
native-appearance light
wait 950
key cmd-f
wait 600
type WWWWWWWW
wait 850
shot light
native-appearance dark
wait 950
shot dark
key escape
wait 400
key cmd-f
wait 650
shot reopened
native-appearance light
wait 950
shot again
key escape
wait 400
key cmd-shift-h
wait 700
click 811 226
type WWWWWWWW
wait 550
shot replace-light
native-appearance dark
wait 950
shot replace-dark
key escape
native-appearance system
wait 450
"""
    steps.write_text(actions)
    subprocess.run([sys.executable, Path(__file__).with_name('run.py'), steps, src, out],
                   env=dict(os.environ, FDL_LIB_NAME='lib'), check=True)
    assert (out/'lib/搜索测试.md').read_text() == doc

# Sample the middle of the text, excluding the border, caret and match counter.
def ink(name, y):
    with Image.open(out/(name+'.png')) as im:
        scale = im.width / 1140
        hist = im.convert('L').crop(tuple(round(v*scale) for v in (756, y, 824, y+19))).histogram()
        return hist.index(max(hist)), sum(hist[:95]), sum(hist[165:])

for name, y, dark in [('light',120,False), ('dark',120,True), ('reopened',120,True), ('again',120,False),
                      ('replace-light',150,False), ('replace-dark',150,True), ('replace-light',220,False), ('replace-dark',220,True)]:
    bg, dim, bright = ink(name, y)
    print(name, y, bg, dim, bright, flush=True)
    assert (bg < 90 and bright > 80) if dark else (bg > 180 and dim > 80), (name, y)
