#!/bin/zsh
# Replace the running hand-test build (dist-preview) with target/release (target/$PREVIEW_PROFILE if set). It
# runs as dist-preview/Halo.md Preview.app (so it is never mistaken for the installed app) on the
# saved preview library, or the default one (~/Documents/Halo.md if it is there, else
# ~/Documents/Halo notes, as the app picks). The app initializes the
# bundled 开始指南 on first launch, just like an installed build.
# When that library is the one an installed build opens (the default place, or where
# library.json says), the preview runs as installed: no HALO_NOTES_HOME, so it finds the
# library the same way and renaming it is remembered for the installed app too. Any other
# library (a temporary or test one, or HALO_NOTES_HOME given) is pinned with HALO_NOTES_HOME.
# Only this checkout's own binaries are stopped:
# pkill matches this checkout's absolute path. Log: /tmp/halo-notes-preview.log
set -e
cd "$(dirname "$0")/.."
default_library="$HOME/Documents/Halo notes"; [ -d "$HOME/Documents/Halo.md" ] && default_library="$HOME/Documents/Halo.md"
preview_library="${HALO_NOTES_HOME:-$(cat dist-preview/library-path 2>/dev/null || printf '%s' "$default_library")}"
# An empty path would put the library in the current directory.
[ -n "$preview_library" ] || { echo "preview.sh: no preview library" >&2; exit 1; }
located=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1])).get("path",""))' "$HOME/Library/Application Support/halo-notes/library.json" 2>/dev/null || true)
installed="${located:-$default_library}"
as_installed=
# the old default still named after a rename: library.json says where it went
if [ -z "${HALO_NOTES_HOME:-}" ] && { [ "$preview_library" = "$installed" ] || { [ -n "$located" ] && [ "$preview_library" = "$HOME/Documents/Halo.md" ]; }; }; then as_installed=1; fi
if [ -n "$as_installed" ]; then unset HALO_NOTES_HOME; echo "preview.sh: the installed app's library ($installed), found as installed"; else export HALO_NOTES_HOME="$preview_library"; fi
app="$PWD/dist-preview/Halo.md Preview.app"
bin="$app/Contents/MacOS/halo_notes"
pkill -f "^$bin" || true
# The bundle's earlier name, from before it said Preview.
old="$PWD/dist-preview/Halo notes.app"
pkill -f "^$old/Contents/MacOS/halo_notes" || true
sleep 1
rm -rf "$old"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp assets/branding/app-icon-dev.png "$app/Contents/Resources/app-icon.png"
icon_tmp=$(mktemp -d)
iconset="$icon_tmp/app-icon.iconset"
mkdir -p "$iconset"
for s in 16 32 128 256 512; do
  sips -z $s $s assets/branding/app-icon-dev.png --out "$iconset/icon_${s}x${s}.png" >/dev/null
  sips -z $((s * 2)) $((s * 2)) assets/branding/app-icon-dev.png --out "$iconset/icon_${s}x${s}@2x.png" >/dev/null
done
iconutil -c icns "$iconset" -o "$app/Contents/Resources/app-icon.icns"
rm -rf "$icon_tmp"
# PREVIEW_PROFILE=quick takes target/quick (cargo build --profile quick --bin halo_notes): the workspace at opt-level 1
# and incremental, a one-line change in app.rs builds in about 4 s instead of about a minute in release (2026-12-14).
# For hand tests of looks and behaviour; measure speed in release.
profile="${PREVIEW_PROFILE:-release}"
[ -f "target/$profile/halo_notes" ] || { echo "preview.sh: no target/$profile/halo_notes (cargo build --profile $profile --bin halo_notes)" >&2; exit 1; }
cp "target/$profile/halo_notes" "$bin.bin"
# Finder launches must use the same library as this script. On the installed app's library the
# cloud state is a preview's own (HALO_NOTES_CLOUD_HOME: a file, never the keychain): the installed
# app's keychain items, made by its signature, each asked for the login password again.
if [ -n "$as_installed" ]; then printf '#!/bin/zsh\nunset HALO_NOTES_HOME\nexport HALO_NOTES_CLOUD_HOME="${HALO_NOTES_CLOUD_HOME:-$HOME/Library/Application Support/halo-notes-preview/cloud}"\nexec "${0:A:h}/halo_notes.bin" "$@"\n' > "$bin"
else printf '#!/bin/zsh\nexport HALO_NOTES_HOME=%q\nexec "${0:A:h}/halo_notes.bin" "$@"\n' "$preview_library" > "$bin"; fi
chmod +x "$bin"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>Halo.md Preview</string>
  <key>CFBundleDisplayName</key><string>Halo.md Preview</string>
  <key>CFBundleIdentifier</key><string>local.halonotes.preview</string>
  <key>CFBundleExecutable</key><string>halo_notes</string>
  <key>CFBundleIconFile</key><string>app-icon.icns</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>NSDocumentsFolderUsageDescription</key><string>Halo notes 把文档库放在「文稿」里的 Halo notes 文件夹。</string>
$(cat packaging/macos/file-types.xml)
</dict></plist>
PLIST
# No CFBundleURLTypes: halonotes:// links (`halo-note --cli open`) go to the installed Halo notes only, never to
# this preview. To try them against a build, see docs/design/CLI.md (测试 URL scheme).
# Signed with one fixed certificate (the first Apple Development identity, or PREVIEW_SIGN_IDENTITY) and
# one identifier, the binary that runs as well as the bundle: the keychain grants access by that
# signature, so one 始终允许 holds for every later build in every checkout. Ad hoc (a fresh hash each
# build) asked for the login keychain's password on every rebuild. No such identity: ad hoc as before.
sign_id="${PREVIEW_SIGN_IDENTITY:-$(security find-identity -v -p codesigning 2>/dev/null | sed -n 's/.*"\(Apple Development[^"]*\)".*/\1/p' | head -1)}"
if [ -n "$sign_id" ]; then
  codesign --force --sign "$sign_id" --identifier local.halonotes.preview "$bin.bin" >/dev/null 2>&1 || sign_id=
fi
codesign --force --sign "${sign_id:--}" "$app" >/dev/null 2>&1 || true
# The Dock and Finder cache a bundle's icon by path: tell them it changed.
touch "$app"
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$app" 2>/dev/null || true
(nohup "$bin" >/tmp/halo-notes-preview.log 2>&1 &)
sleep 2; pgrep -fl "^$bin"
