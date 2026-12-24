#!/usr/bin/env bash
# Makes films of what a script recorded, for scripts/record.sh and scripts/day.sh. They go to
# evidence-out/films, each with a file in the evidence format that says what it shows.
set -euo pipefail
cd "$(dirname "$0")/.."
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
