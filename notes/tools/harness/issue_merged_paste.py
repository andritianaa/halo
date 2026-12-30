"""#946. A merged destination must never swallow a second clipboard value."""
import json
import os
from pathlib import Path
import tempfile

from saved_versions import versions


ROWS = [['地点', '车次'], ['杭州', 'G1'], ['合并保留'], ['无锡', 'G3'], ['上海', 'G4']]
PASTE = [['苏州', 'G12'], ['南京', 'G25']]


def content(doc):
    assert doc.findtext('p') == '表格外不变'
    assert doc.find('.//td[@colspan="2"]') is not None
    return [[''.join(td.itertext()).strip() for td in row if td.tag in ('td', 'th')] for row in doc.iter('tr')]


def verify(states, last, baseline):
    observed = []
    for doc in states + [last]:
        rows = content(doc)
        if not observed or rows != observed[-1]:
            observed.append(rows)
    if baseline:
        damaged = ROWS[:1] + [PASTE[0], PASTE[1][:1]] + ROWS[3:]
        assert observed == [ROWS, damaged, damaged[:3] + PASTE, damaged, ROWS], observed
    else:
        assert observed == [ROWS, ROWS[:3] + PASTE, ROWS], observed
    return observed


def main():
    out = Path(os.environ['SHOTS_DIR']).resolve()
    out.mkdir(exist_ok=True, parents=True)
    baseline = os.environ.get('BASELINE') == '1'
    with tempfile.TemporaryDirectory() as tmp:
        src = Path(tmp)/'source'
        (src/'.quiet').mkdir(parents=True)
        (src/'.quiet/preferences.json').write_text(json.dumps(dict(language='zh', appearance='light', opaque_window=True,
            auto_update=False, quick_hotkey=False, seen_version='9.9.9', always_show_tabs=True)))
        def grid(rows):
            return '<table>' + ''.join('<tr>' + (f'<td colspan="2">{r[0]}</td>' if len(r) == 1 else
                ''.join(f'<td>{v}</td>' for v in r)) + '</tr>' for r in rows) + '</table>'
        (src/'行程.xml').write_text('<title>行程</title>' + grid(ROWS) + '<p>表格外不变</p>')
        page = Path(tmp)/'two-rows.html'
        page.write_text(grid(PASTE))
        steps = Path(tmp)/'steps'
        restore = 'key cmd-z\nkey cmd-s\nwait 1150\n' if baseline else ''
        steps.write_text(f"""resize 1000 720
wait 1550
row 行程
wait 1000
shot initial
clip clear
clip html {page}
record {out}/merged.mp4
wait 500
click 449 235
wait 400
key cmd-v
wait 400
shot conflict
key cmd-s
wait 1150
click 449 314
wait 450
clip html {page}
key cmd-v
key cmd-s
wait 1250
shot pasted
key cmd-z
key cmd-s
wait 1100
{restore}shot restored
record stop
""")
        history, last = versions(steps, src, out, '行程.xml')
        (out/'cells.json').write_text(json.dumps([content(doc) for doc in history], ensure_ascii=False))
        verify(history, last, baseline)


if __name__ == '__main__':
    main()
