#!/bin/zsh
# A release's debug files to the private R2 bucket halo-notes-symbols (never the public downloads),
# where services/stats/symbolicate.mjs finds them to resolve crash reports (src/crash.rs).
#
#   scripts/upload-symbols.sh <version> <os>-<arch> <file>...
#     macos-aarch64 / macos-x86_64: the dSYM zip scripts/release.sh leaves (dSYM-halo-notes-…zip) or a halo_notes.dSYM folder
#     windows-x86_64: halo_notes.exe and halo_notes.pdb from target\dist
#     linux-x86_64:   halo_notes (as built, before the AppImage strips it) and halo_notes.dwp
#     android-aarch64: libhalo_notes.so before stripping
# Stored as <version>/<os>-<arch>/<name>; DRY_RUN=1 only prints.
set -eu
[ $# -ge 3 ] || { sed -n 2,11p "$0"; exit 2; }
version=$1 target=$2; shift 2
cd "$(dirname "$0")/../services/stats"
put() { # <file> <name>
  echo "→ halo-notes-symbols/$version/$target/$2 ($(du -h "$1" | cut -f1))"
  [ "${DRY_RUN:-0}" = 1 ] || npx -y wrangler@4 r2 object put "halo-notes-symbols/$version/$target/$2" --remote --file "$1" >/dev/null
}
for f in "$@"; do
  case "$f" in
    *.dSYM|*.dSYM/) tmp=$(mktemp -d); ditto -c -k --norsrc --keepParent "${f%/}" "$tmp/halo_notes.dSYM.zip"; put "$tmp/halo_notes.dSYM.zip" halo_notes.dSYM.zip; rm -rf "$tmp" ;;
    *dSYM*.zip) put "$f" halo_notes.dSYM.zip ;;
    *) put "$f" "${f:t}" ;;
  esac
done
