#!/bin/sh
# Checks in three tiers (scripts/check.py; AGENTS.md, Before committing):
#   scripts/check.sh --dev [FILTER]   while working: clippy on what you touched (+ tests matching FILTER)
#   scripts/check.sh                  before pushing to main (the pre-push hook): layering and clippy for what changed since origin/main (--tests: its tests too)
#   scripts/check.sh --full           before a release, and on CI: everything, release profile
set -e
cd "$(dirname "$0")/.."
exec python3 scripts/check.py "$@"
