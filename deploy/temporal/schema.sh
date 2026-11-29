#!/bin/sh
# Create or update both of Temporal's schemas, as the `temporal` role. Schemas only move forward.
set -eu
for pair in temporal:temporal temporal_visibility:visibility; do
  db=${pair%:*}
  versions=/etc/temporal/schema/postgresql/v12/${pair#*:}/versioned
  tool() {
    temporal-sql-tool --plugin postgres12 --ep postgres -p 5432 -u temporal --db "$db" "$@"
  }
  # A database without a schema has no version to update from yet.
  if ! tool update-schema -d "$versions" >/dev/null 2>&1; then
    tool setup-schema -v 0.0
    tool update-schema -d "$versions"
  fi
  echo "schema of $db is current"
done
