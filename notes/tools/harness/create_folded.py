"""Creating a page respects the folder-click expansion preference (#891)."""
import json
import os
from pathlib import Path
import re
import subprocess

from hlib import scratch_dir

root = Path(__file__).resolve().parents[2]
exe = os.environ.get("FDL_BIN") or root / "target/release/halo_notes"
work = scratch_dir("halo-create-folded-")
for expand in (False, True):
    out = work / str(expand)
    lib = out / "lib"
    (lib / ".halo").mkdir(parents=True)
    (out / "home").mkdir()
    (lib / ".halo/preferences.json").write_text(json.dumps({
        "folder_name_unfolds": expand, "language": "en", "seen_version": "9.9.9",
        "quick_hotkey": False, "auto_update": False, "usage_stats": False,
    }))
    (lib / "Project").mkdir()
    (lib / "Project/Existing.md").write_text("Example")
    (lib / "Start.md").write_text("Start")
    script = out / "steps"
    script.write_text("""resize 1200 850
wait 1500
row Project
wait 600
showing Project
key cmd-n
wait 1200
type Created
wait 1500
row __rows__
""")
    env = dict(os.environ, HOME=str(out / "home"), HALO_NOTES_HOME=str(lib), FDL_SCRIPT=str(script),
               FDL_SHOTS=str(out), FDL_NOBLINK="1")
    run = subprocess.run([exe], cwd=out, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=90)
    log = run.stdout.decode(errors="replace")
    seen = re.search(r'titled "__rows__"; shown: (\[.*\])', log)
    assert run.returncode == 3 and seen, log[-800:]
    assert ("Existing" in json.loads(seen.group(1))) == expand, seen.group(1)
    assert len([p for p in (lib / "Project").iterdir() if p.suffix in (".xml", ".md")]) == 2, log[-800:]
    print(f"folder_name_unfolds={expand}: passed")
