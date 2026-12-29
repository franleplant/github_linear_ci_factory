#!/usr/bin/env bash
# Runs a command with TEST_DATABASE and DATABASE_URL pointing at a new, empty Postgres that is
# removed afterwards.
set -euo pipefail
. "$(dirname "$0")/env.sh"
# Some systems keep these programs off the path.
found=$(command -v initdb || ls /usr/lib/postgresql/*/bin/initdb | sort -V | tail -1)
bin=$(dirname "$found")
dir=$(mktemp -d /tmp/postgres.XXXXXX) # not TMPDIR, which the postgres user may not be able to enter
as() { if [ "$(id -u)" = 0 ]; then (cd / && setpriv --reuid=postgres --regid=postgres --clear-groups "$@"); else "$@"; fi; }
[ "$(id -u)" = 0 ] && chown postgres "$dir"
stop() { as "$bin/pg_ctl" -D "$dir/data" -m immediate stop >/dev/null 2>&1 || true; rm -rf "$dir"; }
trap stop EXIT
as "$bin/initdb" -D "$dir/data" -U plumbline -A trust >/dev/null
# From 32768 on, systems hand out ports by themselves, and browser checks use thousands of them. Another
# program can have one below as well, so this tries a few, and shows what Postgres said if none will do.
for try in 1 2 3 4 5; do
  port=$((28000 + RANDOM % 4000))
  if as "$bin/pg_ctl" -D "$dir/data" -w -l "$dir/log" -o "-p $port -k $dir -c listen_addresses=127.0.0.1" start >/dev/null 2>&1; then break; fi
  if [ "$try" = 5 ]; then echo "Postgres did not start:" >&2; cat "$dir/log" >&2; exit 1; fi
done
export TEST_DATABASE="postgres://plumbline@127.0.0.1:$port/postgres" DATABASE_URL="postgres://plumbline@127.0.0.1:$port/postgres"
export POSTGRES_BIN="$bin"
"$@"
