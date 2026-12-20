#!/usr/bin/env bash
set -euo pipefail

# Creates a compressed custom-format PostgreSQL backup using pg_dump.
# Usage: DATABASE_URL=postgres://... ./scripts/backup-postgres.sh [output_dir]

if [[ -z "${DATABASE_URL:-}" ]]; then
  echo "Error: DATABASE_URL environment variable is required." >&2
  exit 1
fi

BACKUP_DIR="${1:-./backups}"
mkdir -p "${BACKUP_DIR}"

TIMESTAMP="$(date -u +%Y%m%dT%H%M%SZ)"
OUT_FILE="${BACKUP_DIR}/junto-${TIMESTAMP}.dump"

echo "Backing up PostgreSQL to ${OUT_FILE}..."
pg_dump --format=custom --no-owner --no-privileges --file="${OUT_FILE}" "${DATABASE_URL}"
echo "Backup complete: ${OUT_FILE}"
