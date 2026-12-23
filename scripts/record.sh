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
mkdir -p evidence-out/films
find evidence-out/web -name video.webm | while read -r video; do
  made=$(dirname "$video")
  # Only a script that passed says what its film shows.
  [ -f "$made/film.json" ] || continue
  name=$(cat "$made/name.txt")
  # The empty screen while a script prepares is cut. Counted from the end, because the browser begins
  # its video whenever it first draws something.
  whole=$(ffprobe -v error -show_entries format=duration -of csv=p=0 "$video")
  cut=$(awk -v whole="$whole" -v wanted="$(cat "$made/seconds.txt")" 'BEGIN { print (whole > wanted ? whole - wanted : 0) }')
  ffmpeg -nostdin -v error -y -i "$video" -ss "$cut" -c:v libx264 -crf 20 -pix_fmt yuv420p -movflags +faststart "evidence-out/films/$name.mp4"
  cp "$made/film.json" "evidence-out/films/$name.json"
  echo "evidence-out/films/$name.mp4"
done
exit "$failed"
