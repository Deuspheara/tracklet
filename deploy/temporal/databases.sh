#!/bin/sh
# Temporal's role and its two databases on the product's Postgres, which Temporal must not be
# able to read. Run at every start (compose.temporal.yml): the volume may be older than this.
set -eu
: "${TEMPORAL_DB_PASSWORD:?}"
psql -v ON_ERROR_STOP=1 -qAt -v password="$TEMPORAL_DB_PASSWORD" <<'SQL'
SELECT 'CREATE ROLE temporal' WHERE NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'temporal') \gexec
ALTER ROLE temporal LOGIN PASSWORD :'password';
SELECT format('CREATE DATABASE %I OWNER temporal', name)
  FROM unnest(ARRAY['temporal', 'temporal_visibility']) AS name
 WHERE NOT EXISTS (SELECT 1 FROM pg_database WHERE datname = name) \gexec
REVOKE CONNECT ON DATABASE tracklet FROM PUBLIC;
SQL
echo "Temporal's role and databases are there"
