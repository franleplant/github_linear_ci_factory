#!/usr/bin/env bash
# Fills a new installation and measures how fast it answers. docs/MEASUREMENTS.md has what came out.
#   scripts/load.sh          a small one, in about two minutes, to see that measuring works
#   scripts/load.sh large    a million tickets and a million messages. Takes hours, 25 GB of disk, and 12 GB of memory
#   KEEP=DIRECTORY           keeps the database there, to measure again without filling again
set -euo pipefail
. "$(dirname "$0")/env.sh"
cd "$(dirname "$0")/.."
case "${1:-small}" in
  small)
    size=(--people 1000 --agents 5000 --repositories 20 --channels 100 --tickets 2000 --messages 2000)
    pages=50 rate=50 runs=50 seconds=10 ;;
  large)
    size=(--people 1000 --agents 5000 --repositories 2000 --channels 500 --tickets 1000000 --messages 1000000)
    pages=1000 rate=100 runs=500 seconds=45 ;;
  *) echo "Say small or large." >&2; exit 2 ;;
esac
cargo build -q --release -p server -p load
target=${CARGO_TARGET_DIR:-target}/release
bin=$(dirname "$(command -v initdb || ls /usr/lib/postgresql/*/bin/initdb | sort -V | tail -1)")
dir=${KEEP:-$(mktemp -d /tmp/load.XXXXXX)}
port=$((20000 + RANDOM % 9000))
as() { if [ "$(id -u)" = 0 ]; then (cd / && setpriv --reuid=postgres --regid=postgres --clear-groups "$@"); else "$@"; fi; }
server=
stop() {
  [ -z "$server" ] || { kill "$server" && wait "$server" || true; }
  as "$bin/pg_ctl" -D "$dir/data" -m fast stop >/dev/null 2>&1 || true
  [ -n "${KEEP:-}" ] || rm -rf "$dir"
}
trap stop EXIT
mkdir -p "$dir"
[ "$(id -u)" != 0 ] || chown postgres "$dir"
[ -d "$dir/data" ] || as "$bin/initdb" -D "$dir/data" -U plumbline -A trust >/dev/null
as "$bin/pg_ctl" -D "$dir/data" -w -l "$dir/log" -o "-p $port -k $dir -c listen_addresses=127.0.0.1 -c shared_buffers=${BUFFERS:-3GB}" start >/dev/null
export DATABASE_URL="postgres://plumbline@127.0.0.1:$port/postgres" ADVISORIES=off PUBLIC_URL="http://localhost:$((port + 9000))"
"$target/load" fill "${size[@]}"
"$target/server" serve --listen "127.0.0.1:$((port + 9000))" --files "$dir/files" --copies "$dir/copies" >"$dir/server.log" 2>&1 &
server=$!
for _ in $(seq 100); do curl -sf "$PUBLIC_URL/api/catalog" >/dev/null && break; sleep 0.2; done
curl -sf "$PUBLIC_URL/api/catalog" >/dev/null || { echo "The server did not start:" >&2; tail "$dir/server.log" >&2; exit 1; }
# What follows from everything that was filled in is worked out first, such as the inboxes. Nobody
# measures an installation that is still busy with that.
echo "Waiting until the server has nothing left to do."
quiet=0
while [ "$quiet" -lt 5 ]; do
  before=$(awk '{print $14 + $15}' "/proc/$server/stat"); sleep 2
  after=$(awk '{print $14 + $15}' "/proc/$server/stat")
  if [ $((after - before)) -lt 20 ]; then quiet=$((quiet + 1)); else quiet=0; fi
done
echo "== pages and requests"
"$target/load" measure --url "$PUBLIC_URL" --pages "$pages" --rate "$rate" --seconds "$seconds"
echo "== runs"
"$target/load" runs --url "$PUBLIC_URL" --runs "$runs" --seconds "$((seconds + 15))" --rate 25
echo "== both"
"$target/load" measure --url "$PUBLIC_URL" --pages "$pages" --rate "$rate" --seconds "$seconds" >"$dir/pages" &
measuring=$!
until grep -q "pages open" "$dir/pages"; do sleep 0.5; done
"$target/load" runs --url "$PUBLIC_URL" --runs "$runs" --seconds "$((seconds + 15))" --rate 25
wait "$measuring"
cat "$dir/pages"
