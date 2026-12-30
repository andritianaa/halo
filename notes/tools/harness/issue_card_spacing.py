"""#1014 Change spacing in a live card folder without reopening the app."""
from pathlib import Path
from itertools import groupby
from PIL import Image
import hashlib, json, os, subprocess, sys, tempfile, uuid

out = Path(os.environ['SHOTS_DIR']).resolve()
out.mkdir(parents=True, exist_ok=True)
case = os.getenv('CARD_SPACING', 'both')
reverse = bool(os.getenv('CARD_REVERSE'))
initial, target = ('loose', 'compact') if reverse else ('compact', 'loose')
assert case in ('both', 'line', 'gap')
with tempfile.TemporaryDirectory() as temp:
    src = Path(temp)/'library'
    meta = src/'.quiet'
    device = str(uuid.uuid4())
    folder = '读书卡片'
    (src/folder).mkdir(parents=True)
    shard = meta/'meta'/device
    shard.mkdir(parents=True)
    (meta/'format.json').write_text(json.dumps(dict(format=6,id=str(uuid.uuid4()))))
    (meta/'preferences.json').write_text(json.dumps(dict(language='zh', appearance='light', seen_version='9.9.9',
        line_height=initial, para_gap=initial, auto_update=False, quick_hotkey=False, opaque_window=True)))
    key = folder+'/'
    ident = str(uuid.UUID(bytes=hashlib.sha1(key.encode()).digest()[:16],version=5))
    num = hashlib.sha1(ident.encode()).digest()[0] & 63
    fields = {k:[v,1700000000000] for k,v in dict(path=key,wall=True,created=1700000000,modified=1700000000).items()}
    (shard/f'{num:02x}.json').write_text(json.dumps(dict(v=1,items={ident:fields})))
    text = '\n\n'.join(f'第 {j} 段文字，行高与段间距。' for j in range(1,8))
    for i in range(1,7):
        (src/folder/f'{i}.md').write_text(text)
    steps = Path(temp)/'steps'
    x = 890 if reverse else 982
    changes = []
    if case != 'gap': changes.append(f'click {x} 566')
    if case != 'line': changes.append(f'click {x} 640')
    change = '\nwait 550\n'.join(changes)
    steps.write_text(f"""resize 1250 900
wait 1800
row {folder}
wait 1800
shot {initial}
key cmd-,
wait 800
row 外观
wait 800
wheel 810 640 520
wait 900
{change}
wait 650
shot settings
anchor settings-back
wait 1200
shot {target}
""")
    subprocess.run([sys.executable,Path(__file__).with_name('run.py'),steps,src,out],check=True)
    prefs = json.loads((out/'lib/.quiet/preferences.json').read_text())
    assert prefs['line_height'] == (initial if case == 'gap' else target)
    assert prefs['para_gap'] == (initial if case == 'line' else target)
    for i in range(1,7):
        assert (out/'lib'/folder/f'{i}.md').read_text() == text

# The first saved card is beside the blank one. Look for its white lower edge
# and each line of ink before that edge, so a clipped last line fails the test.
def measure(key):
    im = Image.open(out/(key+'.png')).convert('RGB')
    w, h = im.size
    end = next(y for y in range(h//10, h*3//5) if min(im.getpixel((int(w*.71), y))) <= 251)
    ink = [y for y in range(h//15, end)
           if any(max(im.getpixel((x, y))) < 130 for x in range(int(.508*w), int(.66*w)))]
    rows = [min(y for _, y in group) for _, group in groupby(enumerate(ink), lambda a: a[1]-a[0])]
    print(key, end, rows)
    return end, rows

before, compact = measure('compact')
after, relaxed = measure('loose')
assert len(compact) == len(relaxed) == 7
assert after > before
factor = {'both': 1.6, 'line': 1.18, 'gap': 1.3}[case]
assert relaxed[-1]-relaxed[0] > factor*(compact[-1]-compact[0])
