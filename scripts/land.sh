#!/usr/bin/env bash
# Lands a pull request: scripts/land.sh NUMBER, from its branch with everything committed.
# See land.py for how, and "Checks and landing" in docs/BUILD.md.
set -euo pipefail
. "$(dirname "$0")/env.sh"
exec python3 "$(dirname "$0")/land.py" "$@"
