"""文件夹级排序 under 手动排序: one folder lists by an automatic order of its own, the rest stay as arranged.

Build with --features devtools, then run this file. One temporary library under the global 手动排序
(never set: the default) — folder Alpha (pages Apple/Banana/Cherry, folder Sub with Kiwi/Lemon), folder
Beta (Avocado/Mango), page Delta — whose hand order is newest first, the reverse of the titles. The
sidebar's rows are read back from the `row` step's list (the last step asks for a row that is not there,
so a run ends with exit code 3); settings.json is read on disk.

  set      Alpha's row menu: Sort (not greyed under 手动排序) › Title — Alpha and Sub by title, Beta
           as arranged; page_sort stays manual, folder_sorts has Alpha's
  drag     a drag among Alpha's pages springs back (Alpha sorts on its own); one in Beta still reorders
  page     Alpha's page: 显示 shows Title checked; Manual order there hands Alpha back to the hand order
  follow   set again, then Sort › Follow global: the hand order as it was arranged, nothing lost
  shots    (SHOTS_DIR set) the row menu, the page's 显示 and a refused drag, light and dark, in 简体中文
           (a phone's menus and sheet need an iOS build: the layout is cfg(mobile), a narrow window is not it)
"""
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import time
from hlib import scratch_dir

here = Path(__file__).resolve().parent
repo = here.parent.parent
work = scratch_dir("quiet-folder-sort-manual-")
PREFS = lambda look="light", zh=False: json.dumps({"appearance": look, "english": not zh, "language": "zh" if zh else "en", "seen_version": "9.9.9", "auto_update": False, "quick_hotkey": False})
PROBE = "row __rows__\n"
# A new window's tree: lib unfolded, its folders folded; a click on a folder's row flips its fold.
OPEN_ALL = "row Beta\nwait 600\nrow Alpha\nwait 700\nrow Sub\nwait 700\n"
SET_TITLE = "rrow Alpha\nwait 600\nhoverrow Sort\nwait 500\nrow Title\nwait 600\nkey escape\nwait 300\nkey escape\nwait 300\n"
HAND = {"Alpha": ["Sub", "Lemon", "Kiwi", "Cherry", "Banana", "Apple"], "Beta": ["Mango", "Avocado"]}
TITLES = {"Alpha": ["Sub", "Kiwi", "Lemon", "Apple", "Banana", "Cherry"], "Beta": HAND["Beta"]}


def make_lib():
    lib = work / "lib"
    if lib.exists(): shutil.rmtree(lib)
    (lib / ".quiet").mkdir(parents=True)
    (lib / ".quiet" / "preferences.json").write_text(PREFS())
    for folder in ["Alpha/Sub", "Beta"]:
        (lib / folder).mkdir(parents=True)
    # oldest first: the hand order (newest first, as 手动排序 numbers pages never placed) is the titles reversed
    oldest_first = ["Delta", "Beta/Avocado", "Beta/Mango", "Alpha/Apple", "Alpha/Banana", "Alpha/Cherry", "Alpha/Sub/Kiwi", "Alpha/Sub/Lemon"]
    for i, rel in enumerate(oldest_first):
        title = rel.split("/")[-1]
        (lib / f"{rel}.xml").write_text(f"<title>{title}</title>\n<p>{title} body</p>\n")
        stamp = time.mktime((2026, 1, 1, 0, i, 0, 0, 0, -1))
        os.utime(lib / f"{rel}.xml", (stamp, stamp))
    stamp = time.mktime((2026, 1, 1, 1, 0, 0, 0, 0, -1))
    os.utime(lib / "Alpha" / "Sub", (stamp, stamp))
    return lib


def settings():
    path = work / "lib" / ".quiet" / "settings.json"
    return json.loads(path.read_text()) if path.is_file() else {}


def run(name, script, size=(1300, 850)):
    out = work / name
    out.mkdir()
    (work / "home").mkdir(exist_ok=True)
    kept = settings()
    if kept:
        kept.pop("tabs", None)
        tree = kept.get("sidebar_tree", {})
        tree["expanded"] = [k for k in tree.get("expanded", []) if k.startswith("top:")]
        (work / "lib" / ".quiet" / "settings.json").write_text(json.dumps(kept))
    s = work / f"{name}.txt"
    s.write_text(f"resize {size[0]} {size[1]}\nwait 400\nmove 300 500\nwait 1500\n" + script + PROBE, encoding="utf-8")
    exe = os.environ.get("FDL_BIN") or str(repo / "target" / "release" / "quiet_md")
    env = dict(os.environ, HOME=str(work / "home"), QUIET_MD_HOME=str(work / "lib"), FDL_SCRIPT=str(s), FDL_SHOTS=str(out), FDL_NOBLINK="1", FDL_ANIMATE="1")
    code = subprocess.run([exe], env=env, cwd=out, stdout=open(out / "log", "w"), stderr=subprocess.STDOUT, timeout=300).returncode
    log = (out / "log").read_text(errors="replace")
    seen = re.search(r'titled "__rows__"; shown: (\[.*\])', log)
    assert code == 3 and seen, f"{name}: exit {code}: {log[-800:]}"
    return [r for r in json.loads(seen.group(1)) if r != "Settings"], out


