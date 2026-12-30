"""Comments' ways in and their states (0.2.8). No 评论 in the top bar (飞书's): a page without comments
shows no way in at all, 「…」› 全文评论 opens the box at the page's end, its hint reading on the dark field
(#668); a page with comments folded shows 展开评论's tab at the right edge, a margin mark near the top slipping
below it (its corner showed blue past the tab's), and a page with resolved comments only shows none. With
the pane folded (需要时打开) and the commented words far down the page, the tab picks the first comment and
brings its words into view (#633). A click on a card picks it and shows its reply box without the caret, a click in the box focuses it (飞书's). Your 👍 given, the button is lit and the picker rings it (#669, #670).
Deleting the commented paragraph takes its card out of the pane, kept in 所有评论 as 原文已删除 (#633,
飞书's), a toast saying so with 撤销. A phone-wide window shows the tab too. Build with --features devtools,
then run this file. FDL_BIN selects another build. Only a scratch library is used; SHOTS_DIR keeps the
screenshots, APPEARANCE=dark takes them dark.
"""
from pathlib import Path
import json
import os
import re
import shutil
import subprocess
import sys
from hlib import scratch_dir

here = Path(__file__).resolve().parent
work = scratch_dir("quiet-comment-states-")
COMMENTS = """<comments>
  <comment id="cstate000001" quote="协调法务">
    <reply id="rstate000001" author="李雷" at="2026-12-05T19:14:45.760Z">法务那边我来跟进，周四之前给答复。</reply>
  </comment>
</comments>
"""
NEAR = f"""<title>计划</title>
<p>进度落后两周，需要<span comment-ids="cstate000001">协调法务</span>尽快回复。</p>
<p>第二段没有评论。</p>
{COMMENTS}"""
FAR = "<title>计划</title>\n" + "".join(f"<p>第 {i} 段，没有评论的正文，写得长一点好占一行。</p>\n" for i in range(60)) + \
    f"""<p>进度落后两周，需要<span comment-ids="cstate000001">协调法务</span>尽快回复。</p>\n{COMMENTS}"""
BARE = "<title>计划</title>\n<p>这一页还没有评论。</p>\n"

def run(name, doc, steps, pane="", lang="zh"):
    source = work / f"{name}-source"
    (source / ".quiet").mkdir(parents=True)
    (source / ".quiet" / "preferences.json").write_text(json.dumps({"language": lang, "comment_pane": pane, "profile_name": "韩梅梅", "appearance": os.environ.get("APPEARANCE", "")}))
    (source / "计划.xml").write_text(doc)
    script = work / f"{name}.txt"
    script.write_text("\n".join(["resize 1440 900", "wait 1500", "row 计划", "wait 900", "move 700 860", "wait 400", *steps, "quit", ""]))
    out = work / name
    code = subprocess.run([sys.executable, str(here / "run.py"), str(script), str(source), str(out)]).returncode
    log = (out / "log").read_text(errors="replace")
    assert code == 0 and "PANIC" not in log, f"the {name} run failed; see {out / 'log'}"
    if os.environ.get("SHOTS_DIR"):
        d = Path(os.environ["SHOTS_DIR"]); d.mkdir(parents=True, exist_ok=True)
        for f in out.glob("*.png"): shutil.copy(f, d / f"{name}-{f.name}")
    return log, out / "lib"

def bounds(log, name):
    return [None if m.group(1) == "none" else tuple(float(v) for v in m.group(1).split()) for m in re.finditer(rf'bounds "{re.escape(name)}" (none|[\d. ]+)', log)]

# no way in on a page without comments; 「…」› 全文评论 opens the box at its end
log, _ = run("bare", BARE, ["bounds cm-unfold", "bounds cm-page-box", "shot clean", "clickat doc-more", "wait 400", "shot menu",
    "clickat dm-page-comment", "wait 500", "bounds cm-page-box", "shot box"], lang="en")
