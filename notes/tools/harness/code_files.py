"""Code files in the window (T68), in a scratch library: a folder of code listed in the sidebar with its
notes; one opened, typed in and saved (by ⌘S, by leaving the page, by quitting), its line ends kept; one handed over from outside edited where it is; a file no
program knows the name of opened as text.

Build with --features devtools (any profile). FDL_BIN selects the build; HALO_NOTES_KEEP_TEST_DIRS=1 keeps the files.
"""
import os
from pathlib import Path
import subprocess
import sys
from hlib import scratch_dir

repo = Path(__file__).resolve().parent.parent.parent
binary = os.environ.get("FDL_BIN") or str(repo / "target" / "release" / "halo_notes")
work = scratch_dir("halo-code-files-")
lib, ext = work / "lib", work / "ext"
(lib / "proj").mkdir(parents=True)
ext.mkdir()
main, conf, note = lib / "proj/main.rs", lib / "proj/conf.json", lib / "proj/readme.md"
main.write_bytes(b"fn main() {}\r\n")
conf.write_text('{"a": 1}\n')
note.write_text("# Read me\n\nwords\n")
out, odd = ext / "tool.py", ext / "settings.weird"
out.write_text("print(1)\n")
odd.write_text("k = v\n")


def play(name, steps):
    script = work / f"{name}.txt"
    script.write_text("wait 2500\n" + steps + "\nquit\n")
    env = {"HOME": os.path.expanduser("~"), "HALO_NOTES_HOME": str(lib), "FDL_SCRIPT": str(script), "FDL_SHOTS": str(work), "PATH": "/usr/bin:/bin"}
    log = work / f"{name}.log"
    code = subprocess.run([binary], env=env, cwd=work, stdout=open(log, "w"), stderr=subprocess.STDOUT, timeout=90).returncode
    if code:
        sys.exit(f"{name}: exit {code}; see {log}\n" + "\n".join(log.read_text(errors="replace").splitlines()[-15:]))


def want(what, path, text):
    got = path.read_bytes().decode()
    if got != text:
        sys.exit(f"{what}: {got!r}, not {text!r} ({work})")
    print(f"ok  {what}")


# a row clicked keeps the keys in the sidebar, as for a note: into the text, at its start
into = "click 700 400\nwait 200\nkey cmd-up\n"
play("edit", f"row main.rs\nwait 800\nshowing main.rs\n{into}type a\nkey cmd-s\nwait 300\n"
     f"row conf.json\nwait 800\nshowing conf.json\n{into}type b\nrow main.rs\nwait 800\n{into}type c")
want("⌘S, and quitting before the timer", main, "cafn main() {}\r\n")
want("another page chosen before the timer", conf, 'b{"a": 1}\n')
want("the note beside it", note, "# Read me\n\nwords\n")
play("outside", f"openfile {out}\nwait 1500\nwindow 1\nshowing tool.py\ntype x\nwait 1500\nopenfile {odd}\nwait 1500\nwindow 2\nshowing settings.weird\ntype y\nwait 1500")
want("a script from outside", out, "xprint(1)\n")
want("a name nothing knows", odd, "yk = v\n")
print(f"all passed ({work})")
