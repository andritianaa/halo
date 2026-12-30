"""#993. Compare the actual Rp picker against USD, then select Rp and verify SQLite.
FDL_BIN=... SHOTS_DIR=... [BASELINE=1] [APPEARANCE=light|dark] [IDR_LANG=en] [RECORD=1]
"""
from contextlib import closing
import json
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess
import sys
import tempfile

from PIL import Image, ImageChops

# Measured in the 1300pt grid. The second column's type icon opens its settings.
X, Y = 600, 112
FIELD, TOP = 341, 360
OK = "892 546"
ROWS = [("Hotel", 1250000), ("Airport transfer", 260000), ("Coffee", 32000)]
LANG = os.getenv("IDR_LANG", "zh")



def seed(lib, look):
    (lib/".quiet").mkdir(parents=True)
    prefs = dict(appearance=look, language=LANG, english=LANG=="en", opaque_window=True,
                 auto_update=False, quick_hotkey=False, seen_version="9.9.9")
    (lib/".quiet/preferences.json").write_text(json.dumps(prefs))
    with closing(sqlite3.connect(lib/"Bali.sqlite")) as db:
        db.executescript("""
        CREATE TABLE _meta (key TEXT PRIMARY KEY, value TEXT);
        INSERT INTO _meta VALUES ('format','2'),('app','Quiet.md');
        CREATE TABLE _tables (id INTEGER PRIMARY KEY, name TEXT, position INTEGER, next_auto INTEGER);
        INSERT INTO _tables VALUES (1,'Bali',0,4);
        CREATE TABLE _fields (id INTEGER PRIMARY KEY, table_id INTEGER, table_name TEXT, name TEXT, position INTEGER, type TEXT, options TEXT, description TEXT);
        INSERT INTO _fields VALUES (2,1,'Bali','Expense',0,'text','{}',''),
          (3,1,'Bali','Amount',1,'currency','{"currency":"Rp","precision":0,"style":"thousands"}','');
        CREATE TABLE _views (id INTEGER PRIMARY KEY, table_id INTEGER, table_name TEXT, name TEXT, position INTEGER, type TEXT, config TEXT);
        INSERT INTO _views VALUES (4,1,'Bali','Budget',0,'grid','{}');
        CREATE TABLE Bali (id INTEGER PRIMARY KEY, _order TEXT, _created_at TEXT, _updated_at TEXT,
          _created_by TEXT, _updated_by TEXT, _auto INTEGER, Expense TEXT, Amount REAL);
        """)
        db.executemany("INSERT INTO Bali(id,_order,_auto,Expense,Amount) VALUES(?,?,?,?,?)",
                       [(10+i, f"a{i}", i, name, amount) for i,(name,amount) in enumerate(ROWS,1)])
        db.commit()


def check(lib, symbol):
    path = (lib/"Bali.sqlite").resolve()
    with closing(sqlite3.connect(path.as_uri()+"?mode=ro", uri=True)) as db:
        field, options = db.execute("SELECT type,options FROM _fields WHERE name='Amount'").fetchone()
        opts = json.loads(options)
        assert field == "currency" and opts["currency"] == symbol, (symbol, field, opts)
        assert opts["precision"] == 0 and opts["style"] == "thousands", opts
        assert db.execute("SELECT Expense,Amount FROM Bali ORDER BY _order").fetchall() == ROWS


def picker(tag):
    return f"""click {X} {Y}
wait 650
move 1160 750
shot {tag}-form
click {X+150} {FIELD}
wait 650
wheel {X+150} {TOP+145} -950
wait 450
move 1160 750
shot {tag}-top
wheel {X+150} {TOP+145} 950
wait 650
move 1160 750
shot {tag}-picker"""


def select(y, tag):
    return f"""click {X+150} {y}
wait 500
shot {tag}-draft
click {OK}
wait 1400
move 1160 750
shot {tag}-saved"""