u, b = bounds(log, "cm-unfold"), bounds(log, "cm-page-box")
assert u[0] is None and b[0] is None, f"a page without comments showed a way in: tab {u[0]}, box {b[0]}"
assert b[1], "「…」› 全文评论 didn't open the box at the page's end"
# folded: the tab at the right edge, the marks clear of it (one scrolled up to the top)
log, _ = run("folded", NEAR, ["bounds cm-unfold", "shot unfolded", "clickat cm-fold", "wait 500", "bounds cm-unfold", "shot folded",
    "scroll 860 400 -150 300", "wait 600", "bounds cm-unfold", "shot top"])
u = bounds(log, "cm-unfold")
assert u[0] is None and u[1] and u[2], f"展开评论's tab wasn't there just when folded: {u}"
# resolved only: no way in (历史评论 is in 「…」)
RESOLVED = NEAR.replace('<comment id="cstate000001" quote="协调法务">', '<comment id="cstate000001" quote="协调法务" solved-by="李雷" solved-at="2026-12-06T10:00:00.000Z">')
log, _ = run("resolved", RESOLVED, ["bounds cm-unfold", "shot resolved"])
assert bounds(log, "cm-unfold")[0] is None, "a page with resolved comments only showed the tab"
# a phone-wide window: the tab, opening the sheet
log, _ = run("phone", NEAR, ["resize 390 844", "wait 800", "bounds cm-unfold", "shot phone", "clickat cm-unfold", "wait 600", "shot sheet", "clickat doc-more", "wait 400", "shot phone-menu"])
assert bounds(log, "cm-unfold")[0], "a phone-wide window showed no way to its comments"
# #633: folded, the words far down; 评论 picks the first comment and brings its words into view
log, _ = run("locate", FAR, ["bounds words 协调法务", "bounds cm-active", "clickat cm-unfold", "wait 900", "move 700 500", "wait 300", "bounds words 协调法务", "bounds cm-active", "shot located"], pane="demand")
w, a = bounds(log, "words 协调法务"), bounds(log, "cm-active")
assert w[0] is None and a[0] is None, f"the words were in view or a card picked before: {w[0]} {a[0]}"
assert w[1] and a[1], f"评论 didn't bring the comment's words into view and pick it: words {w[1]}, card {a[1]}"
# a click on a card picks it and shows its reply box without the caret (飞书's, the user 12-16); a click in the box focuses it
log, _ = run("pick", NEAR, ["clickat card 协调法务 0.5 0.15", "wait 600", "bounds cm-active", "bounds cm-reply-box", "shot picked",
    "clickat cm-reply-box", "wait 600", "shot typing"])
assert bounds(log, "cm-active")[0] and bounds(log, "cm-reply-box")[0], "a click on the card didn't pick it and show its reply box"
# #669, #670: your 👍 lights the button and the picker rings it
log, lib = run("react", NEAR, ["moveat card 协调法务", "wait 300", "clickat cm-react", "wait 500", "moveat card 协调法务 0.5 0.8", "wait 300", "shot liked",
    "moveat cm-react", "wait 500", "shot picker"])
assert 'emoji="👍" by="韩梅梅"' in (lib / "计划.xml").read_text(), "the 👍 wasn't given"
# #633: the commented paragraph deleted, its card leaves the pane (所有评论 keeps it, 原文已删除)
log, _ = run("deleted", NEAR, ["bounds card 协调法务", "clickat words 协调法务", "wait 200", "key home", "key shift-end", "key backspace", "wait 700", "bounds card 协调法务", "shot deleted",
    "key cmd-z", "wait 700", "bounds card 协调法务", "shot undone"])
c = bounds(log, "card 协调法务")
assert c[0] and c[1] is None and c[2], f"the card didn't leave with its words and come back on undo: {c}"
print(f"comment states: no way in without comments, 「…」› 全文评论 opens the box, the tab only with open comments; folded it finds the first comment; 👍 lit and ringed; a deleted paragraph's card leaves the pane and comes back on undo ({work})")