def under(rows, folder, n):
    at = rows.index(folder)
    return rows[at + 1: at + 1 + n]


def check(rows, want):
    for folder, kids in want.items():
        assert under(rows, folder, len(kids)) == kids, f"{folder}: {under(rows, folder, len(kids))}, want {kids}; rows {rows}"


def own_sorts():
    return list(settings().get("folder_sorts", {}).values())


def case_set():
    rows, _ = run("set", "rrow Alpha\nwait 600\nhoverrow Sort\nwait 500\nshot 01-sort-open\nrow Title\nwait 600\nkey escape\nwait 300\nkey escape\nwait 300\n" + OPEN_ALL)
    check(rows, TITLES)
    s = settings()
    assert s.get("page_sort", "manual") == "manual", s
    assert own_sorts() == [{"sort": "title", "dir": "asc"}], s


def case_drag():
    # Alpha's Cherry dragged onto Banana's place: it sorts by title, so it goes back; Beta's Avocado above Mango stays
    drag = lambda a, b: f"downat {a}\nwait 100\ndragat {a} 0.5 0.2\nwait 100\ndragat {b} 0.5 0.2\nwait 200\ndragat {b} 0.5 0.1\nwait 300\nupat {b} 0.5 0.1\nwait 900\n"
    rows, _ = run("drag", OPEN_ALL + drag("Cherry", "Apple") + "shot 02-drag-refused\n" + drag("Avocado", "Mango"))
    check(rows, {"Alpha": TITLES["Alpha"], "Beta": ["Avocado", "Mango"]})
    HAND["Beta"] = TITLES["Beta"] = ["Avocado", "Mango"]


def case_page():
    rows, _ = run("page", "row Alpha\nwait 900\nanchor page-view\nwait 500\nshot 03-page-view\nrow Manual order\nwait 600\nkey escape\nwait 300\n"
                  "row Beta\nwait 600\nrow Sub\nwait 700\n")
    check(rows, HAND)
    assert own_sorts() == [], settings()


def case_follow():
    rows, _ = run("follow", SET_TITLE + "rrow Alpha\nwait 600\nhoverrow Sort\nwait 500\nrow Follow global\nwait 600\nkey escape\nwait 300\nkey escape\nwait 300\n" + OPEN_ALL)
    check(rows, HAND)
    assert own_sorts() == [], settings()


def case_shots(dest):
    for look in ["light", "dark"]:
        make_lib()
        (work / "lib" / ".quiet" / "preferences.json").write_text(PREFS(look, zh=True))
        z = ("rrow Alpha\nwait 600\nhoverrow 排序\nwait 600\nshot desk-row-menu\nrow 标题\nwait 600\nkey escape\nwait 300\nkey escape\nwait 300\n"
             + OPEN_ALL + "row Alpha\nwait 600\nrow Alpha\nwait 900\nanchor page-view\nwait 600\nshot desk-page-view\nkey escape\nwait 400\n"
             "downat Banana\nwait 100\ndragat Banana 0.5 0.2\nwait 100\ndragat Apple 0.5 0.2\nwait 200\ndragat Apple 0.5 0.1\nwait 300\nupat Apple 0.5 0.1\nwait 500\nshot desk-drag-toast\nwait 4000\n"
             # Beta follows the global 手动排序: 显示 shows it checked, no direction
             "row Beta\nwait 900\nanchor page-view\nwait 600\nshot desk-page-view-hand\nkey escape\nwait 400\n")
        _, out = run(f"shots-desk-{look}", z)
        for png in out.glob("*.png"):
            shutil.copy(png, Path(dest) / f"{look}-{png.name}")


cases = {"set": case_set, "drag": case_drag, "page": case_page, "follow": case_follow}
make_lib()
failed = []
for name in sys.argv[1:] or cases:
    try:
        cases[name]()
        print(f"ok   {name}")
    except AssertionError as e:
        failed.append(name)
        print(f"FAIL {name}: {e}")
if os.environ.get("SHOTS_DIR"):
    case_shots(os.environ["SHOTS_DIR"])
print(work)
sys.exit(1 if failed else 0)
