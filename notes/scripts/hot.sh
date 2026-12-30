#!/bin/zsh
# Runs Halo notes under `dx serve --hot-patch` (macOS): save a change in src/ and it is patched into the running app in about
# 5 s, the window and what it shows kept (Dioxus's subsecond, src/hotpatch.rs; profile `hot` in Cargo.toml). Shows up
# where the window or the editor renders; changing a struct's fields, a static's value, crates/core or vendor/ needs a
# restart (`r` in dx). The first build takes about two minutes. Needs dx 0.7.10: cargo install dioxus-cli@0.7.10 --locked
# Library: HALO_NOTES_HOME if set, else the default one as an installed build finds it, with the cloud state a preview's
# own (HALO_NOTES_CLOUD_HOME, a file: never the installed app's keychain items), as scripts/preview.sh does.
# HOT_FEATURES adds features (e.g. devtools for FDL_SCRIPT); other arguments go to `dx serve` (e.g. --interactive false).
set -e
cd "$(dirname "$0")/.."
dx="${DX:-$(command -v dx || print "$HOME/.cargo/bin/dx")}"
[[ -x $dx ]] || { print -u2 "hot.sh: dx not found; cargo install dioxus-cli@0.7.10 --locked"; exit 1; }
[[ "$("$dx" --version)" == *0.7.10* ]] || print -u2 "hot.sh: dx is $("$dx" --version), the app is built against subsecond 0.7.10"
[[ -n ${HALO_NOTES_HOME:-} ]] || export HALO_NOTES_CLOUD_HOME="${HALO_NOTES_CLOUD_HOME:-$HOME/Library/Application Support/halo-notes-preview/cloud}"
# Signed like scripts/preview.sh (the first Apple Development identity, or PREVIEW_SIGN_IDENTITY), and bundled as local.halonotes.preview
# (Dioxus.toml, scripts/hot/Info.plist): one grant of screen recording or computer use covers every preview and hot instance. None: ad hoc.
sign_id="${PREVIEW_SIGN_IDENTITY:-$(security find-identity -v -p codesigning 2>/dev/null | sed -n 's/.*"\(Apple Development[^"]*\)".*/\1/p' | head -1)}"
sign=(); [[ -n $sign_id ]] && sign=(--codesign --apple-team-id "$sign_id" --apple-entitlements scripts/hot/entitlements.plist)  # entitlements: none (an empty dict; dx --codesign needs a file; no comments in it, AMFI rejects them)
# dx's first (fat) build needs the tip crate's link to run through its linker interception; a halo_notes cargo finds fresh (dx restarted
# with nothing changed, a seeded worktree) fails with "Missing linker args for fat link": make it relink.
touch src/main.rs
# A patch leaves an index.html in the bundle's root, which codesign refuses ("unsealed contents present in the bundle root").
rm -f target/dx/halo_notes/*/macos/HaloNotes.app/index.html(N)
exec "$dx" serve --hot-patch --platform macos --bin halo_notes --features "hotpatch${HOT_FEATURES:+ $HOT_FEATURES}" --profile hot $sign --open true "$@"
