#!/usr/bin/env bash
# Films the main flows as one video with captions, evidence-out/tour.mp4. It takes about 20 minutes, and needs root, Docker and the network.
# The parts are web/e2e/tour/*.spec.ts, in the order and with the names of parts.json. Arguments go to Playwright, such as tour/2-bug for that part only: the others stay as they were filmed before.
set -euo pipefail
. "$(dirname "$0")/env.sh"
cd "$(dirname "$0")/.."
export TOUR="$PWD/evidence-out/tour"
RECORD=1 JOURNEYS=1 scripts/e2e.sh "$@"
node web/e2e/tour/compose.mjs "$TOUR" evidence-out/tour.mp4
