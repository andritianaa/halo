"""导出为压缩包… (folder_zip): a folder's pictures go with it, wherever the library keeps them.

A scratch library whose pictures and attachment are all in the top-level folder's hidden .assets:
方案/页.xml (two pictures, a cover, an attachment), 方案/笔记.md and 方案/子/深.md (a picture each,
relative to the file), 首页.md at the top. The folder 方案's right-click menu › 导出为压缩包… (a
scripted `pick`) writes 方案.zip, the top-level folder's the whole library's lib.zip. Each zip is
unpacked (Python's zipfile, and `ditto -x -k` on macOS, as Finder does) into a folder of its own and read:
every picture is there in a visible assets/, nothing hidden (.assets, .halo, .DS_Store) came along,
each Markdown picture is found relative to its file and each DocxXML source relative to the zip's
folder, and the library's own files are unchanged. Shot `toast`: 已导出到「方案.zip」 with
在访达中显示 (not clicked).

Build with --features devtools (FDL_BIN selects the build; target/release/halo_notes by default), then
run this file. The window stays parked offscreen; SHOTS_DIR keeps the screenshots, APPEARANCE=dark takes them dark.
"""
from pathlib import Path
import json
import os
import re
import shutil
import subprocess
import sys
import urllib.parse
import xml.etree.ElementTree as ET
import zipfile

from hlib import scratch_dir

here = Path(__file__).resolve().parent
work = scratch_dir("halo-folder-zip-")
src = work / "lib"
assets = src / ".assets"
(assets / "files" / "f1a2b3c4").mkdir(parents=True)
(src / ".halo").mkdir()
(src / "方案" / "子").mkdir(parents=True)
PNG = bytes.fromhex("89504e470d0a1a0a0000000d4948445200000001000000010806000000"
                    "1f15c4890000000d49444154789c6360f8cf000001010100185dd0b70000000049454e44ae426082")
for name in ("sky.png", "leaf.png", "cover.png", "home pic.png"):
    (assets / name).write_bytes(PNG)
(assets / "files" / "f1a2b3c4" / "plan.pdf").write_bytes(b"%PDF-1.4\n%%EOF\n")
(src / ".halo" / "preferences.json").write_text(json.dumps({"theme": "craft", "appearance": os.environ.get("APPEARANCE", "light"), "english": False, "seen_version": "9.9.9",
                                                             "auto_update": False, "quick_hotkey": False}))
(src / "方案" / "页.xml").write_text('<title cover=".assets/cover.png">页</title>\n<img path=".assets/sky.png" align="left"/>\n<img path=".assets/leaf.png" align="left"/>\n'
                                    '<figure view-type="Card"><source path=".assets/files/f1a2b3c4/plan.pdf" name="plan.pdf"/></figure>\n<p></p>\n')
(src / "方案" / "笔记.md").write_text("# 笔记\n\n![](../.assets/leaf.png)\n\n正文。\n")
(src / "方案" / "子" / "深.md").write_text("![天空](../../.assets/sky.png)\n")
(src / "方案" / ".DS_Store").write_bytes(b"\0")
(src / "首页.md").write_text("![](.assets/home%20pic.png)\n")
(src / "缺图").mkdir()
(src / "缺图" / "旧笔记.md").write_text("![](../.assets/gone.png)\n")

out = work / "out"
sub_zip, top_zip, gone_zip = work / "方案.zip", work / "lib.zip", work / "缺图.zip"
script = work / "run.txt"
script.write_text(f"""resize 1280 800
wait 2500
pick {sub_zip}
rrow 方案
wait 600
shot menu
row 更多
wait 500
row 导出为压缩包…
wait 2500
move 1260 780
shot toast
pick {top_zip}
rrow lib
wait 600
shot top-menu
row 更多
wait 500
row 导出为压缩包…
wait 2500
pick {gone_zip}
rrow 缺图
wait 600
row 更多
wait 500
row 导出为压缩包…
wait 2500
move 1260 780
shot toast-missing
quit
""")
binary = os.environ.get("FDL_BIN") or str(here.parent.parent / "target" / "release" / "halo_notes")
code = subprocess.run([sys.executable, str(here / "run.py"), str(script), str(src), str(out)], env=dict(os.environ, FDL_BIN=binary)).returncode
if os.environ.get("SHOTS_DIR"):
    for p in out.glob("*.png"):
        shutil.copy(p, Path(os.environ["SHOTS_DIR"]) / p.name)
left = subprocess.run(["pgrep", "-f", binary], capture_output=True, text=True).stdout.split()
assert not left, f"halo_notes still running: {left}"
assert code == 0, f"the run failed; see {out / 'log'}"
for shot in ("menu", "top-menu", "toast", "toast-missing"):
    assert (out / f"{shot}.png").exists(), f"no {shot} shot ({out})"


def unpacked(zip_path, how):
    """The zip unpacked into a folder of its own, by `how` (zipfile, or ditto as Finder does)."""
    dest = work / f"{zip_path.stem}-{how}"
    dest.mkdir()
    if how == "ditto":
        subprocess.run(["ditto", "-x", "-k", str(zip_path), str(dest)], check=True)
    else:
        with zipfile.ZipFile(zip_path) as z:
            assert z.testzip() is None
            for info in z.infolist():
                assert info.flag_bits & 0x800, f"{info.filename}: no UTF-8 flag"
            z.extractall(dest)
    return dest


def check(root, pictures):
    """Unpacked folder `root`: the pictures in assets/, nothing hidden, every source found."""
    names = [p.relative_to(root).as_posix() for p in root.rglob("*")]
    assert not any(part.startswith(".") for n in names for part in n.split("/")), f"hidden files in the zip: {names}"
    for pic in pictures:
        assert (root / "assets" / pic).is_file(), f"{pic} not in {names}"
    found = 0
    for md in (m for m in root.rglob("*.md") if m.parent.name != "缺图"):
        for dest in re.findall(r"!\[[^\]]*\]\(([^)\s]+)\)", md.read_text()):
            target = md.parent / urllib.parse.unquote(dest)
            assert target.is_file() and root.resolve() in target.resolve().parents, f"{md.name}: {dest} not found in the zip"
            found += 1
    for xml in root.rglob("*.xml"):
        tree = ET.fromstring(f"<doc>{xml.read_text()}</doc>")
        for el in tree.iter():
            for key in ("path", "src", "cover"):
                if v := el.get(key):
                    assert (root / v).is_file(), f"{xml.name}: {key}={v} not found from the zip's folder"
                    found += 1
    return found


for how in ("zipfile", "ditto") if sys.platform == "darwin" else ("zipfile",):
    sub = unpacked(sub_zip, how) / "方案"
    assert check(sub, ["sky.png", "leaf.png", "cover.png", "files/f1a2b3c4/plan.pdf"]) == 6
    assert (sub / "子" / "深.md").read_text() == "![天空](../assets/sky.png)\n"
    top = unpacked(top_zip, how) / "lib"
    assert check(top, ["sky.png", "leaf.png", "cover.png", "home pic.png"]) == 7, "lib.zip"
    assert (top / "首页.md").read_text() == "![](assets/home%20pic.png)\n"
# a source not there: left as written, the rest still zipped
with zipfile.ZipFile(gone_zip) as z:
    assert z.read("缺图/旧笔记.md") == "![](../.assets/gone.png)\n".encode()
# the library's own files as they were
assert "../.assets/leaf.png" in (out / "lib" / "方案" / "笔记.md").read_text()
print(f"folder zip: 方案.zip and lib.zip carry their pictures, every source found once unpacked ({work})")
