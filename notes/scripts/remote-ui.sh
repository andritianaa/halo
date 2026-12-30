#!/bin/bash
# Run tests that open a visible Halo notes window on the UI machine (sida-m1-pro), never here:
#   scripts/remote-ui.sh run <script.txt> [lib_dir]                       tools/harness/run.py there
#   scripts/remote-ui.sh compare <script.txt> <bin_a> <bin_b> [lib_dir]    tools/harness/compare.py there
#   scripts/remote-ui.sh exec [--put <path>]... -- <command...>           any command, in a copy of what it needs
# Built here, run there: the binaries (FDL_BIN, default target/release/halo_notes, built with
# --features devtools), tools/harness, the script, the library and every --put path go to a fresh
# ~/qbuild/ui/<id>/ on the UI machine (laid out as in the repo; bin/a and bin/b are the binaries), the
# command runs there with REPO and BIN pointing into it, and what it leaves in out/ comes back to
# REMOTE_UI_OUT (default target/remote-ui/<id>). One UI run at a time: the lock is ~/qbuild/ui.lock
# there (mkdir takes it, rmdir gives it back, its `owner` says who holds it). An unreachable machine is
# an error: nothing falls back to opening a window here.
# FDL_*, HALO_NOTES_* (but HALO_NOTES_HOME) and HALO_NOTES_CLOUD_* go along. REMOTE_UI_HOST (sida-m1-pro),
# REMOTE_UI_WAIT (seconds to queue for the lock, 1800), REMOTE_UI_LIMIT (seconds a run may take, 900),
# REMOTE_UI_KEEP=1 (leave the remote copy). Exit status is the command's; 75 when the lock never came.
# See local-docs/remote-ui.md.
set -u
say() { printf 'remote-ui: %s\n' "$*" >&2; }
die() { say "$*"; exit 2; }
repo="$(cd "$(dirname "$0")/.." && pwd)"
host="${REMOTE_UI_HOST:-sida-m1-pro}"; wait_s="${REMOTE_UI_WAIT:-1800}"; limit="${REMOTE_UI_LIMIT:-900}"
id="$(hostname -s)-$$-$(date +%Y%m%d-%H%M%S)"
out="${REMOTE_UI_OUT:-$repo/target/remote-ui/$id}"
[ $# -ge 1 ] || { sed -n '2,5p' "$0" | sed 's/^# //' >&2; exit 2; }
mode="$1"; shift
abspath() { (cd "$(dirname "$1")" && printf '%s/%s' "$(pwd)" "$(basename "$1")"); }
devtools() { grep -q 'devtools: cannot read' "$1" 2>/dev/null || die "$1 has no script driver: build it with --features devtools"; }
bins=(); puts=(); cmd=(); lib=""; script=""
case "$mode" in
  run)
    [ $# -ge 1 ] || die "run <script.txt> [lib_dir]"
    script="$(abspath "$1")"; lib="${2:-}"; bins=("${FDL_BIN:-$repo/target/release/halo_notes}")
    rl=tools/harness/lib_clean; [ -z "$lib" ] || rl=in/lib
    cmd=(python3 tools/harness/run.py in/script.txt "$rl" out) ;;
  compare)
    [ $# -ge 3 ] || die "compare <script.txt> <bin_a> <bin_b> [lib_dir]"
    script="$(abspath "$1")"; bins=("$2" "$3"); lib="${4:-}"
    cmd=(python3 tools/harness/compare.py in/script.txt bin/a bin/b out "${lib:+in/lib}") ;;
  exec)
    while [ $# -gt 0 ] && [ "$1" != "--" ]; do
      case "$1" in --put) [ $# -ge 2 ] || die "--put needs a path"; puts+=("$2"); shift 2 ;; *) die "exec: unknown option $1" ;; esac
    done
    [ "${1:-}" = "--" ] && shift; [ $# -ge 1 ] || die "exec [--put <path>]... -- <command...>"
    bins=("${FDL_BIN:-$repo/target/release/halo_notes}"); cmd=("$@") ;;
  *) die "unknown mode $mode (run, compare, exec)" ;;
esac
for b in "${bins[@]}"; do [ -x "$b" ] || die "no binary at $b"; [ "$mode" = exec ] || devtools "$b"; done
[ -z "$lib" ] || [ -d "$lib" ] || die "no library at $lib"
[ -z "$script" ] || [ -f "$script" ] || die "no script at $script"
# an unset lib_dir leaves an empty argument behind
c=(); for a in "${cmd[@]}"; do [ -n "$a" ] && c+=("$a"); done; cmd=("${c[@]}")
[ "$(ssh -o ConnectTimeout=10 -o BatchMode=yes "$host" echo yes 2>/dev/null </dev/null)" = yes ] || die "$host unreachable (Tailscale?) — not running here instead"
q() { printf '%q ' "$@"; }
rsh() { ssh -o BatchMode=yes "$host" "$@" </dev/null; }
# ssh to this machine always exits 0 (it logs in through /usr/bin/login, which drops the status): a
# command's success is read from what it prints, never from ssh's exit status.
ok() { [ "$(rsh "{ $1; } >/dev/null 2>&1 && echo yes")" = yes ]; }
rhome="$(rsh 'printf %s "$HOME"')"; rdir="$rhome/qbuild/ui/$id"; lock="$rhome/qbuild/ui.lock"
held=0
cleanup() {
  # Only what this run started: processes running a binary from its own directory, nothing else.
  rsh "pkill -f $(q "$rdir/bin/") 2>/dev/null; true"
  [ "${REMOTE_UI_KEEP:-}" = 1 ] || rsh "rm -rf $(q "$rdir")"
  [ $held = 1 ] && rsh "[ \"\$(cat $(q "$lock/owner") 2>/dev/null)\" = $(q "$id") ] && rm -f $(q "$lock/owner") $(q "$lock/what") && rmdir $(q "$lock")"
}
trap cleanup EXIT; trap 'exit 130' INT TERM HUP
start=$(date +%s); told=""
while :; do
  ok "mkdir -p $(q "$rhome/qbuild") && mkdir $(q "$lock") && printf %s $(q "$id") > $(q "$lock/owner") && printf %s $(q "$mode ${script##*/} ${cmd[*]}") > $(q "$lock/what")" && { held=1; break; }
  who="$(rsh "cat $(q "$lock/owner") 2>/dev/null; printf ' ('; cat $(q "$lock/what") 2>/dev/null; printf '), since '; stat -f %Sm $(q "$lock") 2>/dev/null" | tr -d '\n')"
  [ "$who" != "$told" ] && { say "waiting for the UI lock on $host, held by $who"; told="$who"; }
  [ $(( $(date +%s) - start )) -lt "$wait_s" ] || { say "gave up after ${wait_s}s; if its holder is gone: ssh $host rm -rf $lock"; exit 75; }
  sleep 10
done
ok "mkdir -p $(q "$rdir/bin" "$rdir/in" "$rdir/out" "$rdir/tools")" || die "cannot make $rdir"
rsync -a --exclude __pycache__ "$repo/tools/harness" "$host:$rdir/tools/" || die "copying tools/harness failed"
n=a; for b in "${bins[@]}"; do rsync -a "$b" "$host:$rdir/bin/$n" || die "copying $b failed"; n=b; done
[ -z "$script" ] || rsync -a "$script" "$host:$rdir/in/script.txt" || die "copying $script failed"
[ -z "$lib" ] || rsync -a "${lib%/}/" "$host:$rdir/in/lib/" || die "copying $lib failed"
for p in ${puts[@]+"${puts[@]}"}; do
  p="$(abspath "$p")"; case "$p" in "$repo"/*) ;; *) die "--put $p is outside the repo" ;; esac
  rsync -aR --exclude __pycache__ "$repo/./${p#$repo/}" "$host:$rdir/" || die "copying $p failed"
done
env=(REPO="$rdir" BIN="$rdir/bin/a" FDL_BIN="$rdir/bin/a" PATH="/opt/homebrew/bin:/Library/Frameworks/Python.framework/Versions/Current/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin")
while IFS='=' read -r k v; do
  case "$k" in HALO_NOTES_HOME|FDL_BIN) ;; FDL_*|HALO_NOTES_*|HALO_NOTES_CLOUD_*) env+=("$k=$v") ;; esac
done < <(env)
say "$mode on $host in $rdir"
# perl's alarm bounds the run; cleanup kills whatever it left behind
rsh "cd $(q "$rdir") && env $(q "${env[@]}") perl -e 'alarm shift; exec @ARGV' $limit $(q "${cmd[@]}"); echo \$? > rc"
code="$(rsh "cat $(q "$rdir/rc") 2>/dev/null")"; case "$code" in ''|*[!0-9]*) say "the run left no exit status"; code=2 ;; esac
[ $code = 142 ] && say "the run took over ${limit}s and was stopped"
mkdir -p "$out"; rsync -a "$host:$rdir/out/" "$out/" && say "results in $out"
exit $code
