#!/usr/bin/env bash
# Merges a pull request: scripts/land.sh NUMBER [CHECKS], from its branch with everything committed.
# See land.py for how, and "Checks and landing" in docs/BUILD.md.
set -euo pipefail
. "$(dirname "$0")/env.sh"
cd "$(dirname "$0")/.."
# The version on main and not the one in this branch, so that everyone follows the same rules.
git fetch -q origin main
newest=$(git rev-parse --path-format=absolute --git-dir)/land.py
git show origin/main:scripts/land.py >"$newest"
exec python3 "$newest" "$@"
