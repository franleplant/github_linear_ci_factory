#!/usr/bin/env bash
# Records the scripts tagged @film at a pace a person can follow. The films go to
# evidence-out/films, each with a file in the evidence format that says what it shows. Arguments go to Playwright, such as a file name to record only that one.
set -euo pipefail
. "$(dirname "$0")/env.sh"
cd "$(dirname "$0")/.."
rm -rf evidence-out/web evidence-out/films
RECORD=1 scripts/e2e.sh --grep @film "$@"
mkdir -p evidence-out/films
find evidence-out/web -name video.webm | while read -r video; do
  made=$(dirname "$video")
  # Only a script that passed says what its film shows.
  [ -f "$made/film.json" ] || continue
  name=$(cat "$made/name.txt")
  # After the input, because these videos have too few key frames to begin at one.
  ffmpeg -nostdin -v error -y -i "$video" -ss "$(cat "$made/cut.txt")" -c:v libx264 -crf 20 -pix_fmt yuv420p -movflags +faststart "evidence-out/films/$name.mp4"
  cp "$made/film.json" "evidence-out/films/$name.json"
  echo "evidence-out/films/$name.mp4"
done
