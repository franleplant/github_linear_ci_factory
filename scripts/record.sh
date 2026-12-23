#!/usr/bin/env bash
# Records the scripts tagged @film at a pace a person can follow. The films go to
# evidence-out/films. Arguments go to Playwright, such as a file name to record only that one.
set -euo pipefail
. "$(dirname "$0")/env.sh"
cd "$(dirname "$0")/.."
rm -rf evidence-out/web evidence-out/films
RECORD=1 scripts/e2e.sh --grep @film "$@"
mkdir -p evidence-out/films
find evidence-out/web -name video.webm | while read -r video; do
  name=$(cat "$(dirname "$video")/name.txt")
  ffmpeg -nostdin -v error -y -i "$video" -c:v libx264 -crf 20 -pix_fmt yuv420p -movflags +faststart "evidence-out/films/$name.mp4"
  echo "evidence-out/films/$name.mp4"
done
