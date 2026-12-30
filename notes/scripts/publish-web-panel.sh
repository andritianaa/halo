#!/bin/bash
# Publish the web build Halo notes shows in an agent's side panel (`halo-note --cli mcp --app`, integrations/codex/PANEL.md,
# "The web build") to the halo.araylab.com R2 bucket, apart from the packages, which don't carry it:
#   web-panel/<build>/…                 the files, and a brotli copy beside most (<file>.br); immutable
#   web-panel/<channel>.json(.minisig)  the list `halo-note --cli` reads: the newest build of the channel, signed
# The channel is a<API>-f<FORMAT>: `API` in crates/cli/src/panel/mod.rs and `store::FORMAT` of this commit;
# every `halo-note --cli` of that channel takes the build, so publish from a commit whose web build works with all of
# them (main, usually). The build's name is <version>-<commit>. Run it when the panel should change, and
# before a release whose channel has no build yet (scripts/publish-downloads.sh refuses to go on without one).
# Committed source only: the build comes from a clean copy of HEAD.
# DRY_RUN=1 builds and prints the uploads without signing or sending them. WRANGLER overrides the wrangler
# command; MINISIGN_KEY the key (default ~/.minisign/halo-notes.key), its password from the login keychain
# (halo-notes-minisign) when stored there, else minisign asks.
set -euo pipefail
export PYTHONIOENCODING=utf-8
cd "$(dirname "$0")/.."
bucket=halo-notes-downloads
host=https://halo.araylab.com
wrangler=${WRANGLER:-npx -y wrangler@4}
key=${MINISIGN_KEY:-$HOME/.minisign/halo-notes.key}
pub=packaging/update-key.pub
api=$(sed -n 's/^pub const API: u32 = \([0-9]*\);.*/\1/p' crates/cli/src/panel/mod.rs)
format=$(sed -n 's/^pub const FORMAT: u32 = \([0-9]*\);.*/\1/p' crates/core/src/library_paths.rs)
[ -n "$api" ] && [ -n "$format" ] || { echo "could not read API (crates/cli/src/panel/mod.rs) or FORMAT (crates/core/src/library_paths.rs)" >&2; exit 1; }
channel="a$api-f$format"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
commit=$(git rev-parse HEAD)
build="$version-${commit:0:8}"
[ -z "$(git status --porcelain --untracked-files=no)" ] || echo "note: uncommitted changes are not in the build (it is made from HEAD, $build)" >&2
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT

put() {  # key file content-type cache-control
  local cmd=($wrangler r2 object put "$bucket/$1" --file "$2" --remote --content-type "$3" --cache-control "$4")
  [ -n "${DRY_RUN:-}" ] && { printf '%q ' "${cmd[@]}"; echo; return; }
  for try in 1 2 3 4; do "${cmd[@]}" >/dev/null 2>"$work/put.err" && return; echo "retrying $1 ($try)" >&2; sleep $((try * 5)); done
  cat "$work/put.err" >&2; exit 1
}
if [ -z "${DRY_RUN:-}" ]; then
  command -v minisign >/dev/null || { echo "minisign is not installed (brew install minisign)" >&2; exit 1; }
  [ -f "$key" ] || { echo "Missing signing key $key (set MINISIGN_KEY)" >&2; exit 1; }
  password=$(security find-generic-password -s halo-notes-minisign -a "$USER" -w 2>/dev/null || true)
fi
command -v brotli >/dev/null || { echo "brotli is not installed (brew install brotli)" >&2; exit 1; }

# A clean copy of HEAD, built with this checkout's target folder (warm).
git worktree add -q --detach "$work/src" HEAD
trap 'git worktree remove --force "$work/src" 2>/dev/null; rm -rf "$work"' EXIT
built="$work/web" packed="$work/web-br" list="$work/$channel.json"
CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}" "$work/src/web/build.sh" "$built" >/dev/null || { echo "web/build.sh failed" >&2; exit 1; }
rm -rf "$built/libraries" "$built/index.html"
# Beside each file a brotli copy where that is much smaller (the wasm 26 → 7 MB): `halo-note --cli` fetches it instead
# and unpacks it (R2 doesn't compress application/wasm, and a proxy may not pass it on).
(cd "$built" && find . -type f | sed 's|^\./||') | while read -r f; do
  mkdir -p "$packed/$(dirname "$f")"; brotli -q 11 -c "$built/$f" >"$packed/$f.br"
  [ $(wc -c <"$packed/$f.br") -lt $(( $(wc -c <"$built/$f") * 9 / 10 )) ] || rm "$packed/$f.br"
done
python3 web/manifest.py "$built" "$packed" "$channel" "$build" "$version" "$commit" >"$list"
if [ -z "${DRY_RUN:-}" ]; then
  if [ -n "$password" ]; then printf '%s\n' "$password" | minisign -S -s "$key" -m "$list" -x "$list.minisig" -t "halo-web-panel $channel" >/dev/null
  else minisign -S -s "$key" -m "$list" -x "$list.minisig" -t "halo-web-panel $channel"; fi
  minisign -V -q -p "$pub" -m "$list" -x "$list.minisig" || { echo "the list's signature does not match $pub" >&2; exit 1; }
fi
type_of() { case "$1" in *.js) echo text/javascript ;; *.wasm) echo application/wasm ;; *.ttf) echo font/ttf ;; *.otf) echo font/otf ;; *.woff2) echo font/woff2 ;; *.json) echo application/json ;; *) echo application/octet-stream ;; esac; }
(cd "$built" && find . -type f | sed 's|^\./||') | while read -r f; do
  put "web-panel/$build/$f" "$built/$f" "$(type_of "$f")" "public, max-age=31536000, immutable"
  [ -f "$packed/$f.br" ] && put "web-panel/$build/$f.br" "$packed/$f.br" application/octet-stream "public, max-age=31536000, immutable"
done
# The list last, once every file it names is there; kept short in caches, so a new build reaches `halo-note --cli` soon.
put "web-panel/$channel.json.minisig" "$list.minisig" "text/plain; charset=utf-8" "public, max-age=300"
put "web-panel/$channel.json" "$list" "application/json" "public, max-age=300"
if [ -z "${DRY_RUN:-}" ]; then
  curl -sf "$host/web-panel/$build/halo_notes.js" >/dev/null || { echo "web-panel/$build is not served" >&2; exit 1; }
  curl -sf "$host/web-panel/$channel.json?check=$RANDOM" | grep -q "\"build\": \"$build\"" || echo "note: $host/web-panel/$channel.json does not name $build yet (cached for up to 5 minutes)" >&2
fi
echo "$host/web-panel/$build/ for $channel ($(wc -c <"$built/halo_notes_bg.wasm" | tr -d ' ') bytes of wasm, $(wc -c <"$packed/halo_notes_bg.wasm.br" | tr -d ' ') as brotli)"
