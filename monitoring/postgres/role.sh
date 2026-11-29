#!/bin/sh
# The role postgres-exporter signs in with: it reads statistics (pg_monitor) and no table of
# Tracklet's. Run at every start (compose.monitoring.yml), so it works on an existing volume;
# it only creates or updates this one role.
set -eu
: "${MONITORING_DB_PASSWORD:?}"
psql -v ON_ERROR_STOP=1 -qAt -v password="$MONITORING_DB_PASSWORD" <<'SQL'
SELECT 'CREATE ROLE tracklet_monitor' WHERE NOT EXISTS
  (SELECT 1 FROM pg_roles WHERE rolname = 'tracklet_monitor') \gexec
ALTER ROLE tracklet_monitor LOGIN CONNECTION LIMIT 5 PASSWORD :'password';
GRANT pg_monitor TO tracklet_monitor;
ALTER ROLE tracklet_monitor SET default_transaction_read_only = on;
SQL
echo "the monitoring role is there"
