"""#965. Open a tall picture's caption, edit it with the toolbar gone and verify the saved text."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from PIL import Image, ImageDraw, ImageChops

out = Path(os.environ['SHOTS_DIR']).resolve()
out.mkdir(exist_ok=True, parents=True)
with tempfile.TemporaryDirectory() as tmp:
    src = Path(tmp)/'source'
    (src/'.quiet').mkdir(parents=True)
    (src/'.quiet/preferences.json').write_text(json.dumps(dict(language='zh', appearance='light', seen_version='9.9.9',
        quick_hotkey=False, auto_update=False)))
    (src/'.assets').mkdir()
    image = Image.new("RGB",(1200,1800),"#e5edf7")
    draw = ImageDraw.Draw(image)
    for i in range(9):
        draw.rounded_rectangle((80,60+i*195,1140-i*75,190+i*195),12,fill='#7a99c9')
    image.save(src/'.assets/chart.png')
    (src/'月报.xml').write_text('<title>月报</title><p>一至九月</p><img path=".assets/chart.png" width="640" caption="月度记录"/><p>附注</p>')
    steps = Path(tmp)/'steps'
    scrolled = os.environ.get('CAPTION_SCROLLED') == '1'
    size = '1370 820' if scrolled else '1160 660'
    scroll = 'wheel 800 500 475\nwait 1100\nspot after-scroll\nshot scrolled' if scrolled else ''
    steps.write_text(f"""resize {size}
wait 1700
row 月报
wait 1250
record {out}/caption.mp4
{scroll}
click 680 407
wait 850
shot toolbar
clickat image-caption-tool
wait 900
shot field
key cmd-a
type 各月新增订单
wait 1200
shot changed
key enter
wait 1100
record stop
""")
    subprocess.run([sys.executable, Path(__file__).with_name('run.py'), steps, src, out], env=dict(os.environ, FDL_LIB_NAME='lib'), check=True)
    saved = (out/'lib/月报.xml').read_text()
    assert 'caption="各月新增订单"' in saved and "月度记录" not in saved and "附注" in saved, saved
    assert (out/'lib/.assets/chart.png').read_bytes() == (src/'.assets/chart.png').read_bytes()

    # A successful save alone would also pass if the toolbar covered the typing.
    # Locate the lower selection edge and require visible text changes below it.
    with Image.open(out/'field.png') as field, Image.open(out/'changed.png') as changed:
        width = int(size.split()[0])
        scale = changed.width / width
        x = round((width/2 + 140)*scale)
        border = max(y for y in range(changed.height) if changed.getpixel((x,y))[0] < 100 and changed.getpixel((x,y))[2] > 200)
        dx = round(120*scale)
        crop = (x-dx, border+1, x+dx, min(changed.height, border+round(30*scale)))
        diff = ImageChops.difference(field.crop(crop).convert('RGB'), changed.crop(crop).convert('RGB'))
        box = diff.convert('L').point(lambda v: 255 if v > 40 else 0).getbbox()
        assert box and box[2]-box[0] > 50*scale and box[3]-box[1] > 9*scale, box
        assert border + 1 + box[3] < changed.height - 2*scale, box
    if scrolled:
        assert 'after-scroll' in (out/'log').read_text()
