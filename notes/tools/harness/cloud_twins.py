"""「Halo notes (2)」 becomes 「Halo notes」 when nothing would be lost (staging).

Build with --release --features devtools (and the `halo-note --cli` CLI beside it), then run with
HALO_NOTES_CLOUD_TEST_SECRET set. A first computer (the CLI) puts its 「Halo notes」 in the cloud.
The second (the app, in a temporary folder) has a 「Halo notes」 of its own that never synced,
and the cloud's came down beside it as 「Halo notes (2)」 (cloned with the CLI, as an older
build did). Once the app has synced it:

  same    the folder here holds nothing the cloud's lacks: it is put away (HALO_NOTES_REMOVED_DIR,
          instead of the Trash), the cloud's takes the name 「Halo notes」 on disk and in the
          sidebar, and it syncs on from there (an edit made afterwards reaches the cloud);
  differs one file only here: both stay, as they were, and the log says which is which.

Everything is in temporary folders with a temporary HOME. Pass case names to run only those.
"""
import json
import os
from pathlib import Path
import subprocess
import sys
import uuid
from hlib import scratch_dir

here = Path(__file__).resolve().parent
repo = here.parent.parent
secret = os.environ.get("HALO_NOTES_CLOUD_TEST_SECRET")
if not secret: sys.exit("HALO_NOTES_CLOUD_TEST_SECRET is needed (staging's test sign-in)")
API = os.environ.get("HALO_NOTES_CLOUD_API", "https://staging.api.halo.invalid")
PREFS = json.dumps({"appearance": "light", "english": True, "language": "en", "seen_version": "9.9.9", "auto_update": False, "quick_hotkey": False})
app = os.environ.get("FDL_BIN") or str(repo / "target" / "release" / "halo_notes")
cli = str(Path(app).with_name("halo-note-cli"))
PNG = bytes([0x89, 80, 78, 71, 13, 10, 26, 10, 1, 2, 3])


def halo(env, *args):
    r = subprocess.run([cli, *args], env=env, capture_output=True, text=True, timeout=180)
    assert r.returncode == 0, f"halo-note-cli {' '.join(args)}: {r.stdout}{r.stderr}"
    return r.stdout


def case(name):
    work = scratch_dir(f"halo-cloud-twins-{name}-").resolve()
    email = f"twins-{uuid.uuid4().hex[:10]}@test.halo.invalid"
    common = {"PATH": "/usr/bin:/bin", "HALO_NOTES_CLOUD_API": API, "HALO_NOTES_CLOUD_TEST_SECRET": secret, "HALO_NOTES_CLOUD_TEST_EMAIL": email}
    if "TMPDIR" in os.environ: common["TMPDIR"] = os.environ["TMPDIR"]
    # The first computer's 「Halo notes」, in the cloud.
    first = work / "first" / "Halo notes"
    (first / ".assets").mkdir(parents=True)
    (first / "周报.md").write_text("# 周报\n\n本周\n")
    (first / ".assets" / "p.png").write_bytes(PNG)
    (work / "first-folders.json").write_text(json.dumps({"v": 1, "folders": [{"key": "k-first", "path": str(first), "added": 1}]}))
    (work / "first-home").mkdir()
    a = dict(common, HOME=str(work / "first-home"), HALO_NOTES_CLOUD_HOME=str(work / "first-cloud"), HALO_NOTES_HOME=str(first), HALO_NOTES_FOLDERS=str(work / "first-folders.json"))
    halo(a, "sync", "login")
    library = json.loads(halo(a, "sync", "on", str(first), "--json").strip().splitlines()[-1])["library"]
    # The second: its own 「Halo notes」 (the same page as the cloud's; one more file when they differ), never synced.
    docs = work / "docs"
    mine = docs / "Halo notes"
    (mine / ".halo").mkdir(parents=True)
    (mine / ".halo" / "preferences.json").write_text(PREFS)
    (mine / "周报.md").write_text("# 周报\n\n本周\n")
    if name == "differs": (mine / "只在这里.md").write_text("# 只在这里\n")
    folders = work / "folders.json"
    folders.write_text(json.dumps({"v": 1, "folders": [{"key": "k-mine", "path": str(mine), "added": 1}]}))
    (work / "home").mkdir()
    b = dict(common, HOME=str(work / "home"), HALO_NOTES_CLOUD_HOME=str(work / "cloud"), HALO_NOTES_HOME=str(mine), HALO_NOTES_FOLDERS=str(folders))
    halo(b, "sync", "login")
    twin = docs / "Halo notes (2)"
    halo(b, "sync", "clone", library, str(twin))
    ((twin / ".halo").mkdir(exist_ok=True), (twin / ".halo" / "preferences.json").write_text(PREFS))
    script = "resize 1300 850\nwait 300\nmove 700 500\nwait 16000\nshot after\n"
    if name == "same":
        # Synced on from its new place: a file put in by another program reaches the cloud.
        script += "wait 500\n"
    (work / "s.txt").write_text(script + "quit\n")
    env = dict(b, FDL_SCRIPT=str(work / "s.txt"), FDL_SHOTS=str(work), FDL_NOBLINK="1", HALO_NOTES_REMOVED_DIR=str(work / "removed"))
    code = subprocess.run(app, env=env, cwd=work, stdout=open(work / "log", "w"), stderr=subprocess.STDOUT, timeout=240).returncode
    log = (work / "log").read_text(errors="replace")
    assert code == 0, f"exit {code}: {log[-1500:]}"
    tops = sorted(p.name for p in docs.iterdir())
    links = json.loads(next((work / "cloud").rglob("config.json")).read_text())["folders"]
    if name == "same":
        assert tops == ["Halo notes"], tops
        assert "holds nothing" in log, [l for l in log.splitlines() if "cloud" in l][-10:]
        removed = list((work / "removed").iterdir())
        assert len(removed) == 1 and (removed[0] / "周报.md").read_text() == "# 周报\n\n本周\n", removed
        # The cloud's folder, under the name: its picture, its link pointing here.
        assert (mine / ".assets" / "p.png").read_bytes() == PNG
        assert [(l["path"], l.get("paused", False)) for l in links if l["library"] == library] == [(str(mine), False)], links
        assert any(f["path"] == str(mine) for f in json.loads(folders.read_text())["folders"]), folders.read_text()
        # It syncs on from there: the CLI (same home) syncs it, and the first computer gets a new file.
        (mine / "之后.md").write_text("# 之后\n")
        halo(b, "sync", "now")
        halo(a, "sync", "now")
        assert (first / "之后.md").read_text() == "# 之后\n"
    else:
        assert tops == ["Halo notes", "Halo notes (2)"], tops
        assert "both kept: 1 differ (只在这里.md)" in log, [l for l in log.splitlines() if "cloud" in l][-10:]
        assert (mine / "只在这里.md").exists() and not (work / "removed").exists()
    print(f"ok {name}: {work}")


for c in sys.argv[1:] or ["same", "differs"]: case(c)
