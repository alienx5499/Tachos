#!/bin/sh
# Runs once, on a fresh database volume: a login role that can read and nothing else.
set -eu
psql -v ON_ERROR_STOP=1 -U postgres -d flagsmith <<SQL
CREATE ROLE tachos_reader LOGIN PASSWORD '${TACHOS_READER_PASSWORD}';
GRANT CONNECT ON DATABASE flagsmith TO tachos_reader;
GRANT USAGE ON SCHEMA public TO tachos_reader;
ALTER ROLE tachos_reader SET default_transaction_read_only = on;
SQL
