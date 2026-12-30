"""#931. A pin protects its page without trapping window-wide Back/Forward."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

out = Path(os.environ["SHOTS_DIR"]).resolve()
with tempfile.TemporaryDirectory() as tmp:
    src = Path(tmp) / "source"
    (src / ".quiet").mkdir(parents=True)
    (src / ".quiet/settings.json").write_text(json.dumps(dict(home_sort="title", home_sort_dir="asc")))
    for name in ("Alpha", "Bravo"):
        (src / f"{name}.md").write_text(f"{name} notes\n")
    for tabs in (False, True):
        dest = out / ("window" if tabs else "here")
        dest.mkdir(parents=True, exist_ok=True)
        (src / ".quiet/preferences.json").write_text(json.dumps(dict(language="en", appearance="light",
            seen_version="9.9.9", auto_update=False, quick_hotkey=False, start_folder=False, new_tab=tabs)))
        steps = ["resize 1280 800", "wait 1800", "row Alpha", "wait 700", "showing Alpha"]
        if tabs:
            steps += [f"record {dest}/history.mp4", "pin", "wait 300", "row Bravo", "wait 700", "tabbar ^Alpha *Bravo",
                      "key cmd-[", "wait 700", "tabbar ^*Alpha Bravo", "shot back",
                      "key cmd-]", "wait 700", "tabbar ^Alpha *Bravo", "shot forward",
                      "pin", "wait 300", "nav back", "wait 700", "tabbar ^*Alpha ^Bravo",
                      "nav forward", "wait 700", "tabbar ^Alpha ^*Bravo", "record stop"]
        else:
            steps += ["row Bravo", "wait 700", "pin", "wait 300", "key cmd-[", "wait 700",
                      "tabbar ^*Bravo", "pin", "wait 300", "key cmd-[", "wait 700",
                      "tabbar *Alpha", "key cmd-]", "wait 700", "tabbar *Bravo"]
        script = Path(tmp) / "steps"
        script.write_text("\n".join(steps) + "\n")
        subprocess.run([sys.executable, Path(__file__).with_name("run.py"), script, src, dest], check=True)
        for note in src.glob("*.md"):
            assert note.read_bytes() == (dest / "lib" / note.name).read_bytes()
