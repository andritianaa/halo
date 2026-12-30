"""#979. Fresh CLI processes over a generated library. No system caches are flushed."""
import json
import os
from pathlib import Path
import platform
import statistics
import subprocess
import tempfile
import time

out = Path(os.environ.get("SHOTS_DIR", "out")).resolve()
out.mkdir(exist_ok=True, parents=True)
with tempfile.TemporaryDirectory() as temp:
    root = Path(temp)
    lib = root / "library"
    lib.mkdir()
    binary = Path(os.environ["FDL_BIN"]).resolve()
    command = [binary] if binary.stem == "halo-note-cli" else [binary, "--cli"]
    env = dict(os.environ, HALO_NOTES_HOME=str(lib), HALO_NOTES_CLOUD_HOME=str(root / "cloud"), HALO_NOTES_NO_TELEMETRY="1")
    for i in range(720):
        text = f"## Milestone {i}\n\n" + "".join(f"Quarterly budget plan {j} for team {i}.\n\n" for j in range(8))
        (lib / f"Review {i}.md").write_text(text, encoding="utf-8")
    data = {"platform": platform.platform(), "documents": 720}
    def run(*args):
        start = time.perf_counter()
        result = subprocess.run([*command, "--library", lib, *args], env=env, capture_output=True, check=True, timeout=90)
        return round((time.perf_counter() - start) * 1000, 1), result.stdout
    for op in ("outline", "read", "find"):
        query = "budget" if op == "find" else "Review 719.md"
        samples = []
        for _ in range(6):
            ms, stdout = run(op, query)
            samples.append(ms)
            assert (b"720 documents match" if op == "find" else b"Milestone 719") in stdout, stdout[:250]
        data[op] = dict(first_ms=samples[0], median_ms=statistics.median(samples[1:]), samples_ms=samples, bytes=len(stdout))
        (out / (op+".txt")).write_bytes(stdout)
    data["skill_bytes"] = len(run("skill")[1])
    section = run("blocks","Review 719.md#Milestone 719","--section","--grep","budget","--json")[1]
    data["section_blocks"] = len(json.loads(section)["blocks"])
    (out / "section.json").write_bytes(section)
    (out / "metrics.json").write_text(json.dumps(data, indent=2))
    if not os.environ.get("BASELINE"):
        assert data["section_blocks"] == 8, section
        data["compact_bytes"] = len(run("skill", "--compact")[1])
        assert data["compact_bytes"] < data["skill_bytes"] / 2
        assert b"6 more blocks match" in stdout
        assert b"1 document matches" in run("find", "--title", "--exact", "Review 719")[1]
    (out / "metrics.json").write_text(json.dumps(data, indent=2))
    print(data)
