#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
[[ $(uname -s) == Linux ]] || { echo 'Run this preview inside Linux.' >&2; exit 1; }
cargo build --release --locked
export HALO_NOTES_HOME="${HALO_NOTES_HOME:-$(mktemp -d "${TMPDIR:-/tmp}/halo-notes-linux-preview.XXXXXX")}"
printf 'Preview library: %s\n' "$HALO_NOTES_HOME"
exec "${CARGO_TARGET_DIR:-target}/release/halo_notes"
