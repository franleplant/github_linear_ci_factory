#!/usr/bin/env bash
# Runs a command with TEST_DATABASE and DATABASE_URL pointing at a new, empty Postgres that is
# removed afterwards.
set -euo pipefail
. "$(dirname "$0")/env.sh"
# Some systems keep these programs off the path.
found=$(command -v initdb || ls /usr/lib/postgresql/*/bin/initdb | sort -V | tail -1)
bin=$(dirname "$found")
dir=$(mktemp -d /tmp/postgres.XXXXXX) # not TMPDIR, which the postgres user may not be able to enter
port=$((20000 + RANDOM % 20000))
as() { if [ "$(id -u)" = 0 ]; then (cd / && setpriv --reuid=postgres --regid=postgres --clear-groups "$@"); else "$@"; fi; }
[ "$(id -u)" = 0 ] && chown postgres "$dir"
stop() { as "$bin/pg_ctl" -D "$dir/data" -m immediate stop >/dev/null 2>&1 || true; rm -rf "$dir"; }
trap stop EXIT
as "$bin/initdb" -D "$dir/data" -U plumbline -A trust >/dev/null
as "$bin/pg_ctl" -D "$dir/data" -w -l "$dir/log" -o "-p $port -k $dir -c listen_addresses=127.0.0.1" start >/dev/null
export TEST_DATABASE="postgres://plumbline@127.0.0.1:$port/postgres" DATABASE_URL="postgres://plumbline@127.0.0.1:$port/postgres"
export POSTGRES_BIN="$bin"
"$@"