def run(tmp, out, name, lib, actions):
    folder = tmp/name
    steps = tmp/(name+".txt")
    record = os.getenv("RECORD") == "1"
    start = f"record {out}/{name}.mp4" if record else ""
    steps.write_text(f"""resize 1300 850
wait 1600
row Bali
wait 1300
move 1160 750
shot {name}-table
{start}
{actions}
wait 500
{"record stop" if record else ""}
""", encoding="utf-8")
    shutil.copy2(steps, out/steps.name)
    env = dict(os.environ, FDL_LIB_NAME="lib", FDL_NOBLINK="1", QUIET_CLOUD_HOME=str(tmp/"cloud"))
    try:
        subprocess.run([sys.executable, Path(__file__).with_name("run.py"), steps, lib, folder],
                       env=env, check=True, timeout=120)
    finally:
        for shot in folder.glob("*.png"):
            shutil.copy2(shot, out/shot.name)
        if (folder/"log").exists():
            shutil.copy2(folder/"log", out/(name+".log"))
    for line in steps.read_text(encoding="utf-8").splitlines():
        if line.startswith("shot "):
            assert (folder/(line[5:]+".png")).is_file(), line
    return folder/"lib"


def tick(folder, tag):
    # USD scrolls out of the 320pt menu. Compare only the checkmark column,
    # away from the labels and scrollbar. No assumption about IDR's list index.
    def menu(name):
        with Image.open(folder/(name+".png")) as im:
            return im.convert("RGB").resize((1300,850)).crop((X, TOP+6, X+308, TOP+315))
    def changed(a, b):
        return ImageChops.difference(a, b).convert("L").point(lambda v: 255 if v>55 else 0)
    active = menu(tag+"-picker")
    scroll = changed(active, menu(tag+"-top")).crop((30, 0, 240, 300))
    assert scroll.histogram()[255] > 100, (tag, "the currency list did not scroll")
    diff = changed(active, menu("usd-picker")).crop((261, 0, 318, 309))
    box = diff.getbbox()
    if box is None:
        return None
    left, top, right, bottom = box
    assert 3 <= right-left <= 20 and 2 <= bottom-top <= 18, (tag, "unexpected picker difference", box)
    return TOP+6+(top+bottom)//2


def scenario(out, look, baseline):
    out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="quiet-idr-") as root:
        tmp = Path(root)
        seed(tmp/"source", look)
        check(tmp/"source", "Rp")
        actions = f"""{picker("rp")}
wheel {X+150} {TOP+145} -950
wait 650
{select(TOP+52,"usd")}
{picker("usd")}"""
        saved = run(tmp, out, "compare", tmp/"source", actions)
        check(saved, "$")
        y = tick(out, "rp")
        if baseline:
            assert y is None, ("baseline unexpectedly offers Rp", y)
        else:
            assert y is not None, "No visible Rp checkmark. Inspect rp-picker.png and usd-picker.png."
            actions = "\n".join([picker("choose"), select(y,"idr"), picker("reopened")])
            # Reopen the persisted database without carrying window state from the first library.
            reopen = tmp/"reopen"
            shutil.copytree(tmp/"source"/".quiet", reopen/".quiet")
            with closing(sqlite3.connect((saved/"Bali.sqlite").resolve().as_uri()+"?mode=ro", uri=True)) as src, \
                 closing(sqlite3.connect(reopen/"Bali.sqlite")) as dst:
                src.backup(dst)
            check(reopen, "$")
            restored = run(tmp, out, "save", reopen, actions)
            check(restored, "Rp")
            again = tick(out, "reopened")
            assert again is not None and abs(again-y) <= 2, (y, again)
        check(tmp/"source", "Rp")
        print(look, "baseline" if baseline else "candidate", "Rp row", y, out)


if __name__ == "__main__":
    before = os.getenv("BASELINE") == "1"
    base = Path(os.environ["SHOTS_DIR"]).resolve()/("before" if before else "after")
    for appearance in ([os.environ["APPEARANCE"]] if os.getenv("APPEARANCE") else ["light","dark"]):
        assert appearance in ("light","dark")
        scenario(base/appearance, appearance, before)
