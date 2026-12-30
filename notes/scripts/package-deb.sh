#!/usr/bin/env bash
# A .deb for Debian and Ubuntu (#651), from the dist build package-linux.sh and package-appimage.sh
# made: the same two programs, desktop entry and icon as the tarball. It doesn't update itself
# (update.rs updates only the AppImage); a newer .deb installs over it. Build on Ubuntu 22.04.
set -euo pipefail
cd "$(dirname "$0")/.."
[[ $(uname -s) == Linux && $(uname -m) == x86_64 ]] || { echo 'Build on Linux x86_64.' >&2; exit 1; }
if command -v magick >/dev/null 2>&1; then resize=magick; else resize=convert; fi
bin="${CARGO_TARGET_DIR:-target}/dist"
[ -x "$bin/halo_notes" ] && [ -x "$bin/halo-note-cli" ] || cargo build --profile dist --locked
version=$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -1)
out="$PWD/dist/linux"
mkdir -p "$out"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
root="$stage/halo-notes"
install -Dm755 "$bin/halo_notes" "$root/usr/bin/halo_notes"
install -Dm755 "$bin/halo-note-cli" "$root/usr/bin/halo-note-cli"
strip --strip-unneeded "$root/usr/bin/halo_notes" "$root/usr/bin/halo-note-cli"
install -Dm644 packaging/linux/com.araylab.halonotes.desktop "$root/usr/share/applications/com.araylab.halonotes.desktop"
for s in 48 64 128 256 512; do
  mkdir -p "$root/usr/share/icons/hicolor/${s}x$s/apps"
  "$resize" assets/branding/app-icon.png -resize "${s}x$s" "$root/usr/share/icons/hicolor/${s}x$s/apps/com.araylab.halonotes.png"
done
install -Dm644 LICENSE "$root/usr/share/doc/halo-notes/copyright"
install -Dm644 THIRD_PARTY.md "$root/usr/share/doc/halo-notes/THIRD_PARTY.md"
# The libraries the programs link, as packages (dpkg-shlibdeps wants a debian/control beside them),
# and those GPUI opens itself: Vulkan, xkbcommon for X11, Wayland's client and cursor.
# WebKitGTK is only recommended: printing and PDF export open it when asked for (printing/webkit.rs).
mkdir -p "$stage/debian" "$root/DEBIAN"
printf 'Source: halo-notes\n\nPackage: halo-notes\nArchitecture: amd64\n' > "$stage/debian/control"
linked=$(cd "$stage" && dpkg-shlibdeps --ignore-missing-info -O halo-notes/usr/bin/halo_notes halo-notes/usr/bin/halo-note-cli | sed -n 's/^shlibs:Depends=//p')
[ -n "$linked" ] || { echo 'dpkg-shlibdeps found no dependencies' >&2; exit 1; }
size=$(du -sk "$root/usr" | cut -f1)
cat > "$root/DEBIAN/control" <<CONTROL
Package: halo-notes
Version: $version
Architecture: amd64
Maintainer: Halo <export@halo.araylab.com>
Installed-Size: $size
Depends: $linked, libvulkan1, libxkbcommon-x11-0, libwayland-client0, libwayland-cursor0, libx11-data
Recommends: fonts-noto-cjk, libwebkit2gtk-4.1-0
Section: editors
Priority: optional
Homepage: https://halo.araylab.com
Description: Halo notes: local notes
 A simple editor for notes kept as files in folders on your computer,
 with Markdown, boards and data tables. Includes the halo-note-cli command line tool.
CONTROL
deb="$out/halo-notes_${version}_amd64.deb"
dpkg-deb --root-owner-group --build -Zxz "$root" "$deb" >/dev/null
# Install it as a user would and run what it put on the PATH.
sudo apt-get install -y "$deb" >/dev/null
HALO_NOTES_NO_TELEMETRY=1 halo-note --cli version | grep -q '^halo-note-cli '
test -x /usr/bin/halo_notes
sudo apt-get remove -y halo-notes >/dev/null
(cd "$out" && sha256sum "$(basename "$deb")" > "$(basename "$deb").sha256")
printf 'deb: %s\nDepends: %s\n' "$deb" "$linked"
