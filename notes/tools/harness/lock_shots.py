"""锁定 (WeChat group report, 2026-12-14: 「文档需要加一个锁的功能」): a page locked from its 「…」 opens
read-only with a lock by its title, keys typed and 删除 bring 已锁定's toast with 解锁, and a folder's
right-click menu locks the folder (the page in it then showing 随所在的文件夹锁定). Each case (light,
dark) runs in a temporary library: 工作 (合同, 周报) and 笔记. Screenshots only: build with
--features devtools (FDL_BIN selects the build), then run this file; SHOTS_DIR keeps the shots.
"""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from hlib import scratch_dir

here = Path(__file__).resolve().parent
work = scratch_dir("quiet-lock-shots-")
SHOTS = ["menu", "locked", "typed", "delete", "rowmenu", "foldermenu", "held"]


def library(root, look):
    (root / ".quiet").mkdir(parents=True)
    (root / ".quiet" / "preferences.json").write_text(json.dumps({"appearance": look, "language": "zh", "seen_version": "9.9.9", "auto_update": False, "quick_hotkey": False}))
    (root / "工作").mkdir()
    (root / "工作" / "合同.md").write_text("# 合同\n\n甲方与乙方就项目合作达成如下约定。\n\n1. 交付时间：2027 年 1 月 15 日\n2. 付款方式：分两期支付\n")
    (root / "工作" / "周报.md").write_text("# 周报\n\n本周完成了三项任务。\n")
    (root / "笔记.md").write_text("# 笔记\n")
    return root


def run(look):
    out = work / look
    steps = ["resize 1200 760", "wait 2000", "row 工作", "wait 600", "row 合同", "wait 900", "move 1100 700", "wait 300",
             "clickat doc-more", "wait 500", "shot menu", "row 锁定", "wait 700", "move 1100 700", "wait 300", "shot locked",
             "wait 5500", "click 700 300", "type x", "wait 500", "shot typed",
             "wait 5500", "rrow 合同", "wait 500", "shot rowmenu", "row 删除", "wait 600", "shot delete",
             "wait 5500", "clickat doc-lock", "wait 700", "rrow 工作", "wait 500", "shot foldermenu", "row 更多", "wait 500", "row 锁定", "wait 700",
             "row 周报", "wait 600", "clickat doc-more", "wait 500", "shot held", "key escape", "quit"]
    (work / f"{look}.txt").write_text("\n".join(steps) + "\n")
    r = subprocess.run([sys.executable, str(here / "run.py"), str(work / f"{look}.txt"), str(library(work / f"src-{look}", look)), str(out)],
                       env=dict(os.environ, FDL_NOBLINK="1", FDL_LIB_NAME="Quiet Notes"), timeout=240)
    log = (out / "log").read_text(errors="replace") if (out / "log").exists() else ""
    assert r.returncode == 0 and "PANIC" not in log, log[-1500:]
    if os.environ.get("SHOTS_DIR"):
        d = Path(os.environ["SHOTS_DIR"]); d.mkdir(parents=True, exist_ok=True)
        for s in SHOTS: shutil.copy(out / f"{s}.png", d / f"{look}-{s}.png")
    for s in SHOTS: print(f"{look} {s}: {out / (s + '.png')}")


for case in sys.argv[1:] or ["light", "dark"]:
    run(case)
print("ok", work)
