"""#776: pasting many paragraphs into the middle of a long document leaves the caret near the
bottom of the page with the last pasted paragraphs visible above it, in both DocxXML and Markdown
documents, instead of snapping the pasted tail to the very top of the viewport.

Build with --features devtools (FDL_BIN selects the build). SHOTS_DIR keeps the screenshots.
"""
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys

from hlib import scratch_dir

here = Path(__file__).resolve().parent
work = scratch_dir("quiet-paste-scroll-")
W, H = 1200, 850
PREFS = {
    "theme": "craft", "appearance": "light", "english": False, "language": "zh",
    "seen_version": "9.9.9", "auto_update": False, "quick_hotkey": False, "typewriter": False,
}


def run_case(name, filename, content, paste_text, plain=False):
    source = work / f"src-{name}"
    (source / ".quiet").mkdir(parents=True, exist_ok=True)
    (source / ".quiet" / "preferences.json").write_text(json.dumps(PREFS))
    (source / filename).write_text(content)
    clip = work / f"clip-{name}.txt"
    clip.write_text(paste_text)
    key = "cmd-shift-v" if plain else "cmd-v"
    script = work / f"{name}.txt"
    script.write_text(
        f"resize {W} {H}\nwait 1500\nrow 长文档测试\nwait 600\nmove 1150 820\n"
        f"wheel 600 400 1200\nwait 400\nclick 550 400\nwait 200\n"
        f"spot before\ncaret\nshot {name}-before\n"
        f"clip text {clip}\nkey {key}\nwait 300\n"
        f"spot after\ncaret\nshot {name}-after\n"
        f"quit\n"
    )
    out = work / name
    env = dict(os.environ, FDL_NOBLINK="1")
    subprocess.run([sys.executable, str(here / "run.py"), str(script), str(source), str(out)],
                   env=env, check=True, timeout=90)
    left = subprocess.run(["pgrep", "-fl", "quiet_md"], capture_output=True, text=True).stdout
    assert str(out / "lib") not in left, f"still running: {left}"
    log = (out / "log").read_text(errors="replace")
    carets = [(float(y), float(h)) for y, h in re.findall(r"devtools: caret (-?[\d.]+) of ([\d.]+)", log)]
    assert len(carets) == 2, f"expected 2 caret probes in {name}, got {carets}; see {out / 'log'}"
    (by, bh), (ay, ah) = carets
    # Before the fix, `scroll_to(ix, 0)` placed the last pasted block at the very top of the
    # viewport (caret y ~99 of 802), hiding all preceding pasted blocks. With the fix, the caret
    # sits near the bottom margin (within ~80pt of `ah - 40`, well in the lower half of the page).
    assert ay > ah * 0.6 and ay <= ah - 35., (
        f"{name}: caret landed at y={ay:.1f} of {ah:.1f} (expected near bottom margin); see {out}"
    )
    shots_dir = os.environ.get("SHOTS_DIR")
    if shots_dir:
        Path(shots_dir).mkdir(parents=True, exist_ok=True)
        for s in (f"{name}-before.png", f"{name}-after.png"):
            shutil.copy2(out / s, Path(shots_dir) / s)
    print(f"ok {name}: caret {by:.1f} -> {ay:.1f} of {ah:.1f}")


if __name__ == "__main__":
    xml_doc = "<title>长文档测试</title>\n" + "".join(
        f"<p>{'这是第 %03d 段原始正文内容，用来撑开页面高度。' % i * 3}</p>\n" for i in range(80)
    )
    md_doc = "# 长文档测试\n\n" + "\n\n".join(
        f"这是第 {i:03d} 段原始正文内容，用来撑开页面高度。" * 3 for i in range(80)
    )
    big_paste = "\n\n".join(
        f"粘贴进来的第 {j:02d} 段大段文字，包含很多字符用来测试长文本粘贴后的滚动位置和光标落点。" * 4
        for j in range(60)
    )
    tall_tail = big_paste + "\n\n" + ("最后一段超长粘贴文本，在窗口里会折成二十多行以便检验高块尾部对齐。" * 45)

    run_case("776-xml", "长文档测试.xml", xml_doc, big_paste)
    run_case("776-md", "长文档测试.md", md_doc, big_paste)
    run_case("776-plain", "长文档测试.xml", xml_doc, tall_tail, plain=True)
    print("all passed")
