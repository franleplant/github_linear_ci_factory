#!/usr/bin/env bash
# Records the scripts tagged @film at a pace a person can follow. The films go to
# evidence-out/films, each with a file in the evidence format that says what it shows. Arguments go to Playwright, such as a file name to record only that one.
# JOURNEYS=1 scripts/record.sh j1 records a journey of PRODUCT.md.
set -euo pipefail
. "$(dirname "$0")/env.sh"
cd "$(dirname "$0")/.."
rm -rf evidence-out/web evidence-out/films
# When one script fails, the films of the others are still kept.
failed=0
RECORD=1 scripts/e2e.sh --grep @film "$@" || failed=$?
scripts/films.sh
exit "$failed"
