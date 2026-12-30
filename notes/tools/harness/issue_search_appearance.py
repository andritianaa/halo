"""#1015. Switch the running app's appearance, then type in document search."""
from pathlib import Path
import json
import os
import subprocess
import sys
import tempfile
from PIL import Image

out = Path(os.environ['SHOTS_DIR']).resolve()
out.mkdir(exist_ok=True, parents=True)
native = os.getenv('NATIVE_APPEARANCE') == '1'
start_dark = os.getenv('START_DARK') == '1'
appearance = '' if native else ('dark' if start_dark else 'light')
with tempfile.TemporaryDirectory() as tmp:
    src = Path(tmp)/'source'
    (src/'.quiet').mkdir(parents=True)
    (src/'.quiet/preferences.json').write_text(json.dumps(dict(language='zh', appearance=appearance,
        seen_version='9.9.9', quick_hotkey=False, auto_update=False)))
    doc = '临时数据\n'
    (src/'搜索测试.md').write_text(doc)
    steps = Path(tmp)/'steps'
    actions = f"""resize 1140 720
wait 1700
row 搜索测试
wait 650
"""
    if native:
        first, second = ('dark', 'light') if start_dark else ('light', 'dark')
        actions += f"""native-appearance {first}
wait 950
key cmd-j
wait 600
type 搜索测试
wait 850
shot {first}
key escape
wait 500
native-appearance {second}
wait 950
key cmd-j
wait 600
type 搜索测试
wait 850
shot {second}
native-appearance {first}
wait 950
shot again
key escape
native-appearance system
wait 500
"""
    else:
        modes = [('dark', None), ('light', 942), ('again', 986)] if start_dark else [('light', None), ('dark', 986), ('again', 942)]
        for name, x in modes:
            if x:
                actions += f"""key cmd-,
wait 750
row 外观
wait 650
click {x} 209
wait 950
shot settings-{name}
key escape
wait 700
"""
            actions += f"""key cmd-j
wait 600
type 搜索测试
wait 850
shot {name}
wait 500
key escape
wait 450
"""
    steps.write_text(actions)
    subprocess.run([sys.executable, Path(__file__).with_name('run.py'), steps, src, out],
                   env=dict(os.environ, FDL_LIB_NAME='lib'), check=True)
    assert (out/'lib/搜索测试.md').read_text() == doc
    if native:
        assert not json.loads((out/'lib/.quiet/preferences.json').read_text()).get('appearance')

def ink(name):
    # Default 540-point search panel centered at x=570. Skip icon, caret and results.
    with Image.open(out/(name+'.png')) as im:
        scale = im.width / 1140
        query = im.convert('L').crop(tuple(round(v*scale) for v in (345, 69, 403, 93)))
        hist = query.histogram()
        return hist.index(max(hist)), sum(hist[:95]), sum(hist[165:])

light, dark, again = (ink(name) for name in ('light', 'dark', 'again'))
print(light, dark, again, flush=True)
assert light[0] > 180 and light[1] > 50, light
assert dark[0] < 90 and dark[2] > 50, dark
if start_dark:
    assert again[0] < 90 and again[2] > 50, again
else:
    assert again[0] > 180 and again[1] > 50, again
