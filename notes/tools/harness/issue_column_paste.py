"""#964 #946. Excel single-column paste with quoted newlines, blank cells and escaped quotes."""
import json
import os
from pathlib import Path
from saved_versions import versions
import tempfile

out = Path(os.environ['SHOTS_DIR']).resolve()
out.mkdir(exist_ok=True, parents=True)
with tempfile.TemporaryDirectory() as tmp:
    src = Path(tmp)/'source'
    (src/'.quiet').mkdir(parents=True)
    (src/'.quiet/preferences.json').write_text(json.dumps(dict(language='zh', appearance='light', opaque_window=True,
        auto_update=False, quick_hotkey=False, seen_version='9.9.9', always_show_tabs=True)))
    rows = [['城市','车次']]+[['',f'G{n}'] for n in range(1,6)]+[['上海','G70']]
    data = Path(tmp)/'stations.txt'
    plain = os.environ.get('PLAIN_COLUMN') == '1'
    data.write_bytes(('苏州\r\n南京\r\n\r\n杭州\r\n宁波\r\n' if plain else '"苏州\n北站"\r\n南京\r\n\r\n"杭州""东站"\r\n宁波\r\n').encode())
    grid = ''.join(f'<tr><td>{city}</td><td>{train}</td></tr>' for city,train in rows)
    (src/'旅行.xml').write_text(f'<title>旅行</title><table>{grid}</table><p>保留这段话</p>')
    steps = Path(tmp)/'steps'
    steps.write_text(f"""resize 1000 720
wait 1550
row 旅行
wait 1000
shot initial
record {out}/rows.mp4
wait 550
click 449 282
wait 500
shot selected
clip text {data}
key cmd-v
wait 800
key cmd-s
wait 1200
shot removed
key cmd-z
key cmd-s
wait 950
shot restored
record stop
""")
    history, last = versions(steps, src, out, '旅行.xml')
    def content(doc):
        return [['|'.join(t.strip() for t in c.itertext() if t.strip()) for c in row if c.tag in ('td','th')] for row in doc.iter('tr')]
    expected = [rows[0],['苏州|北站','G1'],['南京','G2'],rows[3],['杭州"东站','G4'],['宁波','G5'],rows[6]]
    if plain:
        expected[1][0], expected[4][0] = '苏州', '杭州'
    snapshots = [content(doc) for doc in history]
    (out/'cells.json').write_text(json.dumps(snapshots, ensure_ascii=False))
    assert expected in snapshots, snapshots
    assert all(t in [rows, expected] for t in snapshots), snapshots
    assert content(last) == rows and last.find('p').text == '保留这段话'
