"""#905. Unindexed duplicate in Trash vs. same ID, different contents. Never use real notes."""
from pathlib import Path
import json
import os
import subprocess
import tempfile

out = Path(os.environ["SHOTS_DIR"]).resolve()
out.mkdir(exist_ok=True, parents=True)
app = Path(os.environ["FDL_BIN"]).resolve()
report = []
for ext in ("md", "xml"):
    for same in (False, True):
        with tempfile.TemporaryDirectory() as tmp:
            lib = Path(tmp)/"lib"
            lib.mkdir()
            env = dict(os.environ, HALO_NOTES_HOME=str(lib), HALO_NOTES_CLOUD_HOME=tmp+"/cloud", HALO_NOTES_NO_TELEMETRY="1")
            def cli(*args, success=True):
                r = subprocess.run([app, "--cli", "--library", lib, "--json", *args], env=env, capture_output=True, text=True, timeout=30)
                assert (r.returncode==0)==success, (args,r.stdout,r.stderr)
                return json.loads(r.stdout) if success else (r.stderr or r.stdout)
            note = lib/("日程."+ext)
            fmt = "<title>日程</title><p>{}</p>" if ext=="xml" else "{}\n"
            before = fmt.format("周六出发").encode()
            old = before if same else fmt.format("周日出发").encode()
            note.write_bytes(before)
            key = cli("ls")[0]["id"]
            trash = lib/".halo"/"trash"/(key+"."+ext)
            trash.parent.mkdir(exist_ok=True,parents=True)
            trash.write_bytes(old)
            result = cli("rm","日程",success=same)
            assert trash.read_bytes()==old
            assert note.exists()!=same
            if same:
                assert result["trash"] and result["committed"]
                assert cli("untrash","日程")["untrash"]
                assert not trash.exists()
            else:
                assert "回收站" in result or "trash" in result.lower(), result
            assert note.read_bytes()==before
            report.append(dict(name=note.name, identical=same, original=before.decode(), duplicate=old.decode(),
                               deleted=same, restored=same, final=note.read_text()))
(out/"result.json").write_text(json.dumps(report,ensure_ascii=False,indent=2))
print(len(report), "collision and recovery cases passed")
