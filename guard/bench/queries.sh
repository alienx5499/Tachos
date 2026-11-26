#!/bin/sh
# Runs the guard's two statistics queries, exactly as shipped, for the benchmark size $1.
set -eu
DIR=$(cd "$(dirname "$0")/.." && pwd)
WINDOW="'bench-$1', 'f', timestamptz '2026-11-26 00:00Z', timestamptz '2026-12-31 00:00Z'"
{
  printf 'PREPARE counts(text, text, timestamptz, timestamptz) AS\n'; cat "$DIR/sql/arms.sql" "$DIR/sql/counts.sql"; printf ';\n'
  printf 'PREPARE views(text, text, timestamptz, timestamptz) AS\n'; cat "$DIR/sql/arms.sql" "$DIR/sql/views.sql"; printf ';\n'
  printf 'EXECUTE counts(%s);\n' "$WINDOW"
  printf 'EXECUTE views(%s);\n' "$WINDOW"
} | ${PSQL:?set PSQL, e.g. "psql postgres://..." or "docker exec -i pg psql -U postgres"} -q -v ON_ERROR_STOP=1 >/dev/null
