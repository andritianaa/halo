"""Markdown files opened from outside (the Finder's Open With, a double-click, the command line):
with Halo notes running each gets a window of its own, browser-like, not a tab of the window in front
(the user's call, 2026-12-15, after the group report of 2026-12-10 had made them tabs).

In one scratch library, played three times: with the app running, two files handed over as the
system hands them (`openfile`) each get a window (one tab each, the text taking the keyboard), and
one handed over again brings its window forward, no new tab or window (shot `again`); started with
a file on the command line, the main window shows it in place of its page, no tab added; started
with that file again, the same. A PDF handed over is read where it is, in a window of its own, never
copied into the library, and an underline drawn there lands in that file. An HTML page is read where it
is and an Excalidraw board edited there, neither copied in; opening them writes nothing.

Build with --features devtools (any profile). FDL_BIN selects the build; HALO_NOTES_KEEP_TEST_DIRS=1
keeps the shots.
"""
import os
from pathlib import Path
import shutil
import subprocess
import sys
from hlib import scratch_dir

here = Path(__file__).resolve().parent
repo = here.parent.parent
binary = os.environ.get("FDL_BIN") or str(repo / "target" / "release" / "halo_notes")
work = scratch_dir("halo-open-outside-")
lib = work / "lib"
shutil.copytree(here / "lib_clean", lib)
ext = work / "ext"
ext.mkdir()
for name in ("alpha", "beta", "gamma"):
    (ext / f"{name}.md").write_text(f"# {name.title()}\n\n{name} text\n")


def play(name, steps, *args):
    script = work / f"{name}.txt"
    script.write_text("wait 3000\n" + steps + "\nquit\n")
    env = {"HOME": os.path.expanduser("~"), "HALO_NOTES_HOME": str(lib), "FDL_SCRIPT": str(script),
           "FDL_SHOTS": str(work), "PATH": "/opt/homebrew/bin:/usr/bin:/bin"}
    log = work / f"{name}.log"
    code = subprocess.run([binary, *args], env=env, cwd=work, stdout=open(log, "w"), stderr=subprocess.STDOUT).returncode
    text = log.read_text(errors="replace")
    tabs = [l for l in text.splitlines() if l.startswith("devtools: tabs")]
    if code or any("typing false" in l for l in tabs):
        sys.exit(f"{name}: exit {code}, {tabs}; see {log}")
    print(f"ok  {name}: {'; '.join(tabs)}")


a, b, g = (ext / f"{n}.md" for n in ("alpha", "beta", "gamma"))
play("running", f"openfile {a}\nwait 1500\nwindows 2\nwindow 1\ntabs 1\nshowing alpha\n"
     f"openfile {b}\nwait 1500\nwindows 3\nwindow 2\ntabs 1\nshowing beta\n"
     f"openfile {a}\nwait 1500\nwindows 3\nwindow 1\nshowing alpha\ntabs 1\nwait 1000")
play("started-with-a-file", "wait 1000\ntabs 1\nshowing gamma\nwindows 1", str(g))
play("started-with-it-again", "wait 1000\ntabs 1\nshowing gamma\nwindows 1", str(g))
pdf = ext / "report.pdf"
objs = ["<< /Type /Catalog /Pages 2 0 R >>", "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>"]
text = "BT /F1 20 Tf 72 760 Td (A page from outside) Tj ET"
objs.append(f"<< /Length {len(text)} >>\nstream\n{text}\nendstream")
body, at = "%PDF-1.7\n", ""
for i, o in enumerate(objs, 1):
    at += f"{len(body):010} 00000 n \n"
    body += f"{i} 0 obj\n{o}\nendobj\n"
pdf.write_text(body + f"xref\n0 {len(objs) + 1}\n0000000000 65535 f \n{at}trailer\n<< /Size {len(objs) + 1} /Root 1 0 R >>\nstartxref\n{len(body)}\n%%EOF\n")
was = pdf.read_bytes()
play("a-pdf", f"openfile {pdf}\nwait 3000\nwindows 2\nwindow 1\ntabs 1\nshowing report\nshot pdf\nkey cmd-a\nwait 300\nkey cmd-u\nwait 2500")
now = pdf.read_bytes()
if not now.startswith(was) or b"/Underline" not in now[len(was):]: sys.exit(f"the underline is not in the file ({work})")
if list(lib.rglob("*.pdf")): sys.exit(f"the PDF was copied into the library ({work})")
page = ext / "spec.html"
page.write_text("<!doctype html><html><head><title>x</title></head><body><h1>Spec</h1><p>A page from outside</p></body></html>")
board = ext / "flow.excalidraw"
board.write_text('{"type":"excalidraw","version":2,"source":"x","elements":[],"appState":{},"files":{}}')
was = page.read_bytes(), board.read_bytes()
play("html-and-a-board", f"openfile {page}\nwait 2500\nwindows 2\nwindow 1\ntabs 1\nshowing spec\nshot html\n"
     f"openfile {board}\nwait 2500\nwindows 3\nwindow 2\nshowing flow\nshot board\nwait 1500")
if (page.read_bytes(), board.read_bytes()) != was: sys.exit(f"opening a file wrote it ({work})")
play("a-board-drawn-on", "wait 1500\nshowing flow\nkey r\nwait 300\ndrag 700 400 900 520\nwait 3000\nshot drawn", str(board))
if '"rectangle"' not in board.read_text(): sys.exit(f"the rectangle is not in the file ({work})")
if list(lib.rglob("*.html")) or list(lib.rglob("flow*")): sys.exit(f"a file was copied into the library ({work})")
print(f"all passed ({work})")
