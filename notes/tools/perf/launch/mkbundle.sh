#!/bin/zsh
# A test copy of a Halo notes bundle that the perf harness can inject qperf.dylib into:
#   mkbundle.sh <skeleton.app> <out.app> <tag> [binary]
# <skeleton.app> is a shipped bundle (Info.plist, icon, CLI); [binary] replaces its halo_notes
# (a dist build of another tag). The copy gets its own bundle id (com.araylab.halonotes.perf-<tag>,
# so it shares no defaults or Launch Services entry with an installed Halo notes) and an ad-hoc
# signature without the hardened runtime (which would refuse DYLD_INSERT_LIBRARIES).
# The code itself is unchanged; the binary's sha256 is printed for the record.
set -euo pipefail
skel=$1 out=$2 tag=$3 bin=${4:-}
rm -rf "$out"
ditto "$skel" "$out"
[[ -n $bin ]] && cp "$bin" "$out/Contents/MacOS/halo_notes"
plist="$out/Contents/Info.plist"
/usr/libexec/PlistBuddy -c "Set CFBundleIdentifier com.araylab.halonotes.perf-$tag" -c "Set CFBundleName Halo notes perf $tag" "$plist"
/usr/libexec/PlistBuddy -c "Set CFBundleDisplayName Halo notes perf $tag" "$plist" 2>/dev/null || true
codesign --force --deep --sign - "$out" 2>/dev/null
xattr -cr "$out"
shasum -a 256 "$out/Contents/MacOS/halo_notes"
