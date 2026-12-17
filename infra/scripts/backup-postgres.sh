#!/usr/bin/env bash
set -euo pipefail

BACKUP_DIR="${BACKUP_DIR:-/opt/didonate/backups}"
CONTAINER="${DB_CONTAINER:-didonate-db-1}"
DB_USER="${POSTGRES_USER:-didonate}"
DB_NAME="${POSTGRES_DB:-didonate}"
RETENTION_DAYS="${RETENTION_DAYS:-14}"

mkdir -p "$BACKUP_DIR"
STAMP="$(date -u +%Y%m%dT%H%M%SZ)"
OUT_FILE="$BACKUP_DIR/didonate_${STAMP}.dump"

docker exec "$CONTAINER" pg_dump -U "$DB_USER" -Fc "$DB_NAME" > "$OUT_FILE"
chmod 600 "$OUT_FILE"

find "$BACKUP_DIR" -type f -name 'didonate_*.dump' -mtime +"$RETENTION_DAYS" -delete
echo "Backup saved: $OUT_FILE"
