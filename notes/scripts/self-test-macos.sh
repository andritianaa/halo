#!/bin/bash
# Release self-test of a macOS package: unpacks the zip scripts/release.sh
# made into a fresh folder (spaces and CJK in its path, as users' have) and
# runs the app's built-in checks (src/selftest.rs) on a temporary library.
# Never touches the default library (~/Documents/Halo notes or Halo.md). Usage:
#   scripts/self-test-macos.sh <halo-notes-…-macos-<arch>[-unsigned].zip> [output dir]
# The output dir (default: a new temporary one) gets report.json, logs and,
# for a failed scenario, its screenshot. Exit code 0: every scenario passed.
set -euo pipefail
zip=${1:?usage: self-test-macos.sh <package.zip> [output dir]}
out=${2:-$(mktemp -d "${TMPDIR:-/tmp}/halo-notes-self-test.XXXXXX")}
mkdir -p "$out"
out=$(cd "$out" && pwd)
place=$(mktemp -d "${TMPDIR:-/tmp}/halo-notes 自检 安装.XXXXXX")
trap 'rm -rf "$place"' EXIT
# unzip, as third-party tools do: stray `._*` entries would break the seal.
unzip -q "$zip" -d "$place"
# The zip keeps the bundle's name from before 0.2.1 (Halo notes.app since): older updaters look for it.
app="$place/Halo notes.app"
codesign --verify --deep --strict "$app"
# Finder must know the extensions even if no other Markdown editor is installed.
python3 - "$app/Contents/Info.plist" <<'PYTHON'
import plistlib
import sys

with open(sys.argv[1], "rb") as f:
    info = plistlib.load(f)
uti = "net.daringfireball.markdown"
kind = next(t for t in info["UTImportedTypeDeclarations"] if t["UTTypeIdentifier"] == uti)
editor = next(t for t in info["CFBundleDocumentTypes"] if uti in t.get("LSItemContentTypes", []))
assert editor["CFBundleTypeRole"] == "Editor"
assert set(kind["UTTypeTagSpecification"]["public.filename-extension"]) == set(editor["CFBundleTypeExtensions"]) == {"md", "markdown", "mdown", "mdx"}
types = info["CFBundleDocumentTypes"]
assert any("com.adobe.pdf" in t.get("LSItemContentTypes", []) for t in types)
assert any("public.html" in t.get("LSItemContentTypes", []) for t in types)
assert any("excalidraw" in t.get("CFBundleTypeExtensions", []) for t in types)
assert any({"rs", "go", "toml"} <= set(t.get("CFBundleTypeExtensions", [])) for t in types)
assert all(t["LSHandlerRank"] == "Alternate" for t in types)
PYTHON
# A notarized package also passes Gatekeeper as downloaded.
if codesign -dv "$app" 2>&1 | grep -q '^TeamIdentifier=[A-Z0-9]'; then
  spctl --assess --type execute "$app"
fi
# The command line is the app's binary by another name (a link, src/main.rs `cli_args`).
[ -L "$app/Contents/MacOS/halo-note-cli" ] && HALO_NOTES_NO_TELEMETRY=1 "$app/Contents/MacOS/halo-note-cli" version | grep -q '^halo-note-cli [0-9]' || { echo "Contents/MacOS/halo-note-cli does not run as the command line" >&2; exit 1; }
status=0
"$app/Contents/MacOS/halo_notes" --self-test "$out/run" "$out/report.json" || status=$?
echo "self-test output: $out"
exit "$status"
