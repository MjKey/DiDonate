#!/usr/bin/env bash
set -euo pipefail

CONTAINER="${DB_CONTAINER:-didonate-db-1}"
DB_USER="${POSTGRES_USER:-didonate}"
DB_NAME="${POSTGRES_DB:-didonate}"

docker exec -i "$CONTAINER" psql -U "$DB_USER" -d "$DB_NAME" -v ON_ERROR_STOP=1 <<'SQL'
DELETE FROM sessions WHERE expires_at < NOW();
DELETE FROM oauth_states WHERE expires_at < NOW();
DELETE FROM desktop_auth_codes WHERE expires_at < NOW();
SQL

echo "Expired sessions and OAuth tokens cleaned up."
