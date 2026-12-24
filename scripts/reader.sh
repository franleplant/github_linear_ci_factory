#!/usr/bin/env bash
# Works with the product through Orca, the screen reader of Linux desktops, with the keyboard alone. A
# desktop without a screen is started for it. What Orca says is read from its log, so nothing makes a sound.
# RECORD=1 makes films, with what Orca says as captions.
set -euo pipefail
. "$(dirname "$0")/env.sh"
cd "$(dirname "$0")/.."
if [ -z "${AT_SPI:-}" ]; then exec nix develop "$PWD#reader" --command "$0" "$@"; fi
if [ -z "${HEARD:-}" ]; then
  # Where programs that help people use a computer find each other.
  export XDG_DATA_DIRS="$AT_SPI/share:$SCHEMAS" GSETTINGS_BACKEND=memory
  HEARD=$(mktemp -d)/heard
  export HEARD
  exec dbus-run-session --config-file="$SESSION" -- "$0" "$@"
fi
own=$(dirname "$HEARD")
running=()
trap 'kill "${running[@]}" 2>/dev/null || true; rm -rf "$own"' EXIT
mkdir -m 700 "$own/home" "$own/run"
exec 3<><(:)
Xvfb -displayfd 3 -screen 0 1400x1000x24 2>"$own/screen.log" & running+=($!)
read -r number <&3
export DISPLAY=":$number" XDG_SESSION_TYPE=x11
openbox 2>"$own/windows.log" & running+=($!)
"$AT_SPI/libexec/at-spi-bus-launcher" --launch-immediately 2>"$own/bus.log" & running+=($!)
HOME="$own/home" XDG_RUNTIME_DIR="$own/run" orca --debug --debug-file "$HEARD" >"$own/orca.log" 2>&1 & running+=($!)
for _ in $(seq 100); do grep -q "Screen reader on" "$HEARD" 2>/dev/null && break; sleep 0.2; done
grep -q "Screen reader on" "$HEARD" || { echo "Orca did not start:"; tail -20 "$own/orca.log"; exit 1; }
${E2E_BY:-scripts/e2e.sh} --project=reader "$@"
