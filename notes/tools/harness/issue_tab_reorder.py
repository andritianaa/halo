"""#927. Drag the live tab across two neighbours and back, checking order and the active editor."""
from pathlib import Path
import json
import os
import subprocess
import sys
import tempfile

def drag(x0,x1):
    points = [round(x0+(x1-x0)*i/21) for i in range(1,22)]
    return (f"move {x0} 24\ndown {x0} 24\nwait 150\n" +
            "".join(f"dragto {x} 24\nwait 35\n" for x in points) + f"wait 300\nup {x1} 24\nwait 950")

out = Path(os.environ['SHOTS_DIR']).resolve()
out.mkdir(exist_ok=True, parents=True)
with tempfile.TemporaryDirectory() as tmp:
    src = Path(tmp)/'source'
    (src/'.quiet').mkdir(parents=True)
    (src/'.quiet/preferences.json').write_text(json.dumps(dict(language='en', english=True, appearance='light', seen_version='9.9.9',
        quick_hotkey=False, auto_update=False)))
    for title in ('Alpha','Bravo','Charlie'):
        (src/(title+'.md')).write_text('Notes for '+title+'\n')
    steps = Path(tmp)/'steps'
    steps.write_text(f"""resize 1340 850
wait 1700
row Alpha
wait 700
key cmd-t
wait 450
row Bravo
wait 700
key cmd-t
wait 450
row Charlie
wait 700
key cmd-1
wait 800
shot before
tabbar *Alpha Bravo Charlie
record {out}/reorder.mp4
wait 550
{drag(368,932)}
shot right
tabbar Bravo Charlie *Alpha
showing Alpha
{drag(825,330)}
shot left
tabbar *Alpha Bravo Charlie
showing Alpha
record stop
key cmd-2
wait 600
{drag(825,330)}
shot previously_inactive
tabbar *Charlie Alpha Bravo
showing Charlie
key cmd-2
wait 700
showing Alpha
key cmd-3
wait 700
showing Bravo
key cmd-1
wait 700
showing Charlie
shot reselected
""")
    subprocess.run([sys.executable, Path(__file__).with_name('run.py'), steps, src, out],
                   env=dict(os.environ, FDL_LIB_NAME="lib", FDL_ANIMATE="1"), check=True)
    log = (out/'log').read_text()
    assert log.count('devtools: tabbar ')==4 and log.count('devtools: showing "Alpha"')==3, log[-900:]
