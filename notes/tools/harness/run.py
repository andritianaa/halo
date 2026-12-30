"""Scripted run of Halo notes against a throwaway library.

usage: python3 tools/harness/run.py <script.txt> [lib_dir] [work_dir]
  lib_dir  default: tools/harness/lib_clean  (copied fresh every run, never mutated)
  work_dir default: /tmp/fdl-run             (shots/*.png and `log` land here)
  FDL_BIN  default: target/release/halo_notes of this checkout
  FDL_LIB_NAME  default: lib (the copy's folder name, shown as its top-level folder's name)
Bench numbers: grep -a bench <work_dir>/log
"""
import os, shutil, subprocess, sys
here = os.path.dirname(os.path.abspath(__file__))
repo = os.path.dirname(os.path.dirname(here))
lib_src = os.path.abspath(sys.argv[2]) if len(sys.argv) > 2 else os.path.join(here, 'lib_clean')
work = os.path.abspath(sys.argv[3]) if len(sys.argv) > 3 else '/tmp/fdl-run'
os.makedirs(work, exist_ok=True)
script = os.path.join(work, 's.txt')
open(script, 'w').write(open(sys.argv[1]).read() + '\nquit\n')
lib = os.path.join(work, os.environ.get('FDL_LIB_NAME') or 'lib')
shutil.rmtree(lib, ignore_errors=True); shutil.copytree(lib_src, lib)
binary = os.environ.get('FDL_BIN') or os.path.join(repo, 'target', 'release', 'halo_notes')
# Release builds leave the script driver out and would just sit there.
if b'devtools: cannot read' not in open(binary, 'rb').read():
    sys.exit(f'{binary} has no script driver: build it with `cargo build --release --features devtools`')
env = {'HOME': os.path.expanduser('~'), 'HALO_NOTES_HOME': lib, 'FDL_SCRIPT': script,
       'FDL_SHOTS': work, 'PATH': '/opt/homebrew/bin:/usr/bin:/bin'}
if sys.platform == 'win32':
    # Windows needs SystemRoot to initialize the native drag-and-drop helper.
    for name in ('SYSTEMROOT', 'WINDIR', 'TEMP', 'TMP', 'PATH'):
        if name in os.environ: env[name] = os.environ[name]
    env.update(HOME=work, USERPROFILE=work, HALO_NOTES_NO_TELEMETRY='1', HALO_NOTES_CLOUD_HOME=os.path.join(work, 'cloud'))
for k in ('FDL_SEED', 'FDL_BOARD_PROF', 'FDL_BOARD_RENDER', 'FDL_BOARD_SCROLL_BARS', 'FDL_TRACE', 'FDL_FRAMES', 'FDL_NOPARK', 'FDL_WINDOW_CAPTURE', 'FDL_NOBLINK', 'FDL_CLOCK', 'FDL_ANIMATE', 'FDL_TOUCH', 'FDL_RECORD_FPS', 'FDL_RECORD_EVERY', 'FDL_RECORD_START', 'TMPDIR', 'HALO_NOTES_UPDATE_URL', 'HALO_NOTES_FONT_URL', 'HALO_NOTES_FONT_DIR', 'HALO_NOTES_TRIAL_FONTS', 'HALO_NOTES_FOLDERS', 'HALO_NOTES_COMPONENTS', 'FDL_TREE_WRITE_DELAY', 'HALO_NOTES_CLOUD_FAKE', 'HALO_NOTES_CLOUD_API', 'HALO_NOTES_CLOUD_HOME', 'HALO_NOTES_SELFHOST'):
    if k in os.environ: env[k] = os.environ[k]
code = subprocess.run(binary, env=env, cwd=work, stdout=open(os.path.join(work, 'log'), 'w'), stderr=subprocess.STDOUT).returncode
# 3: a `row` / `anchor` step found nothing to click (the reason is in the log).
if code: sys.exit(f'halo_notes exited with {code}; see {os.path.join(work, "log")}')
